//! The passage for a sheet: its floor in plan and its survey walls split over and under.
//!
//! A sheet is a plan, so everything here is seen straight down. The floor comes from the same
//! measured tube the working views shade by depth ([`crate::passage_mesh`] with
//! [`LoftMode::Full`]): the triangles of it that face up from below (the floor, not the roof or
//! the walls), cut small enough that each one is either in the open or under another passage, and
//! flattened to `[x, y]` with the floor height kept beside. The walls are the survey walls the
//! sheet already draws, split where another passage covers them by the working views' own rule
//! ([`crate::under`]: a tube of radius the larger measured left/right, at least 1.5 m, at least
//! 2 m higher; a passage never covers itself). A pitch's tube walls stand upright and so add no
//! width in plan, and nothing here gives a vertical leg a bearing.

use crate::solved::solve;
use crate::under::{Footprints, TOP};
use crate::{Pt, ViewFilter, passage_mesh};
use cave_doc::{Document, Field};
use cave_id::Id;
use cave_mesh::{ColorMode, LoftMode};
use cave_survey::{LegResult, Splay, Vec3};
use serde::Serialize;
use std::collections::{HashMap, HashSet};

/// Longest edge (metres, in plan) a floor triangle is cut down to before it is judged over or under.
const MAX_EDGE: f64 = 1.5;
/// The most pieces one floor triangle is cut into (a stray kilometre-long leg stays bounded).
const MAX_DEPTH: u32 = 10;
/// A triangle facing up less than this (unit normal's z) is wall, not floor.
const FLOOR_FACING: f64 = 0.05;
/// Side of the plan grid used to find a triangle's own leg, metres.
const CELL: f64 = 8.0;

/// One stretch of survey wall in plan.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct WallPiece {
    /// Points `[x, y]` in metres (east, north).
    pub pts: Vec<[f64; 2]>,
    /// True when another passage lies over this stretch seen from above.
    pub under: bool,
}

/// What a sheet draws of the passage, in plan. Lengths are metres rounded to the millimetre.
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct SheetPassage {
    /// Floor triangles `[[x, y]; 3]`, metres.
    pub tris: Vec<[[f64; 2]; 3]>,
    /// Floor height of each triangle (mean of its corners), metres up.
    pub tri_z: Vec<f64>,
    /// Whether each triangle lies under another passage (draw these first, the open ones over them).
    pub tri_under: Vec<bool>,
    /// Lowest and highest floor height, metres (`(0, 0)` with no floor).
    pub z_range: (f64, f64),
    /// The survey walls in pieces, each over or under another passage.
    pub walls: Vec<WallPiece>,
}

/// The passage floor and walls of the open cave for a sheet (adjusted positions when asked and
/// available); shots of trips the `filter` hides take no part, and the walls follow its
/// `passage-wall` switch.
pub fn sheet_passage(doc: &Document, use_adjustment: bool, filter: &ViewFilter) -> SheetPassage {
    let s = solve(doc, use_adjustment);
    let trip_shown =
        |shot| filter.trip_shown(doc.entity(shot).and_then(|e| e.reference(Field::ShotTrip)));
    let legs: Vec<LegResult> = s
        .resolved
        .legs
        .iter()
        .copied()
        .filter(|l| trip_shown(l.shot))
        .collect();
    let splays: Vec<Splay> =
        s.ex.splays
            .iter()
            .filter(|sp| trip_shown(sp.shot))
            .cloned()
            .collect();
    let pos = |id: Id| s.positions.get(&id).copied();
    let feet = Footprints::new(&legs, &pos, &s.ex.lruds, TOP, None);

    let mut out = SheetPassage::default();

    // Walls: exactly the runs the scene draws, each run's own stations exempt.
    if filter.type_shown("passage-wall") {
        let runs = cave_walls::wall_runs(&cave_walls::WallInput {
            stations: &s.positions,
            legs: &legs,
            readings: &s.ex.readings,
            lruds: &s.ex.lruds,
            start_lruds: &s.ex.start_lruds,
            splays: &splays,
        });
        for run in runs.left.iter().chain(&runs.right) {
            let line: Vec<Pt> = cave_walls::outer_shell(&run.points)
                .iter()
                .map(|p| [p.x, p.y, p.z])
                .collect();
            let own: HashSet<Id> = run.stations.iter().copied().collect();
            for (pts, under) in feet.pieces(&line, &own) {
                out.walls.push(WallPiece {
                    pts: pts.iter().map(|p| [mm(p[0]), mm(p[1])]).collect(),
                    under,
                });
            }
        }
    }

    // Floor: the up-facing triangles of the measured tube, cut small, each judged at its middle.
    let mesh = passage_mesh(
        doc,
        use_adjustment,
        ColorMode::Trip,
        false,
        filter,
        LoftMode::Full,
    );
    let owners = Owners::new(&legs, &pos);
    let mut small = Vec::new();
    for c in mesh.positions.as_chunks::<9>().0 {
        let t = [[c[0], c[1], c[2]], [c[3], c[4], c[5]], [c[6], c[7], c[8]]];
        if !t.iter().flatten().all(|v| v.is_finite()) || !faces_up(&t) {
            continue;
        }
        small.clear();
        cut(t, 0, &mut small);
        for t in &small {
            let mid = [
                (t[0][0] + t[1][0] + t[2][0]) / 3.0,
                (t[0][1] + t[1][1] + t[2][1]) / 3.0,
                (t[0][2] + t[1][2] + t[2][2]) / 3.0,
            ];
            let own = owners.own(mid);
            out.tris.push([
                [mm(t[0][0]), mm(t[0][1])],
                [mm(t[1][0]), mm(t[1][1])],
                [mm(t[2][0]), mm(t[2][1])],
            ]);
            out.tri_z.push(mm(mid[2]));
            out.tri_under.push(feet.covers_point(mid, &own));
        }
    }
    out.z_range = out
        .tri_z
        .iter()
        .fold(None, |r: Option<(f64, f64)>, &z| {
            Some(r.map_or((z, z), |(lo, hi)| (lo.min(z), hi.max(z))))
        })
        .unwrap_or((0.0, 0.0));
    out
}

/// True when the triangle is floor: it faces up, seen from inside the passage. The tube's
/// triangles wind with their normals into the passage, so a floor normal points up.
fn faces_up(t: &[Pt; 3]) -> bool {
    let (u, v) = (sub(t[1], t[0]), sub(t[2], t[0]));
    let n = [
        u[1] * v[2] - u[2] * v[1],
        u[2] * v[0] - u[0] * v[2],
        u[0] * v[1] - u[1] * v[0],
    ];
    let len = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt();
    len > 1e-12 && n[2] / len > FLOOR_FACING
}

/// Rounded to the millimetre: plenty for paper, and a third the size as JSON.
fn mm(v: f64) -> f64 {
    (v * 1000.0).round() / 1000.0
}

fn sub(a: Pt, b: Pt) -> Pt {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

/// Cuts a triangle in two across its longest plan edge until every edge is at most [`MAX_EDGE`].
fn cut(t: [Pt; 3], depth: u32, out: &mut Vec<[Pt; 3]>) {
    let plan = |a: Pt, b: Pt| (a[0] - b[0]).hypot(a[1] - b[1]);
    let e = [plan(t[0], t[1]), plan(t[1], t[2]), plan(t[2], t[0])];
    let (i, longest) = e
        .iter()
        .copied()
        .enumerate()
        .fold((0, 0.0), |m, (i, l)| if l > m.1 { (i, l) } else { m });
    if longest <= MAX_EDGE || depth >= MAX_DEPTH {
        out.push(t);
        return;
    }
    let (a, b, c) = (t[i], t[(i + 1) % 3], t[(i + 2) % 3]);
    let m = [
        (a[0] + b[0]) / 2.0,
        (a[1] + b[1]) / 2.0,
        (a[2] + b[2]) / 2.0,
    ];
    cut([a, m, c], depth + 1, out);
    cut([m, b, c], depth + 1, out);
}

/// Finds the leg a floor point belongs to (nearest in 3D), so its own passage never covers it.
struct Owners {
    legs: Vec<(Pt, Pt, Id, Id)>,
    cells: HashMap<(i64, i64), Vec<u32>>,
}

impl Owners {
    fn new(legs: &[LegResult], pos: &dyn Fn(Id) -> Option<Vec3>) -> Self {
        let legs: Vec<(Pt, Pt, Id, Id)> = legs
            .iter()
            .filter_map(|l| {
                let (a, b) = (pos(l.from)?, pos(l.to)?);
                let (a, b) = ([a.x, a.y, a.z], [b.x, b.y, b.z]);
                a.iter()
                    .chain(&b)
                    .all(|v| v.is_finite())
                    .then_some((a, b, l.from, l.to))
            })
            .collect();
        let mut cells: HashMap<(i64, i64), Vec<u32>> = HashMap::new();
        let cell = |v: f64| (v / CELL).floor() as i64;
        for (i, (a, b, _, _)) in legs.iter().enumerate() {
            // a reach of one cell around the leg's box keeps a wide passage's floor near its leg
            let (x0, x1) = (cell(a[0].min(b[0])) - 1, cell(a[0].max(b[0])) + 1);
            let (y0, y1) = (cell(a[1].min(b[1])) - 1, cell(a[1].max(b[1])) + 1);
            if (x1 - x0 + 1).saturating_mul(y1 - y0 + 1) > 4096 {
                continue; // a stray kilometre-long leg: found by the search of every leg below
            }
            for cx in x0..=x1 {
                for cy in y0..=y1 {
                    cells.entry((cx, cy)).or_default().push(i as u32);
                }
            }
        }
        Owners { legs, cells }
    }

    /// The stations of the leg nearest `p` (none when the cave has no placed leg).
    fn own(&self, p: Pt) -> HashSet<Id> {
        let key = ((p[0] / CELL).floor() as i64, (p[1] / CELL).floor() as i64);
        let near = |idx: &mut dyn Iterator<Item = usize>| {
            idx.map(|i| (seg_dist(p, self.legs[i].0, self.legs[i].1), i))
                .min_by(|x, y| x.0.total_cmp(&y.0).then(x.1.cmp(&y.1)))
        };
        let best = match self.cells.get(&key) {
            Some(v) => near(&mut v.iter().map(|&i| i as usize)),
            None => near(&mut (0..self.legs.len())),
        };
        best.map(|(_, i)| HashSet::from([self.legs[i].2, self.legs[i].3]))
            .unwrap_or_default()
    }
}

/// Distance from `p` to the segment `a-b`.
fn seg_dist(p: Pt, a: Pt, b: Pt) -> f64 {
    let (d, r) = (sub(b, a), sub(p, a));
    let len2 = d[0] * d[0] + d[1] * d[1] + d[2] * d[2];
    let t = if len2 < 1e-12 {
        0.0
    } else {
        ((r[0] * d[0] + r[1] * d[1] + r[2] * d[2]) / len2).clamp(0.0, 1.0)
    };
    let q = [a[0] + t * d[0], a[1] + t * d[1], a[2] + t * d[2]];
    let e = sub(p, q);
    (e[0] * e[0] + e[1] * e[1] + e[2] * e[2]).sqrt()
}

#[cfg(test)]
mod tests {
    use super::*;
    use cave_doc::ActorId;

    #[test]
    fn a_level_passage_keeps_its_floor_not_its_roof() {
        let text = r#"{"unit":"m","name":"m","trips":[{"name":"m","startLrud":{"left":1,"right":1,"up":1,"down":1}}],"shots":[
            {"from":"A1","to":"A2","distance":10,"azimuth":0,"inclination":0,"left":1,"right":1,"up":1,"down":1}]}"#;
        let doc = cave_fixture::from_shot_list(text, ActorId(1)).unwrap();
        let p = sheet_passage(&doc, false, &ViewFilter::default());
        assert!(!p.tris.is_empty());
        assert!(
            p.tri_z.iter().all(|z| *z < 0.0),
            "floor below the centreline, roof left out: {:?}",
            p.z_range
        );
        assert!(
            p.tri_under.iter().all(|u| !u),
            "nothing covers a lone passage"
        );
        assert!(p.walls.iter().all(|w| !w.under) && !p.walls.is_empty());
    }

    #[test]
    fn cutting_keeps_the_area_and_bounds_the_edges() {
        let t = [[0.0, 0.0, 0.0], [10.0, 0.0, 1.0], [0.0, 7.0, 2.0]];
        let mut out = Vec::new();
        cut(t, 0, &mut out);
        let area = |t: &[Pt; 3]| {
            ((t[1][0] - t[0][0]) * (t[2][1] - t[0][1]) - (t[2][0] - t[0][0]) * (t[1][1] - t[0][1]))
                .abs()
                / 2.0
        };
        let sum: f64 = out.iter().map(area).sum();
        assert!((sum - 35.0).abs() < 1e-9);
        let plan = |a: Pt, b: Pt| (a[0] - b[0]).hypot(a[1] - b[1]);
        assert!(
            out.iter()
                .all(|t| plan(t[0], t[1]).max(plan(t[1], t[2])).max(plan(t[2], t[0])) <= MAX_EDGE)
        );
    }
}
