//! The smooth passage on the test caves, shaped by their sample section walls.

use cave_doc::{ActorId, Document};
use cave_id::SeqIds;
use cave_samples::sample_sections;
use cave_scene::{
    ColorMode, LoftMode, ViewFilter, map_sections, passage_mesh, section_frame, section_walls,
};

fn with_samples(name: &str) -> Document {
    let path = format!(
        "{}/../cave-survey/tests/golden/{name}.json",
        env!("CARGO_MANIFEST_DIR")
    );
    let mut doc =
        cave_fixture::from_shot_list(&std::fs::read_to_string(path).unwrap(), ActorId(1)).unwrap();
    let actions = sample_sections(&doc, &mut SeqIds::new(99), 1);
    doc.edit(actions).unwrap();
    doc
}

fn smooth(doc: &Document) -> cave_scene::Mesh {
    passage_mesh(
        doc,
        true,
        ColorMode::Trip,
        false,
        &ViewFilter::default(),
        LoftMode::Smooth,
    )
}

fn to_segment(p: [f64; 2], a: [f64; 2], b: [f64; 2]) -> f64 {
    let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
    let len2 = dx * dx + dy * dy;
    let t = if len2 > 0.0 {
        (((p[0] - a[0]) * dx + (p[1] - a[1]) * dy) / len2).clamp(0.0, 1.0)
    } else {
        0.0
    };
    (p[0] - a[0] - t * dx).hypot(p[1] - a[1] - t * dy)
}

#[test]
fn pitfall_passage_runs_exactly_through_every_drawn_wall() {
    let doc = with_samples("PitfallCave");
    let f = ViewFilter::default();
    let mesh = smooth(&doc);
    assert!(mesh.triangles() > 0);
    assert!(mesh.notes.is_empty(), "{:?}", mesh.notes);
    let (walls, _) = section_walls(&doc, true, &f);
    assert!(walls.len() > 20, "{} walls", walls.len());
    let verts: Vec<[f64; 3]> = mesh
        .positions
        .chunks(3)
        .map(|c| [c[0], c[1], c[2]])
        .collect();
    let dot = |a: [f64; 3], b: [f64; 3]| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
    let (mut sketched, mut traced) = (0, 0);
    let mut untraced = Vec::new();
    for ms in map_sections(&doc, true, &f) {
        let id: cave_id::Id = ms.id.parse().unwrap();
        let Some(wall) = walls.get(&id) else { continue };
        let (right, up) = section_frame(&doc, true, id).unwrap();
        let forward = [
            up[1] * right[2] - up[2] * right[1],
            up[2] * right[0] - up[0] * right[2],
            up[0] * right[1] - up[1] * right[0],
        ];
        sketched += 1;
        let mut on_plane = 0;
        for v in &verts {
            let d = [v[0] - ms.at[0], v[1] - ms.at[1], v[2] - ms.at[2]];
            if dot(d, forward).abs() > 1e-7 || dot(d, d) > 900.0 {
                continue;
            }
            on_plane += 1;
            let p = [dot(d, right), dot(d, up)];
            let w = &wall.points;
            let miss = (0..w.len())
                .map(|i| to_segment(p, w[i], w[(i + 1) % w.len()]))
                .fold(f64::INFINITY, f64::min);
            assert!(
                miss < 1e-3,
                "{}: vertex {miss} m off the drawn wall",
                ms.label
            );
        }
        if on_plane >= 64 {
            traced += 1;
        } else {
            untraced.push(ms.label.clone());
        }
    }
    println!(
        "walls {}, traced {traced} of {sketched}; untraced: {untraced:?}",
        walls.len()
    );
    // Junction stations are sketched but their rings stand along each leg, not in the section
    // plane, so they are not traced; most Pitfall stations are not junctions.
    assert!(
        traced * 5 >= sketched * 3,
        "{traced} of {sketched} stations traced"
    );
}

#[test]
fn vertical_caves_build_a_finite_smooth_passage() {
    for name in ["PlumblinePit", "StairstepCave"] {
        let mesh = smooth(&with_samples(name));
        assert!(mesh.triangles() > 0, "{name}");
        assert!(mesh.positions.iter().all(|v| v.is_finite()), "{name}");
        let (lo, hi) = mesh.bounds.unwrap();
        assert!(
            [lo.x, lo.y, lo.z, hi.x, hi.y, hi.z]
                .iter()
                .all(|v| v.is_finite()),
            "{name}"
        );
    }
}

#[cfg(not(debug_assertions))]
#[test]
fn pitfall_smooth_passage_builds_in_under_50_ms() {
    let doc = with_samples("PitfallCave");
    let best = (0..5)
        .map(|_| {
            let t = std::time::Instant::now();
            let m = smooth(&doc);
            assert!(m.triangles() > 0);
            t.elapsed()
        })
        .min()
        .unwrap();
    println!("best build time {best:?}");
    assert!(best.as_millis() < 50, "{best:?}");
}

/// How low and high the stations' own rings reach: the Full passage (measured walls) and every
/// drawn section wall placed in its plane.
fn station_reach(doc: &Document) -> (f64, f64) {
    let f = ViewFilter::default();
    let full = passage_mesh(doc, true, ColorMode::Trip, false, &f, LoftMode::Full);
    let (lo, hi) = full.bounds.unwrap();
    let (walls, _) = section_walls(doc, true, &f);
    let mut reach = (lo.z, hi.z);
    for ms in map_sections(doc, true, &f) {
        let id: cave_id::Id = ms.id.parse().unwrap();
        let (Some(wall), Some((right, up))) = (walls.get(&id), section_frame(doc, true, id)) else {
            continue;
        };
        for p in &wall.points {
            let z = ms.at[2] + p[0] * right[2] + p[1] * up[2];
            reach = (reach.0.min(z), reach.1.max(z));
        }
    }
    reach
}

#[test]
fn vertical_caves_smooth_passage_stays_within_its_station_rings_heights() {
    // Between stations the smooth passage eases from ring to ring; it must not swing past the
    // lowest or highest station ring. A ring tilted to its leg at a run end (Plumbline Pit's A5,
    // at the foot of a pitch with no ring) once turned in one 0.5 m step and folded the passage
    // back on itself, reaching 1 m below anything measured or drawn.
    for name in ["PlumblinePit", "StairstepCave"] {
        let doc = with_samples(name);
        let (lo, hi) = smooth(&doc).bounds.unwrap();
        let (low, high) = station_reach(&doc);
        println!(
            "{name}: smooth z {:.2}..{:.2}, station rings {low:.2}..{high:.2}",
            lo.z, hi.z
        );
        assert!(
            lo.z >= low - 0.3,
            "{name}: {:.2} m below the lowest ring",
            low - lo.z
        );
        assert!(
            hi.z <= high + 0.3,
            "{name}: {:.2} m above the highest ring",
            hi.z - high
        );
    }
}
