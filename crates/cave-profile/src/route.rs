//! Ways through the survey: the stations a profile passes between the ones it was told to go through.

use crate::band::{Band, BandLeg, BandStation, StopReason};
use crate::runs::{Graph, LegInfo};
use cave_id::Id;
use cave_survey::StationLrud;
use std::cmp::Reverse;
use std::collections::{BinaryHeap, HashMap, HashSet};

/// Every surveyed leg as a way to go, with its measured length. Unlike [`Graph`], the leg that closes a loop is a way
/// like any other: the passage is there. Everything here is decided by lengths, then by station id, so it is the same
/// on every device.
pub struct Ways {
    from: HashMap<Id, Vec<(Id, u64)>>,
}

/// Lengths are compared in whole tenths of a millimetre, so sums do not depend on the order they were added in.
fn units(m: f64) -> u64 {
    if m.is_finite() {
        (m.abs() * 1e4).round() as u64
    } else {
        u64::MAX / 1_000_000
    }
}

impl Ways {
    /// The ways the legs give. `length` is a shot's measured length (a pitch has one though its plan length is none).
    pub fn new(legs: &[LegInfo], length: &dyn Fn(Id) -> f64) -> Self {
        let mut from: HashMap<Id, Vec<(Id, u64)>> = HashMap::new();
        for l in legs.iter().filter(|l| l.from != l.to) {
            let n = units(length(l.shot));
            from.entry(l.from).or_default().push((l.to, n));
            from.entry(l.to).or_default().push((l.from, n));
        }
        for v in from.values_mut() {
            v.sort_by_key(|(id, n)| (*id, *n));
            v.dedup_by_key(|(id, _)| *id);
        }
        Ways { from }
    }

    /// True when a surveyed leg joins the two stations.
    pub fn joined(&self, a: Id, b: Id) -> bool {
        self.from
            .get(&a)
            .is_some_and(|v| v.iter().any(|(id, _)| *id == b))
    }

    /// The nearest station one leg from `at` that `wanted` accepts.
    pub fn nearest(&self, at: Id, wanted: &dyn Fn(Id) -> bool) -> Option<Id> {
        self.from
            .get(&at)?
            .iter()
            .filter(|(id, _)| wanted(*id))
            .min_by_key(|(id, n)| (*n, *id))
            .map(|(id, _)| *id)
    }

    /// The stations one leg from `at`, nearest first.
    pub fn next(&self, at: Id) -> Vec<Id> {
        let mut v = self.from.get(&at).cloned().unwrap_or_default();
        v.sort_by_key(|(id, n)| (*n, *id));
        v.into_iter().map(|(id, _)| id).collect()
    }

    /// How long a way is, in tenths of a millimetre.
    pub fn length(&self, way: &[Id]) -> u64 {
        way.windows(2)
            .filter_map(|w| self.from.get(&w[0])?.iter().find(|(id, _)| *id == w[1]))
            .fold(0, |sum, (_, n)| sum.saturating_add(*n))
    }

    /// The shortest way from `a` to `b` that passes none of `avoid`, both ends included.
    pub fn shortest(&self, a: Id, b: Id, avoid: &HashSet<Id>) -> Option<Vec<Id>> {
        if a == b {
            return Some(vec![a]);
        }
        let mut best: HashMap<Id, (u64, Id)> = HashMap::from([(a, (0, a))]);
        let mut done: HashSet<Id> = HashSet::new();
        let mut heap = BinaryHeap::from([Reverse((0_u64, a))]);
        while let Some(Reverse((d, at))) = heap.pop() {
            if !done.insert(at) {
                continue;
            }
            if at == b {
                let mut path = vec![b];
                while *path.last().expect("a path has its end") != a {
                    path.push(best[path.last().expect("a path has its end")].1);
                }
                path.reverse();
                return Some(path);
            }
            for (to, n) in self.from.get(&at).into_iter().flatten() {
                if done.contains(to) || avoid.contains(to) {
                    continue;
                }
                let next = (d.saturating_add(*n), at);
                if best.get(to).is_none_or(|b| next < *b) {
                    best.insert(*to, next);
                    heap.push(Reverse((next.0, *to)));
                }
            }
        }
        None
    }

    /// The one connected way through `stops` in their order, never passing a station twice; `None` when there is none
    /// (two of them are not joined by survey, or the way would have to come back over itself).
    pub fn through(&self, stops: &[Id]) -> Option<Vec<Id>> {
        let mut out = vec![*stops.first()?];
        for (i, pair) in stops.windows(2).enumerate() {
            // keep clear of where it has been, and of the stops still to come
            let avoid: HashSet<Id> = out
                .iter()
                .copied()
                .filter(|s| *s != pair[0])
                .chain(stops[i + 2..].iter().copied())
                .collect();
            if avoid.contains(&pair[1]) {
                return None;
            }
            out.extend(self.shortest(pair[0], pair[1], &avoid)?.into_iter().skip(1));
        }
        Some(out)
    }
}

/// Lays a chain of stations out as a band: distance along it across, elevation up. A station without an elevation, or
/// two with no leg between them, stops it there.
pub fn lay_out(
    key: &str,
    chain: &[Id],
    graph: &Graph,
    labels: &HashMap<Id, String>,
    z_of: &dyn Fn(Id) -> Option<f64>,
    lruds: &HashMap<Id, StationLrud>,
) -> Band {
    let (mut stations, mut legs): (Vec<BandStation>, Vec<BandLeg>) = (Vec::new(), Vec::new());
    let (mut stopped, mut s) = (None, 0.0);
    for &id in chain {
        let Some(z) = z_of(id) else {
            stopped = Some((id, StopReason::NoElevation));
            break;
        };
        if let Some(last) = stations.last() {
            let Some(leg) = graph
                .leg_between(last.id, id)
                .or_else(|| graph.tie_leg_between(last.id, id))
            else {
                stopped = Some((id, StopReason::NoLeg));
                break;
            };
            s += leg.plan.abs();
            legs.push(BandLeg {
                shot: leg.shot,
                from: last.id,
                to: id,
                kind: leg.kind,
                from_s: last.s,
                from_z: last.z,
                to_s: s,
                to_z: z,
            });
        }
        let lrud = lruds.get(&id);
        stations.push(BandStation {
            id,
            label: labels.get(&id).cloned().unwrap_or_default(),
            s,
            z,
            up: lrud.and_then(|l| l.up),
            down: lrud.and_then(|l| l.down),
        });
    }
    Band {
        key: key.to_string(),
        tie: None,
        datum: stations.first().map(|x| x.z),
        stations,
        legs,
        omitted: Vec::new(),
        stopped,
    }
}

impl Band {
    /// The band moved along so that a station at `s` sits at `s + by`.
    pub fn shifted(mut self, by: f64) -> Self {
        for x in &mut self.stations {
            x.s += by;
        }
        for l in &mut self.legs {
            l.from_s += by;
            l.to_s += by;
        }
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use cave_id::{IdSource, SeqIds};
    use cave_survey::LegKind;

    fn cave(legs: &[(&str, &str, f64)]) -> (Ways, HashMap<String, Id>) {
        let mut ids = SeqIds::new(3);
        let mut by: HashMap<String, Id> = HashMap::new();
        let mut infos = Vec::new();
        let mut len = HashMap::new();
        for (a, b, n) in legs {
            for x in [a, b] {
                by.entry(x.to_string()).or_insert_with(|| ids.next_id());
            }
            let shot = ids.next_id();
            len.insert(shot, *n);
            infos.push(LegInfo {
                shot,
                from: by[*a],
                to: by[*b],
                kind: LegKind::New,
                plan: *n,
            });
        }
        (Ways::new(&infos, &|s| len[&s]), by)
    }

    fn names(by: &HashMap<String, Id>, path: Option<Vec<Id>>) -> String {
        path.map_or("none".into(), |p| {
            p.iter()
                .map(|x| by.iter().find(|(_, i)| *i == x).unwrap().0.clone())
                .collect::<Vec<_>>()
                .join(" ")
        })
    }

    #[test]
    fn a_loop_goes_the_short_way_unless_a_station_says_otherwise() {
        let (w, by) = cave(&[
            ("A1", "A2", 5.0),
            ("A2", "A3", 5.0),
            ("A3", "A4", 5.0),
            ("A4", "A1", 5.0),
            ("A4", "A5", 5.0),
        ]);
        let go = |s: &[&str]| {
            names(
                &by,
                w.through(&s.iter().map(|n| by[*n]).collect::<Vec<_>>()),
            )
        };
        assert_eq!(go(&["A1", "A5"]), "A1 A4 A5");
        assert_eq!(go(&["A1", "A2", "A5"]), "A1 A2 A3 A4 A5");
        assert_eq!(go(&["A5", "A1"]), "A5 A4 A1");
        // the way would have to come back through A4
        assert_eq!(go(&["A1", "A5", "A3"]), "none");
    }

    #[test]
    fn stations_that_are_not_joined_have_no_way() {
        let (w, by) = cave(&[("A1", "A2", 1.0), ("B1", "B2", 1.0)]);
        assert!(w.through(&[by["A1"], by["B2"]]).is_none());
    }

    #[test]
    fn the_nearest_of_several_is_the_shortest_leg() {
        let (w, by) = cave(&[("A4", "B1", 6.0), ("A4", "C1", 2.0), ("A3", "A4", 1.0)]);
        let a3 = by["A3"];
        assert_eq!(w.nearest(by["A4"], &|x| x != a3), Some(by["C1"]));
    }
}
