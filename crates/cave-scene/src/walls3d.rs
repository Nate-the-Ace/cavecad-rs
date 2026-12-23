//! The walls drawn on cross sections, ready to shape the 3D passage (`LoftMode::Smooth`).

use crate::ViewFilter;
use crate::section::{label, section_frames, sketches_by_station};
use cave_doc::{Document, Field, Stamp};
use cave_id::Id;
use cave_mesh::{SectionWall, resample};
use std::collections::HashMap;

/// Largest gap between samples of a drawn wall, metres.
const SAMPLE: f64 = 0.05;

fn stamp(doc: &Document, id: &str) -> Option<Stamp> {
    doc.entity(id.parse().ok()?)?.stamp(Field::FeaturePath)
}

/// Each station's drawn wall (its newest closed `wall` sketch of a trip the filter leaves visible), sampled
/// along the same curve the sheet draws and carried in the plane it was drawn in, plus notes for a
/// caver to check (several walls on one section, a wall too small to use). Only the filter's trips count
/// ([`ViewFilter::trips_only`]): hiding a layer hides drawings only, the passage keeps its shape (Nathan, 2026-12-23).
pub fn section_walls(
    doc: &Document,
    use_adjustment: bool,
    filter: &ViewFilter,
) -> (HashMap<Id, SectionWall>, Vec<String>) {
    let frames = section_frames(doc, use_adjustment);
    let mut walls = HashMap::new();
    let mut notes = Vec::new();
    for (station, sketches) in sketches_by_station(doc, &filter.trips_only()) {
        let drawn: Vec<_> = sketches
            .into_iter()
            .filter(|s| s.kind == "wall" && s.closed)
            .collect();
        let Some(frame) = frames.get(&station) else {
            continue;
        };
        let name = label(doc, station);
        if drawn.len() > 1 {
            notes.push(format!(
                "{name}: {} closed walls are drawn on this section; the most recently drawn or edited shapes the passage",
                drawn.len()
            ));
        }
        let Some(newest) = drawn.into_iter().max_by_key(|s| stamp(doc, &s.id)) else {
            continue;
        };
        let pts = &newest.points;
        let longest = (0..pts.len())
            .map(|i| {
                let (a, b) = (pts[i], pts[(i + 1) % pts.len()]);
                (b[0] - a[0]).hypot(b[1] - a[1])
            })
            .fold(0.0, f64::max);
        let per = ((longest / SAMPLE).ceil() as usize).clamp(4, 200);
        let flags = cave_geom::spline::straight_flags(&newest.straight, pts.len());
        let points = cave_geom::spline::smooth_mixed(pts, true, per, &flags);
        if resample(&points).is_none() {
            notes.push(format!(
                "{name}: the drawn wall is too small to shape the passage; the measured walls are used"
            ));
            continue;
        }
        walls.insert(
            station,
            SectionWall {
                label: name,
                across: frame.right,
                up: frame.up,
                points,
            },
        );
    }
    (walls, notes)
}
