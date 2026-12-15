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
use cave_doc::{Document, Field, Kind};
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
/// sketch on the page. Stations no longer in the cave are left out.
fn matched_stations(doc: &Document) -> BTreeMap<String, BTreeSet<Id>> {
    let mut out: BTreeMap<String, BTreeSet<Id>> = BTreeMap::new();
    for trip in doc.ids_of(Kind::Trip) {
        let Some(e) = doc.entity(trip) else { continue };
        for (k, text) in e.map(Field::TripScanAlign) {
            if k.starts_with(&format!("{LOOK_MARK}|")) {
                continue;
            }
            let Some((_, key_path)) = split_key(&k) else {
                continue;
            };
            let Some(al) = Alignment::decode(&text) else {
                continue;
            };
            let page = split_piece(key_path).0.to_string();
            let set = out.entry(page).or_default();
            for a in &al.anchors {
                if let Target::Station { id } = a.target
                    && doc.entity(id).is_some_and(|s| s.kind() == Kind::Station)
                {
                    set.insert(id);
                }
            }
        }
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
}

/// Every page with matches, and its trips (the trips of the stations its spots are matched to, in
/// trip order, each once), pages in path order.
pub fn all_page_trips(doc: &Document) -> Vec<PageTrips> {
    let sets = station_trip_sets(doc);
    let order = trip_order(doc);
    matched_stations(doc)
        .into_iter()
        .map(|(path, stations)| {
            let mine: BTreeSet<Id> = stations
                .iter()
                .filter_map(|s| sets.get(s))
                .flatten()
                .copied()
                .collect();
            let trips = order.iter().copied().filter(|t| mine.contains(t)).collect();
            PageTrips { path, trips }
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

/// True when the trip's records hold anything of the page (a match, a look or an outline, any view
/// or sketch).
fn keeps(doc: &Document, trip: Id, page: &str) -> bool {
    let Some(e) = doc.entity(trip).filter(|e| e.kind() == Kind::Trip) else {
        return false;
    };
    e.map(Field::TripScanAlign).keys().any(|k| {
        crate::look::is_look_of(k, page)
            || (!k.starts_with(&format!("{LOOK_MARK}|"))
                && split_key(k).is_some_and(|(_, p)| split_piece(p).0 == page))
    }) || !crate::trim::trims_of(doc, trip, page).is_empty()
}

/// The trip a page's matches, outlines and looks are kept on: the first (in trip order) that keeps
/// any of them, or `None` when nothing is kept for the page yet. Where they are kept, not which trips
/// the page goes with (that is [`page_trips`]).
pub fn holder(doc: &Document, path: &str) -> Option<Id> {
    let (page, _) = split_piece(path);
    trip_order(doc).into_iter().find(|t| keeps(doc, *t, page))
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
    for trip in doc.ids_of(Kind::Trip) {
        let Some(e) = doc.entity(trip) else { continue };
        for k in e.map(Field::TripScanAlign).keys() {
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
        if let Some(e) = doc.entity(id) {
            let p = e.text(Field::ScanTrimPath);
            if !p.is_empty() {
                out.insert(split_piece(&p).0.to_string());
            }
        }
    }
    out.into_iter().collect()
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
}
