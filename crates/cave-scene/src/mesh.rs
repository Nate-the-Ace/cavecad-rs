//! The 3D passage surface for the canvas.

use crate::ViewFilter;
use crate::solved::solve;
use cave_doc::{Document, Field};
pub use cave_mesh::{ColorMode, LoftMode, Mesh};
use cave_mesh::{MeshInput, build};

/// Builds the passage mesh from the open cave (adjusted positions when asked and available).
/// `fill_gaps` draws a paler inferred section through stations with no measurements. Shots of
/// trips the `filter` hides leave no surface; its layers never change the shape (hiding a layer
/// hides drawings only, Nathan 2026-12-23). `loft` is how rings are joined: `Smooth` uses the
/// drawn section walls of shown trips.
pub fn passage_mesh(
    doc: &Document,
    use_adjustment: bool,
    color: ColorMode,
    fill_gaps: bool,
    filter: &ViewFilter,
    loft: LoftMode,
) -> Mesh {
    let s = solve(doc, use_adjustment);
    let trip_shown =
        |shot| filter.trip_shown(doc.entity(shot).and_then(|e| e.reference(Field::ShotTrip)));
    let legs: Vec<_> = s
        .resolved
        .legs
        .iter()
        .copied()
        .filter(|l| trip_shown(l.shot))
        .collect();
    let splays: Vec<_> =
        s.ex.splays
            .iter()
            .filter(|sp| trip_shown(sp.shot))
            .cloned()
            .collect();
    let (walls, mut notes) = if loft == LoftMode::Smooth {
        crate::section_walls(doc, use_adjustment, filter)
    } else {
        Default::default()
    };
    let mut mesh = build(&MeshInput {
        stations: &s.positions,
        legs: &legs,
        splays: &splays,
        first_arrival_lruds: &s.ex.first_arrival_lruds,
        start_lruds: &s.ex.start_lruds,
        station_trip: &s.ex.station_trip,
        color,
        loft,
        fill_gaps,
        section_walls: &walls,
    });
    notes.append(&mut mesh.notes);
    mesh.notes = notes;
    mesh
}

/// The Smooth passage as per-leg rings for the cave void, with the same leg, splay and sketch filtering as
/// [`passage_mesh`].
pub fn passage_legs(
    doc: &Document,
    use_adjustment: bool,
    fill_gaps: bool,
    filter: &ViewFilter,
) -> Vec<cave_mesh::LegTube> {
    let s = solve(doc, use_adjustment);
    let trip_shown =
        |shot| filter.trip_shown(doc.entity(shot).and_then(|e| e.reference(Field::ShotTrip)));
    let legs: Vec<_> = s
        .resolved
        .legs
        .iter()
        .copied()
        .filter(|l| trip_shown(l.shot))
        .collect();
    let splays: Vec<_> =
        s.ex.splays
            .iter()
            .filter(|sp| trip_shown(sp.shot))
            .cloned()
            .collect();
    let (walls, _) = crate::section_walls(doc, use_adjustment, filter);
    cave_mesh::smooth_legs(&MeshInput {
        stations: &s.positions,
        legs: &legs,
        splays: &splays,
        first_arrival_lruds: &s.ex.first_arrival_lruds,
        start_lruds: &s.ex.start_lruds,
        station_trip: &s.ex.station_trip,
        color: ColorMode::Trip,
        loft: LoftMode::Smooth,
        fill_gaps,
        section_walls: &walls,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use cave_doc::ActorId;

    #[test]
    fn a_measured_passage_becomes_triangles() {
        let text = r#"{"unit":"m","name":"m","trips":[{"name":"m","startLrud":{"left":1,"right":1,"up":1,"down":1}}],"shots":[
            {"from":"A1","to":"A2","distance":10,"azimuth":0,"inclination":0,"left":1,"right":1,"up":1,"down":1}]}"#;
        let doc = cave_fixture::from_shot_list(text, ActorId(1)).unwrap();
        let all = ViewFilter::default();
        let m = passage_mesh(&doc, true, ColorMode::Trip, false, &all, LoftMode::Full);
        assert_eq!(m.triangles(), 8);
        let trip = doc.ids_of(cave_doc::Kind::Trip)[0].to_string();
        let hidden = ViewFilter {
            hidden_trips: [trip].into(),
            ..ViewFilter::default()
        };
        assert_eq!(
            passage_mesh(&doc, true, ColorMode::Trip, false, &hidden, LoftMode::Full).triangles(),
            0,
            "a hidden trip leaves no surface"
        );
        assert!(
            passage_mesh(
                &Document::new(ActorId(1)),
                true,
                ColorMode::Depth,
                true,
                &all,
                LoftMode::Full
            )
            .triangles()
                == 0
        );
    }

    use cave_doc::{Document, Field, Kind};
    use cave_id::{Id, SeqIds};

    const TUBE: &str = r#"{"unit":"m","name":"m","trips":[{"name":"m","startLrud":{"left":1,"right":1,"up":1,"down":1}}],"shots":[
        {"from":"A1","to":"A2","distance":10,"azimuth":0,"inclination":0,"left":1,"right":1,"up":1,"down":1},
        {"from":"A2","to":"A3","distance":10,"azimuth":0,"inclination":0,"left":1,"right":1,"up":1,"down":1}]}"#;

    fn station(doc: &Document, label: &str) -> Id {
        doc.ids_of(Kind::Station)
            .into_iter()
            .find(|&id| doc.entity(id).unwrap().text(Field::StationLabel) == label)
            .unwrap()
    }

    fn draw(doc: &mut Document, kind: &str, r: f64, closed: bool, trip: Option<Id>, seq: u64) {
        let at = station(doc, "A2");
        let pts: Vec<[f64; 2]> = (0..12)
            .map(|i| {
                let a = std::f64::consts::TAU * i as f64 / 12.0;
                [r * a.cos(), r * a.sin()]
            })
            .collect();
        let (_, a) =
            cave_draw::section_sketch(doc, &mut SeqIds::new(seq), kind, at, &pts, None, trip)
                .unwrap();
        doc.edit(cave_draw::with_closed(a, closed).unwrap())
            .unwrap();
    }

    /// Farthest mesh vertex from A2 in A2's section plane (y = 10).
    fn reach_at_a2(doc: &Document, filter: &ViewFilter) -> f64 {
        let m = passage_mesh(doc, false, ColorMode::Trip, false, filter, LoftMode::Smooth);
        m.positions
            .chunks(3)
            .filter(|c| (c[1] - 10.0).abs() < 1e-9)
            .map(|c| c[0].hypot(c[2]))
            .fold(0.0, f64::max)
    }

    fn tube() -> Document {
        cave_fixture::from_shot_list(TUBE, ActorId(1)).unwrap()
    }

    #[test]
    fn smooth_only_a_closed_wall_shapes_the_passage() {
        let all = ViewFilter::default();
        let plain = reach_at_a2(&tube(), &all);
        assert!(plain <= 1.0 + 1e-9);
        for (kind, closed) in [("wall", false), ("ledge", true)] {
            let mut d = tube();
            draw(&mut d, kind, 1.6, closed, None, 7);
            assert!(
                (reach_at_a2(&d, &all) - plain).abs() < 1e-9,
                "{kind} closed={closed}"
            );
        }
        let mut d = tube();
        draw(&mut d, "wall", 1.6, true, None, 7);
        assert!(reach_at_a2(&d, &all) > 1.5);
    }

    #[test]
    fn smooth_the_newest_of_two_walls_wins_with_a_note() {
        let all = ViewFilter::default();
        let mut d = tube();
        draw(&mut d, "wall", 1.0, true, None, 7);
        draw(&mut d, "wall", 1.4, true, None, 8);
        assert!((reach_at_a2(&d, &all) - 1.4).abs() < 0.02);
        let m = passage_mesh(&d, false, ColorMode::Trip, false, &all, LoftMode::Smooth);
        assert!(
            m.notes.iter().any(|n| n.starts_with("A2: 2 closed walls")),
            "{:?}",
            m.notes
        );
    }

    #[test]
    fn smooth_a_wall_of_a_hidden_trip_is_not_used() {
        let mut d = tube();
        let sketch_trip = Id::from_u128(77);
        draw(&mut d, "wall", 1.6, true, Some(sketch_trip), 7);
        let hidden = ViewFilter {
            hidden_trips: [sketch_trip.to_string()].into(),
            ..ViewFilter::default()
        };
        assert!(reach_at_a2(&d, &hidden) <= 1.0 + 1e-9);
        assert!(reach_at_a2(&d, &ViewFilter::default()) > 1.5);
    }
}
