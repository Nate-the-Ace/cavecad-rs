//! How a trip's matches, fits and looks are kept: one record each, so two people placing scans at the same time never
//! overwrite each other.
//!
//! They used to be one map on the trip ([`Field::TripScanAlign`]). A field is settled last-writer-wins as a whole, so of
//! two people matching different pages of one trip at once, one lost everything they had just done. That map is now only
//! read, never written here: what it holds is the base, and the records say what was added to it or taken off it.
//!
//! A record is a [`Kind::ScanTrim`] entity: it already says trip, view and path, and every CaveCAD knows it. A new kind
//! or field would make an app that is not updated refuse the edits it arrives with. Its view is marked
//! (`match|<view>`, `fit|<view>`, `look|<view>`), which is never a view, so an older app passes over it.
//! What it says is in the outline's place: a match's spot, a fit's name, a look, or [`OFF`] (not there, whatever the
//! base says). Its id comes from what it is about, so two people making the same record make one.

use crate::align::{Alignment, Anchor, FitMode, Target};
use crate::{LOOK_MARK, split_key, split_piece};
use cave_doc::{Action, Document, Entity, Field, Kind, Stamp, Value};
use cave_id::Id;
use std::collections::{BTreeMap, HashMap, HashSet};

const MATCH: &str = "match";
const FIT: &str = "fit";
/// Says a match or look of the base is taken off.
const OFF: &str = "off";

/// True when a [`Kind::ScanTrim`] entity is one of these records and not an outline.
pub(crate) fn is_record(e: &Entity) -> bool {
    e.text(Field::ScanTrimView).contains('|')
}

/// The spot and what it is: what makes two matches the same one.
fn spot(a: &Anchor) -> String {
    let target = match a.target {
        Target::Station { id } => id.to_string(),
        Target::Point { x, y } => format!("{x}:{y}"),
    };
    format!("{},{},{target}", a.px, a.py)
}

fn record_id(trip: Id, mark: &str, key: &str, spot: &str) -> Id {
    Id::from_name(&format!("scan-record|{trip}|{mark}|{key}|{spot}"))
}

/// One record as kept.
struct Record<'a> {
    id: Id,
    mark: &'a str,
    /// `<view>|<path>`.
    key: String,
    text: &'a str,
    made: Option<Stamp>,
}

/// The records of the trip asked for (`None`: every trip) about one page (`None`: every page), by trip, oldest first
/// (the order they were made in, the same on every device). One pass over the cave.
fn records<'a>(
    doc: &'a Document,
    trip: Option<Id>,
    page: Option<&str>,
) -> HashMap<Id, Vec<Record<'a>>> {
    let mut out: HashMap<Id, Vec<Record<'a>>> = HashMap::new();
    for id in doc.ids_of(Kind::ScanTrim) {
        let Some(e) = doc.entity(id) else { continue };
        let Some((mark, view)) = e.text_ref(Field::ScanTrimView).split_once('|') else {
            continue;
        };
        let path = e.text_ref(Field::ScanTrimPath);
        if page.is_some_and(|p| split_piece(path).0 != p) {
            continue;
        }
        let Some(on) = e
            .reference(Field::ScanTrimTrip)
            .filter(|t| trip.is_none_or(|want| want == *t))
        else {
            continue;
        };
        out.entry(on).or_default().push(Record {
            id,
            mark,
            key: format!("{view}|{path}"),
            text: e.text_ref(Field::ScanTrimOutline),
            made: e.stamp(Field::ScanTrimPath),
        });
    }
    for v in out.values_mut() {
        v.sort_by(|a, b| a.made.cmp(&b.made).then(a.id.cmp(&b.id)));
    }
    out
}

/// The ids of a trip's records (they go when the trip goes).
pub(crate) fn ids(doc: &Document, trip: Id) -> Vec<Id> {
    let mut found = records(doc, Some(trip), None);
    let mine = found.remove(&trip).unwrap_or_default();
    mine.into_iter().map(|r| r.id).collect()
}

/// The map an older CaveCAD kept on the trip.
fn base(doc: &Document, trip: Id) -> BTreeMap<String, String> {
    doc.entity(trip)
        .filter(|e| e.kind() == Kind::Trip)
        .map(|e| e.map(Field::TripScanAlign))
        .unwrap_or_default()
}

/// The page a kept key is about, or `None` for something a newer version keeps there.
fn page_of(k: &str) -> Option<&str> {
    let key = k
        .strip_prefix(LOOK_MARK)
        .and_then(|r| r.strip_prefix('|'))
        .unwrap_or(k);
    split_key(key).map(|(_, p)| split_piece(p).0)
}

/// Everything kept for scans on a trip, by key: matches under `<view>|<path>`, looks under `look|<view>|<path>`, and
/// whatever a newer version keeps there. The base with the records laid over it.
pub(crate) fn kept(doc: &Document, trip: Id) -> BTreeMap<String, String> {
    let mut found = records(doc, Some(trip), None);
    lay(base(doc, trip), found.remove(&trip).unwrap_or_default())
}

/// What is kept on a trip for one page only (any view, any sketch on it), as [`kept`] gives it.
pub(crate) fn kept_page(doc: &Document, trip: Id, path: &str) -> BTreeMap<String, String> {
    let page = split_piece(path).0;
    let mut found = records(doc, Some(trip), Some(page));
    let mut map = base(doc, trip);
    map.retain(|k, _| page_of(k) == Some(page));
    lay(map, found.remove(&trip).unwrap_or_default())
}

/// [`kept`] for each of `trips`, in their order.
pub(crate) fn kept_all(doc: &Document, trips: Vec<Id>) -> Vec<(Id, BTreeMap<String, String>)> {
    let mut found = records(doc, None, None);
    trips
        .into_iter()
        .map(|t| (t, lay(base(doc, t), found.remove(&t).unwrap_or_default())))
        .collect()
}

/// The first of `trips` that keeps a match or look of `page`.
pub(crate) fn first_keeping(doc: &Document, trips: &[Id], page: &str) -> Option<usize> {
    let mut found = records(doc, None, Some(page));
    trips.iter().position(|t| {
        let mut map = base(doc, *t);
        map.retain(|k, _| page_of(k) == Some(page));
        !lay(map, found.remove(t).unwrap_or_default()).is_empty()
    })
}

/// What the records say of one sketch in one view: its fit, and each spot with its match (`None`: taken off).
type Changes = (Option<FitMode>, Vec<(String, Option<Anchor>)>);

/// Lays records over a base.
fn lay(mut out: BTreeMap<String, String>, records: Vec<Record>) -> BTreeMap<String, String> {
    let mut placed: BTreeMap<String, Changes> = BTreeMap::new();
    for r in records {
        match r.mark {
            LOOK_MARK => {
                let k = format!("{LOOK_MARK}|{}", r.key);
                if r.text == OFF {
                    out.remove(&k);
                } else {
                    out.insert(k, r.text.to_string());
                }
            }
            FIT => placed.entry(r.key).or_default().0 = FitMode::named(r.text),
            MATCH => {
                let (state, at) = r.text.split_once(';').unwrap_or((r.text, ""));
                if let Some(a) = Anchor::decode(at) {
                    let s = spot(&a);
                    let a = (state != OFF).then_some(a);
                    placed.entry(r.key).or_default().1.push((s, a));
                }
            }
            _ => {} // a newer version's record
        }
    }
    for (key, (mode, spots)) in placed {
        let mut al = out
            .get(&key)
            .and_then(|t| Alignment::decode(t))
            .unwrap_or(Alignment {
                mode: FitMode::Warp,
                anchors: Vec::new(),
            });
        if let Some(m) = mode {
            al.mode = m;
        }
        for (s, a) in spots {
            let here = al.anchors.iter().position(|x| spot(x) == s);
            match (here, a) {
                (Some(i), Some(a)) => al.anchors[i] = a,
                (None, Some(a)) => al.anchors.push(a),
                (_, None) => al.anchors.retain(|x| spot(x) != s),
            }
        }
        if al.anchors.is_empty() {
            out.remove(&key);
        } else {
            out.insert(key, al.encode());
        }
    }
    out
}

/// The actions that turn `have` (what [`kept`] or [`kept_page`] gave) into `want`: only the matches, fits and looks that
/// differ are written, each to its own record. Keys that are neither are left alone.
pub(crate) fn write(
    doc: &Document,
    trip: Id,
    have: &BTreeMap<String, String>,
    want: &BTreeMap<String, String>,
) -> Vec<Action> {
    if have == want {
        return Vec::new();
    }
    let mut w = Writer {
        doc,
        trip,
        actions: Vec::new(),
    };
    let mut base = base(doc, trip);
    let mut unread = false;
    let keys: std::collections::BTreeSet<&String> = have.keys().chain(want.keys()).collect();
    for k in keys {
        let (old, new) = (have.get(k), want.get(k));
        if old == new {
            continue;
        }
        if let Some(key) = k.strip_prefix(LOOK_MARK).and_then(|r| r.strip_prefix('|')) {
            match new {
                Some(text) => w.set(LOOK_MARK, key, "", text),
                None => w.take_off(LOOK_MARK, key, "", OFF, base.contains_key(k)),
            }
            continue;
        }
        if split_key(k).is_none() {
            continue;
        }
        let read = |t: Option<&String>| t.and_then(|t| Alignment::decode(t));
        let in_base = read(base.get(k));
        if in_base.is_none() && base.remove(k).is_some() {
            unread = true; // matches this version cannot read are replaced whole, as they always were
        }
        let old = read(old);
        let Some(new) = read(new) else {
            for a in old.iter().flat_map(|a| &a.anchors) {
                w.unmatch(k, a, in_base.as_ref());
            }
            w.take_off(FIT, k, "", OFF, false);
            continue;
        };
        let was: BTreeMap<String, &Anchor> = old
            .iter()
            .flat_map(|a| &a.anchors)
            .map(|a| (spot(a), a))
            .collect();
        let stays: HashSet<String> = new.anchors.iter().map(spot).collect();
        for a in old.iter().flat_map(|a| &a.anchors) {
            if !stays.contains(&spot(a)) {
                w.unmatch(k, a, in_base.as_ref());
            }
        }
        for a in &new.anchors {
            if was.get(&spot(a)) != Some(&a) {
                w.set(MATCH, k, &spot(a), &format!("on;{}", a.encode()));
            }
        }
        let mode = old
            .map(|a| a.mode)
            .or(in_base.map(|a| a.mode))
            .unwrap_or(FitMode::Warp);
        if new.mode != mode {
            w.set(FIT, k, "", new.mode.name());
        }
    }
    if unread {
        w.actions.push(Action::Set {
            id: trip,
            field: Field::TripScanAlign,
            value: Value::Map(base),
        });
    }
    w.actions
}

struct Writer<'a> {
    doc: &'a Document,
    trip: Id,
    actions: Vec<Action>,
}

impl Writer<'_> {
    fn set(&mut self, mark: &str, key: &str, spot: &str, text: &str) {
        let Some((view, path)) = split_key(key) else {
            return;
        };
        let id = record_id(self.trip, mark, key, spot);
        let put = |field, value| Action::Set { id, field, value };
        if self.doc.entity(id).is_none() {
            self.actions.extend([
                Action::Create {
                    id,
                    kind: Kind::ScanTrim,
                },
                put(Field::ScanTrimTrip, Value::Ref(Some(self.trip))),
                put(Field::ScanTrimView, Value::Text(format!("{mark}|{view}"))),
                put(Field::ScanTrimPath, Value::Text(path.to_string())),
            ]);
        }
        self.actions
            .push(put(Field::ScanTrimOutline, Value::Text(text.to_string())));
    }

    /// Takes a record away; when the base still has the thing, the record says it is off instead.
    fn take_off(&mut self, mark: &str, key: &str, spot: &str, off: &str, in_base: bool) {
        let id = record_id(self.trip, mark, key, spot);
        if in_base {
            self.set(mark, key, spot, off);
        } else if self.doc.entity(id).is_some() {
            self.actions.push(Action::Remove {
                id,
                kind: Kind::ScanTrim,
            });
        }
    }

    fn unmatch(&mut self, key: &str, a: &Anchor, base: Option<&Alignment>) {
        let s = spot(a);
        let in_base = base.is_some_and(|b| b.anchors.iter().any(|x| spot(x) == s));
        self.take_off(MATCH, key, &s, &format!("{OFF};{}", a.encode()), in_base);
    }
}
