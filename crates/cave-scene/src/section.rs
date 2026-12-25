//! The Cross Section panel: the passage cut across at a station, and the sketches drawn on it.
//!
//! Sections are cut at stations only (that is where they are sketched). The outline is the ring of
//! measured wall points at the station, built exactly as the 3D tube builds it (every LRUD tick and
//! splay tip, projected across the passage), so the panel and the tube always agree. It is a guide
//! to trace against, never the passage itself. A station with too few measurements gets a plain-words
//! note instead of an outline, and can still be sketched on (the field-book page is the evidence
//! then); where "fill gaps" supplies an inferred ring the section says so.
//!
//! Sketches are features drawn in the `section` view, naming their station, with points in the section's own
//! plane (`[across, up]` metres from the station, the plane's orientation being the tube's frame at
//! that station), so they follow the station when the survey is adjusted.

use crate::{
    ViewFilter,
    solved::{Solved, solve},
};
use cave_doc::{Document, Field, Kind, Value};
use cave_id::Id;
use cave_mesh::{
    ColorMode, Frame, LegRings, LoftMode, MeshInput, RingPoint, build_with_rings, cut_outline,
    frame_at,
};
use cave_survey::{StationLrud, Vec3};
use serde::Serialize;
use std::collections::{BTreeMap, HashMap};

/// A station a section can be cut at.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct SectionStation {
    /// The station's id as text.
    pub id: String,
    /// Its label.
    pub label: String,
    /// True when there are enough measured (or inferred) wall points for an outline.
    pub outlined: bool,
    /// Sketches already drawn on this station's section.
    pub sketches: usize,
}

/// A stroke sketched on a section, `[across, up]` metres from the station.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct SectionSketch {
    /// The feature's id as text.
    pub id: String,
    /// What it is (`wall`, `ledge`, `sketch`, ...): the palette type that styles it.
    pub kind: String,
    /// The stroke.
    pub points: Vec<[f64; 2]>,
    /// Pen weight per point, when drawn with pressure.
    pub widths: Option<Vec<f64>>,
    /// True when the curve loops back from the last point to the first.
    pub closed: bool,
    /// Words that go with it (a symbol's label, or the text of a text stroke).
    pub text: String,
    /// How this one line differs from its type's look: `linetype;scale;density`, empty for the type's own.
    pub style: String,
    /// This line's own look, `#rrggbb;mm;opacity;mask;maskscale` (each empty: By Kind).
    #[serde(default)]
    pub look: String,
    /// Its layer (`cave_layers::view_layer`: a layer of your own, or its view's default layer of its kind), as text;
    /// empty (and left out of the JSON) only on its kind's plan default layer, whose look is its kind's palette entry.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub layer: String,
    /// Which stretches are straight instead of curved (`Field::FeatureStraight`): one `0` or `1` per point, or empty.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub straight: String,
    /// True when its layer, its trip or its trip on that layer is locked: drawn, but never picked.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub locked: bool,
}

/// The section at one station. Points are `[across, up]` in metres from the station.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct StationSection {
    /// The station's id as text.
    pub id: String,
    /// Its label.
    pub label: String,
    /// The closed outline in angle order; empty when there are too few measurements.
    pub outline: Vec<[f64; 2]>,
    /// The outline with each left or right ledge (`2.5/10`) cut into it as a step; left out when there is none.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub stepped: Vec<[f64; 2]>,
    /// The ledges as strokes: a step's top, or a short bar across a near reading that makes no step.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub ledges: Vec<[[f64; 2]; 2]>,
    /// The measured wall points the outline is made from.
    pub measured: Vec<[f64; 2]>,
    /// The ring is an inference from neighbouring stations, not a measurement.
    pub inferred: bool,
    /// What "up the page" means: `up`, or `north` in a shaft where no direction is up.
    pub up_means: String,
    /// Why there is no outline, in words a caver can act on.
    pub note: Option<String>,
    /// Sketches on this section.
    pub sketches: Vec<SectionSketch>,
    /// The section plane's `across` direction (east, north, up): what the first coordinate measures.
    pub right: [f64; 3],
    /// The section plane's `up` direction (east, north, up): what the second coordinate measures.
    pub up: [f64; 3],
}

fn dot(a: Vec3, b: Vec3) -> f64 {
    a.x * b.x + a.y * b.y + a.z * b.z
}

/// Cuts a station's ledges into its section `outline` (angle order): `(stepped outline, ledge strokes)`.
///
/// A left or right side read `2.5/10` is taken as a ledge level with the station: the outline runs from the far wall
/// in along the ledge's top to the near rock, then down to the floor (station height is Nathan's rule, 2026-12-25). An
/// up or down pair is an overhang: it says how far but not on which side, so it gets a bar at the near reading and no
/// step. So does any pair in a shaft (`level`: the section lies flat), where no side is below.
fn cut_ledges(
    outline: &[[f64; 2]],
    lrud: &StationLrud,
    level: bool,
) -> (Vec<[f64; 2]>, Vec<[[f64; 2]; 2]>) {
    // twice the Map's mark, so its dashes read as a line
    let half = cave_walls::LEDGE_MARK;
    let mut stepped = outline.to_vec();
    let mut strokes = Vec::new();
    let mut cut = false;
    for (near, sign) in [(lrud.left_near, -1.0), (lrud.right_near, 1.0)] {
        let Some(near) = near else { continue };
        let at = [sign * near, 0.0];
        // the outline's wall straight out on this side, past the ledge
        let far = stepped
            .iter()
            .position(|p| p[1].abs() < 1e-9 && p[0] * sign > near + 1e-9)
            .filter(|_| !level);
        if let Some(i) = far {
            strokes.push([stepped[i], at]);
            // angles run anticlockwise from the right: the floor comes before the right wall and after the left
            stepped.insert(if sign > 0.0 { i } else { i + 1 }, at);
            cut = true;
        } else {
            strokes.push([[at[0], -half], [at[0], half]]);
        }
    }
    for (near, sign) in [(lrud.up_near, 1.0), (lrud.down_near, -1.0)] {
        if let Some(near) = near {
            strokes.push([[-half, sign * near], [half, sign * near]]);
        }
    }
    if !cut {
        stepped.clear();
    }
    (stepped, strokes)
}

/// The tube's rings for every ordinary leg of what the filter leaves visible.
fn leg_rings(doc: &Document, s: &Solved, fill_gaps: bool, filter: &ViewFilter) -> Vec<LegRings> {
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
    let mut out = Vec::new();
    build_with_rings(
        &MeshInput {
            stations: &s.positions,
            legs: &legs,
            splays: &splays,
            first_arrival_lruds: &s.ex.first_arrival_lruds,
            start_lruds: &s.ex.start_lruds,
            station_trip: &s.ex.station_trip,
            color: ColorMode::Trip,
            loft: LoftMode::Full,
            fill_gaps,
            section_walls: &HashMap::new(),
        },
        &mut |r| out.push(r.clone()),
    );
    out
}

/// Where a station's section comes from: the first ordinary leg arriving at it (walls are recorded
/// with the shot into a station), else the first leaving it. `(rings, at the leg's end, t)`.
fn pick(rings: &[LegRings], station: Id) -> Option<(&LegRings, bool)> {
    rings
        .iter()
        .find(|r| r.to == station)
        .map(|r| (r, true))
        .or_else(|| rings.iter().find(|r| r.from == station).map(|r| (r, false)))
}

pub(crate) fn label(doc: &Document, id: Id) -> String {
    doc.entity(id)
        .map(|e| e.text(Field::StationLabel))
        .unwrap_or_default()
}

/// Every section sketch the filter leaves visible (by layer, trip and trip on layer; locked ones flagged), grouped by the station it is drawn on.
pub fn sketches_by_station(
    doc: &Document,
    filter: &ViewFilter,
) -> BTreeMap<Id, Vec<SectionSketch>> {
    let mut out: BTreeMap<Id, Vec<SectionSketch>> = BTreeMap::new();
    for id in doc.ids_of(Kind::Feature) {
        let Some(e) = doc.entity(id) else { continue };
        if e.text(Field::FeatureView) != cave_draw::VIEW_SECTION || !filter.thing_shown(doc, id) {
            continue;
        }
        let (Some(station), Value::Path(Some(path))) =
            (cave_draw::sketch_station(doc, e), e.get(Field::FeaturePath))
        else {
            continue;
        };
        out.entry(station).or_default().push(SectionSketch {
            id: id.to_string(),
            kind: e.text(Field::FeatureType),
            points: path.points().iter().map(|p| [p.x, p.y]).collect(),
            widths: path.widths().map(<[f64]>::to_vec),
            closed: matches!(path, cave_geom::Path::Spline { closed: true, .. }),
            text: e.text(Field::FeatureText),
            style: e.text(Field::FeatureStyle),
            look: cave_draw::item_look_text(e),
            layer: crate::own_layer_text(doc, id),
            straight: e.text(Field::FeatureStraight),
            locked: filter.thing_locked(doc, id),
        });
    }
    out
}

/// Where each station's sketches were placed by hand in `view` (`map` or `profile`): the offset
/// from the station, in that view's metres. Stations never placed are absent (the view picks a
/// default beside the station).
pub fn placements(doc: &Document, view: &str) -> HashMap<Id, [f64; 3]> {
    let mut out = HashMap::new();
    for id in doc.ids_of(Kind::Feature) {
        let Some(e) = doc.entity(id) else { continue };
        if e.text(Field::FeatureType) != cave_draw::SECTION_PLACEMENT
            || e.text(Field::FeatureRun) != view
        {
            continue;
        }
        let (Some(station), Value::Map(tags)) = (
            e.reference(Field::FeatureStation),
            e.get(Field::FeatureTags),
        ) else {
            continue;
        };
        let get = |k: &str| {
            tags.get(k)
                .and_then(|v| v.parse::<f64>().ok())
                .filter(|v| v.is_finite())
        };
        if let (Some(x), Some(y), Some(z)) = (get("x"), get("y"), get("z")) {
            out.insert(station, [x, y, z]);
        }
    }
    out
}

/// The sketches on `station`'s section that the trip filter leaves visible.
fn sketches_of(doc: &Document, station: Id, filter: &ViewFilter) -> Vec<SectionSketch> {
    sketches_by_station(doc, filter)
        .remove(&station)
        .unwrap_or_default()
}

/// A station's section sketches as the Map shows them, next to the station.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct MapSection {
    /// The station's id as text.
    pub id: String,
    /// Its label.
    pub label: String,
    /// The station's position in the map's metres.
    pub at: [f64; 3],
    /// The strokes, `[across, up]` metres from the station.
    pub sketches: Vec<SectionSketch>,
    /// Where they were placed by hand: offset from the station (east, north, up); `None` until
    /// placed, when the map draws them beside the station.
    pub placement: Option<[f64; 3]>,
}

/// Every station with section sketches, for the Map, at its position now.
pub fn map_sections(doc: &Document, use_adjustment: bool, filter: &ViewFilter) -> Vec<MapSection> {
    let s = solve(doc, use_adjustment);
    let placed = placements(doc, "map");
    sketches_by_station(doc, filter)
        .into_iter()
        .filter_map(|(id, sketches)| {
            let p = s.positions.get(&id)?;
            Some(MapSection {
                id: id.to_string(),
                label: label(doc, id),
                at: [p.x, p.y, p.z],
                sketches,
                placement: placed.get(&id).copied(),
            })
        })
        .collect()
}

/// Why a station's ring cannot make an outline, in words a caver can act on.
fn thin_reason(name: &str, directions: usize) -> String {
    if directions == 0 {
        format!(
            "Station {name} has no measured wall points of its own, so there is no outline to trace against. \
             Walls are recorded with the shot INTO a station, so the first station of a survey chain has none. \
             You can still sketch here."
        )
    } else {
        format!(
            "Station {name} has only {directions} measured wall direction{}; 3 are needed for an outline. You can still sketch here.",
            if directions == 1 { "" } else { "s" }
        )
    }
}

/// Every station a section can be cut at, in survey order, with whether it has an outline.
pub fn section_stations(
    doc: &Document,
    use_adjustment: bool,
    fill_gaps: bool,
    filter: &ViewFilter,
) -> Vec<SectionStation> {
    let rings = leg_rings(doc, &solve(doc, use_adjustment), fill_gaps, filter);
    let mut seen: Vec<Id> = Vec::new();
    for r in &rings {
        for s in [r.from, r.to] {
            if !seen.contains(&s) {
                seen.push(s);
            }
        }
    }
    let mut counts: HashMap<Id, usize> = HashMap::new();
    for id in doc.ids_of(Kind::Feature) {
        if let Some(e) = doc.entity(id)
            && e.text(Field::FeatureView) == cave_draw::VIEW_SECTION
            && filter.thing_shown(doc, id)
            && let Some(st) = cave_draw::sketch_station(doc, e)
        {
            *counts.entry(st).or_default() += 1;
        }
    }
    seen.into_iter()
        .map(|id| SectionStation {
            id: id.to_string(),
            label: label(doc, id),
            outlined: pick(&rings, id)
                .is_some_and(|(r, end)| cut_outline(r, if end { 1.0 } else { 0.0 }).is_some()),
            sketches: counts.get(&id).copied().unwrap_or(0),
        })
        .collect()
}

/// The trip that surveyed `station` (the trip of the first shot touching it), for filing a new
/// sketch under it so the trip filter hides the sketch with its passage.
pub fn section_trip(doc: &Document, use_adjustment: bool, station: &str) -> Option<Id> {
    let station: Id = station.parse().ok()?;
    let s = solve(doc, use_adjustment);
    s.resolved
        .legs
        .iter()
        .find(|l| l.from == station || l.to == station)
        .and_then(|l| doc.entity(l.shot)?.reference(Field::ShotTrip))
}

/// The plane the section at `station` is drawn in: its `right` and `up` directions (east, north,
/// up), as [`section_at`] flattens onto them. `None` when it is not a station on any leg.
pub fn section_frame(
    doc: &Document,
    use_adjustment: bool,
    station: Id,
) -> Option<([f64; 3], [f64; 3])> {
    let rings = leg_rings(
        doc,
        &solve(doc, use_adjustment),
        false,
        &ViewFilter::default(),
    );
    let (leg, at_end) = pick(&rings, station)?;
    let frame = frame_at(if at_end { leg.dir_b } else { leg.dir_a })?;
    let v = |p: Vec3| [p.x, p.y, p.z];
    Some((v(frame.right), v(frame.up)))
}

/// [`section_frame`] for every station at once, from one build of the rings: the frame each
/// station's section is drawn in. It matches `pick` except that a leg with no direction is
/// skipped (the next leg at the station is used instead).
pub(crate) fn section_frames(doc: &Document, use_adjustment: bool) -> HashMap<Id, Frame> {
    let rings = leg_rings(
        doc,
        &solve(doc, use_adjustment),
        false,
        &ViewFilter::default(),
    );
    let mut out: HashMap<Id, Frame> = HashMap::new();
    // The same choice as `pick`: the first leg arriving at a station, else the first leaving it.
    for r in &rings {
        if let Some(f) = frame_at(r.dir_b) {
            out.entry(r.to).or_insert(f);
        }
    }
    for r in &rings {
        if let Some(f) = frame_at(r.dir_a) {
            out.entry(r.from).or_insert(f);
        }
    }
    out
}

/// The sketches drawn ahead at the name `label` that no station of that name holds yet.
fn sketches_ahead(doc: &Document, label: &str, filter: &ViewFilter) -> Vec<SectionSketch> {
    let want = label.trim().to_lowercase();
    doc.ids_of(Kind::Feature)
        .into_iter()
        .filter_map(|id| {
            let e = doc.entity(id)?;
            (e.text(Field::FeatureView) == cave_draw::VIEW_SECTION
                && e.reference(Field::FeatureStation).is_none()
                && e.text(Field::FeatureStationLabel).trim().to_lowercase() == want
                && filter.thing_shown(doc, id))
            .then_some(id)
        })
        .filter_map(|id| {
            let e = doc.entity(id)?;
            let Value::Path(Some(path)) = e.get(Field::FeaturePath) else {
                return None;
            };
            Some(SectionSketch {
                id: id.to_string(),
                kind: e.text(Field::FeatureType),
                points: path.points().iter().map(|p| [p.x, p.y]).collect(),
                widths: path.widths().map(<[f64]>::to_vec),
                closed: matches!(path, cave_geom::Path::Spline { closed: true, .. }),
                text: e.text(Field::FeatureText),
                style: e.text(Field::FeatureStyle),
                look: cave_draw::item_look_text(e),
                layer: crate::own_layer_text(doc, id),
                straight: e.text(Field::FeatureStraight),
                locked: filter.thing_locked(doc, id),
            })
        })
        .collect()
}

/// The section at `station` (an id as text), or `None` when it is not a station on any leg. `ahead:<name>` (a station
/// the survey has not reached, [`cave_draw::AHEAD`]) is that station's section once a station of the name is on a leg,
/// else an empty section holding the sketches drawn ahead at that name, drawn upright (across east, up up).
pub fn section_at(
    doc: &Document,
    use_adjustment: bool,
    station: &str,
    fill_gaps: bool,
    filter: &ViewFilter,
) -> Option<StationSection> {
    if let Some(label) = station.strip_prefix(cave_draw::AHEAD) {
        if let Some(real) = cave_draw::station_by_label(doc, label)
            && let Some(s) = section_at(doc, use_adjustment, &real.to_string(), fill_gaps, filter)
        {
            return Some(s);
        }
        let label = label.trim().to_string();
        return (!label.is_empty()).then(|| StationSection {
            id: station.to_string(),
            label: label.clone(),
            outline: Vec::new(),
            stepped: Vec::new(),
            ledges: Vec::new(),
            measured: Vec::new(),
            inferred: false,
            up_means: "up".into(),
            note: Some(format!(
                "Drawing ahead at {label} · placed when the survey reaches {label}"
            )),
            sketches: sketches_ahead(doc, &label, filter),
            right: [1.0, 0.0, 0.0],
            up: [0.0, 0.0, 1.0],
        });
    }
    let id: Id = station.parse().ok()?;
    let s = solve(doc, use_adjustment);
    let rings = leg_rings(doc, &s, fill_gaps, filter);
    let (leg, at_end) = pick(&rings, id)?;
    let (centre, dir, ring, inferred): (Vec3, Vec3, &[RingPoint], bool) = if at_end {
        (leg.b, leg.dir_b, &leg.ring_b, leg.inferred_b)
    } else {
        (leg.a, leg.dir_a, &leg.ring_a, leg.inferred_a)
    };
    let frame = frame_at(dir)?;
    let flat = |p: Vec3| {
        let w = p.minus(centre);
        [dot(w, frame.right), dot(w, frame.up)]
    };
    let name = label(doc, id);
    let outline: Vec<[f64; 2]> = cut_outline(leg, if at_end { 1.0 } else { 0.0 })
        .map(|o| o.iter().map(|(_, p)| flat(*p)).collect())
        .unwrap_or_default();
    let level = frame.forward.z.abs() > 0.98;
    // the same walls the ring was made from; an inferred ring is not this station's to step
    let (stepped, ledges) =
        s.ex.first_arrival_lruds
            .get(&id)
            .or_else(|| s.ex.start_lruds.get(&id))
            .filter(|_| !inferred)
            .map(|l| cut_ledges(&outline, l, level))
            .unwrap_or_default();
    let note = outline.is_empty().then(|| {
        // Count directions, not points: two measurements the same way make one wall point.
        let mut angles: Vec<f64> = ring.iter().map(|p| p.angle).collect();
        angles.dedup_by(|x, y| (*x - *y).abs() < 1e-9);
        thin_reason(&name, angles.len())
    });
    Some(StationSection {
        id: station.to_string(),
        label: name,
        measured: ring.iter().map(|p| flat(p.p)).collect(),
        outline,
        stepped,
        ledges,
        inferred,
        up_means: if level { "north" } else { "up" }.to_string(),
        note,
        sketches: sketches_of(doc, id, filter),
        right: [frame.right.x, frame.right.y, frame.right.z],
        up: [frame.up.x, frame.up.y, frame.up.z],
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use cave_doc::ActorId;
    use cave_id::{IdSource, SeqIds};

    const BOX: &str = r#"{"unit":"m","name":"b","trips":[{"name":"b","startLrud":{"left":1,"right":1,"up":1,"down":1}}],"shots":[
        {"from":"A1","to":"A2","distance":10,"azimuth":0,"inclination":0,"left":1,"right":1,"up":1,"down":1},
        {"from":"A2","to":"A3","distance":10,"azimuth":0,"inclination":0,"left":3,"right":3,"up":3,"down":3}]}"#;

    fn doc(text: &str) -> Document {
        cave_fixture::from_shot_list(text, ActorId(1)).unwrap()
    }

    fn all() -> ViewFilter {
        ViewFilter::default()
    }

    fn station(d: &Document, name: &str) -> String {
        section_stations(d, false, false, &all())
            .into_iter()
            .find(|s| s.label == name)
            .unwrap_or_else(|| panic!("no station {name}"))
            .id
    }

    fn at(d: &Document, name: &str) -> StationSection {
        section_at(d, false, &station(d, name), false, &all()).unwrap()
    }

    fn has(points: &[[f64; 2]], u: f64, v: f64) -> bool {
        points
            .iter()
            .any(|p| (p[0] - u).abs() < 1e-9 && (p[1] - v).abs() < 1e-9)
    }

    #[test]
    fn stations_are_listed_in_survey_order_with_whether_they_have_an_outline() {
        let list = section_stations(&doc(BOX), false, false, &all());
        let labels: Vec<_> = list.iter().map(|s| s.label.as_str()).collect();
        assert_eq!(labels, ["A1", "A2", "A3"]);
        assert!(list.iter().all(|s| s.outlined && s.sketches == 0));
    }

    #[test]
    fn a_section_names_its_plane() {
        // the legs run north: across is east, up is up
        let s = at(&doc(BOX), "A2");
        let near = |a: [f64; 3], b: [f64; 3]| a.iter().zip(&b).all(|(x, y)| (x - y).abs() < 1e-9);
        assert!(near(s.right, [1.0, 0.0, 0.0]), "{:?}", s.right);
        assert!(near(s.up, [0.0, 0.0, 1.0]), "{:?}", s.up);
    }

    #[test]
    fn a_stations_section_is_its_measured_ring() {
        let s = at(&doc(BOX), "A3");
        assert!(s.note.is_none() && !s.inferred);
        assert_eq!(s.outline.len(), 4, "four measured walls, nothing invented");
        for (u, v) in [(3.0, 0.0), (-3.0, 0.0), (0.0, 3.0), (0.0, -3.0)] {
            assert!(has(&s.outline, u, v), "{u},{v}");
        }
        assert_eq!(s.measured.len(), 4);
        assert_eq!(s.up_means, "up");
    }

    /// Sets A3's (3 m each way) or the shaft's near readings.
    fn ledge(d: &mut Document, name: &str, sides: &[(Field, f64)]) {
        let id: Id = station(d, name).parse().unwrap();
        let on = cave_draw::walls_source(d, id).unwrap().entity;
        let actions = sides
            .iter()
            .map(|(field, v)| cave_doc::Action::Set {
                id: on,
                field: *field,
                value: Value::Number(Some(*v)),
            })
            .collect();
        d.edit(actions).unwrap();
    }

    #[test]
    fn a_ledge_is_a_step_from_the_far_wall_in_to_the_near_rock_then_down() {
        let mut d = doc(BOX);
        let plain = at(&d, "A3");
        assert!(plain.stepped.is_empty() && plain.ledges.is_empty());
        ledge(
            &mut d,
            "A3",
            &[(Field::ShotLeftNear, 1.0), (Field::ShotRightNear, 0.0)],
        );
        let s = at(&d, "A3");
        assert_eq!(s.outline, plain.outline, "the full extent is unchanged");
        assert_eq!(s.measured, plain.measured);
        assert_eq!(s.stepped.len(), 6);
        // going round: floor, right ledge's edge, right wall, ceiling, left wall, left ledge's edge
        let want = [
            [0.0, -3.0],
            [0.0, 0.0],
            [3.0, 0.0],
            [0.0, 3.0],
            [-3.0, 0.0],
            [-1.0, 0.0],
        ];
        for (p, w) in s.stepped.iter().zip(want) {
            assert!(
                (p[0] - w[0]).abs() < 1e-9 && (p[1] - w[1]).abs() < 1e-9,
                "{:?}",
                s.stepped
            );
        }
        assert_eq!(s.ledges.len(), 2);
    }

    #[test]
    fn an_up_or_down_pair_is_marked_but_never_given_a_side() {
        let mut d = doc(BOX);
        ledge(&mut d, "A3", &[(Field::ShotDownNear, 1.0)]);
        let s = at(&d, "A3");
        assert!(s.stepped.is_empty());
        assert_eq!(s.ledges, vec![[[-0.5, -1.0], [0.5, -1.0]]]);
    }

    #[test]
    fn a_ledge_in_a_shaft_is_marked_with_no_step() {
        let text = r#"{"unit":"m","name":"s","trips":[{"name":"s","startLrud":{"left":1,"right":1,"up":1,"down":1}}],"shots":[
            {"from":"A1","to":"A2","distance":10,"azimuth":0,"inclination":-90,"left":2,"right":2,"up":2,"down":2}]}"#;
        let mut d = doc(text);
        ledge(&mut d, "A2", &[(Field::ShotLeftNear, 1.0)]);
        let s = at(&d, "A2");
        assert!(s.stepped.is_empty(), "no side of a level section is below");
        assert_eq!(s.ledges.len(), 1);
    }

    #[test]
    fn a_station_with_no_measurements_says_why_and_can_still_be_sketched_on() {
        let text = r#"{"unit":"m","name":"n","shots":[
            {"from":"A1","to":"A2","distance":10,"azimuth":0,"inclination":0}]}"#;
        let d = doc(text);
        assert!(
            section_stations(&d, false, false, &all())
                .iter()
                .all(|s| !s.outlined)
        );
        let s = at(&d, "A1");
        assert!(s.outline.is_empty());
        let note = s.note.unwrap();
        assert!(
            note.contains("A1")
                && note.contains("no measured wall points")
                && note.contains("sketch")
        );
    }

    #[test]
    fn a_shaft_has_north_up_the_page_and_finite_geometry() {
        let text = r#"{"unit":"m","name":"s","trips":[{"name":"s","startLrud":{"left":1,"right":1,"up":1,"down":1}}],"shots":[
            {"from":"A1","to":"A2","distance":10,"azimuth":0,"inclination":-90,"left":2,"right":2,"up":2,"down":2}]}"#;
        let s = at(&doc(text), "A2");
        assert_eq!(s.up_means, "north");
        assert!(s.outline.len() >= 3 && s.outline.iter().flatten().all(|v| v.is_finite()));
    }

    #[test]
    fn sketches_come_back_on_their_own_station_and_follow_the_trip_filter() {
        let mut d = doc(BOX);
        let a2: Id = station(&d, "A2").parse().unwrap();
        let trip = section_trip(&d, false, &a2.to_string());
        assert!(trip.is_some());
        let (_, actions) = cave_draw::section_sketch(
            &d,
            &mut SeqIds::new(9),
            "wall",
            a2,
            &[[0.0, 0.0], [1.0, 0.5], [2.0, 0.0]],
            Some(vec![0.5, 1.0, 1.5]),
            trip,
        )
        .unwrap();
        d.edit(actions).unwrap();
        let s = at(&d, "A2");
        assert_eq!(s.sketches.len(), 1);
        assert_eq!(
            s.sketches[0].points,
            vec![[0.0, 0.0], [1.0, 0.5], [2.0, 0.0]]
        );
        assert_eq!(s.sketches[0].widths.as_deref(), Some(&[0.5, 1.0, 1.5][..]));
        assert!(
            at(&d, "A3").sketches.is_empty(),
            "sketches belong to their station"
        );
        let counted = section_stations(&d, false, false, &all());
        assert_eq!(counted.iter().map(|s| s.sketches).sum::<usize>(), 1);
        let hidden = ViewFilter {
            hidden_trips: [trip.unwrap().to_string()].into(),
            ..ViewFilter::default()
        };
        assert!(
            section_at(&d, false, &a2.to_string(), false, &hidden).is_none(),
            "with the trip hidden the station is not on any visible leg"
        );
    }

    #[test]
    fn sketches_appear_on_the_map_next_to_their_station_and_remember_where_they_were_placed() {
        let mut d = doc(BOX);
        let a2: Id = station(&d, "A2").parse().unwrap();
        let (_, actions) = cave_draw::section_sketch(
            &d,
            &mut SeqIds::new(9),
            "wall",
            a2,
            &[[0.0, 0.0], [1.0, 1.0]],
            None,
            None,
        )
        .unwrap();
        d.edit(actions).unwrap();
        let m = map_sections(&d, false, &all());
        assert_eq!(m.len(), 1);
        assert_eq!(m[0].label, "A2");
        assert!((m[0].at[1] - 10.0).abs() < 1e-9, "A2 is 10 m north of A1");
        assert_eq!(m[0].sketches.len(), 1);
        assert_eq!(
            m[0].placement, None,
            "not placed yet: the map picks a default"
        );
        let (_, actions) =
            cave_draw::place_section(&d, &mut SeqIds::new(10), a2, "map", [4.0, -2.0, 0.0])
                .unwrap();
        d.edit(actions).unwrap();
        assert_eq!(
            map_sections(&d, false, &all())[0].placement,
            Some([4.0, -2.0, 0.0])
        );
        assert!(
            placements(&d, "profile").is_empty(),
            "each view has its own placement"
        );
        // the placement record is not a drawing and does not count as one
        assert_eq!(sketches_by_station(&d, &all()).len(), 1);
    }

    #[test]
    fn unknown_stations_are_none() {
        let d = doc(BOX);
        assert!(section_at(&d, false, "nope", false, &all()).is_none());
        assert!(section_at(&d, false, &Id::from_name("x").to_string(), false, &all()).is_none());
    }

    #[test]
    fn every_station_of_the_test_caves_gives_finite_geometry_or_says_why_not() {
        for name in [
            "PitfallCave.json",
            "PlumblinePit.json",
            "StairstepCave.json",
        ] {
            let path = format!(
                "{}/../cave-survey/tests/golden/{name}",
                env!("CARGO_MANIFEST_DIR")
            );
            let d = doc(&std::fs::read_to_string(path).unwrap());
            let (mut outlined, mut noted) = (0, 0);
            for st in section_stations(&d, true, true, &all()) {
                let s = section_at(&d, true, &st.id, true, &all()).unwrap();
                assert_eq!(s.outline.is_empty(), !st.outlined, "{name} {}", st.label);
                if s.outline.is_empty() {
                    assert!(s.note.is_some(), "{name} {}", st.label);
                    noted += 1;
                } else {
                    assert!(s.outline.len() >= 3);
                    assert!(
                        s.outline
                            .iter()
                            .chain(&s.measured)
                            .flatten()
                            .all(|v| v.is_finite())
                    );
                    outlined += 1;
                }
            }
            assert!(
                outlined > 0,
                "{name}: something has an outline ({noted} noted)"
            );
        }
    }

    /// A shot from `from` to a new station `to`, as the X1 phone writes it (raw actions: this crate has no notebook).
    fn shoot(d: &mut Document, from: &str, to: &str, ids: &mut SeqIds) {
        let from_id: Id = station(d, from).parse().unwrap();
        let st = ids.next_id();
        let shot = ids.next_id();
        let trip = d.ids_of(Kind::Trip)[0];
        d.edit(vec![
            cave_doc::Action::Create {
                id: st,
                kind: Kind::Station,
            },
            cave_doc::Action::Set {
                id: st,
                field: Field::StationLabel,
                value: Value::Text(to.into()),
            },
            cave_doc::Action::Create {
                id: shot,
                kind: Kind::Shot,
            },
            cave_doc::Action::Set {
                id: shot,
                field: Field::ShotTrip,
                value: Value::Ref(Some(trip)),
            },
            cave_doc::Action::Set {
                id: shot,
                field: Field::ShotFrom,
                value: Value::Ref(Some(from_id)),
            },
            cave_doc::Action::Set {
                id: shot,
                field: Field::ShotTo,
                value: Value::Ref(Some(st)),
            },
            cave_doc::Action::Set {
                id: shot,
                field: Field::ShotDistance,
                value: Value::Number(Some(10.0)),
            },
            cave_doc::Action::Set {
                id: shot,
                field: Field::ShotAzimuth,
                value: Value::Number(Some(0.0)),
            },
            cave_doc::Action::Set {
                id: shot,
                field: Field::ShotInclination,
                value: Value::Number(Some(0.0)),
            },
            cave_doc::Action::Set {
                id: shot,
                field: Field::ShotOrder,
                value: Value::Number(Some(99.0)),
            },
        ])
        .unwrap();
    }

    #[test]
    fn a_section_drawn_ahead_waits_by_name_and_lands_when_the_survey_arrives() {
        let mut d = doc(BOX);
        let mut ids = SeqIds::new(0xa4);
        let (_, a) = cave_draw::section_sketch_ahead(
            &mut ids,
            "wall",
            "a4",
            &[[-1.0, 0.0], [0.0, 1.0], [1.0, 0.0]],
            None,
        )
        .unwrap();
        d.edit(a).unwrap();
        let ahead = section_at(&d, false, "ahead:A4", true, &all()).unwrap();
        assert_eq!((ahead.sketches.len(), ahead.outline.len()), (1, 0));
        assert!(
            ahead
                .note
                .unwrap()
                .contains("placed when the survey reaches A4")
        );
        assert!(section_at(&d, false, "ahead:", true, &all()).is_none());
        shoot(&mut d, "A3", "A4", &mut ids);
        let here = at(&d, "A4");
        assert_eq!(
            here.sketches.len(),
            1,
            "the sketch is on A4 now, matched by name"
        );
        assert_eq!(
            section_at(&d, false, "ahead:A4", true, &all()).unwrap().id,
            station(&d, "A4"),
            "ahead: now opens the real station"
        );
    }

    #[test]
    fn a_section_ahead_and_the_shot_that_reaches_it_agree_in_either_sync_order() {
        let mut base = doc(BOX);
        base.take_outbox();
        let mut a = base.clone();
        a.set_actor(ActorId(2));
        let mut b = base.clone();
        b.set_actor(ActorId(3));
        let (_, acts) = cave_draw::section_sketch_ahead(
            &mut SeqIds::new(0xa),
            "wall",
            "A4",
            &[[0.0, 0.0], [1.0, 1.0]],
            None,
        )
        .unwrap();
        a.edit(acts).unwrap();
        shoot(&mut b, "A3", "A4", &mut SeqIds::new(0xb));
        let (sa, sb) = (a.take_outbox(), b.take_outbox());
        let mut ab = base.clone();
        for op in sa.iter().chain(&sb) {
            ab.apply(op).unwrap();
        }
        let mut ba = base.clone();
        for op in sb.iter().chain(&sa) {
            ba.apply(op).unwrap();
        }
        assert_eq!(ab, ba);
        assert_eq!(at(&ab, "A4").sketches.len(), 1);
    }
}
