//! Helpers shared by the cave-void tests.
#![allow(dead_code)]

use cave_id::Id;
use cave_mesh::{LegTube, RingSource};
use cave_survey::Vec3;
use cave_void::Source;
use cave_void::extract::ChunkMesh;
use cave_void::join::Joined;
use std::collections::{BTreeMap, HashMap};

fn v(x: f64, y: f64, z: f64) -> Vec3 {
    Vec3 { x, y, z }
}

/// A straight leg along +x from `a` to `b` with circular rings of `r` metres every half metre.
pub fn tube(a: f64, b: f64, r: f64, from: RingSource, to: RingSource) -> LegTube {
    let n = (((b - a) / 0.5).ceil() as usize).max(1);
    let rings = (0..=n)
        .map(|k| {
            let x = a + (b - a) * k as f64 / n as f64;
            (0..64)
                .map(|j| {
                    let t = j as f64 / 64.0 * std::f64::consts::TAU;
                    v(x, r * t.sin(), r * t.cos())
                })
                .collect()
        })
        .collect();
    LegTube {
        from: Id::from_name("a"),
        to: Id::from_name("b"),
        rings,
        source_from: from,
        source_to: to,
        trip: 0,
    }
}

pub fn sphere(c: Vec3, r: f64, band: f64) -> impl Fn(Vec3) -> Joined {
    move |p: Vec3| {
        let d = (((p.x - c.x).powi(2) + (p.y - c.y).powi(2) + (p.z - c.z).powi(2)).sqrt() - r)
            .clamp(-band, band);
        Joined {
            d,
            source: Source::Lrud,
            leg: 0,
            survey_d: d,
        }
    }
}

/// Merges chunk meshes by vertex key and counts (open edges, V - E + F).
pub fn topology(meshes: &[ChunkMesh]) -> (usize, i64) {
    let mut id: HashMap<([i64; 3], [i64; 3]), usize> = HashMap::new();
    let mut tris = Vec::new();
    for m in meshes {
        let ids: Vec<usize> = m
            .verts
            .iter()
            .map(|v| {
                let n = id.len();
                *id.entry(v.key).or_insert(n)
            })
            .collect();
        for t in &m.tris {
            tris.push([ids[t[0] as usize], ids[t[1] as usize], ids[t[2] as usize]]);
        }
    }
    let mut edges: BTreeMap<(usize, usize), usize> = BTreeMap::new();
    for t in &tris {
        for (a, b) in [(t[0], t[1]), (t[1], t[2]), (t[2], t[0])] {
            *edges.entry((a.min(b), a.max(b))).or_default() += 1;
        }
    }
    let open = edges.values().filter(|n| **n != 2).count();
    (
        open,
        id.len() as i64 - edges.len() as i64 + tris.len() as i64,
    )
}
