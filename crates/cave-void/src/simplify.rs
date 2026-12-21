//! Per-chunk simplification by half-edge collapse (a vertex moves onto a neighbour; no new positions), ordered by
//! quadric error then edge, so the same chunk always simplifies the same way. A vertex on the chunk's border is never
//! moved (neighbouring chunks share it), a collapse never joins two sources, and the link condition and a normal-flip
//! check keep the surface closed and unfolded. Unused vertices are dropped at the end.

use crate::extract::{ChunkMesh, normal};
use crate::grid::{CHUNK, ChunkKey, Lattice};
use cave_survey::Vec3;
use std::cmp::Reverse;
use std::collections::BinaryHeap;

type Q = [f64; 10];

fn plane_q(a: Vec3, b: Vec3, c: Vec3) -> Q {
    let n = normal(a, b, c);
    let d = -(n.x * a.x + n.y * a.y + n.z * a.z);
    let p = [n.x, n.y, n.z, d];
    [
        p[0] * p[0],
        p[0] * p[1],
        p[0] * p[2],
        p[0] * p[3],
        p[1] * p[1],
        p[1] * p[2],
        p[1] * p[3],
        p[2] * p[2],
        p[2] * p[3],
        p[3] * p[3],
    ]
}

fn q_err(q: &Q, v: Vec3) -> f64 {
    let (x, y, z) = (v.x, v.y, v.z);
    q[0] * x * x
        + 2.0 * q[1] * x * y
        + 2.0 * q[2] * x * z
        + 2.0 * q[3] * x
        + q[4] * y * y
        + 2.0 * q[5] * y * z
        + 2.0 * q[6] * y
        + q[7] * z * z
        + 2.0 * q[8] * z
        + q[9]
}

fn on_border(k: ChunkKey, key: ([i64; 3], [i64; 3])) -> bool {
    let o = k.origin();
    (0..3).any(|ax| {
        let (a, b) = (key.0[ax], key.1[ax]);
        (a == o[ax] && b == o[ax]) || (a == o[ax] + CHUNK && b == o[ax] + CHUNK)
    })
}

/// Simplifies chunk `k`'s mesh until no collapse stays within `max_error` metres.
pub fn simplify(m: &mut ChunkMesh, lat: &Lattice, k: ChunkKey, max_error: f64) {
    simplify_locked(m, lat, k, max_error, &|_| false)
}

/// [`simplify`], also never moving a vertex whose lattice edge `lock` names (where this chunk meets a finer one).
pub fn simplify_locked(
    m: &mut ChunkMesh,
    _lat: &Lattice,
    k: ChunkKey,
    max_error: f64,
    lock: &dyn Fn(([i64; 3], [i64; 3])) -> bool,
) {
    let n = m.verts.len();
    let locked: Vec<bool> = m
        .verts
        .iter()
        .map(|v| on_border(k, v.key) || lock(v.key))
        .collect();
    let mut alive_tri = vec![true; m.tris.len()];
    let mut vt: Vec<Vec<usize>> = vec![Vec::new(); n];
    let mut q: Vec<Q> = vec![[0.0; 10]; n];
    for (ti, t) in m.tris.iter().enumerate() {
        let pq = plane_q(
            m.verts[t[0] as usize].p,
            m.verts[t[1] as usize].p,
            m.verts[t[2] as usize].p,
        );
        for v in t {
            vt[*v as usize].push(ti);
            for (a, b) in q[*v as usize].iter_mut().zip(pq) {
                *a += b;
            }
        }
    }
    let neighbours = |vt: &Vec<Vec<usize>>, tris: &Vec<[u32; 3]>, v: usize| -> Vec<usize> {
        let mut out: Vec<usize> = vt[v]
            .iter()
            .flat_map(|t| tris[*t].iter().map(|x| *x as usize))
            .filter(|x| *x != v)
            .collect();
        out.sort_unstable();
        out.dedup();
        out
    };
    let limit = max_error * max_error;
    let cost = |q: &Vec<Q>, m: &ChunkMesh, u: usize, v: usize| -> f64 {
        let mut s = q[u];
        for (a, b) in s.iter_mut().zip(q[v]) {
            *a += b;
        }
        q_err(&s, m.verts[v].p).max(0.0)
    };
    let mut heap = BinaryHeap::new();
    let push = |heap: &mut BinaryHeap<Reverse<(u64, usize, usize)>>, c: f64, u: usize, v: usize| {
        if c <= limit {
            heap.push(Reverse((c.to_bits(), u, v)));
        }
    };
    for (u, _) in locked.iter().enumerate().filter(|(_, l)| !**l) {
        for v in neighbours(&vt, &m.tris, u) {
            if m.verts[u].source == m.verts[v].source {
                push(&mut heap, cost(&q, m, u, v), u, v);
            }
        }
    }
    let mut gone = vec![false; n];
    while let Some(Reverse((c, u, v))) = heap.pop() {
        if gone[u]
            || gone[v]
            || locked[u]
            || !vt[u].iter().any(|t| m.tris[*t].contains(&(v as u32)))
        {
            continue;
        }
        if cost(&q, m, u, v).to_bits() != c {
            continue; // stale entry
        }
        // link condition: u and v share exactly the two vertices opposite their common edge
        let (nu, nv) = (neighbours(&vt, &m.tris, u), neighbours(&vt, &m.tris, v));
        if nu.iter().filter(|x| nv.binary_search(x).is_ok()).count() != 2 {
            continue;
        }
        // no triangle around u may flip when u moves to v
        let pv = m.verts[v].p;
        let flips = vt[u].iter().any(|t| {
            let tri = m.tris[*t];
            if tri.contains(&(v as u32)) {
                return false;
            }
            let p = |i: u32| m.verts[i as usize].p;
            let before = normal(p(tri[0]), p(tri[1]), p(tri[2]));
            let moved = |i: u32| if i as usize == u { pv } else { p(i) };
            let after = normal(moved(tri[0]), moved(tri[1]), moved(tri[2]));
            before.x * after.x + before.y * after.y + before.z * after.z < 0.2
        });
        if flips {
            continue;
        }
        // collapse u onto v
        let tris_u: Vec<usize> = vt[u].clone();
        for t in tris_u {
            if m.tris[t].contains(&(v as u32)) {
                alive_tri[t] = false;
                for w in m.tris[t] {
                    vt[w as usize].retain(|x| *x != t);
                }
            } else {
                for w in m.tris[t].iter_mut() {
                    if *w as usize == u {
                        *w = v as u32;
                    }
                }
                vt[v].push(t);
            }
        }
        vt[u].clear();
        gone[u] = true;
        let qu = q[u];
        for (a, b) in q[v].iter_mut().zip(qu) {
            *a += b;
        }
        for w in neighbours(&vt, &m.tris, v) {
            if !locked[w] && m.verts[w].source == m.verts[v].source {
                push(&mut heap, cost(&q, m, w, v), w, v);
            }
            if !locked[v] && m.verts[w].source == m.verts[v].source {
                push(&mut heap, cost(&q, m, v, w), v, w);
            }
        }
    }
    // compact
    let mut remap = vec![u32::MAX; n];
    let mut verts = Vec::new();
    let mut tris = Vec::new();
    for (ti, t) in m.tris.iter().enumerate() {
        if !alive_tri[ti] {
            continue;
        }
        let mut nt = [0u32; 3];
        for (i, v) in t.iter().enumerate() {
            if remap[*v as usize] == u32::MAX {
                remap[*v as usize] = verts.len() as u32;
                verts.push(m.verts[*v as usize]);
            }
            nt[i] = remap[*v as usize];
        }
        tris.push(nt);
    }
    m.verts = verts;
    m.tris = tris;
}
