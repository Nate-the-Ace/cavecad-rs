//! Which trips a page goes with, worked out from the stations its spots are matched to (declutter
//! spec item 14). A station belongs to every trip with a shot from or to it, so a tie-in station
//! gives both trips. Nothing here is stored: moving a shot to another trip moves its pages with it.
//!
//! A page's matches, outlines and looks are still kept on a trip (the trip's alignment map and its
//! trims), as they always were. That trip is only where they are kept (the page's holder), not a
//! trip the page is said to belong to. The old hand-made links (`Field::TripScans`) stay in the file
//! untouched and are no longer read here.

use crate::align::{Alignment, Target};
use crate::{LOOK_MARK, split_key, split_piece};
use cave_doc::{Action, Document, Field, Kind, Value};
use cave_id::Id;
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet, HashMap};

/// The cave's trips in the order the notebook shows them (by their order number, then id).
pub fn trip_order(doc: &Document) -> Vec<Id> {
    let mut v: Vec<(f64, Id)> = doc
        .ids_of(Kind::Trip)
        .into_iter()
        .map(|id| {
            let n = doc
                .entity(id)
                .and_then(|e| e.number(Field::TripOrder))
                .unwrap_or(f64::MAX);
            (n, id)
        })
        .collect();
    v.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
    v.into_iter().map(|x| x.1).collect()
}

/// Every station's trips: the trips with a shot from or to it (splays included). Stations and trips
/// no longer in the cave are left out.
fn station_trip_sets(doc: &Document) -> HashMap<Id, BTreeSet<Id>> {
    let mut out: HashMap<Id, BTreeSet<Id>> = HashMap::new();
    for shot in doc.ids_of(Kind::Shot) {
        let Some(e) = doc.entity(shot) else { continue };
        let Some(trip) = e
            .reference(Field::ShotTrip)
            .filter(|t| doc.entity(*t).is_some_and(|t| t.kind() == Kind::Trip))
        else {
            continue;
        };
        for f in [Field::ShotFrom, Field::ShotTo] {
            if let Some(st) = e
                .reference(f)
                .filter(|s| doc.entity(*s).is_some_and(|s| s.kind() == Kind::Station))
            {
                out.entry(st).or_default().insert(trip);
            }
        }
    }
    out
}

/// The trips that surveyed a station (a shot from or to it), in trip order.
pub fn station_trips(doc: &Document, station: Id) -> Vec<Id> {
    let sets = station_trip_sets(doc);
    let Some(mine) = sets.get(&station) else {
        return Vec::new();
    };
    trip_order(doc)
        .into_iter()
        .filter(|t| mine.contains(t))
        .collect()
}

/// Every page's matched stations, across every trip that keeps matches, every view and every
/// sketch on the page, with the station a cross section it is placed in is drawn at. Stations no
/// longer in the cave are left out.
fn matched_stations(doc: &Document) -> BTreeMap<String, BTreeSet<Id>> {
    let mut out: BTreeMap<String, BTreeSet<Id>> = BTreeMap::new();
    for (_, kept) in crate::records::kept_all(doc, doc.ids_of(Kind::Trip)) {
        for (k, text) in kept {
            if k.starts_with(&format!("{LOOK_MARK}|")) {
                continue;
            }
            let Some((view, key_path)) = split_key(&k) else {
                continue;
            };
            let Some(al) = Alignment::decode(&text) else {
                continue;
            };
            let page = split_piece(key_path).0.to_string();
            let set = out.entry(page).or_default();
            // a cross section is drawn at a station: a page placed in it goes with that station's trips,
            // even when every spot is matched to a place (a wall point) and not to a station
            if !al.anchors.is_empty()
                && let Some(id) = view
                    .strip_prefix("section:")
                    .and_then(|s| s.parse::<Id>().ok())
                && doc.entity(id).is_some_and(|s| s.kind() == Kind::Station)
            {
                set.insert(id);
            }
            for a in &al.anchors {
                if let Target::Station { id } = a.target
                    && doc.entity(id).is_some_and(|s| s.kind() == Kind::Station)
                {
                    set.insert(id);
                }
            }
        }
    }
    let names = crate::Names::of(doc);
    for s in crate::sketches(doc).iter().filter(|s| s.older.is_none()) {
        let set = out.entry(s.page.clone()).or_default();
        set.extend(s.pins.iter().filter_map(|p| names.station(doc, &p.at)));
    }
    out
}

/// A page and the trips it goes with.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct PageTrips {
    /// The page, relative to the scans folder.
    pub path: String,
    /// Its trips, in trip order. Empty: not placed (or placed only on spots no station marks).
    pub trips: Vec<Id>,
    /// The one trip it is listed under: the first that alone surveyed a station on it, else the first of `trips`.
    /// A station two trips share (a tie-in) does not decide it.
    pub home: Option<Id>,
}

/// Every page with matches, and its trips (the trips of the stations its spots are matched to, in
/// trip order, each once), pages in path order.
pub fn all_page_trips(doc: &Document) -> Vec<PageTrips> {
    let sets = station_trip_sets(doc);
    let order = trip_order(doc);
    matched_stations(doc)
        .into_iter()
        .map(|(path, stations)| {
            let of: Vec<&BTreeSet<Id>> = stations.iter().filter_map(|s| sets.get(s)).collect();
            let mine: BTreeSet<Id> = of.iter().flat_map(|t| t.iter().copied()).collect();
            let alone: BTreeSet<Id> = of
                .iter()
                .filter(|t| t.len() == 1)
                .flat_map(|t| t.iter().copied())
                .collect();
            let trips: Vec<Id> = order.iter().copied().filter(|t| mine.contains(t)).collect();
            let home = trips
                .iter()
                .copied()
                .find(|t| alone.contains(t))
                .or(trips.first().copied());

            PageTrips { path, trips, home }
        })
        .collect()
}

/// The trips a page goes with: the trips of the stations its spots are matched to, across all its
/// placements (map, profiles, cross sections) and sketches, in trip order, each once. None for a
/// page that is not placed. Worked out every time, never stored; old hand-made links never count.
pub fn page_trips(doc: &Document, path: &str) -> Vec<Id> {
    let (page, _) = split_piece(path);
    all_page_trips(doc)
        .into_iter()
        .find(|p| p.path == page)
        .map(|p| p.trips)
        .unwrap_or_default()
}

/// The pages whose trips include `trip`, in path order.
pub fn pages_of_trip(doc: &Document, trip: Id) -> Vec<String> {
    all_page_trips(doc)
        .into_iter()
        .filter(|p| p.trips.contains(&trip))
        .map(|p| p.path)
        .collect()
}

/// The trip a page's matches, outlines and looks are kept on: the first (in trip order) that keeps
/// any of them, or `None` when nothing is kept for the page yet. Worked out from what is stored,
/// never from which station was matched first, so two devices that placed the same page on
/// different trips agree after a merge (the earlier trip in the notebook's order holds it; the
/// other trip's records stay in the file). Where they are kept, not which trips
/// the page goes with (that is [`page_trips`]).
pub fn holder(doc: &Document, path: &str) -> Option<Id> {
    let (page, _) = split_piece(path);
    let order = trip_order(doc);
    let outlined: BTreeSet<Id> = doc
        .ids_of(Kind::ScanTrim)
        .into_iter()
        .filter_map(|id| doc.entity(id))
        .filter(|e| {
            !crate::records::is_record(e) && split_piece(e.text_ref(Field::ScanTrimPath)).0 == page
        })
        .filter_map(|e| e.reference(Field::ScanTrimTrip))
        .collect();
    let outline = order.iter().position(|t| outlined.contains(t));
    let kept = crate::records::first_keeping(doc, &order, page);
    kept.into_iter().chain(outline).min().map(|i| order[i])
}

/// Where a page's records go: its [`holder`] when it has one; else the first trip of `station` (the
/// station a first match is to), so the records go with the trip that surveyed it; else the cave's
/// first trip. `None` only for a cave with no trips.
pub fn holder_for(doc: &Document, path: &str, station: Option<Id>) -> Option<Id> {
    holder(doc, path)
        .or_else(|| station.and_then(|s| station_trips(doc, s).into_iter().next()))
        .or_else(|| trip_order(doc).into_iter().next())
}

/// Every page the cave keeps something for (a match, a look, an outline, or an old hand-made link),
/// in path order: the pages that travel inside the cave file.
pub fn kept_pages(doc: &Document) -> Vec<String> {
    let mut out: BTreeSet<String> = BTreeSet::new();
    for (trip, kept) in crate::records::kept_all(doc, doc.ids_of(Kind::Trip)) {
        for k in kept.keys() {
            let rest = k
                .strip_prefix(LOOK_MARK)
                .and_then(|r| r.strip_prefix('|'))
                .unwrap_or(k);
            if let Some((_, p)) = split_key(rest) {
                out.insert(split_piece(p).0.to_string());
            }
        }
        out.extend(crate::scans_of(doc, trip));
    }
    for id in doc.ids_of(Kind::ScanTrim) {
        if let Some(e) = doc.entity(id).filter(|e| !crate::records::is_record(e)) {
            let p = e.text(Field::ScanTrimPath);
            if !p.is_empty() {
                out.insert(split_piece(&p).0.to_string());
            }
        }
    }
    out.extend(crate::sketches(doc).into_iter().map(|s| s.page));
    out.into_iter().collect()
}

/// The key a page's records in one view are kept under (`<view>|<path>`) for a key of the trip's
/// alignment map: a match's key is itself, a look's is its key without the look mark. `None` for a
/// key that is neither (something a newer version keeps there).
fn record_key(k: &str) -> Option<&str> {
    let rest = k
        .strip_prefix(LOOK_MARK)
        .and_then(|r| r.strip_prefix('|'))
        .unwrap_or(k);
    split_key(rest).map(|_| rest)
}

/// Every outline kept on a trip, by the key of the record it belongs to (`<view>|<path>`).
fn trims_on(doc: &Document, trip: Id) -> BTreeMap<String, Id> {
    doc.ids_of(Kind::ScanTrim)
        .into_iter()
        .filter_map(|id| {
            let e = doc.entity(id)?;
            (e.reference(Field::ScanTrimTrip) == Some(trip) && !crate::records::is_record(e))
                .then_some(())?;
            Some((
                crate::key(&e.text(Field::ScanTrimView), &e.text(Field::ScanTrimPath))?,
                id,
            ))
        })
        .collect()
}

/// What deleting trip `from` hands on to trip `to` (the trip the notebook hands the cave's name to),
/// so the pages kept on `from` keep their matches, outlines and looks: its records move to `to`
/// (outlines are made again under `to`, since an outline's id comes from its trip, and the old ones
/// go), and its old hand-made links are added to `to`'s, with a link for every page whose records
/// move, so an older app still draws them. Where both trips keep a record of the same page in the
/// same view, the one in use stays: the earlier trip's in the notebook's order (see [`placements`]).
/// Keys a newer version keeps on the trip are carried when `to` has none of its own. Empty when
/// either is not a trip.
///
/// [`placements`]: crate::placements
pub fn hand_on(doc: &Document, from: Id, to: Id) -> Vec<Action> {
    let trip = |id: Id| doc.entity(id).filter(|e| e.kind() == Kind::Trip);
    let (Some(f), Some(t)) = (trip(from), trip(to)) else {
        return Vec::new();
    };
    if from == to {
        return Vec::new();
    }
    let order = trip_order(doc);
    let at = |id: Id| order.iter().position(|o| *o == id);
    let from_first = at(from) < at(to);
    let theirs = crate::records::kept(doc, from);
    let have = crate::records::kept(doc, to);
    let mut map = have.clone();
    let (trims_from, trims_to) = (trims_on(doc, from), trims_on(doc, to));
    let mut records: BTreeSet<String> = theirs
        .keys()
        .filter_map(|k| record_key(k))
        .map(String::from)
        .collect();
    records.extend(trims_from.keys().cloned());
    let mut actions = Vec::new();
    let mut pages: BTreeSet<String> = BTreeSet::new();
    for r in &records {
        let look_key = format!("{LOOK_MARK}|{r}");
        let kept_there =
            map.contains_key(r) || map.contains_key(&look_key) || trims_to.contains_key(r);
        if kept_there && !from_first {
            continue; // `to` comes first: its own record was the one in use
        }
        for k in [r.clone(), look_key] {
            match theirs.get(&k) {
                Some(v) => map.insert(k, v.clone()),
                None => map.remove(&k),
            };
        }
        let Some((view, path)) = split_key(r) else {
            continue;
        };
        pages.insert(split_piece(path).0.to_string());
        match trims_from.get(r).and_then(|id| doc.entity(*id)) {
            Some(old) => {
                let Some(id) = crate::trim_id(to, view, path) else {
                    continue;
                };
                if doc.entity(id).is_none() {
                    actions.push(Action::Create {
                        id,
                        kind: Kind::ScanTrim,
                    });
                    actions.push(Action::Set {
                        id,
                        field: Field::ScanTrimTrip,
                        value: Value::Ref(Some(to)),
                    });
                    for field in [Field::ScanTrimView, Field::ScanTrimPath] {
                        actions.push(Action::Set {
                            id,
                            field,
                            value: Value::Text(old.text(field)),
                        });
                    }
                }
                actions.push(Action::Set {
                    id,
                    field: Field::ScanTrimOutline,
                    value: Value::Text(old.text(Field::ScanTrimOutline)),
                });
            }
            None => {
                if let Some(id) = trims_to.get(r) {
                    actions.push(Action::Remove {
                        id: *id,
                        kind: Kind::ScanTrim,
                    });
                }
            }
        }
    }
    // what a newer version keeps on the trip: carried where `to` has none
    let before = t.map(Field::TripScanAlign);
    let mut newer = before.clone();
    for (k, v) in f.map(Field::TripScanAlign) {
        if record_key(&k).is_none() {
            newer.entry(k).or_insert(v);
        }
    }
    // the removed trip's outlines go with it (those in use were made again above)
    for id in trims_from.values() {
        actions.push(Action::Remove {
            id: *id,
            kind: Kind::ScanTrim,
        });
    }
    actions.extend(crate::records::write(doc, to, &have, &map));
    for id in crate::records::ids(doc, from) {
        actions.push(Action::Remove {
            id,
            kind: Kind::ScanTrim,
        });
    }
    if newer != before {
        actions.push(Action::Set {
            id: to,
            field: Field::TripScanAlign,
            value: Value::Map(newer),
        });
    }
    let now = crate::scans_of(doc, to);
    let mut links = now.clone();
    for p in crate::scans_of(doc, from).into_iter().chain(pages) {
        if !links.contains(&p) {
            links.push(p);
        }
    }
    if links != now {
        actions.push(Action::Set {
            id: to,
            field: Field::TripScans,
            value: Value::Text(links.join("\n")),
        });
    }
    actions
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{FitMode, add_anchor, link, set_trim};
    use cave_doc::{Action, ActorId, Value};

    struct Cave {
        doc: Document,
        t1: Id,
        t2: Id,
        /// Surveyed on trip 1 only.
        a: Id,
        /// The tie-in: trip 1 ends here, trip 2 starts here.
        b: Id,
        /// Surveyed on trip 2 only.
        c: Id,
    }

    fn id(name: &str) -> Id {
        Id::from_name(&format!("scan-trips-test|{name}"))
    }

    fn set(id: Id, field: Field, value: Value) -> Action {
        Action::Set { id, field, value }
    }

    fn shot(name: &str, trip: Id, from: Id, to: Id) -> Vec<Action> {
        let s = id(name);
        vec![
            Action::Create {
                id: s,
                kind: Kind::Shot,
            },
            set(s, Field::ShotTrip, Value::Ref(Some(trip))),
            set(s, Field::ShotFrom, Value::Ref(Some(from))),
            set(s, Field::ShotTo, Value::Ref(Some(to))),
        ]
    }

    /// Two trips; trip 2 is listed first by id order but second by its order number.
    fn cave() -> Cave {
        let mut doc = Document::new(ActorId(1));
        let (t1, t2) = (id("t1"), id("t2"));
        let (a, b, c) = (id("a"), id("b"), id("c"));
        let mut acts = Vec::new();
        for (t, n) in [(t2, 2.0), (t1, 1.0)] {
            acts.push(Action::Create {
                id: t,
                kind: Kind::Trip,
            });
            acts.push(set(t, Field::TripOrder, Value::Number(Some(n))));
        }
        for (s, label) in [(a, "A1"), (b, "A2"), (c, "B1")] {
            acts.push(Action::Create {
                id: s,
                kind: Kind::Station,
            });
            acts.push(set(s, Field::StationLabel, Value::Text(label.into())));
        }
        acts.extend(shot("s1", t1, a, b));
        acts.extend(shot("s2", t2, b, c));
        doc.edit(acts).unwrap();
        Cave {
            doc,
            t1,
            t2,
            a,
            b,
            c,
        }
    }

    fn matched(doc: &mut Document, keeper: Id, view: &str, path: &str, station: Id) {
        let acts = add_anchor(
            doc,
            keeper,
            view,
            path,
            1.0,
            1.0,
            Target::Station { id: station },
            None,
        )
        .unwrap();
        doc.edit(acts).unwrap();
    }

    #[test]
    fn a_station_on_one_trip_gives_that_trip() {
        let mut c = cave();
        let t2 = c.t2;
        let station = c.c;
        // kept on trip 2's records, matched to a trip-1 station: the station decides
        matched(&mut c.doc, t2, "map", "p1.png", c.a);
        assert_eq!(page_trips(&c.doc, "p1.png"), vec![c.t1]);
        matched(&mut c.doc, t2, "map", "p2.png", station);
        assert_eq!(page_trips(&c.doc, "p2.png"), vec![c.t2]);
        assert_eq!(pages_of_trip(&c.doc, c.t1), vec!["p1.png".to_string()]);
        assert_eq!(pages_of_trip(&c.doc, c.t2), vec!["p2.png".to_string()]);
    }

    #[test]
    fn a_tie_in_station_gives_both_trips_in_trip_order_once() {
        let mut c = cave();
        let t1 = c.t1;
        matched(&mut c.doc, t1, "map", "p.png", c.b);
        assert_eq!(station_trips(&c.doc, c.b), vec![c.t1, c.t2]);
        assert_eq!(page_trips(&c.doc, "p.png"), vec![c.t1, c.t2]);
        // more matches (another view, another sketch) to the same trips: each trip still once
        matched(&mut c.doc, t1, "profile:A", "p.png", c.a);
        matched(&mut c.doc, t1, "section:x", "p.png|#2", c.c);
        assert_eq!(page_trips(&c.doc, "p.png"), vec![c.t1, c.t2]);
        assert_eq!(
            page_trips(&c.doc, "p.png|#2"),
            vec![c.t1, c.t2],
            "a sketch is its page"
        );
    }

    #[test]
    fn a_page_with_no_matches_has_no_trip() {
        let mut c = cave();
        assert!(page_trips(&c.doc, "p.png").is_empty());
        // an outline alone, or a match to a place no station marks, is not a trip
        let acts = set_trim(
            &c.doc,
            c.t1,
            "map",
            "p.png",
            Some(vec![[0.0, 0.0], [10.0, 0.0], [0.0, 10.0]]),
        )
        .unwrap();
        c.doc.edit(acts).unwrap();
        let acts = add_anchor(
            &c.doc,
            c.t1,
            "section:x",
            "p.png",
            1.0,
            1.0,
            Target::Point { x: 1.0, y: 2.0 },
            None,
        )
        .unwrap();
        c.doc.edit(acts).unwrap();
        assert!(page_trips(&c.doc, "p.png").is_empty());
        assert_eq!(
            holder(&c.doc, "p.png"),
            Some(c.t1),
            "kept on trip 1 all the same"
        );
    }

    #[test]
    fn a_match_to_a_removed_station_is_ignored() {
        let mut c = cave();
        let t1 = c.t1;
        matched(&mut c.doc, t1, "map", "p.png", c.c);
        assert_eq!(page_trips(&c.doc, "p.png"), vec![c.t2]);
        c.doc
            .edit(vec![
                Action::Remove {
                    id: id("s2"),
                    kind: Kind::Shot,
                },
                Action::Remove {
                    id: c.c,
                    kind: Kind::Station,
                },
            ])
            .unwrap();
        assert!(page_trips(&c.doc, "p.png").is_empty());
        // the match itself is kept (source), only no longer counted
        assert_eq!(
            crate::alignment(&c.doc, t1, "map", "p.png")
                .unwrap()
                .anchors
                .len(),
            1
        );
    }

    #[test]
    fn an_old_link_is_kept_but_never_counted() {
        let mut c = cave();
        let acts = link(&c.doc, c.t2, "old.png").unwrap();
        c.doc.edit(acts).unwrap();
        assert!(
            page_trips(&c.doc, "old.png").is_empty(),
            "linked, not placed"
        );
        assert!(pages_of_trip(&c.doc, c.t2).is_empty());
        assert_eq!(crate::scans_of(&c.doc, c.t2), vec!["old.png".to_string()]);
        assert_eq!(kept_pages(&c.doc), vec!["old.png".to_string()]);
        // placed later on trip-1 stations: trip 1 only, the old trip-2 link still not counted
        let t2 = c.t2;
        matched(&mut c.doc, t2, "map", "old.png", c.a);
        assert_eq!(page_trips(&c.doc, "old.png"), vec![c.t1]);
    }

    #[test]
    fn moving_a_shot_to_another_trip_moves_its_pages() {
        let mut c = cave();
        let t1 = c.t1;
        matched(&mut c.doc, t1, "map", "p.png", c.a);
        assert_eq!(page_trips(&c.doc, "p.png"), vec![c.t1]);
        c.doc
            .edit(vec![set(id("s1"), Field::ShotTrip, Value::Ref(Some(c.t2)))])
            .unwrap();
        assert_eq!(page_trips(&c.doc, "p.png"), vec![c.t2]);
    }

    #[test]
    fn where_records_go() {
        let mut c = cave();
        assert_eq!(holder(&c.doc, "p.png"), None);
        assert_eq!(
            holder_for(&c.doc, "p.png", Some(c.c)),
            Some(c.t2),
            "the station's trip"
        );
        assert_eq!(
            holder_for(&c.doc, "p.png", None),
            Some(c.t1),
            "else the first trip"
        );
        let t2 = c.t2;
        matched(&mut c.doc, t2, "map", "p.png|#3", c.a);
        assert_eq!(
            holder(&c.doc, "p.png"),
            Some(c.t2),
            "a sketch's records count for the page"
        );
        assert_eq!(
            holder_for(&c.doc, "p.png", Some(c.a)),
            Some(c.t2),
            "kept where they are"
        );
        assert_eq!(kept_pages(&c.doc), vec!["p.png".to_string()]);
        let acts = crate::set_mode(&c.doc, t2, "map", "p.png|#3", FitMode::Rigid).unwrap();
        c.doc.edit(acts).unwrap();
        assert_eq!(page_trips(&c.doc, "p.png"), vec![c.t1]);
    }

    #[test]
    fn worked_out_the_same_whatever_order_the_records_came_in() {
        // convergence: the same matches written in either order give the same trips
        let mut one = cave();
        let mut two = cave();
        let (t1, t2) = (one.t1, one.t2);
        matched(&mut one.doc, t1, "map", "p.png", one.a);
        matched(&mut one.doc, t2, "profile:A", "p.png", one.c);
        matched(&mut two.doc, t2, "profile:A", "p.png", two.c);
        matched(&mut two.doc, t1, "map", "p.png", two.a);
        assert_eq!(page_trips(&one.doc, "p.png"), page_trips(&two.doc, "p.png"));
        assert_eq!(page_trips(&one.doc, "p.png"), vec![t1, t2]);
        assert_eq!(all_page_trips(&one.doc), all_page_trips(&two.doc));
    }

    fn two_matches(doc: &mut Document, keeper: Id, path: &str, s1: Id, s2: Id) {
        matched(doc, keeper, "map", path, s1);
        let acts = add_anchor(
            doc,
            keeper,
            "map",
            path,
            50.0,
            1.0,
            Target::Station { id: s2 },
            None,
        )
        .unwrap();
        doc.edit(acts).unwrap();
    }

    fn positions(c: &Cave) -> crate::Positions {
        [(c.a, (0.0, 0.0)), (c.b, (10.0, 0.0)), (c.c, (20.0, 0.0))]
            .into_iter()
            .collect()
    }

    /// A copy of the cave on another device.
    fn device(doc: &Document, actor: u64) -> Document {
        let mut d = Document::new(ActorId(actor));
        for op in doc.snapshot() {
            d.apply(&op).unwrap();
        }
        d
    }

    #[test]
    fn a_page_placed_first_on_two_trips_on_two_devices_is_one_placement_after_the_merge() {
        let c = cave();
        let (t1, t2) = (c.t1, c.t2);
        let mut one = device(&c.doc, 1);
        let mut two = device(&c.doc, 2);
        // each device picks the trip of the station it matched first
        assert_eq!(holder_for(&one, "p.png", Some(c.a)), Some(t1));
        assert_eq!(holder_for(&two, "p.png", Some(c.c)), Some(t2));
        two_matches(&mut one, t1, "p.png", c.a, c.b);
        two_matches(&mut two, t2, "p.png", c.c, c.b);
        let (from_one, from_two) = (one.take_outbox(), two.take_outbox());
        // the same two edits, arriving in either order
        for op in &from_two {
            one.apply(op).unwrap();
        }
        for op in &from_one {
            two.apply(op).unwrap();
        }
        let at = positions(&c);
        let (p1, p2) = (
            crate::placements(&one, "map", &at),
            crate::placements(&two, "map", &at),
        );
        assert_eq!(p1, p2, "both devices draw the same");
        assert_eq!(p1.len(), 1, "one placement, not one per trip");
        assert_eq!(p1[0].trip, t1, "the earlier trip in the notebook's order");
        assert_eq!(holder(&one, "p.png"), Some(t1));
        assert_eq!(holder(&two, "p.png"), Some(t1));
        assert_eq!(
            holder_for(&two, "p.png", Some(c.c)),
            Some(t1),
            "whichever station is clicked"
        );
        // the other trip's matches stay in the file
        assert!(crate::alignment(&one, t2, "map", "p.png").is_some());
        // edits go to the holder, and the placement follows them
        let acts = crate::set_mode(&one, t1, "map", "p.png", FitMode::Rigid).unwrap();
        one.edit(acts).unwrap();
        assert_eq!(crate::placements(&one, "map", &at)[0].mode, FitMode::Rigid);
    }

    #[test]
    fn an_old_file_with_a_page_linked_and_matched_on_two_trips_has_one_placement() {
        let mut c = cave();
        let (t1, t2) = (c.t1, c.t2);
        for (t, s1, s2) in [(t2, c.c, c.b), (t1, c.a, c.b)] {
            let acts = link(&c.doc, t, "p.png").unwrap();
            c.doc.edit(acts).unwrap();
            two_matches(&mut c.doc, t, "p.png", s1, s2);
        }
        let placed = crate::placements(&c.doc, "map", &positions(&c));
        assert_eq!(placed.len(), 1);
        assert_eq!(placed[0].trip, t1);
        assert_eq!(holder(&c.doc, "p.png"), Some(t1));
    }

    #[test]
    fn the_first_record_of_a_page_links_it_to_its_trip_for_older_apps() {
        let mut c = cave();
        let t2 = c.t2;
        matched(&mut c.doc, t2, "map", "p.png|#2", c.c);
        assert_eq!(crate::scans_of(&c.doc, t2), vec!["p.png".to_string()]);
        // more records add no second link
        matched(&mut c.doc, t2, "profile:A", "p.png", c.c);
        assert_eq!(crate::scans_of(&c.doc, t2), vec!["p.png".to_string()]);
        // an outline alone, or a look alone, links too
        let acts = set_trim(
            &c.doc,
            c.t1,
            "map",
            "q.png",
            Some(vec![[0.0, 0.0], [10.0, 0.0], [0.0, 10.0]]),
        )
        .unwrap();
        c.doc.edit(acts).unwrap();
        let look = crate::Look {
            clean: true,
            ..crate::Look::default()
        };
        let acts = crate::set_look(&c.doc, c.t1, "map", "r.png", look).unwrap();
        c.doc.edit(acts).unwrap();
        assert_eq!(
            crate::scans_of(&c.doc, c.t1),
            vec!["q.png".to_string(), "r.png".to_string()]
        );
        // taking a match away links nothing
        let acts = crate::remove_anchor(&c.doc, t2, "map", "p.png|#2", 0).unwrap();
        assert_eq!(acts.len(), 1);
    }

    #[test]
    fn a_page_placed_in_a_cross_section_goes_with_the_station_it_is_drawn_at() {
        let mut c = cave();
        let view = format!("section:{}", c.c);
        let acts = add_anchor(
            &c.doc,
            c.t1,
            &view,
            "p.png",
            1.0,
            1.0,
            Target::Point { x: 1.0, y: 2.0 },
            None,
        )
        .unwrap();
        c.doc.edit(acts).unwrap();
        assert_eq!(page_trips(&c.doc, "p.png"), vec![c.t2]);
    }

    #[test]
    fn handing_on_moves_records_outlines_looks_and_links() {
        let mut c = cave();
        let (t1, t2) = (c.t1, c.t2);
        two_matches(&mut c.doc, t1, "p.png", c.a, c.b);
        let outline = vec![[0.0, 0.0], [10.0, 0.0], [0.0, 10.0]];
        let acts = set_trim(&c.doc, t1, "map", "p.png", Some(outline.clone())).unwrap();
        c.doc.edit(acts).unwrap();
        let look = crate::Look {
            clean: true,
            ..crate::Look::default()
        };
        let acts = crate::set_look(&c.doc, t1, "map", "p.png", look).unwrap();
        c.doc.edit(acts).unwrap();
        let acts = link(&c.doc, t1, "old.png").unwrap();
        c.doc.edit(acts).unwrap();
        // trip 2 has its own record of the same page in the map: trip 1 comes first, so trip 1's wins
        two_matches(&mut c.doc, t2, "p.png", c.c, c.b);
        // trip 2 already held one of these matches, so the order they are listed in may differ (it changes no fit)
        let matches = |d: &Document, t: Id| {
            let mut a = crate::alignment(d, t, "map", "p.png").unwrap();
            a.anchors.sort_by(|x, y| x.px.total_cmp(&y.px));
            a
        };
        let before = matches(&c.doc, t1);
        let acts = hand_on(&c.doc, t1, t2);
        let mut acts = acts;
        acts.push(Action::Remove {
            id: t1,
            kind: Kind::Trip,
        });
        c.doc.edit(acts).unwrap();
        assert_eq!(matches(&c.doc, t2), before);
        assert_eq!(crate::trim(&c.doc, t2, "map", "p.png"), Some(outline));
        assert_eq!(crate::look(&c.doc, t2, "map", "p.png"), look);
        assert_eq!(
            crate::scans_of(&c.doc, t2),
            vec!["p.png".to_string(), "old.png".to_string()]
        );
        assert_eq!(holder(&c.doc, "p.png"), Some(t2));
        let placed = crate::placements(&c.doc, "map", &positions(&c));
        assert_eq!(placed.len(), 1);
        assert_eq!(placed[0].trim.as_ref().map(|o| o.len()), Some(3));
        assert!(
            doc_trims_on(&c.doc, t1).is_empty(),
            "no outline is left on the removed trip"
        );
    }

    #[test]
    fn handing_on_to_an_earlier_trip_keeps_that_trips_own_record() {
        let mut c = cave();
        let (t1, t2) = (c.t1, c.t2);
        two_matches(&mut c.doc, t1, "p.png", c.a, c.b);
        two_matches(&mut c.doc, t2, "p.png", c.c, c.b);
        matched(&mut c.doc, t2, "profile:A", "p.png", c.c);
        let mine = crate::alignment(&c.doc, t1, "map", "p.png");
        let acts = hand_on(&c.doc, t2, t1);
        c.doc.edit(acts).unwrap();
        assert_eq!(crate::alignment(&c.doc, t1, "map", "p.png"), mine);
        assert!(
            crate::alignment(&c.doc, t1, "profile:A", "p.png").is_some(),
            "a view only trip 2 kept moves over"
        );
    }

    fn doc_trims_on(doc: &Document, trip: Id) -> Vec<Id> {
        trims_on(doc, trip).into_values().collect()
    }

    #[test]
    fn a_page_is_listed_under_one_trip_and_a_tie_in_does_not_decide_it() {
        let home = |c: &Cave| all_page_trips(&c.doc)[0].home;
        // stations of both trips: the first
        let mut c = cave();
        let (t1, t2, a, tie, st2) = (c.t1, c.t2, c.a, c.b, c.c);
        matched(&mut c.doc, t1, "map", "p.png", a);
        matched(&mut c.doc, t1, "map", "p.png", st2);
        assert_eq!(home(&c), Some(t1));
        // the tie-in and a station of trip 2 alone: trip 2, though the tie-in is on trip 1 too
        let mut c = cave();
        matched(&mut c.doc, t2, "map", "p.png", tie);
        assert_eq!(
            home(&c),
            Some(t1),
            "only a shared station: the first of its trips"
        );
        matched(&mut c.doc, t2, "map", "p.png", st2);
        assert_eq!(page_trips(&c.doc, "p.png"), vec![t1, t2]);
        assert_eq!(home(&c), Some(t2));
    }
}
