//! What the bring-in window shows before anything changes: counts, suggested ties, clashes, loops and positions.

use crate::actions::{Tie, tie_actions};
use crate::kept::{pattern_plan, setting_clashes};
use crate::rename::rename_label;
use cave_doc::{Document, Entity, Field, Kind, Stamp, tie_groups};
use cave_id::Id;
use cave_survey::{Params, adjust, extract, label_key, resolve, survey_order};
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet, HashSet};

/// What theirs holds, for the first step.
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Counts {
    /// Stations.
    pub stations: u32,
    /// Survey legs (shots that are not splays).
    pub legs: u32,
    /// Splays.
    pub splays: u32,
    /// Trips.
    pub trips: u32,
    /// Cavers.
    pub cavers: u32,
    /// Still photos.
    pub photos: u32,
    /// Clips (photos with a length).
    pub clips: u32,
    /// Voice notes.
    pub voice_notes: u32,
    /// Drawn lines (records about the drawing, such as section placements, are not counted).
    pub features: u32,
    /// Placed symbols.
    pub symbols: u32,
}

/// One thing the two caves disagree on.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(tag = "clash", rename_all = "kebab-case")]
pub enum Clash {
    /// Untied stations of theirs whose names this cave uses too: `labels` take the prefix, `left` stay shared (not
    /// letters then a number, or the new name would be shared too, or no prefix).
    NameClash {
        /// Names that take the prefix, in their survey order.
        labels: Vec<String>,
        /// Names left as is (they stay a shared name).
        left: Vec<String>,
    },
    /// A drawing-wide setting both set differently: yours is kept.
    SettingDiffers {
        /// The setting's key.
        key: String,
        /// Your value (kept).
        yours: String,
        /// Their value.
        theirs: String,
    },
    /// A pattern of the same kind and name with another definition: theirs comes in renamed.
    PatternDiffers {
        /// The pattern's kind (motif, linetype, fill).
        kind: String,
        /// Its name.
        name: String,
    },
    /// A photo, clip, voice note or LiDAR shot of theirs tied only by a typed name: it is tied to that station by id.
    LabelOnly {
        /// The photo, clip, voice note or LiDAR shot.
        entity: Id,
        /// The typed station name.
        label: String,
        /// The station that name means in theirs, or `None` while theirs has no such station (it keeps waiting).
        station: Option<Id>,
    },
    /// A caver both caves have: one caver.
    SameCaver {
        /// The caver's name (yours).
        name: String,
    },
}

/// A loop the ties close.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Loop {
    /// How far apart the two ends were, as surveyed (metres).
    pub misfit: f64,
    /// The loop's length (metres).
    pub length: f64,
}

/// A station as the tie step draws it: plan position from the scratch survey (theirs at their own origin while untied).
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Placed {
    /// The station.
    pub id: Id,
    /// East (metres).
    pub x: f64,
    /// North (metres).
    pub y: f64,
    /// Whether the station is theirs.
    pub theirs: bool,
    /// Its name.
    pub label: String,
}

/// Everything the window shows before anything changes.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Preview {
    /// What theirs holds.
    pub counts: Counts,
    /// Suggested ties, entrance pair first.
    pub suggested: Vec<Tie>,
    /// What the two caves disagree on.
    pub clashes: Vec<Clash>,
    /// Theirs has a survey and no tie is made yet: it cannot come in.
    pub needs_tie: bool,
    /// The loops the chosen ties close.
    pub loops: Vec<Loop>,
    /// The prefix offered for clashing names: the next letter neither cave uses.
    pub next_prefix: String,
    /// Every station of both caves, for the plan view.
    pub positions: Vec<Placed>,
    /// The two caves share ids that must not be shared (both were imported from files): it cannot come in.
    pub needs_new_ids: bool,
    /// Why, in a sentence ([`SHARED_IDS`]), when `needs_new_ids`; empty otherwise.
    pub new_ids_note: String,
}

/// Why two caves that share ids cannot be brought together.
pub const SHARED_IDS: &str = "These two caves share objects with the same id (both were imported from files), so they cannot be brought together safely.";

/// Kinds whose ids are drawn at random when made, so one in both caves is a collision, never the same thing. The rest
/// (cavers, settings, patterns, scans, LiDAR shots, trip members, ties, bring-in records...) take ids from what they
/// are, and are meant to be shared.
const FRESH_ID_KINDS: [Kind; 6] = [
    Kind::Trip,
    Kind::Station,
    Kind::Shot,
    Kind::Feature,
    Kind::Symbol,
    Kind::Text,
];

/// Ids of theirs that would land on something else of yours (another kind, or a fresh-id object you hold apart), in id order.
///
/// An id of one kind in yours and another in theirs always counts. A trip, station, shot or drawn thing counts when
/// both hold it yet share no write of it: an object brought in before shares its writes, two imports with one id do not.
pub fn shared_ids(yours: &Document, theirs: &Document) -> Vec<Id> {
    let id_of = |op: &cave_doc::Op| match op.action {
        cave_doc::Action::Create { id, kind } | cave_doc::Action::Remove { id, kind } => (id, kind),
        cave_doc::Action::Set { id, field, .. } => (id, field.kind()),
    };
    let mut kinds: BTreeMap<Id, (Kind, Vec<Stamp>)> = BTreeMap::new();
    for op in theirs.snapshot() {
        let (id, kind) = id_of(&op);
        kinds
            .entry(id)
            .or_insert((kind, Vec::new()))
            .1
            .push(op.stamp);
    }
    let mut written: HashSet<(Id, Stamp)> = HashSet::new();
    for op in yours.snapshot() {
        let (id, _) = id_of(&op);
        if kinds.contains_key(&id) {
            written.insert((id, op.stamp));
        }
    }
    kinds
        .into_iter()
        .filter(|(id, (kind, stamps))| {
            let fresh = FRESH_ID_KINDS.contains(kind)
                && !stamps.iter().any(|s| written.contains(&(*id, *s)));
            match yours.entity(*id) {
                Some(e) => e.kind() != *kind || fresh,
                None => yours.was_removed(*id) && fresh,
            }
        })
        .map(|(id, _)| id)
        .collect()
}

/// A live entity of `kind`, or `None`.
pub(crate) fn live(doc: &Document, id: Id, kind: Kind) -> Option<&Entity> {
    doc.entity(id).filter(|e| e.kind() == kind)
}

/// A station's name (empty when it has none).
pub(crate) fn label_of(doc: &Document, id: Id) -> String {
    doc.entity(id)
        .map(|e| e.text(Field::StationLabel))
        .unwrap_or_default()
}

/// Yours with every op of theirs applied and the ties made: the cave as it will be (labels not yet renamed).
pub(crate) fn scratch(yours: &Document, theirs: &Document, fold: Id, ties: &[Tie]) -> Document {
    let mut d = yours.clone();
    for op in theirs.snapshot() {
        // an id of one kind in yours and another in theirs cannot happen with real ids; skip it rather than fail
        let _ = d.apply(&op);
    }
    let mut acts = Vec::new();
    for t in ties {
        tie_actions(fold, *t, &mut acts);
    }
    let _ = d.edit(acts);
    d
}

/// Theirs' stations, in their survey order, then any not reached by the survey (in id order).
pub(crate) fn their_stations(theirs: &Document) -> Vec<Id> {
    let mut out: Vec<Id> = survey_order(theirs).into_iter().map(|(s, _)| s).collect();
    let seen: HashSet<Id> = out.iter().copied().collect();
    out.extend(
        theirs
            .ids_of(Kind::Station)
            .into_iter()
            .filter(|s| !seen.contains(s)),
    );
    out
}

/// Stations with their names.
pub(crate) type Named = Vec<(Id, String)>;

/// A station of theirs, its current name and the name it is given.
pub(crate) type Renamed = Vec<(Id, String, String)>;

/// Theirs' stations whose current name in `merged` is used by a station of yours that is not the same place (not in
/// its tie group), split into those renamed with `prefix` and those left as is. A rename never makes a new shared
/// name: a new name is accepted only if no other place uses it, whether a station of yours, another of theirs (as it
/// will read) or another new name. The renames are decided as a set, so two new names that collide are both refused
/// and the order stations arrive in never decides a name. An empty prefix ("Keep both names") leaves every clash.
pub(crate) fn name_clashes(
    merged: &Document,
    their_doc: &Document,
    theirs: &[Id],
    prefix: &str,
) -> (Renamed, Named) {
    let ours: HashSet<Id> = theirs.iter().copied().collect();
    let groups = tie_groups(merged);
    let place = |s: Id| *groups.get(&s).unwrap_or(&s);
    let stations: Vec<(Id, String)> = merged
        .ids_of(Kind::Station)
        .into_iter()
        .map(|s| (s, label_of(merged, s)))
        .collect();
    let mut yours: BTreeMap<String, BTreeSet<Id>> = BTreeMap::new();
    for (s, name) in &stations {
        let key = label_key(name);
        if !ours.contains(s) && !key.is_empty() {
            yours.entry(key).or_default().insert(place(*s));
        }
    }
    // names given to stations of theirs by an earlier bring-in (their own file still has the old name)
    let mut given: BTreeMap<String, BTreeSet<Id>> = BTreeMap::new();
    for &s in theirs {
        let name = label_of(merged, s);
        if live(merged, s, Kind::Station).is_some()
            && label_key(&name) != label_key(&label_of(their_doc, s))
        {
            given.entry(label_key(&name)).or_default().insert(place(s));
        }
    }
    let mut clashing: Vec<(Id, String)> = Vec::new();
    let mut forced: BTreeSet<Id> = BTreeSet::new();
    for &s in theirs {
        if live(merged, s, Kind::Station).is_none() {
            continue;
        }
        let name = label_of(merged, s);
        let other = |m: &BTreeMap<String, BTreeSet<Id>>| {
            m.get(&label_key(&name))
                .is_some_and(|places| places.iter().any(|p| *p != place(s)))
        };
        if other(&yours) {
            clashing.push((s, name));
        } else if other(&given) {
            // their phone later named a station what an earlier bring-in renamed one of theirs to (A3 became N3,
            // then they surveyed an N3): accepted as a shared name rather than undoing a rename others have seen
            forced.insert(s);
            clashing.push((s, name));
        }
    }
    // the candidates, refused one round at a time until every accepted name is used by its own place only
    let mut accepted: BTreeMap<Id, String> = clashing
        .iter()
        .filter(|(s, _)| !prefix.is_empty() && !forced.contains(s))
        .filter_map(|(s, name)| Some((*s, rename_label(name, prefix)?)))
        .collect();
    loop {
        let mut used: BTreeMap<String, BTreeSet<Id>> = BTreeMap::new();
        for (s, name) in &stations {
            let name = accepted.get(s).unwrap_or(name);
            let key = label_key(name);
            if !key.is_empty() {
                used.entry(key).or_default().insert(place(*s));
            }
        }
        let refused: Vec<Id> = accepted
            .iter()
            .filter(|(s, new)| {
                used.get(&label_key(new))
                    .is_some_and(|places| places.iter().any(|p| *p != place(**s)))
            })
            .map(|(s, _)| *s)
            .collect();
        if refused.is_empty() {
            break;
        }
        for s in refused {
            accepted.remove(&s);
        }
    }
    let (mut renamed, mut left) = (Vec::new(), Vec::new());
    for (s, name) in clashing {
        match accepted.remove(&s) {
            Some(new) => renamed.push((s, name, new)),
            None => left.push((s, name)),
        }
    }
    (renamed, left)
}

/// A photo, clip, voice note or LiDAR shot waiting for a station by name.
pub(crate) struct Waiting {
    pub entity: Id,
    pub kind: Kind,
    pub label: String,
    pub station: Option<Id>,
}

/// Theirs' items that are tied only by a typed name in `current` (theirs itself, or the cave they came into), each
/// with the station that name means in `theirs`, by the matching crate's own rule.
pub(crate) fn label_only(theirs: &Document, current: &Document) -> Vec<Waiting> {
    let mut out = Vec::new();
    let waiting = |id: Id, kind: Kind, station: Field, label: Field| {
        let e = live(current, id, kind)?;
        let text = e.text(label);
        (e.reference(station).is_none() && !text.trim().is_empty()).then_some(text)
    };
    let photos: Vec<(Id, String)> = theirs
        .ids_of(Kind::Photo)
        .into_iter()
        .filter_map(|p| {
            Some((
                p,
                waiting(
                    p,
                    Kind::Photo,
                    Field::PhotoStation,
                    Field::PhotoStationLabel,
                )?,
            ))
        })
        .collect();
    if !photos.is_empty() {
        let r = cave_photo::Resolver::new(theirs);
        out.extend(photos.into_iter().map(|(entity, label)| Waiting {
            entity,
            kind: Kind::Photo,
            station: r.station_of(entity),
            label,
        }));
    }
    let notes: Vec<(Id, String)> = theirs
        .ids_of(Kind::VoiceNote)
        .into_iter()
        .filter_map(|n| {
            Some((
                n,
                waiting(
                    n,
                    Kind::VoiceNote,
                    Field::NoteStation,
                    Field::NoteStationLabel,
                )?,
            ))
        })
        .collect();
    if !notes.is_empty() {
        let r = cave_voice::Resolver::new(theirs);
        out.extend(notes.into_iter().map(|(entity, label)| Waiting {
            entity,
            kind: Kind::VoiceNote,
            station: r.station_of(entity),
            label,
        }));
    }
    // a LiDAR shot whose header names a station id is matched by id already: only a typed label waits
    let shots: Vec<(Id, String)> = theirs
        .ids_of(Kind::LidarShot)
        .into_iter()
        .filter(|s| {
            live(current, *s, Kind::LidarShot)
                .is_some_and(|e| e.text(Field::LidarHeaderStation).is_empty())
        })
        .filter_map(|s| {
            Some((
                s,
                waiting(
                    s,
                    Kind::LidarShot,
                    Field::LidarStation,
                    Field::LidarStationLabel,
                )?,
            ))
        })
        .collect();
    if !shots.is_empty() {
        // old CaveCAD Capture shots (retired, carried): a chosen station in the cave, else the first station in survey
        // order whose label matches the typed one (case and spaces ignored), as Capture resolved them
        let order = survey_order(theirs);
        let station_of = |shot: Id| -> Option<Id> {
            let e = theirs.entity(shot)?;
            if let Some(chosen) = e.reference(Field::LidarStation) {
                return order.iter().any(|(s, _)| *s == chosen).then_some(chosen);
            }
            let want = label_key(&e.text(Field::LidarStationLabel));
            if want.is_empty() {
                return None;
            }
            order
                .iter()
                .find(|(_, l)| label_key(l) == want)
                .map(|(s, _)| *s)
        };
        out.extend(shots.into_iter().map(|(entity, label)| Waiting {
            entity,
            kind: Kind::LidarShot,
            station: station_of(entity),
            label,
        }));
    }
    out
}

/// The station the first trip of a cave starts from: the FROM of its earliest leg.
fn first_station(doc: &Document) -> Option<Id> {
    doc.ids_of(Kind::Shot)
        .into_iter()
        .filter_map(|id| {
            let e = doc.entity(id)?;
            if e.flag(Field::ShotSplay) {
                return None;
            }
            let from = e
                .reference(Field::ShotFrom)
                .filter(|s| live(doc, *s, Kind::Station).is_some())?;
            Some((e.number(Field::ShotOrder).unwrap_or(f64::MAX), id, from))
        })
        .min_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)))
        .map(|x| x.2)
}

/// Suggested ties: the entrance pair first (the first station of each cave's first trip, when their names match), then
/// every other same-name pair in theirs' survey order. No station is suggested twice.
pub fn suggest_ties(yours: &Document, theirs: &Document) -> Vec<Tie> {
    let mut out = Vec::new();
    let mut used = HashSet::new();
    if let (Some(y), Some(t)) = (first_station(yours), first_station(theirs)) {
        let key = label_key(&label_of(theirs, t));
        if !key.is_empty() && key == label_key(&label_of(yours, y)) {
            out.push(Tie {
                theirs: t,
                yours: y,
            });
            used.extend([t, y]);
        }
    }
    let yours_order = survey_order(yours);
    for (t, name) in survey_order(theirs) {
        let key = label_key(&name);
        if key.is_empty() || used.contains(&t) {
            continue;
        }
        if let Some((y, _)) = yours_order
            .iter()
            .find(|(y, l)| !used.contains(y) && label_key(l) == key)
        {
            out.push(Tie {
                theirs: t,
                yours: *y,
            });
            used.extend([t, *y]);
        }
    }
    out
}

fn counts(theirs: &Document) -> Counts {
    let n = |v: usize| v as u32;
    let (mut legs, mut splays) = (0, 0);
    for s in theirs.ids_of(Kind::Shot) {
        if theirs.entity(s).is_some_and(|e| e.flag(Field::ShotSplay)) {
            splays += 1;
        } else {
            legs += 1;
        }
    }
    let (mut photos, mut clips) = (0, 0);
    for p in theirs.ids_of(Kind::Photo) {
        if theirs
            .entity(p)
            .is_some_and(|e| e.number(Field::PhotoSeconds).is_some())
        {
            clips += 1;
        } else {
            photos += 1;
        }
    }
    let features = theirs
        .ids_of(Kind::Feature)
        .into_iter()
        .filter(|f| {
            theirs
                .entity(*f)
                .is_some_and(|e| e.text(Field::FeatureType) != cave_draw::SECTION_PLACEMENT)
        })
        .count();
    Counts {
        stations: n(theirs.ids_of(Kind::Station).len()),
        legs,
        splays,
        trips: n(theirs.ids_of(Kind::Trip).len()),
        cavers: n(theirs.ids_of(Kind::Caver).len()),
        photos,
        clips,
        voice_notes: n(theirs.ids_of(Kind::VoiceNote).len()),
        features: n(features),
        symbols: n(theirs.ids_of(Kind::Symbol).len()),
    }
}

/// Everything the window shows for bringing `theirs` into `yours` (yours as it is, before their edits came in) with
/// the ties made so far and the prefix chosen (`None`: the one offered, `next_prefix`; `Some("")`: keep both names).
pub fn preview(yours: &Document, theirs: &Document, ties: &[Tie], prefix: Option<&str>) -> Preview {
    if !shared_ids(yours, theirs).is_empty() {
        // their ops would land on your objects: nothing else is worked out, the refusal is all there is to say
        return Preview {
            counts: counts(theirs),
            suggested: Vec::new(),
            clashes: Vec::new(),
            needs_tie: false,
            loops: Vec::new(),
            next_prefix: String::new(),
            positions: Vec::new(),
            needs_new_ids: true,
            new_ids_note: SHARED_IDS.to_string(),
        };
    }
    let merged = scratch(yours, theirs, Id::from_name("fold|preview"), ties);
    let theirs_order = their_stations(theirs);
    let theirs_set: HashSet<Id> = theirs_order.iter().copied().collect();

    let mut clashes = Vec::new();
    let next_prefix = cave_team::next_free_prefix(&merged, Id::from_name("fold|no trip"));
    let prefix = prefix.map_or(next_prefix.clone(), |p| p.trim().to_uppercase());
    let (renamable, left) = name_clashes(&merged, theirs, &theirs_order, &prefix);
    if !renamable.is_empty() || !left.is_empty() {
        clashes.push(Clash::NameClash {
            labels: renamable.into_iter().map(|x| x.1).collect(),
            left: left.into_iter().map(|x| x.1).collect(),
        });
    }
    let none = HashSet::new();
    for (_, key, y, t) in setting_clashes(yours, theirs, &none) {
        clashes.push(Clash::SettingDiffers {
            key,
            yours: y,
            theirs: t,
        });
    }
    for p in pattern_plan(yours, theirs, &none, "", None) {
        if p.yours.is_some() {
            clashes.push(Clash::PatternDiffers {
                kind: p.kind,
                name: p.name,
            });
        }
    }
    // old CaveCAD Capture shots (retired, carried) are never shown: rebound silently by `bring_in_actions`
    for w in label_only(theirs, theirs)
        .into_iter()
        .filter(|w| w.kind != Kind::LidarShot)
    {
        clashes.push(Clash::LabelOnly {
            entity: w.entity,
            label: w.label,
            station: w.station,
        });
    }
    for c in theirs.ids_of(Kind::Caver) {
        if let Some(e) = live(yours, c, Kind::Caver) {
            clashes.push(Clash::SameCaver {
                name: e.text(Field::CaverName),
            });
        }
    }

    let has_legs = theirs
        .ids_of(Kind::Shot)
        .into_iter()
        .any(|s| theirs.entity(s).is_some_and(|e| !e.flag(Field::ShotSplay)));

    let ex = extract(&merged);
    let resolved = resolve(&ex.legs, &ex.fixed);
    // a loop the ties close runs through stations of both caves; loops of either cave alone are not news
    let loops = resolved
        .closures
        .iter()
        .filter(|c| {
            let mut ring = c.path.iter().chain([&c.at]);
            let (mut a, mut b) = (false, false);
            for s in ring.by_ref() {
                if theirs_set.contains(s) {
                    a = true;
                } else {
                    b = true;
                }
            }
            a && b
        })
        .map(|c| Loop {
            misfit: c.distance,
            length: c.traverse_length,
        })
        .collect();
    let adjusted = adjust(&ex.legs, &resolved, &Params::default());
    let positions = adjusted
        .stations
        .iter()
        .filter(|(id, _)| live(&merged, **id, Kind::Station).is_some())
        .map(|(id, v)| Placed {
            id: *id,
            x: v.x,
            y: v.y,
            theirs: theirs_set.contains(id),
            label: label_of(&merged, *id),
        })
        .collect();

    Preview {
        counts: counts(theirs),
        suggested: suggest_ties(yours, theirs),
        clashes,
        needs_tie: has_legs && ties.is_empty(),
        loops,
        // a trip id no trip has, so every trip's prefix counts as used
        next_prefix,
        positions,
        needs_new_ids: false,
        new_ids_note: String::new(),
    }
}
