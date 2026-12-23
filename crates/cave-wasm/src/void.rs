//! The cave void for the browser: one build per scope ("all", "shown"), stepped from the page so it stays responsive.
//! While part of the void is unfinished the passage tube is drawn there instead. Thin wrappers over `cave-void`.

use crate::depth::{FILES, mapping, placed, seed_of, span_of};
use crate::{DOC, PassageMesh, cave_filter};
use cave_id::Id;
use cave_survey::Vec3;
use cave_void::build::VoidBuild;
use std::cell::RefCell;
use std::collections::{BTreeSet, HashMap};
use wasm_bindgen::prelude::*;

thread_local! {
    /// Per scope: the build, and the passage tube made when it began (drawn where the void is not finished yet).
    static BUILDS: RefCell<HashMap<String, (VoidBuild, cave_scene::Mesh)>> = RefCell::new(HashMap::new());
}

/// Every-n-th frame and every-n-th pixel taken from a clip for the void (as the station cloud thins).
const EVERY: usize = 2;
const STRIDE: usize = 4;

/// Starts (or restarts) the `scope` build of the open cave, `cell` metres near clips; the previous build of that scope
/// lends its unchanged chunks. Clips count when their station is on a shown leg.
#[wasm_bindgen]
pub fn void_begin(scope: &str, adjusted: bool, filter: &str, cell: f64) {
    // what shows is stored in the cave (the viewer's `filter` is ignored); the `all` scope is the whole cave
    let _ = filter;
    let f = DOC.with(|d| match d.borrow().as_ref() {
        Some(doc) if scope != "all" => cave_filter(doc),
        _ => cave_scene::ViewFilter::default(),
    });
    let legs = DOC.with(|d| {
        d.borrow()
            .as_ref()
            .map(|doc| cave_scene::passage_legs(doc, adjusted, true, &f))
            .unwrap_or_default()
    });
    let shown: BTreeSet<Id> = legs.iter().flat_map(|l| [l.from, l.to]).collect();
    let keys: Vec<String> = FILES.with(|m| {
        let mut k: Vec<String> = m.borrow().keys().cloned().collect();
        k.sort();
        k
    });
    let clips: Vec<_> = keys
        .iter()
        .filter_map(|key| {
            let (p, _) = placed(key)?;
            let station: Id = p.place.station.as_deref()?.parse().ok()?;
            if !shown.contains(&station) {
                return None;
            }
            let (rigid, _, compass) = mapping(key)?;
            FILES.with(|m| {
                let m = m.borrow();
                let file = m.get(key)?;
                Some(cave_void::fuse::readings_of(
                    file,
                    &rigid,
                    span_of(key),
                    EVERY,
                    STRIDE,
                    seed_of(key),
                    compass,
                ))
            })
        })
        .collect();
    let tube = DOC.with(|d| {
        d.borrow()
            .as_ref()
            .map(|doc| {
                cave_scene::passage_mesh(
                    doc,
                    adjusted,
                    cave_scene::ColorMode::Trip,
                    true,
                    &f,
                    cave_scene::LoftMode::Smooth,
                )
            })
            .unwrap_or_default()
    });
    BUILDS.with(|b| {
        let mut b = b.borrow_mut();
        let prev = b.remove(scope).map(|p| p.0);
        b.insert(
            scope.to_string(),
            (VoidBuild::new(legs, cell, clips, prev), tube),
        );
    });
}

/// Does up to `max` units of the `scope` build: `{"done","total","finished","drawn"}` (`drawn`: finished patches).
#[wasm_bindgen]
pub fn void_step(scope: &str, max: u32) -> String {
    BUILDS.with(|b| {
        let mut b = b.borrow_mut();
        let Some((v, _)) = b.get_mut(scope) else {
            return r#"{"done":0,"total":0,"finished":true,"drawn":0}"#.to_string();
        };
        let (done, total) = v.step(max as usize);
        format!(
            r#"{{"done":{done},"total":{total},"finished":{},"drawn":{}}}"#,
            v.finished(),
            v.drawn_count()
        )
    })
}

/// Volume, shares by source and cut-back volume of the finished part of the `scope` build.
#[wasm_bindgen]
pub fn void_stats(scope: &str) -> String {
    BUILDS.with(|b| {
        let b = b.borrow();
        let Some((v, _)) = b.get(scope) else {
            return r#"{"finished":false,"void_m3":0,"shares":[0,0,0,0,0],"cut_back_m3":0}"#
                .to_string();
        };
        let s = v.stats();
        format!(
            r#"{{"finished":{},"void_m3":{},"shares":[{},{},{},{},{}],"cut_back_m3":{}}}"#,
            v.finished(),
            s.void_m3,
            s.shares[0],
            s.shares[1],
            s.shares[2],
            s.shares[3],
            s.shares[4],
            s.cut_back_m3
        )
    })
}

/// Floor, ceiling, wall (the standard registry's label order).
const SURFACE: [[f32; 3]; 3] = [[0.79, 0.64, 0.42], [0.44, 0.48, 0.57], [0.56, 0.61, 0.70]];
/// Clips, clips placed by compass, section, LRUD, filled in (`cave_void::Source` order).
const SOURCE: [[f32; 3]; 5] = [
    [0.25, 0.75, 0.56],
    [0.18, 0.52, 0.40],
    [0.35, 0.64, 1.0],
    [0.91, 0.58, 0.35],
    [0.42, 0.45, 0.53],
];

/// The `scope` void as triangles coloured by `mode` ("surface", "source", "trip", "depth"), with the passage tube made
/// when the build began wherever the void is not finished yet.
#[wasm_bindgen]
pub fn void_mesh(scope: &str, mode: &str) -> PassageMesh {
    let (mut pos, mut nor, mut col) = (Vec::new(), Vec::new(), Vec::new());
    let (mut filled, mut notes) = (0, Vec::new());
    BUILDS.with(|b| {
        let b = b.borrow();
        let Some((v, tube)) = b.get(scope) else {
            return;
        };
        filled = tube.filled;
        notes = tube.notes.clone();
        for t in 0..tube.positions.len() / 9 {
            let p = &tube.positions[t * 9..t * 9 + 9];
            let c = Vec3 {
                x: (p[0] + p[3] + p[6]) / 3.0,
                y: (p[1] + p[4] + p[7]) / 3.0,
                z: (p[2] + p[5] + p[8]) / 3.0,
            };
            if v.is_done_at(c) {
                continue;
            }
            pos.extend(p.iter().map(|x| *x as f32));
            nor.extend(tube.normals[t * 9..t * 9 + 9].iter().map(|x| *x as f32));
            col.extend(tube.colors[t * 9..t * 9 + 9].iter().map(|x| *x as f32));
        }
        let (zmin, zmax) = tube.bounds.map(|(a, b)| (a.z, b.z)).unwrap_or((0.0, 1.0));
        let legs = v.legs();
        for (_, chunk) in v.meshes() {
            let m = &chunk.mesh;
            for (ti, t) in m.tris.iter().enumerate() {
                let vs = [
                    m.verts[t[0] as usize],
                    m.verts[t[1] as usize],
                    m.verts[t[2] as usize],
                ];
                let n = cave_void::extract::normal(vs[0].p, vs[1].p, vs[2].p);
                for vx in vs {
                    pos.extend([vx.p.x as f32, vx.p.y as f32, vx.p.z as f32]);
                    nor.extend([n.x as f32, n.y as f32, n.z as f32]);
                    let c = match mode {
                        "source" => SOURCE[vx.source as usize],
                        "trip" => {
                            let trip = legs.get(vx.leg as usize).map(|l| l.trip).unwrap_or(0);
                            let c = cave_mesh::TRIP_COLORS[trip % cave_mesh::TRIP_COLORS.len()];
                            [c[0] as f32, c[1] as f32, c[2] as f32]
                        }
                        "depth" => {
                            let c =
                                cave_mesh::depth_color((vx.p.z - zmin) / (zmax - zmin).max(1e-9));
                            [c[0] as f32, c[1] as f32, c[2] as f32]
                        }
                        _ => SURFACE[(chunk.labels[ti] as usize).min(2)],
                    };
                    col.extend(c);
                }
            }
        }
    });
    PassageMesh {
        positions: pos,
        normals: nor,
        colors: col,
        filled,
        notes,
    }
}
