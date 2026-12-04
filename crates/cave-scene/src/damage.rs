//! A small plan of a damaged cave: the survey as it can still be read, with the parts that damaged changes belonged to
//! marked on it. It answers "where in the cave is the damage?" at a glance, before anything is recovered.

use crate::{Scene, build, map_lines_3d};
use cave_doc::{Document, Field, Kind, Value};
use cave_id::Id;
use serde::Serialize;
use std::collections::{HashMap, HashSet};

/// Parts of the cave to mark on the plan, all in plan metres (east, north).
#[derive(Clone, Debug, PartialEq, Serialize, Default)]
pub struct Marks {
    /// Survey shots (legs and splays).
    pub segs: Vec<[f64; 4]>,
    /// Stations.
    pub dots: Vec<[f64; 2]>,
    /// Drawn lines.
    pub lines: Vec<Vec<[f64; 2]>>,
    /// Things with no place on a plan (a setting, a scan page, a pattern) or that can no longer be found.
    pub unplaced: u32,
}

/// The plan of a damaged cave.
#[derive(Clone, Debug, PartialEq, Serialize, Default)]
pub struct DamagePlan {
    /// `[min x, min y, max x, max y]` of everything drawn, or `None` when the cave has nothing surveyed.
    pub bounds: Option<[f64; 4]>,
    /// Every survey leg, as the backdrop.
    pub legs: Vec<[f64; 4]>,
    /// Every drawn line of the map, as the backdrop.
    pub drawn: Vec<Vec<[f64; 2]>>,
    /// What the damaged changes belonged to.
    pub damaged: Marks,
    /// What sound changes made after the damage belonged to: what going back to before the damage gives up.
    pub after: Marks,
}

/// Where each id sits on the plan.
struct Places<'a> {
    doc: &'a Document,
    stations: HashMap<String, [f64; 2]>,
    shots: HashMap<String, [f64; 4]>,
    drawn: HashMap<String, Vec<[f64; 2]>>,
}

impl Places<'_> {
    fn mark(&self, ids: &[Id]) -> Marks {
        let mut m = Marks::default();
        let mut seen = HashSet::new();
        for id in ids {
            if !seen.insert(*id) {
                continue;
            }
            let key = id.to_string();
            if let Some(at) = self.stations.get(&key) {
                m.dots.push(*at);
            } else if let Some(seg) = self.shots.get(&key) {
                m.segs.push(*seg);
            } else if let Some(line) = self.drawn.get(&key) {
                m.lines.push(line.clone());
            } else if self.doc.entity(*id).is_some_and(|e| e.kind() == Kind::Trip) {
                // a trip has no place of its own: its shots show where it is
                let mut any = false;
                for shot in self.doc.ids_of(Kind::Shot) {
                    let of = self.doc.entity(shot).map(|e| e.get(Field::ShotTrip));
                    if of == Some(Value::Ref(Some(*id)))
                        && let Some(seg) = self.shots.get(&shot.to_string())
                    {
                        m.segs.push(*seg);
                        any = true;
                    }
                }
                if !any {
                    m.unplaced += 1;
                }
            } else {
                m.unplaced += 1;
            }
        }
        m
    }
}

fn grow(b: &mut Option<[f64; 4]>, x: f64, y: f64) {
    if !x.is_finite() || !y.is_finite() {
        return;
    }
    *b = Some(match *b {
        None => [x, y, x, y],
        Some([a, c, d, e]) => [a.min(x), c.min(y), d.max(x), e.max(y)],
    });
}

/// The plan of `doc` (the cave as far as it can be read) with the objects named by `damaged` and `after` marked: the
/// targets of the damaged changes, and of the sound changes that came after the damage.
pub fn damage_plan(doc: &Document, damaged: &[Id], after: &[Id]) -> DamagePlan {
    let scene: Scene = build(doc, false);
    let mut places = Places {
        doc,
        stations: HashMap::new(),
        shots: HashMap::new(),
        drawn: HashMap::new(),
    };
    let mut plan = DamagePlan::default();
    for s in &scene.stations {
        places.stations.insert(s.id.clone(), [s.at[0], s.at[1]]);
        grow(&mut plan.bounds, s.at[0], s.at[1]);
    }
    for l in &scene.legs {
        let seg = [l.from[0], l.from[1], l.to[0], l.to[1]];
        places.shots.insert(l.shot.clone(), seg);
        plan.legs.push(seg);
    }
    for (ray, shot) in scene.splays.iter().zip(&scene.splay_shots) {
        places
            .shots
            .insert(shot.clone(), [ray[0], ray[1], ray[3], ray[4]]);
    }
    for line in map_lines_3d(doc, false) {
        let pts: Vec<[f64; 2]> = line.points.iter().map(|p| [p[0], p[1]]).collect();
        for p in &pts {
            grow(&mut plan.bounds, p[0], p[1]);
        }
        plan.drawn.push(pts.clone());
        places.drawn.insert(line.id, pts);
    }
    plan.damaged = places.mark(damaged);
    plan.after = places.mark(after);
    plan
}

#[cfg(test)]
mod tests {
    use super::*;
    use cave_doc::ActorId;

    fn pitfall() -> Document {
        let path = format!(
            "{}/../cave-survey/tests/golden/PitfallCave.json",
            env!("CARGO_MANIFEST_DIR")
        );
        cave_fixture::from_shot_list(&std::fs::read_to_string(path).unwrap(), ActorId(1)).unwrap()
    }

    #[test]
    fn stations_shots_and_trips_are_marked_where_they_are_and_the_rest_is_counted() {
        let doc = pitfall();
        let station = doc.ids_of(Kind::Station)[3];
        let shot = doc.ids_of(Kind::Shot)[2];
        let trip = doc.ids_of(Kind::Trip)[0];
        let nowhere = cave_id::IdSource::next_id(&mut cave_id::SeqIds::new(999));
        let plan = damage_plan(&doc, &[station, shot, station, nowhere], &[trip]);
        let b = plan.bounds.unwrap();
        assert!(b[2] > b[0] && b[3] > b[1], "{b:?}");
        assert!(plan.legs.len() > 5);
        assert_eq!(
            plan.damaged.dots.len(),
            1,
            "a station named twice is marked once"
        );
        assert_eq!(plan.damaged.segs.len(), 1);
        assert_eq!(
            plan.damaged.unplaced, 1,
            "an id that is nowhere is counted, not drawn"
        );
        assert!(plan.after.segs.len() > 1, "a trip is shown by its shots");
        let inside = |x: f64, y: f64| x >= b[0] && x <= b[2] && y >= b[1] && y <= b[3];
        assert!(plan.damaged.dots.iter().all(|d| inside(d[0], d[1])));
    }

    #[test]
    fn an_empty_cave_has_no_plan() {
        let plan = damage_plan(&Document::new(ActorId(1)), &[], &[]);
        assert_eq!(plan.bounds, None);
        assert!(plan.legs.is_empty());
    }
}
