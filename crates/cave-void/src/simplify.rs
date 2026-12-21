//! Per-chunk simplification by half-edge collapse (a vertex moves onto a neighbour; no new positions), ordered by
//! quadric error then edge, so the same chunk always simplifies the same way. A vertex on the chunk's border is never
//! moved (neighbouring chunks share it), a collapse never joins two sources, and the link condition and a normal-flip
//! check keep the surface closed and unfolded. Unused vertices are dropped at the end.

use crate::Source;
use crate::extract::{ChunkMesh, normal};
use crate::grid::{CHUNK, ChunkKey, Lattice};
use cave_survey::Vec3;
use std::cmp::Reverse;
use std::collections::BinaryHeap;

/// How far survey-shaped surface may move when simplified, metres.
pub const SURVEY_ERROR: f64 = 0.08;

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
    // the neighbours of `v`, sorted, into a buffer that is reused (this runs for every candidate collapse)
    fn neighbours_into(vt: &[Vec<usize>], tris: &[[u32; 3]], v: usize, out: &mut Vec<usize>) {
        out.clear();
        for t in &vt[v] {
            for x in tris[*t] {
                if x as usize != v {
                    out.push(x as usize);
                }
            }
        }
        out.sort_unstable();
        out.dedup();
    }
    let (mut nu, mut nv) = (Vec::with_capacity(32), Vec::with_capacity(32));
    // survey-shaped surface (tape, LRUD, sketches) is good to decimetres: it may be simplified much further than
    // clip-measured surface, which keeps to `max_error` (about the LiDAR's noise)
    let lims: Vec<f64> = m
        .verts
        .iter()
        .map(|v| {
            let e = if matches!(v.source, Source::Lidar | Source::LidarCompass) {
                max_error
            } else {
                max_error.max(SURVEY_ERROR)
            };
            e * e
        })
        .collect();
    let cost = |q: &Vec<Q>, m: &ChunkMesh, u: usize, v: usize| -> f64 {
        let mut s = q[u];
        for (a, b) in s.iter_mut().zip(q[v]) {
            *a += b;
        }
        q_err(&s, m.verts[v].p).max(0.0)
    };
    let mut heap = BinaryHeap::new();
    let push = |heap: &mut BinaryHeap<Reverse<(u64, usize, usize)>>, c: f64, u: usize, v: usize| {
        if c <= lims[u] {
            heap.push(Reverse((c.to_bits(), u, v)));
        }
    };
    for (u, _) in locked.iter().enumerate().filter(|(_, l)| !**l) {
        neighbours_into(&vt, &m.tris, u, &mut nu);
        for &v in &nu {
            if group(m.verts[u].source) == group(m.verts[v].source) {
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
        neighbours_into(&vt, &m.tris, u, &mut nu);
        neighbours_into(&vt, &m.tris, v, &mut nv);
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
        neighbours_into(&vt, &m.tris, v, &mut nv);
        for &w in &nv {
            if !locked[w] && group(m.verts[w].source) == group(m.verts[v].source) {
                push(&mut heap, cost(&q, m, w, v), w, v);
            }
            if !locked[v] && group(m.verts[w].source) == group(m.verts[v].source) {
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
    drop_specks(m, k);
}

/// Clip-measured surface (card or compass) and survey-shaped surface (section, LRUD, filled): a collapse stays within one
/// (inside one, neighbouring vertices often alternate sources where two blend, which would stop every collapse).
fn group(s: Source) -> bool {
    matches!(s, Source::Lidar | Source::LidarCompass)
}

/// Clip-measured pieces with fewer triangles than this, wholly inside one chunk, are noise (a few stray readings): dropped.
pub const SPECK_TRIANGLES: usize = 200;

/// Drops the sealed specks of a chunk: wholly clip-measured pieces under [`SPECK_TRIANGLES`] that touch no chunk border (so nothing else
/// meets them, and the surface stays closed). The volume comes from the samples, not the mesh, and is unchanged.
fn drop_specks(m: &mut ChunkMesh, k: ChunkKey) {
    let n = m.verts.len();
    let mut parent: Vec<usize> = (0..n).collect();
    fn find(p: &mut [usize], mut x: usize) -> usize {
        while p[x] != x {
            p[x] = p[p[x]];
            x = p[x];
        }
        x
    }
    for t in &m.tris {
        let (a, b, c) = (
            find(&mut parent, t[0] as usize),
            find(&mut parent, t[1] as usize),
            find(&mut parent, t[2] as usize),
        );
        parent[a] = c;
        let b2 = find(&mut parent, b);
        parent[b2] = c;
    }
    let mut size = vec![0usize; n];
    let mut border = vec![false; n];
    for t in &m.tris {
        let r = find(&mut parent, t[0] as usize);
        size[r] += 1;
    }
    for (i, v) in m.verts.iter().enumerate() {
        // a piece reaching a chunk border, or holding any survey-shaped surface, is never noise
        if on_border(k, v.key) || !group(v.source) {
            let r = find(&mut parent, i);
            border[r] = true;
        }
    }
    let keep: Vec<bool> = m
        .tris
        .iter()
        .map(|t| {
            let r = find(&mut parent, t[0] as usize);
            border[r] || size[r] >= SPECK_TRIANGLES
        })
        .collect();
    if keep.iter().all(|k| *k) {
        return;
    }
    let mut remap = vec![u32::MAX; n];
    let mut verts = Vec::new();
    let mut tris = Vec::new();
    for (t, _) in m.tris.iter().zip(&keep).filter(|(_, k)| **k) {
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
