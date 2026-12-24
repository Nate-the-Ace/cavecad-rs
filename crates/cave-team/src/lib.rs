//! Trips, teams and cavers: who worked on a cave. Pure rules on the document; no file, clock or entropy access
//! (wasm32-safe). Every edit is returned as ordinary [`Action`]s, so it merges, syncs and undoes like any other.
//!
//! - A **caver** (`Kind::Caver`) is one person who worked on the cave. Its id comes from the name with case and spaces
//!   ignored ([`caver_id`]), so two devices that type "Ana Ruiz" and "ana ruiz" offline make one caver. A rename sets
//!   `CaverName` and keeps the id.
//! - A **trip member** (`Kind::TripMember`) is one person on one trip. Its id comes from trip and caver
//!   ([`member_id`]), so two devices adding Ana to the same trip agree, and Ana added on one phone and Ben on another
//!   are both kept. Taking someone off a trip removes that member entity.
//! - `TripTeam` (free text) keeps its meaning. Imports fill it and [`import_team`] makes cavers and members from it
//!   (split on commas, semicolons and "and"); a written name no member stands for yet shows as a written chip
//!   ([`team`]) and the trip's next team edit makes it a member, so no name is lost; team edits rewrite `TripTeam` so an older
//!   CaveCAD still reads the team; exports write [`team_text`].
//! - **Merge** ([`merge`]) moves every place of one caver onto another (new member entities, the old ones removed) and
//!   records `CaverMergedInto` on the merged caver instead of removing it. [`resolve`] follows that record, so a place
//!   another device gave the merged caver before the sync is shown under the caver it was merged into; it is a field
//!   like any other, so the result is the same in any sync order (two cavers merged into each other on two devices
//!   resolve to the one with the smaller id).
//! - **Near-duplicates** ([`looks_alike`]): the Cavers list asks "like Ana Ruiz?" beside a caver whose name is one slip
//!   or an initial away from another's, with a one-tap Merge.
//! - **Roles** are free text; the trip sheet's five ([`ROLES`]) are kept in one spelling ([`canonical_role`]). Who took
//!   a station photo (`PhotoBy`) is the trip member tagged `photographer` ([`capture_photographer`]); Merge credits a
//!   merged caver's photos to the survivor and [`photo_by`] resolves a credit given meanwhile on another device.
//! - A trip's **station prefix** (`TripPrefix`, [`check_prefix`]) keeps teams from handing out the same station names;
//!   [`prefix_clashes`] names the other trips that already use it. `TripStartStation` is where the trip starts.

use cave_doc::{Action, Document, Entity, Field, Kind, Value};
use cave_id::Id;
use serde::Serialize;
use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet};

/// The longest name, note or role kept, in characters.
pub const MAX_TEXT: usize = 200;
/// The longest station prefix, in characters.
pub const MAX_PREFIX: usize = 8;
/// The role of the person who takes the trip's photos: a photo taken on the trip is credited to them (`PhotoBy`).
pub const PHOTOGRAPHER: &str = "photographer";
/// The views a member may draw on the trip's phones (cave mode), in the order they are kept.
pub const DRAWS: [&str; 3] = ["plan", "profile", "section"];

/// Draws as they are kept: the known views named in `draws` (any case, separated by commas or spaces), each once, in
/// [`DRAWS`] order, comma-separated; anything else is dropped.
pub fn canonical_draws(draws: &str) -> String {
    let named: BTreeSet<String> = draws
        .split(|c: char| c == ',' || c.is_whitespace())
        .map(|w| w.trim().to_lowercase())
        .filter(|w| !w.is_empty())
        .collect();
    DRAWS
        .iter()
        .filter(|d| named.contains(**d))
        .copied()
        .collect::<Vec<_>>()
        .join(",")
}

/// The five roles the trip sheet offers as buttons. Any other role is typed text (`MemberRole` is free text).
pub const ROLES: [&str; 5] = ["instruments", "book", "sketch", "point", PHOTOGRAPHER];

/// A role as it is kept: one of [`ROLES`] whatever its case, "photo" and "photography" (and "photos") read as
/// `photographer`, anything else as typed (trimmed, at most [`MAX_TEXT`] characters).
pub fn canonical_role(role: &str) -> String {
    let r = clean(role);
    let low = r.to_lowercase();
    if let Some(known) = ROLES.iter().find(|k| **k == low) {
        return (*known).to_string();
    }
    match low.as_str() {
        "photo" | "photos" | "photography" => PHOTOGRAPHER.to_string(),
        _ => r,
    }
}

/// Why a team edit was refused.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TeamError {
    /// The trip is not in the cave.
    NoSuchTrip,
    /// The caver is not in the cave, or not on that trip.
    NoSuchCaver,
    /// The station is not in the cave.
    NoSuchStation,
    /// A caver's name is empty (or only spaces).
    EmptyName,
    /// A caver cannot be merged into itself.
    SameCaver,
    /// The photo is not in the cave.
    NoSuchPhoto,
    /// The voice note is not in the cave.
    NoSuchNote,
    /// The station prefix cannot be used; the words say why.
    BadPrefix(&'static str),
}

impl std::fmt::Display for TeamError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            TeamError::NoSuchTrip => write!(f, "there is no such trip"),
            TeamError::NoSuchCaver => write!(f, "there is no such caver"),
            TeamError::NoSuchStation => write!(f, "there is no such station"),
            TeamError::EmptyName => write!(f, "a caver needs a name"),
            TeamError::SameCaver => write!(f, "a caver cannot be merged into itself"),
            TeamError::NoSuchPhoto => write!(f, "there is no such photo"),
            TeamError::NoSuchNote => write!(f, "there is no such voice note"),
            TeamError::BadPrefix(why) => write!(f, "{why}"),
        }
    }
}

impl std::error::Error for TeamError {}

/// One person on a trip, as the team field shows them.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Member {
    /// The member entity's id ([`member_id`]).
    pub id: Id,
    /// The caver.
    pub caver: Id,
    /// The caver's name.
    pub name: String,
    /// What they did on the trip, or empty.
    pub role: String,
    /// The views they draw on the trip's phones ([`DRAWS`], comma-separated in that order), or empty.
    pub draws: String,
    /// A name only written in the trip's `TripTeam` so far: no caver or member exists for it yet (the trip's first team
    /// edit makes them).
    pub written: bool,
}

/// One person in the Cavers list.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Contributor {
    /// The caver, or `None` for someone who only edited the cave (the file's people table).
    pub id: Option<Id>,
    /// Their name.
    pub name: String,
    /// The note kept about them.
    pub note: String,
    /// How many trips they were on.
    pub trips: usize,
    /// The date of their first dated trip (`YYYY-MM-DD`), or empty.
    pub first: String,
    /// The date of their last dated trip, or empty.
    pub last: String,
    /// The roles they had on their trips, each once, in order.
    pub roles: Vec<String>,
    /// They edited the cave in CaveCAD.
    pub edited: bool,
    /// Another caver whose name looks like a slip of this one's ([`looks_alike`]): the one to offer "like …? · Merge"
    /// into. Set on the one of the pair with fewer trips.
    pub like: Option<Id>,
    /// That caver's name, or empty.
    pub like_name: String,
}

/// A name as names are matched: lower case, every space removed (`" Ana  Ruiz"` and `"ana ruiz"` are one person).
pub fn name_key(name: &str) -> String {
    name.chars()
        .filter(|c| !c.is_whitespace())
        .flat_map(char::to_lowercase)
        .collect()
}

/// The id of the caver called `name`: the same on every device, so the same person typed twice is one caver. `None`
/// for a name with nothing in it.
pub fn caver_id(name: &str) -> Option<Id> {
    let key = name_key(name);
    (!key.is_empty()).then(|| Id::from_name(&format!("caver|{key}")))
}

/// The id of `caver`'s place on `trip`: the same on every device.
pub fn member_id(trip: Id, caver: Id) -> Id {
    Id::from_name(&format!("trip-member|{trip}|{caver}"))
}

fn clean(text: &str) -> String {
    text.trim().chars().take(MAX_TEXT).collect()
}

/// The names in a written team, split on commas, semicolons and the word "and" (any case, standing alone), each once.
/// A role written after a name in brackets ("Ana Ruiz (book)", as Compass files carry it) is not part of the name.
pub fn split_team(text: &str) -> Vec<String> {
    split_team_roles(text).into_iter().map(|(n, _)| n).collect()
}

/// The names in a written team with the role written after each in brackets ("Ana Ruiz (book), Ben Ott" gives
/// `("Ana Ruiz", "book")` and `("Ben Ott", "")`), split as [`split_team`] splits them, each name once.
pub fn split_team_roles(text: &str) -> Vec<(String, String)> {
    let mut out = Vec::new();
    let mut seen = BTreeSet::new();
    for part in text.split([',', ';']) {
        for piece in split_and(part) {
            let (name, role) = strip_role(&piece);
            if !name.is_empty() && seen.insert(name_key(&name)) {
                out.push((name, role));
            }
        }
    }
    out
}

/// A written name and the role in brackets at its end, if any: "Ana Ruiz (book)" is Ana Ruiz, book.
fn strip_role(piece: &str) -> (String, String) {
    let p = piece.trim();
    if let Some(body) = p.strip_suffix(')')
        && let Some(open) = body.rfind('(')
    {
        let name = clean(&body[..open]);
        if !name.is_empty() {
            return (name, clean(&body[open + 1..]));
        }
    }
    (clean(p), String::new())
}

/// `part` split on the word "and": "Ana and Ben" is two names, "Andy Sandal" one.
fn split_and(part: &str) -> Vec<String> {
    let mut out = vec![String::new()];
    for word in part.split_whitespace() {
        if word.eq_ignore_ascii_case("and") {
            out.push(String::new());
        } else if let Some(last) = out.last_mut() {
            if !last.is_empty() {
                last.push(' ');
            }
            last.push_str(word);
        }
    }
    out
}

fn trip_of(doc: &Document, trip: Id) -> Result<&Entity, TeamError> {
    doc.entity(trip)
        .filter(|e| e.kind() == Kind::Trip)
        .ok_or(TeamError::NoSuchTrip)
}

fn caver_of(doc: &Document, caver: Id) -> Result<&Entity, TeamError> {
    doc.entity(caver)
        .filter(|e| e.kind() == Kind::Caver)
        .ok_or(TeamError::NoSuchCaver)
}

/// The caver `caver` stands for now: itself, or the caver it was merged into (`CaverMergedInto`, followed through
/// further merges). Two cavers merged into each other on two devices before a sync make a loop; the one with the
/// smallest id in the loop stands for them all, on every device, whatever order the merges arrived in.
pub fn resolve(doc: &Document, caver: Id) -> Id {
    let mut seen = vec![caver];
    let mut at = caver;
    loop {
        let next = caver_of(doc, at)
            .ok()
            .and_then(|e| e.reference(Field::CaverMergedInto))
            .filter(|n| caver_of(doc, *n).is_ok());
        let Some(next) = next else { return at };
        if let Some(i) = seen.iter().position(|s| *s == next) {
            return seen[i..].iter().copied().min().unwrap_or(next);
        }
        seen.push(next);
        at = next;
    }
}

/// Whether two names are probably one person typed two ways, to ask "like Ana Ruiz?" with a one-tap Merge. Field books
/// show two slips over and over, and only those are flagged: one letter wrong, missing or extra ("Ana Ruis",
/// "Anna Ruiz"), on names of five letters or more so short names (Al Li, Al Lu) are not paired; and an initial in place
/// of the first name with the same surname ("A. Ruiz", "N. Schonegg"). Anything further apart is more often two
/// people. Names with the same key are not "alike" here: typed, they are one caver; two cavers that came to share one
/// (a rename onto a name another device had typed) are paired for Merge by [`contributors`].
pub fn looks_alike(a: &str, b: &str) -> bool {
    let (ka, kb) = (name_key(a), name_key(b));
    if ka == kb || ka.is_empty() || kb.is_empty() {
        return false;
    }
    if ka.chars().count() >= 5 && kb.chars().count() >= 5 && within_one_edit(&ka, &kb) {
        return true;
    }
    let words = |s: &str| -> Vec<String> {
        s.split_whitespace()
            .map(|w| w.trim_matches('.').to_lowercase())
            .filter(|w| !w.is_empty())
            .collect()
    };
    let (wa, wb) = (words(a), words(b));
    if wa.len() < 2 || wb.len() < 2 || wa.last() != wb.last() {
        return false;
    }
    let initial = |short: &str, long: &str| {
        short.chars().count() == 1 && long.chars().count() > 1 && long.starts_with(short)
    };
    initial(&wa[0], &wb[0]) || initial(&wb[0], &wa[0])
}

/// One letter changed, added or taken away turns `a` into `b` (they differ).
fn within_one_edit(a: &str, b: &str) -> bool {
    let (a, b): (Vec<char>, Vec<char>) = (a.chars().collect(), b.chars().collect());
    let (s, l) = if a.len() <= b.len() { (a, b) } else { (b, a) };
    if l.len() - s.len() > 1 {
        return false;
    }
    let mut i = 0;
    while i < s.len() && s[i] == l[i] {
        i += 1;
    }
    if i == s.len() {
        return true;
    }
    if s.len() == l.len() {
        s[i + 1..] == l[i + 1..]
    } else {
        s[i..] == l[i + 1..]
    }
}

/// The live caver (not merged away) whose name is now `name`, case and spaces ignored. A renamed caver keeps the id
/// its first name gave it, so typing its new name must find it here, not hash the name into a second caver. Of several
/// with that name (two devices named two cavers alike before a sync), the one whose id the name gives, else the
/// smallest id: the same on every device.
fn caver_named(doc: &Document, name: &str) -> Option<Id> {
    let key = name_key(name);
    if key.is_empty() {
        return None;
    }
    let hashed = caver_id(name);
    let found: Vec<Id> = doc
        .ids_of(Kind::Caver)
        .into_iter()
        .filter(|id| resolve(doc, *id) == *id)
        .filter(|id| {
            doc.entity(*id)
                .is_some_and(|c| name_key(&c.text(Field::CaverName)) == key)
        })
        .collect();
    match hashed {
        Some(h) if found.contains(&h) => Some(h),
        _ => found.into_iter().min(),
    }
}

/// The caver a typed `name` stands for, without making one: a live caver called that now ([`caver_named`]), else the
/// caver the name's own id is (as it stands now, [`resolve`]), else the id a new caver of that name would get.
fn caver_for_name(doc: &Document, name: &str) -> Option<Id> {
    if let Some(found) = caver_named(doc, name) {
        return Some(found);
    }
    let id = caver_id(name)?;
    Some(if caver_of(doc, id).is_ok() {
        resolve(doc, id)
    } else {
        id
    })
}

/// The actions that make sure a caver called `name` is in the cave: none when a live caver is called that now (a
/// renamed caver is found by its new name) or the name's own id is a caver (its name as first typed is kept), else
/// make it with the name as typed. Returns its id too.
pub fn ensure_caver(doc: &Document, name: &str) -> Result<(Id, Vec<Action>), TeamError> {
    let name = clean(name);
    let id = caver_for_name(doc, &name).ok_or(TeamError::EmptyName)?;
    if caver_of(doc, id).is_ok() {
        return Ok((id, Vec::new()));
    }
    Ok((
        id,
        vec![
            Action::Create {
                id,
                kind: Kind::Caver,
            },
            Action::Set {
                id,
                field: Field::CaverName,
                value: Value::Text(name),
            },
        ],
    ))
}

/// Makes `caver`'s place on `trip`. A place taken away before keeps its old fields; its role is cleared, so someone
/// put back on a trip does not come back with the role they had before.
fn member_actions(doc: &Document, trip: Id, caver: Id) -> Vec<Action> {
    let id = member_id(trip, caver);
    let mut out = vec![
        Action::Create {
            id,
            kind: Kind::TripMember,
        },
        Action::Set {
            id,
            field: Field::MemberTrip,
            value: Value::Ref(Some(trip)),
        },
        Action::Set {
            id,
            field: Field::MemberCaver,
            value: Value::Ref(Some(caver)),
        },
    ];
    if doc.was_removed(id) {
        out.push(Action::Set {
            id,
            field: Field::MemberRole,
            value: Value::Text(String::new()),
        });
    }
    out
}

/// Every live place on the trip (`TripMember` entities), whoever they stand for now: two places may stand for one
/// caver (one under a caver merged away on another device), so this is what removing a trip's team removes.
pub fn places(doc: &Document, trip: Id) -> Vec<Id> {
    doc.ids_of(Kind::TripMember)
        .into_iter()
        .filter(|id| {
            doc.entity(*id)
                .is_some_and(|m| m.reference(Field::MemberTrip) == Some(trip))
        })
        .collect()
}

/// The trip's members (live, with a live caver), each under the caver it stands for now ([`resolve`]), by name. Two
/// places that stand for one caver (a place given to a merged-away caver on another device before the sync) are one:
/// the place made for that caver itself is kept, with a role from either.
pub fn members(doc: &Document, trip: Id) -> Vec<Member> {
    let mut by: BTreeMap<Id, Member> = BTreeMap::new();
    for id in doc.ids_of(Kind::TripMember) {
        let Some(m) = doc.entity(id) else { continue };
        if m.reference(Field::MemberTrip) != Some(trip) {
            continue;
        }
        let Some(caver) = m.reference(Field::MemberCaver) else {
            continue;
        };
        if caver_of(doc, caver).is_err() {
            continue;
        }
        let now = resolve(doc, caver);
        let Ok(c) = caver_of(doc, now) else { continue };
        let place = Member {
            id,
            caver: now,
            name: c.text(Field::CaverName),
            role: m.text(Field::MemberRole),
            draws: m.text(Field::MemberDraws),
            written: false,
        };
        match by.get_mut(&now) {
            None => {
                by.insert(now, place);
            }
            Some(have) => {
                if id == member_id(trip, now) {
                    let role = if place.role.is_empty() {
                        have.role.clone()
                    } else {
                        place.role.clone()
                    };
                    let draws = if place.draws.is_empty() {
                        have.draws.clone()
                    } else {
                        place.draws.clone()
                    };
                    *have = Member {
                        role,
                        draws,
                        ..place
                    };
                } else {
                    if have.role.is_empty() {
                        have.role = place.role;
                    }
                    if have.draws.is_empty() {
                        have.draws = place.draws;
                    }
                }
            }
        }
    }
    let mut out: Vec<Member> = by.into_values().collect();
    out.sort_by(|a, b| {
        name_key(&a.name)
            .cmp(&name_key(&b.name))
            .then(a.caver.cmp(&b.caver))
    });
    out
}

/// The names in the trip's written team (`TripTeam`) that no member stands for yet, each with the caver it would be
/// ([`caver_for_name`]), in written order, each caver once. A name matches a member by name key or by caver (a written
/// name a caver was since renamed from still names that caver).
fn written_only(doc: &Document, trip: Id, live: &[Member]) -> Vec<(String, Id, String)> {
    let Ok(t) = trip_of(doc, trip) else {
        return Vec::new();
    };
    let keys: BTreeSet<String> = live.iter().map(|m| name_key(&m.name)).collect();
    let mut cavers: BTreeSet<Id> = live.iter().map(|m| m.caver).collect();
    split_team_roles(&t.text(Field::TripTeam))
        .into_iter()
        .filter_map(|(name, role)| {
            if keys.contains(&name_key(&name)) {
                return None;
            }
            let caver = caver_for_name(doc, &name)?;
            cavers
                .insert(caver)
                .then(|| (name, caver, canonical_role(&role)))
        })
        .collect()
}

/// The trip's team as people see it: its members and, marked `written`, the names its written team (`TripTeam`) has
/// that no member stands for yet (an import, an older CaveCAD, or another device's team text); in the order the written
/// team names them, the rest of the members after, by name. A written name is never dropped from view: the trip's next
/// team edit makes it a member. (A person taken off on one device while another device rewrote the team text before
/// the sync can come back as a written name; taking them off again removes it.)
pub fn team(doc: &Document, trip: Id) -> Vec<Member> {
    let Ok(t) = trip_of(doc, trip) else {
        return Vec::new();
    };
    let typed = split_team(&t.text(Field::TripTeam));
    let mut live = members(doc, trip);
    let mut extra = written_only(doc, trip, &live);
    let mut out = Vec::new();
    for n in &typed {
        let k = name_key(n);
        if let Some(i) = live.iter().position(|m| name_key(&m.name) == k) {
            out.push(live.remove(i));
        } else if let Some(i) = extra.iter().position(|(w, _, _)| name_key(w) == k) {
            let (name, caver, role) = extra.remove(i);
            out.push(Member {
                id: member_id(trip, caver),
                caver,
                name,
                role,
                draws: String::new(),
                written: true,
            });
        } else if let Some(caver) = caver_for_name(doc, n)
            && let Some(i) = live.iter().position(|m| m.caver == caver)
        {
            out.push(live.remove(i));
        }
    }
    out.extend(live);
    out
}

/// What a survey file's team line says for the trip: whenever the trip has members, its team's names as they are
/// called now ([`team`], written names no member has yet included), joined with ", " so every writer can split them;
/// the written team as it is for a trip with no members.
pub fn team_text(doc: &Document, trip: Id) -> String {
    let Ok(t) = trip_of(doc, trip) else {
        return String::new();
    };
    if members(doc, trip).is_empty() {
        return t.text(Field::TripTeam);
    }
    team(doc, trip)
        .into_iter()
        .map(|m| m.name)
        .collect::<Vec<_>>()
        .join(", ")
}

/// Sets `TripTeam` to `names` (so an older CaveCAD still reads the team), when it differs.
///
/// The team text is one field written whole, so two devices that change a trip's team before a sync each write their
/// own text and the later write wins. That is kept on purpose: an older CaveCAD reads only `TripTeam`, so member edits
/// must keep writing it. Nothing is lost by it: the members are the team (a name missing from the winning text is
/// still a member and shows), and a name the winning text has that no member has shows as a written chip ([`team`])
/// and becomes a member on the next team edit. A person taken off on one device can so come back as a written chip
/// from the other device's text; taking them off again removes it.
fn team_text_actions(doc: &Document, trip: Id, names: &[String]) -> Vec<Action> {
    let text = names.join(", ");
    match doc.entity(trip) {
        Some(t) if t.text(Field::TripTeam) != text => vec![Action::Set {
            id: trip,
            field: Field::TripTeam,
            value: Value::Text(text),
        }],
        _ => Vec::new(),
    }
}

fn import_except(doc: &Document, trip: Id, except: Option<Id>) -> Vec<Action> {
    let live = members(doc, trip);
    let mut actions = Vec::new();
    for (name, _, role) in written_only(doc, trip, &live) {
        let Ok((caver, made)) = ensure_caver(doc, &name) else {
            continue;
        };
        if Some(caver) == except {
            continue;
        }
        actions.extend(made);
        actions.extend(member_actions(doc, trip, caver));
        if !role.is_empty() {
            actions.push(Action::Set {
                id: member_id(trip, caver),
                field: Field::MemberRole,
                value: Value::Text(role),
            });
        }
    }
    actions
}

/// The actions that turn the names of a trip's written team (`TripTeam`) that no member stands for yet into cavers and
/// members; nothing when every name has a member. Imports call it for every trip; the team edits call it first so no
/// written name is lost (never overwritten away by the team text the edit writes).
pub fn import_team(doc: &Document, trip: Id) -> Vec<Action> {
    import_except(doc, trip, None)
}

/// Puts the caver called `name` on the trip (making the caver when the cave has none of that name; a renamed caver is
/// found by its new name). Nothing when they are on it already.
pub fn add_member(doc: &Document, trip: Id, name: &str) -> Result<Vec<Action>, TeamError> {
    trip_of(doc, trip)?;
    let (caver, made) = ensure_caver(doc, name)?;
    put_on_trip(doc, trip, caver, made, clean(name))
}

/// Puts the cave's caver `caver` on the trip, by id (a pick from this cave's own cavers: no name is matched, so two
/// cavers that share a name are never mixed up). Nothing when they are on it already.
pub fn add_caver(doc: &Document, trip: Id, caver: Id) -> Result<Vec<Action>, TeamError> {
    trip_of(doc, trip)?;
    caver_of(doc, caver)?;
    let caver = resolve(doc, caver);
    put_on_trip(doc, trip, caver, Vec::new(), String::new())
}

fn put_on_trip(
    doc: &Document,
    trip: Id,
    caver: Id,
    made: Vec<Action>,
    typed: String,
) -> Result<Vec<Action>, TeamError> {
    let before = team(doc, trip);
    let mut actions = import_team(doc, trip);
    if before.iter().any(|m| m.caver == caver) {
        return Ok(actions);
    }
    let shown = caver_of(doc, caver)
        .map(|c| c.text(Field::CaverName))
        .unwrap_or(typed);
    actions.extend(made);
    actions.extend(member_actions(doc, trip, caver));
    let mut names: Vec<String> = before.into_iter().map(|m| m.name).collect();
    names.push(shown);
    actions.extend(team_text_actions(doc, trip, &names));
    Ok(actions)
}

/// Takes `caver` off the trip (the caver stays in the cave). Nothing when they are not on it.
pub fn remove_member(doc: &Document, trip: Id, caver: Id) -> Result<Vec<Action>, TeamError> {
    trip_of(doc, trip)?;
    let before = team(doc, trip);
    if !before.iter().any(|m| m.caver == caver) {
        return Ok(Vec::new());
    }
    let mut actions = import_except(doc, trip, Some(caver));
    // every place that stands for this caver on the trip (one of them may be under a merged-away name)
    for id in doc.ids_of(Kind::TripMember) {
        let Some(m) = doc.entity(id) else { continue };
        if m.reference(Field::MemberTrip) == Some(trip)
            && m.reference(Field::MemberCaver)
                .is_some_and(|c| resolve(doc, c) == caver)
        {
            actions.push(Action::Remove {
                id,
                kind: Kind::TripMember,
            });
        }
    }
    let names: Vec<String> = before
        .into_iter()
        .filter(|m| m.caver != caver)
        .map(|m| m.name)
        .collect();
    actions.extend(team_text_actions(doc, trip, &names));
    Ok(actions)
}

/// Sets what `caver` did on the trip (empty clears it; the role is kept as [`canonical_role`] reads it).
pub fn set_role(doc: &Document, trip: Id, caver: Id, role: &str) -> Result<Vec<Action>, TeamError> {
    trip_of(doc, trip)?;
    let now = team(doc, trip)
        .into_iter()
        .find(|m| m.caver == caver)
        .ok_or(TeamError::NoSuchCaver)?;
    let role = canonical_role(role);
    if now.role == role {
        return Ok(Vec::new());
    }
    let mut actions = import_team(doc, trip);
    actions.push(Action::Set {
        id: now.id,
        field: Field::MemberRole,
        value: Value::Text(role),
    });
    Ok(actions)
}

/// Sets the views `caver` draws on the trip's phones (cave mode; kept as [`canonical_draws`] reads it, empty for none).
pub fn set_draws(
    doc: &Document,
    trip: Id,
    caver: Id,
    draws: &str,
) -> Result<Vec<Action>, TeamError> {
    trip_of(doc, trip)?;
    let now = team(doc, trip)
        .into_iter()
        .find(|m| m.caver == caver)
        .ok_or(TeamError::NoSuchCaver)?;
    let draws = canonical_draws(draws);
    if now.draws == draws {
        return Ok(Vec::new());
    }
    let mut actions = import_team(doc, trip);
    actions.push(Action::Set {
        id: now.id,
        field: Field::MemberDraws,
        value: Value::Text(draws),
    });
    Ok(actions)
}

/// Renames a caver. The id stays; a name that is now another caver's too is left for Merge.
pub fn rename(doc: &Document, caver: Id, name: &str) -> Result<Vec<Action>, TeamError> {
    let c = caver_of(doc, caver)?;
    let name = clean(name);
    if name.is_empty() {
        return Err(TeamError::EmptyName);
    }
    if c.text(Field::CaverName) == name {
        return Ok(Vec::new());
    }
    Ok(vec![Action::Set {
        id: caver,
        field: Field::CaverName,
        value: Value::Text(name),
    }])
}

/// Sets the note kept about a caver (empty clears it).
pub fn set_note(doc: &Document, caver: Id, note: &str) -> Result<Vec<Action>, TeamError> {
    let c = caver_of(doc, caver)?;
    let note = clean(note);
    if c.text(Field::CaverNote) == note {
        return Ok(Vec::new());
    }
    Ok(vec![Action::Set {
        id: caver,
        field: Field::CaverNote,
        value: Value::Text(note),
    }])
}

/// Folds `from` into `into` (each taken as the caver it stands for now): every place `from` has on a trip moves to
/// `into` (a new member entity, the old one removed; a trip `into` was on already keeps one place), a role and a note
/// `into` lacks are kept, the photos `from` took (`PhotoBy`) are credited to `into`, and `from` is marked merged (`CaverMergedInto`), not removed, so a place another device gives
/// it before the next sync lands on `into` too. Undo clears the mark and puts the places back.
pub fn merge(doc: &Document, from: Id, into: Id) -> Result<Vec<Action>, TeamError> {
    caver_of(doc, from)?;
    caver_of(doc, into)?;
    let (from, into) = (resolve(doc, from), resolve(doc, into));
    if from == into {
        return Err(TeamError::SameCaver);
    }
    let f = caver_of(doc, from)?;
    let t = caver_of(doc, into)?;
    let mut actions = Vec::new();
    for id in doc.ids_of(Kind::TripMember) {
        let Some(m) = doc.entity(id) else { continue };
        if m.reference(Field::MemberCaver) != Some(from) {
            continue;
        }
        let Some(trip) = m.reference(Field::MemberTrip) else {
            continue;
        };
        let role = m.text(Field::MemberRole);
        let draws = m.text(Field::MemberDraws);
        actions.push(Action::Remove {
            id,
            kind: Kind::TripMember,
        });
        let target = member_id(trip, into);
        let (target_role, target_draws) = match doc.entity(target) {
            Some(e) => (e.text(Field::MemberRole), e.text(Field::MemberDraws)),
            None => {
                actions.extend(member_actions(doc, trip, into));
                (String::new(), String::new())
            }
        };
        if target_draws.is_empty() && !draws.is_empty() {
            actions.push(Action::Set {
                id: target,
                field: Field::MemberDraws,
                value: Value::Text(draws),
            });
        }
        if target_role.is_empty() && !role.is_empty() {
            actions.push(Action::Set {
                id: target,
                field: Field::MemberRole,
                value: Value::Text(role),
            });
        }
    }
    let note = f.text(Field::CaverNote);
    if t.text(Field::CaverNote).is_empty() && !note.is_empty() {
        actions.push(Action::Set {
            id: into,
            field: Field::CaverNote,
            value: Value::Text(note),
        });
    }
    // the photos `from` took are credited to `into` (a credit given on another device meanwhile resolves the same way)
    for photo in doc.ids_of(Kind::Photo) {
        if doc.entity(photo).and_then(|e| e.reference(Field::PhotoBy)) == Some(from) {
            actions.push(Action::Set {
                id: photo,
                field: Field::PhotoBy,
                value: Value::Ref(Some(into)),
            });
        }
    }
    // and the voice notes `from` recorded (`NoteBy`), the same way
    for note in doc.ids_of(Kind::VoiceNote) {
        if doc.entity(note).and_then(|e| e.reference(Field::NoteBy)) == Some(from) {
            actions.push(Action::Set {
                id: note,
                field: Field::NoteBy,
                value: Value::Ref(Some(into)),
            });
        }
    }
    actions.push(Action::Set {
        id: from,
        field: Field::CaverMergedInto,
        value: Value::Ref(Some(into)),
    });
    Ok(actions)
}

/// Everyone who worked on the cave: each caver (a merged-away caver is counted under the caver it was merged into) with
/// their trip count, first and last trip dates and roles, then each of `editors` (the names in the file's people table)
/// marked `edited`: on the caver of that name, or a row of its own. Every editor is listed, default device names
/// ("Laptop", "Phone") included (Nathan, 2026-12-11). By name; a caver whose name looks like a slip of another's
/// ([`looks_alike`]), or is the same name on a caver with another id (a rename onto a name another device had typed),
/// and who has fewer trips gets `like`. Derived each time; nothing is stored.
pub fn contributors(doc: &Document, editors: &[String]) -> Vec<Contributor> {
    // per caver: the trips (each once), first and last dates, roles
    type Tally = (BTreeSet<Id>, String, String, BTreeSet<String>);
    let mut by: BTreeMap<Id, Tally> = BTreeMap::new();
    for id in doc.ids_of(Kind::TripMember) {
        let Some(m) = doc.entity(id) else { continue };
        let (Some(c), Some(t)) = (
            m.reference(Field::MemberCaver),
            m.reference(Field::MemberTrip),
        ) else {
            continue;
        };
        if caver_of(doc, c).is_err() {
            continue;
        }
        let Ok(trip) = trip_of(doc, t) else { continue };
        let e = by.entry(resolve(doc, c)).or_default();
        if e.0.insert(t) {
            let date = trip.text(Field::TripDate);
            if !date.is_empty() {
                if e.1.is_empty() || date < e.1 {
                    e.1 = date.clone();
                }
                if date > e.2 {
                    e.2 = date;
                }
            }
        }
        let role = m.text(Field::MemberRole);
        if !role.is_empty() {
            e.3.insert(role);
        }
    }
    let mut out: Vec<Contributor> = doc
        .ids_of(Kind::Caver)
        .into_iter()
        .filter(|id| resolve(doc, *id) == *id)
        .filter_map(|id| {
            let c = doc.entity(id)?;
            let (trips, first, last, roles) = by.remove(&id).unwrap_or_default();
            Some(Contributor {
                id: Some(id),
                name: c.text(Field::CaverName),
                note: c.text(Field::CaverNote),
                trips: trips.len(),
                first,
                last,
                roles: roles.into_iter().collect(),
                edited: false,
                like: None,
                like_name: String::new(),
            })
        })
        .collect();
    for name in editors {
        let name = clean(name);
        let key = name_key(&name);
        if key.is_empty() {
            continue;
        }
        match out.iter_mut().find(|c| name_key(&c.name) == key) {
            Some(c) => c.edited = true,
            None => out.push(Contributor {
                id: None,
                name,
                note: String::new(),
                trips: 0,
                first: String::new(),
                last: String::new(),
                roles: Vec::new(),
                edited: true,
                like: None,
                like_name: String::new(),
            }),
        }
    }
    out.sort_by(|a, b| {
        name_key(&a.name)
            .cmp(&name_key(&b.name))
            .then(a.id.cmp(&b.id))
    });
    // of a look-alike pair the one kept is the one with more trips (as many: the earlier name, then the smaller id)
    let rank = |c: &Contributor| (c.trips, Reverse(name_key(&c.name)), Reverse(c.id));
    let likes: Vec<Option<usize>> = (0..out.len())
        .map(|i| {
            out[i].id?;
            (0..out.len())
                .filter(|&j| {
                    j != i
                        && out[j].id.is_some()
                        && (looks_alike(&out[i].name, &out[j].name)
                            || name_key(&out[i].name) == name_key(&out[j].name))
                        && rank(&out[j]) > rank(&out[i])
                })
                .max_by_key(|&j| rank(&out[j]))
        })
        .collect();
    for (i, like) in likes.into_iter().enumerate() {
        if let Some(j) = like {
            out[i].like = out[j].id;
            out[i].like_name = out[j].name.clone();
        }
    }
    out
}

/// A station prefix as it is kept (trimmed, in capitals: `b` is kept as `B`, so the stations it names, the clash
/// warning and the next free letter all agree whatever was typed), or why it cannot be one: letters, digits, `-` and `_`, at most
/// [`MAX_PREFIX`] characters, not ending in a digit (`B2` would read as `B` and 2). Empty is no prefix.
pub fn check_prefix(prefix: &str) -> Result<String, TeamError> {
    let p = prefix.trim();
    if p.is_empty() {
        return Ok(String::new());
    }
    if p.chars().count() > MAX_PREFIX {
        return Err(TeamError::BadPrefix(
            "a station prefix is at most 8 characters",
        ));
    }
    if !p
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
    {
        return Err(TeamError::BadPrefix(
            "a station prefix is letters and digits only",
        ));
    }
    if p.ends_with(|c: char| c.is_ascii_digit()) {
        return Err(TeamError::BadPrefix(
            "a station prefix must not end in a digit (B, not B2): the numbers come after it",
        ));
    }
    Ok(p.to_ascii_uppercase())
}

/// Sets the trip's station prefix (empty clears it).
pub fn set_prefix(doc: &Document, trip: Id, prefix: &str) -> Result<Vec<Action>, TeamError> {
    let t = trip_of(doc, trip)?;
    let p = check_prefix(prefix)?;
    if t.text(Field::TripPrefix) == p {
        return Ok(Vec::new());
    }
    Ok(vec![Action::Set {
        id: trip,
        field: Field::TripPrefix,
        value: Value::Text(p),
    }])
}

/// The names of the other trips that already use `prefix` (case ignored), in trip order. Empty for no prefix.
pub fn prefix_clashes(doc: &Document, trip: Id, prefix: &str) -> Vec<String> {
    let p = prefix.trim().to_lowercase();
    if p.is_empty() {
        return Vec::new();
    }
    let mut out: Vec<(f64, Id, String)> = doc
        .ids_of(Kind::Trip)
        .into_iter()
        .filter(|id| *id != trip)
        .filter_map(|id| {
            let e = doc.entity(id)?;
            if e.text(Field::TripPrefix).trim().to_lowercase() != p {
                return None;
            }
            let name = e.text(Field::TripName);
            Some((
                e.number(Field::TripOrder).unwrap_or(f64::MAX),
                id,
                if name.is_empty() {
                    "Untitled trip".to_string()
                } else {
                    name
                },
            ))
        })
        .collect();
    out.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
    out.into_iter().map(|(_, _, name)| name).collect()
}

/// The caver who took `photo` (its `PhotoBy`), as the caver it stands for now: a photo credited to a caver merged away
/// on another device shows the caver it was merged into. `None` when not known.
pub fn photo_by(doc: &Document, photo: Id) -> Option<Id> {
    let by = doc
        .entity(photo)
        .filter(|e| e.kind() == Kind::Photo)?
        .reference(Field::PhotoBy)?;
    caver_of(doc, by).ok()?;
    Some(resolve(doc, by))
}

/// Credits `photos` to `caver` (`None`: not known). Only the photos that differ are written.
pub fn set_photo_by(
    doc: &Document,
    photos: &[Id],
    caver: Option<Id>,
) -> Result<Vec<Action>, TeamError> {
    let caver = match caver {
        Some(c) => {
            caver_of(doc, c)?;
            Some(resolve(doc, c))
        }
        None => None,
    };
    let mut actions = Vec::new();
    for &photo in photos {
        let e = doc
            .entity(photo)
            .filter(|e| e.kind() == Kind::Photo)
            .ok_or(TeamError::NoSuchPhoto)?;
        if e.reference(Field::PhotoBy) != caver {
            actions.push(Action::Set {
                id: photo,
                field: Field::PhotoBy,
                value: Value::Ref(caver),
            });
        }
    }
    Ok(actions)
}

/// The caver who recorded voice note `note` (its `NoteBy`), as the caver it stands for now (a merged-away caver shows
/// the caver it was merged into). `None` when not known.
pub fn note_by(doc: &Document, note: Id) -> Option<Id> {
    let by = doc
        .entity(note)
        .filter(|e| e.kind() == Kind::VoiceNote)?
        .reference(Field::NoteBy)?;
    caver_of(doc, by).ok()?;
    Some(resolve(doc, by))
}

/// Says `notes` were recorded by `caver` (`None`: not known). Only the notes that differ are written.
pub fn set_note_by(
    doc: &Document,
    notes: &[Id],
    caver: Option<Id>,
) -> Result<Vec<Action>, TeamError> {
    let caver = match caver {
        Some(c) => {
            caver_of(doc, c)?;
            Some(resolve(doc, c))
        }
        None => None,
    };
    let mut actions = Vec::new();
    for &note in notes {
        let e = doc
            .entity(note)
            .filter(|e| e.kind() == Kind::VoiceNote)
            .ok_or(TeamError::NoSuchNote)?;
        if e.reference(Field::NoteBy) != caver {
            actions.push(Action::Set {
                id: note,
                field: Field::NoteBy,
                value: Value::Ref(caver),
            });
        }
    }
    Ok(actions)
}

/// Says `notes` were recorded by the caver called `name` (the person using the phone), making that caver when the cave
/// has none of that name (a name merged into another caver lands on it). Only the notes that differ are written.
pub fn set_note_by_name(
    doc: &Document,
    notes: &[Id],
    name: &str,
) -> Result<Vec<Action>, TeamError> {
    let (caver, mut actions) = ensure_caver(doc, name)?;
    for &note in notes {
        let e = doc
            .entity(note)
            .filter(|e| e.kind() == Kind::VoiceNote)
            .ok_or(TeamError::NoSuchNote)?;
        if e.reference(Field::NoteBy) != Some(caver) {
            actions.push(Action::Set {
                id: note,
                field: Field::NoteBy,
                value: Value::Ref(Some(caver)),
            });
        }
    }
    Ok(actions)
}

/// The trip's members tagged `photographer`, by name.
pub fn photographers(doc: &Document, trip: Id) -> Vec<Member> {
    team(doc, trip)
        .into_iter()
        .filter(|m| !m.written && m.role == PHOTOGRAPHER)
        .collect()
}

/// Who a photo taken now on `trip` is credited to: its one photographer; with several, `remembered` (the one picked
/// last on this device for this trip) when still one of them; else `None`, and the after-shot sheet offers the
/// picker. With no photographer on the trip, `None` too.
pub fn capture_photographer(doc: &Document, trip: Id, remembered: Option<Id>) -> Option<Id> {
    let found = photographers(doc, trip);
    match found.as_slice() {
        [one] => Some(one.caver),
        [] => None,
        many => {
            let r = remembered
                .filter(|r| caver_of(doc, *r).is_ok())
                .map(|r| resolve(doc, r))?;
            many.iter().any(|m| m.caver == r).then_some(r)
        }
    }
}

/// The prefix the trip sheet suggests: the first letter A-Z that no other trip uses as its prefix and no station name
/// starts with (letters, then only digits: `A7` uses A, `LS3` uses LS). Empty when every letter is taken. It knows only
/// this copy of the cave: two phones that have not synced suggest the same letter, so the trip sheet always tells the
/// teams to agree letters before they split up. Nothing here makes ids from the letter.
pub fn next_free_prefix(doc: &Document, trip: Id) -> String {
    let mut used: BTreeSet<String> = doc
        .ids_of(Kind::Trip)
        .into_iter()
        .filter(|id| *id != trip)
        .filter_map(|id| doc.entity(id))
        .map(|e| e.text(Field::TripPrefix).trim().to_uppercase())
        .filter(|p| !p.is_empty())
        .collect();
    for id in doc.ids_of(Kind::Station) {
        let Some(e) = doc.entity(id) else { continue };
        let label = e.text(Field::StationLabel);
        let label = label.trim();
        let letters: String = label
            .chars()
            .take_while(|c| c.is_ascii_alphabetic())
            .collect();
        let rest = &label[letters.len()..];
        if !letters.is_empty() && !rest.is_empty() && rest.chars().all(|c| c.is_ascii_digit()) {
            used.insert(letters.to_uppercase());
        }
    }
    ('A'..='Z')
        .map(String::from)
        .find(|l| !used.contains(l))
        .unwrap_or_default()
}

/// Sets the station the trip starts from (`None` clears it).
pub fn set_start(doc: &Document, trip: Id, station: Option<Id>) -> Result<Vec<Action>, TeamError> {
    let t = trip_of(doc, trip)?;
    if let Some(s) = station {
        doc.entity(s)
            .filter(|e| e.kind() == Kind::Station)
            .ok_or(TeamError::NoSuchStation)?;
    }
    if t.reference(Field::TripStartStation) == station {
        return Ok(Vec::new());
    }
    Ok(vec![Action::Set {
        id: trip,
        field: Field::TripStartStation,
        value: Value::Ref(station),
    }])
}

#[cfg(test)]
mod tests {
    #[test]
    fn draws_are_kept_as_known_views_in_order() {
        assert_eq!(super::canonical_draws("Section, plan"), "plan,section");
        assert_eq!(
            super::canonical_draws("profile profile PLAN"),
            "plan,profile"
        );
        assert_eq!(super::canonical_draws("sketch, , book"), "");
        assert_eq!(super::canonical_draws(""), "");
    }

    use super::*;
    use cave_doc::ActorId;

    fn cave() -> (Document, Id) {
        let mut d = Document::new(ActorId(1));
        let t = Id::from_name("test-trip");
        d.edit(vec![
            Action::Create {
                id: t,
                kind: Kind::Trip,
            },
            Action::Set {
                id: t,
                field: Field::TripName,
                value: Value::Text("Trip 1".into()),
            },
        ])
        .unwrap();
        (d, t)
    }

    fn run(d: &mut Document, f: impl FnOnce(&Document) -> Result<Vec<Action>, TeamError>) {
        let actions = f(d).unwrap();
        d.edit(actions).unwrap();
    }

    fn set(d: &mut Document, id: Id, field: Field, value: Value) {
        d.edit(vec![Action::Set { id, field, value }]).unwrap();
    }

    fn create(d: &mut Document, id: Id, kind: Kind) {
        d.edit(vec![Action::Create { id, kind }]).unwrap();
    }

    fn names(d: &Document, t: Id) -> Vec<String> {
        team(d, t).into_iter().map(|m| m.name).collect()
    }

    #[test]
    fn a_renamed_caver_is_found_by_its_new_name() {
        let (mut d, t) = cave();
        let t2 = Id::from_name("test-trip-2");
        create(&mut d, t2, Kind::Trip);
        run(&mut d, |d| add_member(d, t, "Ana Ruiz"));
        let ana = caver_id("Ana Ruiz").unwrap();
        run(&mut d, |d| rename(d, ana, "Ana Smith"));
        run(&mut d, |d| add_member(d, t2, "ana  smith"));
        assert_eq!(
            d.ids_of(Kind::Caver),
            [ana],
            "no second caver for the new name"
        );
        assert_eq!(team(&d, t2)[0].caver, ana);
        // a written name on an imported trip finds her by her new name too
        let t3 = Id::from_name("test-trip-3");
        create(&mut d, t3, Kind::Trip);
        set(&mut d, t3, Field::TripTeam, Value::Text("Ana Smith".into()));
        assert_eq!(team(&d, t3)[0].caver, ana);
        run(&mut d, |d| Ok(import_team(d, t3)));
        assert_eq!(d.ids_of(Kind::Caver), [ana]);
        // a pick from this cave goes by id
        let t4 = Id::from_name("test-trip-4");
        create(&mut d, t4, Kind::Trip);
        run(&mut d, |d| add_caver(d, t4, ana));
        assert_eq!(team(&d, t4)[0].caver, ana);
        assert_eq!(
            add_caver(&d, t4, Id::from_name("nobody")),
            Err(TeamError::NoSuchCaver)
        );
    }

    #[test]
    fn two_cavers_that_come_to_share_a_name_are_offered_merge() {
        // Ben Ott was typed on one device; on another, "Benny O" was renamed to "Ben Ott": after the sync two cavers
        // (two ids) share one name key
        let (mut d, t) = cave();
        run(&mut d, |d| add_member(d, t, "Ben Ott"));
        run(&mut d, |d| add_member(d, t, "Benny O"));
        let (ben, b) = (caver_id("Ben Ott").unwrap(), caver_id("Benny O").unwrap());
        assert!(contributors(&d, &[]).iter().all(|r| r.like.is_none()));
        run(&mut d, |d| rename(d, b, "Ben Ott"));
        let rows = contributors(&d, &[]);
        assert_eq!(rows.len(), 2);
        assert!(
            rows.iter().any(|r| r.like.is_some()),
            "one of the pair is offered Merge into the other"
        );
        // typing the name now lands on the one whose id the name gives
        let (found, made) = ensure_caver(&d, "ben ott").unwrap();
        assert_eq!((found, made.len()), (ben, 0));
        let loser = rows.iter().find(|r| r.like.is_some()).unwrap();
        let (from, into) = (loser.id.unwrap(), loser.like.unwrap());
        run(&mut d, |d| merge(d, from, into));
        assert!(contributors(&d, &[]).iter().all(|r| r.like.is_none()));
    }

    #[test]
    fn a_written_name_beside_members_shows_and_is_made_a_member_never_dropped() {
        // the trip has members; then an older CaveCAD (or another device's team text) writes a name no member has
        let (mut d, t) = cave();
        run(&mut d, |d| add_member(d, t, "Ana Ruiz"));
        set(
            &mut d,
            t,
            Field::TripTeam,
            Value::Text("Ana Ruiz, Ben Ott".into()),
        );
        let shown = team(&d, t);
        assert_eq!(names(&d, t), ["Ana Ruiz", "Ben Ott"]);
        assert!(
            !shown[0].written && shown[1].written,
            "Ben shows as a written chip"
        );
        assert_eq!(
            team_text(&d, t),
            "Ana Ruiz, Ben Ott",
            "and goes out in exports"
        );
        // the next team edit makes him a member and keeps him in the team text
        run(&mut d, |d| add_member(d, t, "Carl Hale"));
        assert_eq!(names(&d, t), ["Ana Ruiz", "Ben Ott", "Carl Hale"]);
        assert!(team(&d, t).iter().all(|m| !m.written));
        assert_eq!(d.ids_of(Kind::TripMember).len(), 3);
        assert_eq!(
            d.entity(t).unwrap().text(Field::TripTeam),
            "Ana Ruiz, Ben Ott, Carl Hale"
        );
        // taking a written name off is the edit that drops it
        set(
            &mut d,
            t,
            Field::TripTeam,
            Value::Text("Ana Ruiz, Ben Ott, Carl Hale, Dee Fox".into()),
        );
        let dee = caver_id("Dee Fox").unwrap();
        run(&mut d, |d| remove_member(d, t, dee));
        assert_eq!(names(&d, t), ["Ana Ruiz", "Ben Ott", "Carl Hale"]);
        assert!(d.entity(dee).is_none());
        // a role given to a written chip makes the member with it
        set(
            &mut d,
            t,
            Field::TripTeam,
            Value::Text("Ana Ruiz, Ben Ott, Carl Hale, Eve Ng".into()),
        );
        let eve = caver_id("Eve Ng").unwrap();
        run(&mut d, |d| set_role(d, t, eve, "sketch"));
        assert_eq!(team(&d, t)[3].role, "sketch");
        assert!(!team(&d, t)[3].written);
    }

    #[test]
    fn a_written_name_a_caver_was_renamed_from_is_that_member() {
        let (mut d, t) = cave();
        set(&mut d, t, Field::TripTeam, Value::Text("Ana Ruis".into()));
        run(&mut d, |d| Ok(import_team(d, t)));
        let ana = caver_id("Ana Ruis").unwrap();
        run(&mut d, |d| rename(d, ana, "Ana Ruiz"));
        assert_eq!(team(&d, t).len(), 1, "no written chip for her old name");
        assert!(import_team(&d, t).is_empty());
    }

    #[test]
    fn a_role_written_in_brackets_is_the_members_role() {
        assert_eq!(
            split_team_roles("Ana Ruiz (book), Ben Ott and Cy (photo)"),
            [
                ("Ana Ruiz".to_string(), "book".to_string()),
                ("Ben Ott".to_string(), String::new()),
                ("Cy".to_string(), "photo".to_string())
            ]
        );
        assert_eq!(
            split_team("(book)"),
            ["(book)"],
            "a bracket alone is a name"
        );
        let (mut d, t) = cave();
        set(
            &mut d,
            t,
            Field::TripTeam,
            Value::Text("Ana Ruiz (book), Cy Dee (photo)".into()),
        );
        assert_eq!(team(&d, t)[0].role, "book", "the written chip shows it");
        run(&mut d, |d| Ok(import_team(d, t)));
        let shown = team(&d, t);
        assert_eq!(
            shown
                .iter()
                .map(|m| (m.name.as_str(), m.role.as_str(), m.written))
                .collect::<Vec<_>>(),
            [("Ana Ruiz", "book", false), ("Cy Dee", PHOTOGRAPHER, false)]
        );
        assert!(
            import_team(&d, t).is_empty(),
            "no written leftover for a bracketed name"
        );
    }

    #[test]
    fn someone_put_back_on_a_trip_comes_back_without_their_old_role() {
        let (mut d, t) = cave();
        run(&mut d, |d| add_member(d, t, "Ana Ruiz"));
        let ana = caver_id("Ana Ruiz").unwrap();
        run(&mut d, |d| set_role(d, t, ana, "book"));
        run(&mut d, |d| remove_member(d, t, ana));
        run(&mut d, |d| add_member(d, t, "Ana Ruiz"));
        assert_eq!(team(&d, t)[0].role, "");
    }

    #[test]
    fn a_station_prefix_is_kept_in_capitals() {
        assert_eq!(check_prefix(" ls ").unwrap(), "LS");
        let (mut d, t) = cave();
        run(&mut d, |d| set_prefix(d, t, "b"));
        assert_eq!(d.entity(t).unwrap().text(Field::TripPrefix), "B");
        assert!(set_prefix(&d, t, "B").unwrap().is_empty());
    }

    #[test]
    fn a_name_key_ignores_case_and_spaces() {
        assert_eq!(name_key(" Ana  Ruiz "), "anaruiz");
        assert_eq!(caver_id("Ana Ruiz"), caver_id("ana ruiz"));
        assert_ne!(caver_id("Ana Ruiz"), caver_id("Ana Ruis"));
        assert_eq!(caver_id("   "), None);
    }

    #[test]
    fn a_written_team_splits_on_commas_semicolons_and_and() {
        assert_eq!(
            split_team("N. SCHONEGG, R. WEBB"),
            ["N. SCHONEGG", "R. WEBB"]
        );
        assert_eq!(
            split_team("Ana Ruiz and Ben Ott; carl"),
            ["Ana Ruiz", "Ben Ott", "carl"]
        );
        assert_eq!(
            split_team("Andy Sandal AND Brandon"),
            ["Andy Sandal", "Brandon"]
        );
        assert_eq!(split_team("Ana, ana ,, and"), ["Ana"]);
        assert!(split_team("").is_empty());
    }

    #[test]
    fn importing_a_trip_makes_its_cavers_and_members() {
        let (mut d, t) = cave();
        set(
            &mut d,
            t,
            Field::TripTeam,
            Value::Text("Ana Ruiz and Ben Ott".into()),
        );
        assert!(team(&d, t).iter().all(|m| m.written));
        run(&mut d, |d| Ok(import_team(d, t)));
        assert_eq!(d.ids_of(Kind::Caver).len(), 2);
        assert_eq!(names(&d, t), ["Ana Ruiz", "Ben Ott"]);
        assert!(team(&d, t).iter().all(|m| !m.written));
        assert!(
            import_team(&d, t).is_empty(),
            "a trip with members is not imported again"
        );
        assert_eq!(
            team_text(&d, t),
            "Ana Ruiz, Ben Ott",
            "a trip with members goes out as its members' names, split for every writer"
        );
    }

    #[test]
    fn adding_someone_twice_keeps_one_and_keeps_the_written_names() {
        let (mut d, t) = cave();
        set(
            &mut d,
            t,
            Field::TripTeam,
            Value::Text("Ana Ruiz; Ben Ott".into()),
        );
        run(&mut d, |d| add_member(d, t, "Carl Hale"));
        run(&mut d, |d| add_member(d, t, "carl  hale"));
        assert_eq!(names(&d, t), ["Ana Ruiz", "Ben Ott", "Carl Hale"]);
        assert_eq!(d.ids_of(Kind::TripMember).len(), 3);
        assert_eq!(
            d.entity(t).unwrap().text(Field::TripTeam),
            "Ana Ruiz, Ben Ott, Carl Hale"
        );
        assert_eq!(add_member(&d, t, "  "), Err(TeamError::EmptyName));
        assert_eq!(
            add_member(&d, Id::from_name("nowhere"), "Ana"),
            Err(TeamError::NoSuchTrip)
        );
    }

    #[test]
    fn taking_someone_off_a_trip_removes_only_their_place() {
        let (mut d, t) = cave();
        run(&mut d, |d| add_member(d, t, "Ana Ruiz"));
        run(&mut d, |d| add_member(d, t, "Ben Ott"));
        let ben = caver_id("Ben Ott").unwrap();
        run(&mut d, |d| remove_member(d, t, ben));
        assert_eq!(names(&d, t), ["Ana Ruiz"]);
        assert!(d.entity(ben).is_some(), "Ben stays a caver of the cave");
        assert_eq!(d.entity(t).unwrap().text(Field::TripTeam), "Ana Ruiz");
    }

    #[test]
    fn taking_a_written_name_off_makes_no_caver_for_it() {
        let (mut d, t) = cave();
        set(
            &mut d,
            t,
            Field::TripTeam,
            Value::Text("Ana Ruiz, Ben Ott".into()),
        );
        let ben = caver_id("Ben Ott").unwrap();
        run(&mut d, |d| remove_member(d, t, ben));
        assert!(d.entity(ben).is_none());
        assert_eq!(names(&d, t), ["Ana Ruiz"]);
        assert!(!team(&d, t)[0].written);
    }

    #[test]
    fn exports_name_the_members_as_they_are_called_now() {
        let (mut d, t) = cave();
        set(&mut d, t, Field::TripTeam, Value::Text("Ana Ruis".into()));
        run(&mut d, |d| Ok(import_team(d, t)));
        let ana = caver_id("Ana Ruis").unwrap();
        run(&mut d, |d| rename(d, ana, "Ana Ruiz"));
        assert_eq!(team_text(&d, t), "Ana Ruiz");
        assert_eq!(rename(&d, ana, " "), Err(TeamError::EmptyName));
    }

    #[test]
    fn merge_moves_every_trip_keeps_the_role_and_note_and_removes_the_typo() {
        let (mut d, t) = cave();
        let t2 = Id::from_name("test-trip-2");
        create(&mut d, t2, Kind::Trip);
        run(&mut d, |d| add_member(d, t, "Ana Ruis"));
        run(&mut d, |d| add_member(d, t2, "Ana Ruis"));
        run(&mut d, |d| add_member(d, t2, "Ana Ruiz"));
        let (typo, ana) = (caver_id("Ana Ruis").unwrap(), caver_id("Ana Ruiz").unwrap());
        run(&mut d, |d| set_role(d, t, typo, "book"));
        run(&mut d, |d| set_note(d, typo, "rigs the drop"));
        assert_eq!(merge(&d, ana, ana), Err(TeamError::SameCaver));
        run(&mut d, |d| merge(d, typo, ana));
        assert_eq!(
            resolve(&d, typo),
            ana,
            "the misspelt caver is kept as a record that it is Ana now"
        );
        assert!(!contributors(&d, &[]).iter().any(|c| c.id == Some(typo)));
        assert_eq!(team(&d, t)[0].caver, ana);
        assert_eq!(team(&d, t)[0].role, "book");
        assert_eq!(
            team(&d, t2).len(),
            1,
            "Ana was on trip 2 already: one place, not two"
        );
        assert_eq!(
            d.entity(ana).unwrap().text(Field::CaverNote),
            "rigs the drop"
        );
        // typing the misspelt name again lands on Ana, with no new caver
        run(&mut d, |d| add_member(d, t2, "Ana Ruis"));
        assert_eq!(team(&d, t2).len(), 1);
        assert_eq!(
            merge(&d, typo, ana),
            Err(TeamError::SameCaver),
            "already one"
        );
    }

    #[test]
    fn near_duplicate_names_are_one_slip_or_an_initial_apart() {
        assert!(looks_alike("Ana Ruiz", "Ana Ruis"));
        assert!(looks_alike("Ana Ruiz", "Anna Ruiz"));
        assert!(looks_alike("A. Ruiz", "Ana Ruiz"));
        assert!(looks_alike("N. SCHONEGG", "Nathan Schonegg"));
        assert!(
            !looks_alike("Ana Ruiz", "ana  ruiz"),
            "the same key is the same caver, not a look-alike"
        );
        assert!(!looks_alike("Al Li", "Al Lu"), "short names are not paired");
        assert!(!looks_alike("Ana Ruiz", "Ben Ruiz"));
        assert!(!looks_alike("Ana Ruiz", "Ana Ortiz"));
        assert!(!looks_alike("B. Ruiz", "Ana Ruiz"));
    }

    #[test]
    fn a_look_alike_with_fewer_trips_is_asked_like_the_other() {
        let (mut d, t) = cave();
        let t2 = Id::from_name("test-trip-2");
        create(&mut d, t2, Kind::Trip);
        run(&mut d, |d| add_member(d, t, "Ana Ruiz"));
        run(&mut d, |d| add_member(d, t2, "Ana Ruiz"));
        run(&mut d, |d| add_member(d, t2, "Anna Ruiz"));
        run(&mut d, |d| add_member(d, t, "Ben Ott"));
        let rows = contributors(&d, &[]);
        let anna = rows.iter().find(|r| r.name == "Anna Ruiz").unwrap();
        assert_eq!(
            (anna.like, anna.like_name.as_str()),
            (caver_id("Ana Ruiz"), "Ana Ruiz")
        );
        assert!(
            rows.iter()
                .filter(|r| r.name != "Anna Ruiz")
                .all(|r| r.like.is_none())
        );
    }

    #[test]
    fn roles_keep_one_spelling_and_photo_means_photographer() {
        assert_eq!(canonical_role(" Book "), "book");
        assert_eq!(canonical_role("Photographer"), "photographer");
        assert_eq!(canonical_role("photo"), "photographer");
        assert_eq!(canonical_role("Photography"), "photographer");
        assert_eq!(canonical_role(" rigging "), "rigging");
        assert_eq!(canonical_role(""), "");
        let (mut d, t) = cave();
        run(&mut d, |d| add_member(d, t, "Ana Ruiz"));
        let ana = caver_id("Ana Ruiz").unwrap();
        run(&mut d, |d| set_role(d, t, ana, "Photo"));
        assert_eq!(team(&d, t)[0].role, "photographer");
    }

    #[test]
    fn a_photo_is_credited_to_the_trips_photographer() {
        let (mut d, t) = cave();
        for n in ["Ana Ruiz", "Ben Ott", "Cy Dee"] {
            run(&mut d, |d| add_member(d, t, n));
        }
        let (ana, ben, cy) = (
            caver_id("Ana Ruiz").unwrap(),
            caver_id("Ben Ott").unwrap(),
            caver_id("Cy Dee").unwrap(),
        );
        assert_eq!(
            capture_photographer(&d, t, None),
            None,
            "no photographer: not known, the sheet asks"
        );
        run(&mut d, |d| set_role(d, t, ana, "photographer"));
        assert_eq!(
            capture_photographer(&d, t, Some(ben)),
            Some(ana),
            "one photographer: them"
        );
        run(&mut d, |d| set_role(d, t, ben, "photographer"));
        assert_eq!(
            capture_photographer(&d, t, Some(ben)),
            Some(ben),
            "several: the one picked last here"
        );
        assert_eq!(
            capture_photographer(&d, t, None),
            None,
            "several, none picked yet: the sheet asks"
        );
        assert_eq!(
            capture_photographer(&d, t, Some(cy)),
            None,
            "the one picked last is no photographer now"
        );
        let photo = Id::from_name("test-photo");
        create(&mut d, photo, Kind::Photo);
        run(&mut d, |d| set_photo_by(d, &[photo], Some(ana)));
        assert_eq!(photo_by(&d, photo), Some(ana));
        assert!(
            set_photo_by(&d, &[photo], Some(ana)).unwrap().is_empty(),
            "nothing to write"
        );
        assert_eq!(
            set_photo_by(&d, &[t], Some(ana)),
            Err(TeamError::NoSuchPhoto)
        );
    }

    #[test]
    fn merge_credits_the_merged_cavers_photos_to_the_survivor() {
        let (mut d, t) = cave();
        run(&mut d, |d| add_member(d, t, "Ana Ruis"));
        run(&mut d, |d| add_member(d, t, "Ana Ruiz"));
        let (typo, ana) = (caver_id("Ana Ruis").unwrap(), caver_id("Ana Ruiz").unwrap());
        let photo = Id::from_name("test-photo");
        create(&mut d, photo, Kind::Photo);
        run(&mut d, |d| set_photo_by(d, &[photo], Some(typo)));
        run(&mut d, |d| merge(d, typo, ana));
        assert_eq!(
            d.entity(photo).unwrap().reference(Field::PhotoBy),
            Some(ana)
        );
        assert_eq!(photo_by(&d, photo), Some(ana));
    }

    #[test]
    fn who_recorded_a_note_is_kept_and_follows_a_merge() {
        let (mut d, t) = cave();
        run(&mut d, |d| add_member(d, t, "Ana Ruis"));
        run(&mut d, |d| add_member(d, t, "Ana Ruiz"));
        let (typo, ana) = (caver_id("Ana Ruis").unwrap(), caver_id("Ana Ruiz").unwrap());
        let note = Id::from_name("test-note");
        create(&mut d, note, Kind::VoiceNote);
        assert_eq!(note_by(&d, note), None);
        run(&mut d, |d| set_note_by(d, &[note], Some(typo)));
        assert_eq!(note_by(&d, note), Some(typo));
        assert!(
            set_note_by(&d, &[note], Some(typo)).unwrap().is_empty(),
            "nothing to write"
        );
        assert_eq!(set_note_by(&d, &[t], Some(ana)), Err(TeamError::NoSuchNote));
        let note2 = Id::from_name("test-note-2");
        create(&mut d, note2, Kind::VoiceNote);
        run(&mut d, |d| set_note_by_name(d, &[note2], "Dana Lee"));
        assert_eq!(
            note_by(&d, note2),
            caver_id("Dana Lee"),
            "the person on the phone becomes a caver"
        );
        assert_eq!(
            set_note_by_name(&d, &[note2], " "),
            Err(TeamError::EmptyName)
        );
        run(&mut d, |d| merge(d, typo, ana));
        assert_eq!(d.entity(note).unwrap().reference(Field::NoteBy), Some(ana));
        assert_eq!(note_by(&d, note), Some(ana));
    }

    #[test]
    fn the_next_free_prefix_skips_letters_in_use() {
        let (mut d, t) = cave();
        for (i, label) in ["A1", "A2", "LS3", "Entrance"].iter().enumerate() {
            let s = Id::from_name(&format!("test-station-{i}"));
            create(&mut d, s, Kind::Station);
            set(&mut d, s, Field::StationLabel, Value::Text((*label).into()));
        }
        let t2 = Id::from_name("test-trip-2");
        create(&mut d, t2, Kind::Trip);
        run(&mut d, |d| set_prefix(d, t2, "b"));
        assert_eq!(next_free_prefix(&d, t), "C");
        assert_eq!(
            next_free_prefix(&d, t2),
            "B",
            "a trip's own prefix is free for it"
        );
    }

    #[test]
    fn the_cavers_list_counts_trips_dates_and_editors() {
        let (mut d, t) = cave();
        let t2 = Id::from_name("test-trip-2");
        create(&mut d, t2, Kind::Trip);
        set(&mut d, t, Field::TripDate, Value::Text("2026-03-01".into()));
        set(
            &mut d,
            t2,
            Field::TripDate,
            Value::Text("2026-10-12".into()),
        );
        run(&mut d, |d| add_member(d, t, "Ana Ruiz"));
        run(&mut d, |d| add_member(d, t2, "Ana Ruiz"));
        run(&mut d, |d| add_member(d, t2, "Ben Ott"));
        let ana = caver_id("Ana Ruiz").unwrap();
        run(&mut d, |d| set_role(d, t, ana, "book"));
        run(&mut d, |d| set_role(d, t2, ana, "photo"));
        let editors = ["ana ruiz", "Nathan", "Laptop", " "].map(String::from);
        let rows = contributors(&d, &editors);
        let shown: Vec<&str> = rows.iter().map(|r| r.name.as_str()).collect();
        assert_eq!(
            shown,
            ["Ana Ruiz", "Ben Ott", "Laptop", "Nathan"],
            "every editor shows, a device name too"
        );
        assert_eq!(
            (
                rows[0].trips,
                rows[0].first.as_str(),
                rows[0].last.as_str(),
                rows[0].edited
            ),
            (2, "2026-03-01", "2026-10-12", true)
        );
        assert_eq!(
            rows[0].roles,
            ["book", "photographer"],
            "\"photo\" is kept as photographer"
        );
        assert_eq!((rows[1].trips, rows[1].edited), (1, false));
        assert_eq!((rows[2].id, rows[2].trips, rows[2].edited), (None, 0, true));
    }

    #[test]
    fn a_station_prefix_is_checked_and_clashes_are_named() {
        assert_eq!(check_prefix(" b "), Ok("B".to_string()));
        assert_eq!(check_prefix(""), Ok(String::new()));
        assert!(matches!(check_prefix("B2"), Err(TeamError::BadPrefix(_))));
        assert!(matches!(check_prefix("B 1x"), Err(TeamError::BadPrefix(_))));
        assert!(matches!(
            check_prefix("ABCDEFGHI"),
            Err(TeamError::BadPrefix(_))
        ));
        let (mut d, t) = cave();
        let t2 = Id::from_name("test-trip-2");
        create(&mut d, t2, Kind::Trip);
        set(&mut d, t2, Field::TripName, Value::Text("Team B".into()));
        run(&mut d, |d| set_prefix(d, t2, "B"));
        assert_eq!(prefix_clashes(&d, t, "b"), ["Team B"]);
        assert!(
            prefix_clashes(&d, t2, "B").is_empty(),
            "a trip does not clash with itself"
        );
        assert!(prefix_clashes(&d, t, "").is_empty());
    }

    #[test]
    fn the_start_station_must_be_a_station() {
        let (mut d, t) = cave();
        let s = Id::from_name("test-station");
        create(&mut d, s, Kind::Station);
        run(&mut d, |d| set_start(d, t, Some(s)));
        assert_eq!(
            d.entity(t).unwrap().reference(Field::TripStartStation),
            Some(s)
        );
        assert_eq!(set_start(&d, t, Some(t)), Err(TeamError::NoSuchStation));
        run(&mut d, |d| set_start(d, t, None));
        assert_eq!(
            d.entity(t).unwrap().reference(Field::TripStartStation),
            None
        );
    }
}
