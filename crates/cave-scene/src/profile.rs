//! The Profile panel's scene: a run unrolled onto one horizontal axis, with the sketches drawn on it.
//!
//! Coordinates are `(s, z)` in metres: `s` is distance along the run, `z` is elevation.

use crate::bands::{Bands, Shown, frames_of, spots};
use crate::solved::Solved;
use cave_doc::{Document, Field, Frame, Kind, Value};
use cave_id::Id;
use cave_profile::{FLAT_SPLAY_DEG, LegInfo, WallInput, band_wall_runs};
use cave_survey::LegKind;
use serde::Serialize;
use std::collections::{HashMap, HashSet};

/// A run offered in the panel's dropdown.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct RunInfo {
    /// The run key (`A`, `B1`, `A13a`).
    pub key: String,
    /// Stations on the band.
    pub stations: usize,
    /// Length of the band in metres.
    pub length: f64,
    /// Label of the parent station this run ties in at, if any.
    pub tie: Option<String>,
    /// The name of a profile a person made; empty for a survey's own.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub name: String,
}

/// A station a profile goes through.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct BandStop {
    /// The station's id as text.
    pub id: String,
    /// Its label.
    pub label: String,
}

/// A station on the band.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct BandDot {
    /// The station's id as text.
    pub id: String,
    /// Label.
    pub label: String,
    /// Distance along the run.
    pub s: f64,
    /// Elevation.
    pub z: f64,
    /// Measured ceiling height above the station.
    pub up: Option<f64>,
    /// Measured floor depth below the station.
    pub down: Option<f64>,
}

/// A stroke sketched on the band.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Sketch {
    /// The feature's id, as text.
    pub id: String,
    /// What it is (`wall`, `ledge`, `sketch`, ...): the palette type that styles it.
    pub kind: String,
    /// Points `(s, z)`.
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
    /// The survey it is kept with.
    pub run: String,
    /// True when the line goes on to legs this profile does not pass: this is only the piece shown here, so it can be
    /// picked but not reshaped.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub clipped: bool,
}

/// A station's cross-section sketches as the band shows them, next to the station.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct BandSection {
    /// The station's id as text.
    pub id: String,
    /// Its label.
    pub label: String,
    /// Where the station is on the band.
    pub s: f64,
    /// Its elevation.
    pub z: f64,
    /// The strokes, `[across, up]` metres from the station.
    pub sketches: Vec<crate::SectionSketch>,
    /// Where they were placed by hand: offset from the station (along the band, elevation);
    /// `None` until placed, when the band draws them beside the station.
    pub placement: Option<[f64; 2]>,
}

/// Everything the Profile panel draws for one run.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct ProfileScene {
    /// The run key.
    pub key: String,
    /// Parent tie station label, if the band starts at one.
    pub tie: Option<String>,
    /// Stations in band order.
    pub stations: Vec<BandDot>,
    /// Surveyed legs as `[s1, z1, s2, z2]`.
    pub legs: Vec<[f64; 4]>,
    /// The shot of each leg (id as text), in the same order as `legs`: a sheet judges a leg's trip by it.
    pub leg_shots: Vec<String>,
    /// What each leg is drawn as (`centerline` or `tie`), in the same order as `legs`.
    pub leg_kinds: Vec<String>,
    /// Ceiling lines.
    pub ceiling: Vec<Vec<[f64; 2]>>,
    /// Floor lines.
    pub floor: Vec<Vec<[f64; 2]>>,
    /// Ledge lines: near up and down readings (`2.5/10`) joined between neighbouring stations.
    pub ledges: Vec<Vec<[f64; 2]>>,
    /// Every near up or down reading.
    pub ledge_marks: Vec<[f64; 2]>,
    /// Near-level splays, as `(s, z)` ticks: real wall hits that say nothing about the ceiling or floor.
    pub flat: Vec<[f64; 2]>,
    /// Strokes sketched on this band, oldest first.
    pub sketches: Vec<Sketch>,
    /// Cross-section sketches of the stations on this band.
    pub sections: Vec<BandSection>,
    /// Sketches of this survey that cannot be placed because a station they hang on is not on this band.
    pub unplaced: usize,
    /// Sketches of this survey that a person's own choice of ends leaves out, wholly or in part.
    pub outside: usize,
    /// The name of a profile a person made; empty for a survey's own.
    pub name: String,
    /// True for a survey's own profile whose ends were found, not set.
    pub auto: bool,
    /// The stations it goes through: first, any that settle the way, last.
    pub stops: Vec<BandStop>,
    /// The stations one leg on from its first station and from its last, nearest first: where it can be carried on to.
    pub next: [Vec<BandStop>; 2],
    /// How many run stations are not on the band (side branches).
    pub omitted: usize,
    /// Plain-language note when the band stopped short.
    pub note: Option<String>,
    /// `[min_s, min_z, max_s, max_z]` around everything, or `None` when empty.
    pub bounds: Option<[f64; 4]>,
}

/// The ceiling and floor of a band, with splays: the survey's own LRUD and every splay that points
/// up or down, as the old app drew them. Lines break at junctions, closures and stations with no
/// vertical evidence.
///
/// Built from the splays `splay_shown` keeps and only from shots `shot_ok` keeps (their trip shows): a hidden trip's
/// legs and splays take no part (junctions and pitches are read from the kept legs alone), and a station's LRUD is
/// left out only where every leg reaching it is hidden, as the plan's walls are built only from what stays. With
/// nothing hidden it is exactly the band's walls as before.
fn band_walls(
    s: &Solved,
    band: &cave_profile::Band,
    splay_shown: &dyn Fn(&cave_survey::Splay) -> bool,
    shot_ok: &dyn Fn(Id) -> bool,
) -> cave_profile::BandWalls {
    let legs: Vec<_> = s
        .resolved
        .legs
        .iter()
        .copied()
        .filter(|l| shot_ok(l.shot))
        .collect();
    let hiding = legs.len() != s.resolved.legs.len();
    let axes = cave_walls::stations_axes(&s.positions, &legs, cave_walls::AXIS_TOLERANCE_DEG);
    let mut counts: HashMap<Id, usize> = HashMap::new();
    for l in &legs {
        *counts.entry(l.from).or_default() += 1;
        *counts.entry(l.to).or_default() += 1;
    }
    let is_junction = |n: Id| {
        axes.get(&n).map_or_else(
            || counts.get(&n).copied().unwrap_or(0) > 2,
            |a| a.is_junction(),
        )
    };
    let mut splays_at: HashMap<Id, Vec<cave_survey::Splay>> = HashMap::new();
    for sp in
        s.ex.splays
            .iter()
            .filter(|sp| !sp.exclude_from_plot && shot_ok(sp.shot) && splay_shown(sp))
    {
        splays_at.entry(sp.from).or_default().push(*sp);
    }
    // a station's LRUD goes only where legs reach it and every one of them is hidden
    let reached_kept: HashSet<Id> = legs.iter().flat_map(|l| [l.from, l.to]).collect();
    let reached_any: HashSet<Id> = s
        .resolved
        .legs
        .iter()
        .flat_map(|l| [l.from, l.to])
        .collect();
    let kept =
        |m: &HashMap<Id, cave_survey::StationLrud>| -> HashMap<Id, cave_survey::StationLrud> {
            m.iter()
                .filter(|(id, _)| reached_kept.contains(*id) || !reached_any.contains(*id))
                .map(|(id, l)| (*id, *l))
                .collect()
        };
    let (lruds, start_lruds) = if hiding {
        (kept(&s.ex.lruds), kept(&s.ex.start_lruds))
    } else {
        (s.ex.lruds.clone(), s.ex.start_lruds.clone())
    };
    band_wall_runs(
        band,
        &WallInput {
            splays_at: &splays_at,
            readings: &s.ex.readings,
            lruds: &lruds,
            start_lruds: &start_lruds,
            legs: &legs,
            is_junction: &is_junction,
            flat_deg: FLAT_SPLAY_DEG,
        },
    )
}

pub(crate) fn leg_infos(s: &Solved) -> Vec<LegInfo> {
    let plan: HashMap<Id, f64> =
        s.ex.legs
            .iter()
            .map(|l| (l.shot, l.offset.horizontal()))
            .collect();
    let infos: Vec<LegInfo> = s
        .resolved
        .legs
        .iter()
        .filter_map(|l| {
            plan.get(&l.shot).map(|p| LegInfo {
                shot: l.shot,
                from: l.from,
                to: l.to,
                kind: l.kind,
                plan: *p,
            })
        })
        .collect();
    infos
}

fn run_info(s: &Solved, band: &cave_profile::Band, name: String) -> RunInfo {
    let ends = (band.stations.first(), band.stations.last());
    RunInfo {
        key: band.key.clone(),
        stations: band.stations.len(),
        length: match ends {
            (Some(a), Some(b)) => b.s - a.s,
            _ => 0.0,
        },
        tie: band.tie.map(|t| s.labels[&t].clone()),
        name,
    }
}

/// Every survey (run) in the cave with the length of its own stations' band, in survey order.
pub fn runs(doc: &Document, use_adjustment: bool) -> Vec<RunInfo> {
    let b = Bands::new(doc, use_adjustment);
    b.grouped
        .runs
        .iter()
        .filter_map(|r| b.natural(&r.key))
        .map(|band| run_info(&b.s, &band, String::new()))
        .collect()
}

/// Every profile there is to show: each survey's own, in survey order, then the ones people made, by name.
pub fn profiles(doc: &Document, use_adjustment: bool) -> Vec<RunInfo> {
    let b = Bands::new(doc, use_adjustment);
    b.grouped
        .runs
        .iter()
        .map(|r| r.key.clone())
        .chain(
            cave_draw::named_profiles(doc)
                .into_iter()
                .map(|p| p.id.to_string()),
        )
        .filter_map(|key| b.shown(&key))
        .map(|p| run_info(&b.s, &p.band, p.name.unwrap_or_default()))
        .collect()
}

/// The band for one run with its sketches, or `None` if the cave has no such run. Everything shows (sheets and the
/// views' own frames use this; the Profile panel uses [`profile_scene_filtered`]).
pub fn profile_scene(doc: &Document, key: &str, use_adjustment: bool) -> Option<ProfileScene> {
    profile_scene_filtered(doc, key, use_adjustment, &crate::ViewFilter::default())
}

/// [`profile_scene`] showing what `filter` leaves visible: sketches by their layer, trip and trip on that layer
/// (locked ones flagged), legs and splays one thing, one layer (`ViewFilter::shot_shown`: a leg on Centreline, a tie
/// on Ties, a near-level splay tick on its splay kind's layer), the ceiling and floor on the Profile walls layer, and
/// the cross sections by their sketches' layers. Stations stay (the band is laid out on them).
pub fn profile_scene_filtered(
    doc: &Document,
    key: &str,
    use_adjustment: bool,
    filter: &crate::ViewFilter,
) -> Option<ProfileScene> {
    let b = Bands::new(doc, use_adjustment);
    let shown = b.shown(key)?;
    Some(scene_on(doc, &b, shown, false, filter))
}

/// A survey's own band as an export draws it: its own stations whatever ends its profile was given, and each line once
/// over all the surveys (a line is on its survey's band; only one that runs on to other surveys' legs is in pieces).
pub fn survey_scene(doc: &Document, key: &str, use_adjustment: bool) -> Option<ProfileScene> {
    let b = Bands::new(doc, use_adjustment);
    let band = (*b.natural(key)?).clone();
    let shown = Shown {
        band,
        name: None,
        stops: Vec::new(),
        auto: true,
    };
    Some(scene_on(
        doc,
        &b,
        shown,
        true,
        &crate::ViewFilter::default(),
    ))
}

fn scene_on(
    doc: &Document,
    b: &Bands,
    shown: Shown,
    once: bool,
    filter: &crate::ViewFilter,
) -> ProfileScene {
    let s = &b.s;
    let Shown {
        band,
        name,
        stops,
        auto,
    } = shown;
    let key = band.key.clone();

    let named = |ids: &[Id]| -> Vec<BandStop> {
        ids.iter()
            .map(|x| BandStop {
                id: x.to_string(),
                label: s.labels.get(x).cloned().unwrap_or_default(),
            })
            .collect()
    };

    // Sketches are anchored to stations: place them from where the stations are NOW.
    let at = spots(&band);
    let (mut unplaced, mut outside) = (0, 0);
    let mut sketches: Vec<Sketch> = Vec::new();
    for id in doc.ids_of(Kind::Feature) {
        let Some(e) = doc.entity(id) else { continue };
        if e.text(Field::FeatureView) != cave_draw::VIEW_PROFILE || !filter.thing_shown(doc, id) {
            continue;
        }
        let Value::Anchored(Some(anchored)) = e.get(Field::FeatureAnchored) else {
            continue;
        };
        let (home, kind) = (e.text(Field::FeatureRun), e.text(Field::FeatureType));
        let own = home == key;
        if once
            && !own
            && b.natural(&home).is_some_and(|n| {
                let on = spots(&n);
                anchored.stations().all(|x| on.contains_key(&x))
            })
        {
            continue;
        }
        let straight = e.text(Field::FeatureStraight);
        let pieces = b.place(&at, &anchored, &home, &kind, &straight, own && auto);
        if own && auto && pieces.is_empty() {
            unplaced += 1;
        }
        if own && !auto && (pieces.is_empty() || pieces.iter().any(|p| p.clipped)) {
            outside += 1;
        }
        sketches.extend(pieces.into_iter().map(|p| Sketch {
            id: id.to_string(),
            kind: kind.clone(),
            points: p.points,
            widths: p.widths,
            closed: p.closed,
            text: e.text(Field::FeatureText),
            style: e.text(Field::FeatureStyle),
            look: cave_draw::item_look_text(e),
            layer: crate::own_layer_text(doc, id),
            straight: p.straight,
            locked: filter.thing_locked(doc, id),
            run: home.clone(),
            clipped: p.clipped,
        }));
    }

    let all_sketches = crate::sketches_by_station(doc, filter);
    let placed = crate::placements(doc, "profile");
    let sections: Vec<BandSection> = band
        .stations
        .iter()
        .filter_map(|x| {
            Some(BandSection {
                id: x.id.to_string(),
                label: x.label.clone(),
                s: x.s,
                z: x.z,
                sketches: all_sketches.get(&x.id)?.clone(),
                placement: placed.get(&x.id).map(|p| [p[0], p[1]]),
            })
        })
        .collect();
    // a hidden trip's shots take no part in the ceiling and floor (its legs and splays are left out first)
    let trip_ok =
        |shot: Id| filter.trip_shown(doc.entity(shot).and_then(|e| e.reference(Field::ShotTrip)));
    let walls = band_walls(s, &band, &|_| true, &trip_ok);
    let (ceiling, floor, ledges, ledge_marks) = if filter.type_shown("profile-wall") {
        (walls.ceiling, walls.floor, walls.ledges, walls.ledge_marks)
    } else {
        Default::default()
    };
    // the ceiling and floor are drawings of their own; the near-level ticks are splays, each on its kind's layer
    let ticks = if filter.is_empty() {
        walls.flat
    } else {
        let splay_shown =
            |sp: &cave_survey::Splay| filter.shot_shown(doc, sp.shot, crate::splay_type(sp));
        band_walls(s, &band, &splay_shown, &trip_ok).flat
    };
    let flat: Vec<[f64; 2]> = ticks.iter().map(|f| f.at).collect();
    let mut pts: Vec<[f64; 2]> = band.stations.iter().map(|x| [x.s, x.z]).collect();
    pts.extend(ceiling.iter().chain(&floor).flatten().copied());
    pts.extend(flat.iter().copied());
    pts.extend(sketches.iter().flat_map(|k| k.points.iter().copied()));
    let bounds = pts.iter().fold(None, |b: Option<[f64; 4]>, p| {
        Some(match b {
            None => [p[0], p[1], p[0], p[1]],
            Some(b) => [
                b[0].min(p[0]),
                b[1].min(p[1]),
                b[2].max(p[0]),
                b[3].max(p[1]),
            ],
        })
    });
    let note = band.stopped.map(|(id, _)| {
        format!(
            "The band stops at {}: no usable connection beyond it.",
            s.labels[&id]
        )
    });
    let shown_legs: Vec<_> = band
        .legs
        .iter()
        .filter(|l| match l.kind {
            LegKind::Closure => false,
            LegKind::Tie => filter.shot_shown(doc, l.shot, "tie"),
            LegKind::New => filter.shot_shown(doc, l.shot, "centerline"),
        })
        .collect();
    ProfileScene {
        name: name.unwrap_or_default(),
        auto,
        stops: named(&stops),
        next: [named(&b.next(&band, false)), named(&b.next(&band, true))],
        outside,
        key: band.key,
        tie: band.tie.map(|t| s.labels[&t].clone()),
        stations: band
            .stations
            .iter()
            .map(|x| BandDot {
                id: x.id.to_string(),
                label: x.label.clone(),
                s: x.s,
                z: x.z,
                up: x.up,
                down: x.down,
            })
            .collect(),
        legs: shown_legs
            .iter()
            .map(|l| [l.from_s, l.from_z, l.to_s, l.to_z])
            .collect(),
        leg_shots: shown_legs.iter().map(|l| l.shot.to_string()).collect(),
        leg_kinds: shown_legs
            .iter()
            .map(|l| {
                if l.kind == LegKind::Tie {
                    "tie"
                } else {
                    "centerline"
                }
                .to_string()
            })
            .collect(),
        ceiling,
        floor,
        ledges,
        ledge_marks,
        flat,
        sketches,
        sections,
        unplaced,
        omitted: band.omitted.len(),
        note,
        bounds,
    }
}

/// A profile sketch placed in the cave itself, in the vertical plane of its run.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Sketch3d {
    /// The feature's id as text.
    pub id: String,
    /// What it is (`wall`, `ledge`, ...): the palette type that styles it.
    pub kind: String,
    /// The run (key) the stroke was drawn on (empty for a line drawn in plan).
    pub run: String,
    /// The stroke in the map's metres (east, north, up).
    pub points: Vec<[f64; 3]>,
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

/// Every profile sketch placed along its run in 3D, so the Map can show it where it belongs: each
/// point sits in the vertical plane through the leg it hangs on, `s` along the leg's plan
/// direction and `z` up, relative to the leg's start station. A sketch whose stations are gone is
/// left out. Seen from straight above or below such a drawing collapses onto the centreline, which
/// is why the viewer hides it there.
pub fn profile_sketches_3d(doc: &Document, use_adjustment: bool) -> Vec<Sketch3d> {
    profile_sketches_3d_filtered(doc, use_adjustment, &crate::ViewFilter::default())
}

/// [`profile_sketches_3d`] with the sketches `filter` hides (by layer, trip and trip on layer) left out and the
/// locked ones flagged `locked`.
pub fn profile_sketches_3d_filtered(
    doc: &Document,
    use_adjustment: bool,
    filter: &crate::ViewFilter,
) -> Vec<Sketch3d> {
    let b = Bands::new(doc, use_adjustment);
    let s = &b.s;
    let mut bands: HashMap<String, HashMap<Id, [f64; 2]>> = HashMap::new();
    let mut out = Vec::new();
    for id in doc.ids_of(Kind::Feature) {
        let Some(e) = doc.entity(id) else { continue };
        if e.text(Field::FeatureView) != cave_draw::VIEW_PROFILE || !filter.thing_shown(doc, id) {
            continue;
        }
        let key = e.text(Field::FeatureRun);
        let Value::Anchored(Some(anchored)) = e.get(Field::FeatureAnchored) else {
            continue;
        };
        let at = bands.entry(key.clone()).or_insert_with(|| {
            b.natural(&key).map_or_else(HashMap::new, |n| {
                n.stations.iter().map(|x| (x.id, [x.s, x.z])).collect()
            })
        });
        // each leg flat as the line was drawn on it; a leg no survey's own band passes is laid out by itself
        let flat: Vec<Option<([f64; 2], [f64; 2])>> = anchored
            .frames
            .iter()
            .map(|(p, q)| match (at.get(p), at.get(q)) {
                (Some(p), Some(q)) => Some((*p, *q)),
                _ => b.flat(*p, *q),
            })
            .collect();
        let mut points = Vec::with_capacity(anchored.points.len());
        for p in &anchored.points {
            let Some((&(a, c), Some((pa, pb)))) = anchored
                .frames
                .get(p.frame as usize)
                .zip(flat.get(p.frame as usize))
            else {
                break;
            };
            let (Some(a3), Some(b3)) = (s.positions.get(&a), s.positions.get(&c)) else {
                break;
            };
            let d = [pb[0] - pa[0], pb[1] - pa[1]];
            let len = d[0].hypot(d[1]);
            if len <= 1e-9 || !len.is_finite() {
                break;
            }
            // The leg's direction on the ground; a leg straight up or down has none, so north.
            let (hx, hy) = (b3.x - a3.x, b3.y - a3.y);
            let hl = hx.hypot(hy);
            let (hx, hy) = if hl > 1e-6 {
                (hx / hl, hy / hl)
            } else {
                (0.0, 1.0)
            };
            let (ds, dz) = (p.u * d[0] - p.v * d[1] / len, p.u * d[1] + p.v * d[0] / len);
            points.push([a3.x + hx * ds, a3.y + hy * ds, a3.z + dz]);
        }
        if points.len() == anchored.points.len() {
            out.push(Sketch3d {
                id: id.to_string(),
                kind: e.text(Field::FeatureType),
                run: key,
                points,
                widths: anchored.widths.clone(),
                closed: anchored.closed,
                text: e.text(Field::FeatureText),
                style: e.text(Field::FeatureStyle),
                look: cave_draw::item_look_text(e),
                layer: crate::own_layer_text(doc, id),
                straight: e.text(Field::FeatureStraight),
                locked: filter.thing_locked(doc, id),
            });
        }
    }
    out
}

/// Where a band station sits and which way the band runs there on the ground: what a slice along
/// the passage (LiDAR profile walls) needs to land on the band exactly as its stations do.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct BandAxis {
    /// The station's id as text.
    pub id: String,
    /// Its label.
    pub label: String,
    /// Distance along the run (the band's horizontal axis), metres.
    pub s: f64,
    /// Elevation (the band's vertical axis), metres.
    pub z: f64,
    /// The plan direction `[east, north]` (unit) in which `s` grows at this station: the mean of
    /// its band legs' directions; a pitch takes the nearest band leg that has one, else north.
    pub along: [f64; 2],
    /// Where the station is in the cave: east, north, up in metres.
    pub at: [f64; 3],
}

/// Every station of a run's band with its band position and ground direction (see [`BandAxis`]),
/// or `None` if the cave has no such run.
pub fn profile_axes(doc: &Document, key: &str, use_adjustment: bool) -> Option<Vec<BandAxis>> {
    let b = Bands::new(doc, use_adjustment);
    let band = b.shown(key)?.band;
    Some(axes_on(&b.s, &band))
}

/// [`profile_axes`] of a survey's whole profile, whatever ends a person gave it (a named profile is as it shows): what
/// stands its scans up in the cave.
pub fn profile_axes_whole(
    doc: &Document,
    key: &str,
    use_adjustment: bool,
) -> Option<Vec<BandAxis>> {
    let b = Bands::new(doc, use_adjustment);
    let band = match b.automatic(key) {
        Some(band) => band,
        None => b.shown(key)?.band,
    };
    Some(axes_on(&b.s, &band))
}

fn axes_on(s: &Solved, band: &cave_profile::Band) -> Vec<BandAxis> {
    let st = &band.stations;
    // each band step's ground direction, turned to point the way s grows; None for a pitch
    let steps: Vec<Option<[f64; 2]>> = st
        .windows(2)
        .map(|w| {
            let (a, b) = (s.positions.get(&w[0].id)?, s.positions.get(&w[1].id)?);
            let (mut x, mut y) = (b.x - a.x, b.y - a.y);
            let l = x.hypot(y);
            if l < 1e-6 {
                return None;
            }
            if w[1].s < w[0].s {
                (x, y) = (-x, -y);
            }
            Some([x / l, y / l])
        })
        .collect();
    let nearest = |i: usize| -> [f64; 2] {
        (0..steps.len())
            .filter_map(|k| steps[k].map(|d| ((k as f64 + 0.5 - i as f64).abs(), d)))
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .map_or([0.0, 1.0], |(_, d)| d)
    };
    st.iter()
        .enumerate()
        .map(|(i, x)| {
            let near: Vec<[f64; 2]> = [i.checked_sub(1), (i < steps.len()).then_some(i)]
                .into_iter()
                .flatten()
                .filter_map(|k| steps[k])
                .collect();
            let sum = near
                .iter()
                .fold([0.0, 0.0], |a, d| [a[0] + d[0], a[1] + d[1]]);
            let l = sum[0].hypot(sum[1]);
            BandAxis {
                id: x.id.to_string(),
                label: x.label.clone(),
                s: x.s,
                z: x.z,
                at: s
                    .positions
                    .get(&x.id)
                    .map_or([0.0, 0.0, x.z], |p| [p.x, p.y, p.z]),
                along: if l > 1e-6 {
                    [sum[0] / l, sum[1] / l]
                } else {
                    nearest(i)
                },
            }
        })
        .collect()
}

/// The band's consecutive station pairs with their band positions: what a new stroke anchors to.
pub fn profile_frames(doc: &Document, key: &str, use_adjustment: bool) -> Option<Vec<Frame>> {
    Some(frames_of(&Bands::new(doc, use_adjustment).shown(key)?.band))
}

/// [`profile_frames`] of a survey's own stations, whatever ends its profile was given (what an import draws on).
pub fn survey_frames(doc: &Document, key: &str, use_adjustment: bool) -> Option<Vec<Frame>> {
    Some(frames_of(&*Bands::new(doc, use_adjustment).natural(key)?))
}

#[cfg(test)]
mod tests {
    use super::*;
    use cave_doc::ActorId;
    use cave_id::SeqIds;

    const CAVE: &str = r#"{"unit":"m","name":"p","shots":[
        {"from":"A1","to":"A2","distance":10,"azimuth":0,"inclination":0,"up":3,"down":1},
        {"from":"A2","to":"A3","distance":10,"azimuth":90,"inclination":-30,"up":4,"down":2},
        {"from":"A3","to":"B1","distance":5,"azimuth":90,"inclination":0},
        {"from":"B1","to":"B2","distance":6,"azimuth":90,"inclination":10}]}"#;

    fn cave() -> Document {
        cave_fixture::from_shot_list(CAVE, ActorId(1)).unwrap()
    }

    /// The band's walls as they were built before trips could be left out: every leg, splay and LRUD.
    fn walls_as_before(s: &Solved, band: &cave_profile::Band) -> cave_profile::BandWalls {
        let axes = cave_walls::stations_axes(
            &s.positions,
            &s.resolved.legs,
            cave_walls::AXIS_TOLERANCE_DEG,
        );
        let mut counts: HashMap<Id, usize> = HashMap::new();
        for l in &s.resolved.legs {
            *counts.entry(l.from).or_default() += 1;
            *counts.entry(l.to).or_default() += 1;
        }
        let is_junction = |n: Id| {
            axes.get(&n).map_or_else(
                || counts.get(&n).copied().unwrap_or(0) > 2,
                |a| a.is_junction(),
            )
        };
        let mut splays_at: HashMap<Id, Vec<cave_survey::Splay>> = HashMap::new();
        for sp in s.ex.splays.iter().filter(|sp| !sp.exclude_from_plot) {
            splays_at.entry(sp.from).or_default().push(*sp);
        }
        band_wall_runs(
            band,
            &WallInput {
                splays_at: &splays_at,
                readings: &s.ex.readings,
                lruds: &s.ex.lruds,
                start_lruds: &s.ex.start_lruds,
                legs: &s.resolved.legs,
                is_junction: &is_junction,
                flat_deg: FLAT_SPLAY_DEG,
            },
        )
    }

    #[test]
    fn with_no_trip_hidden_the_profile_walls_are_as_before() {
        for name in [
            "PitfallCave.json",
            "PlumblinePit.json",
            "StairstepCave.json",
        ] {
            let path = format!(
                "{}/../cave-survey/tests/golden/{name}",
                env!("CARGO_MANIFEST_DIR")
            );
            let doc =
                cave_fixture::from_shot_list(&std::fs::read_to_string(path).unwrap(), ActorId(1))
                    .unwrap();
            let b = Bands::new(&doc, true);
            let s = &b.s;
            let mut walls = 0;
            for run in &b.grouped.runs {
                let band = b.natural(&run.key).unwrap();
                let now = band_walls(s, &band, &|_| true, &|_| true);
                assert_eq!(now, walls_as_before(s, &band), "{name} run {}", run.key);
                walls += now.ceiling.len() + now.floor.len();
            }
            assert!(walls > 0, "{name} has profile walls to compare");
        }
    }

    #[test]
    fn profile_axes_follow_the_band() {
        let ax = profile_axes(&cave(), "A", false).unwrap();
        let labels: Vec<&str> = ax.iter().map(|a| a.label.as_str()).collect();
        assert_eq!(labels, ["A1", "A2", "A3", "B1"], "on to the next survey");
        let near =
            |a: [f64; 2], b: [f64; 2]| (a[0] - b[0]).abs() < 1e-6 && (a[1] - b[1]).abs() < 1e-6;
        assert!(near(ax[0].along, [0.0, 1.0]), "{:?}", ax[0].along); // A1 to A2 runs north
        assert!(near(ax[2].along, [1.0, 0.0]), "{:?}", ax[2].along); // A2 to A3 runs east
        let h = std::f64::consts::FRAC_1_SQRT_2;
        assert!(
            near(ax[1].along, [h, h]),
            "the bend takes the mean: {:?}",
            ax[1].along
        );
        let scene = profile_scene(&cave(), "A", false).unwrap();
        for (a, d) in ax.iter().zip(&scene.stations) {
            assert_eq!((a.s, a.z), (d.s, d.z), "the band's own positions");
            assert!(
                (a.at[2] - a.z).abs() < 1e-9,
                "the band's height is the cave's"
            );
        }
        // along the band is as far as along the ground, so a drawing folds onto the legs without stretching
        for w in ax.windows(2) {
            let plan = (w[1].at[0] - w[0].at[0]).hypot(w[1].at[1] - w[0].at[1]);
            assert!((plan - (w[1].s - w[0].s)).abs() < 1e-6, "{plan}");
        }
        assert!(profile_axes(&cave(), "nope", false).is_none());
    }

    #[test]
    fn runs_are_listed_with_their_lengths() {
        let r = runs(&cave(), false);
        let keys: Vec<&str> = r.iter().map(|x| x.key.as_str()).collect();
        assert_eq!(keys, vec!["A", "B"]);
        assert!(
            (r[0].length - (10.0 + 10.0 * 30f64.to_radians().cos())).abs() < 1e-9,
            "plan length, not slope"
        );
        assert_eq!(r[0].stations, 3);
    }

    #[test]
    fn a_profile_sketch_is_placed_in_the_vertical_plane_of_its_run() {
        let mut doc = cave();
        let frames = profile_frames(&doc, "A", false).unwrap();
        // Band coordinates: the middle of A1-A2 raised 1 m, and the middle of the sloping A2-A3.
        let run = 10.0 + 10.0 * 30f64.to_radians().cos() / 2.0;
        let (_, actions) = cave_draw::profile_sketch(
            &doc,
            &mut SeqIds::new(3),
            "wall",
            "A",
            &[[5.0, 1.0], [run, -2.5]],
            Some(vec![0.5, 1.5]),
            &frames,
        )
        .unwrap();
        doc.edit(actions).unwrap();
        let all = profile_sketches_3d(&doc, false);
        assert_eq!(all.len(), 1);
        assert_eq!(
            (all[0].run.as_str(), all[0].widths.as_deref()),
            ("A", Some(&[0.5, 1.5][..]))
        );
        let near = |p: [f64; 3], x: f64, y: f64, z: f64| {
            (p[0] - x).abs() < 1e-6 && (p[1] - y).abs() < 1e-6 && (p[2] - z).abs() < 1e-6
        };
        // A1-A2 runs north (so along-the-run is north); A2-A3 runs east.
        assert!(near(all[0].points[0], 0.0, 5.0, 1.0), "{:?}", all[0].points);
        assert!(
            near(
                all[0].points[1],
                10.0 * 30f64.to_radians().cos() / 2.0,
                10.0,
                -2.5
            ),
            "{:?}",
            all[0].points
        );
    }

    #[test]
    fn section_sketches_show_on_the_band_beside_their_station() {
        let mut doc = cave();
        let a2 = *doc
            .ids_of(Kind::Station)
            .iter()
            .find(|id| doc.entity(**id).unwrap().text(Field::StationLabel) == "A2")
            .unwrap();
        let (_, actions) = cave_draw::section_sketch(
            &doc,
            &mut SeqIds::new(4),
            "wall",
            a2,
            &[[0.0, 0.0], [1.0, 0.5]],
            None,
            None,
        )
        .unwrap();
        doc.edit(actions).unwrap();
        let p = profile_scene(&doc, "A", false).unwrap();
        assert_eq!(p.sections.len(), 1);
        let sec = &p.sections[0];
        assert_eq!(sec.label, "A2");
        assert!((sec.s - 10.0).abs() < 1e-9);
        assert_eq!(sec.placement, None);
        let (_, actions) =
            cave_draw::place_section(&doc, &mut SeqIds::new(5), a2, "profile", [3.0, 2.0, 0.0])
                .unwrap();
        doc.edit(actions).unwrap();
        let sec = &profile_scene(&doc, "A", false).unwrap().sections[0];
        assert_eq!(sec.placement, Some([3.0, 2.0]));
        assert!(
            profile_scene(&doc, "B", false).unwrap().sections.is_empty(),
            "only stations on the band"
        );
    }

    #[test]
    fn splays_shape_the_ceiling_and_floor_and_level_ones_are_ticks() {
        let text = r#"{"unit":"m","name":"w","shots":[
            {"from":"A1","to":"A2","distance":10,"azimuth":90,"inclination":0,"up":2,"down":1},
            {"from":"A2","to":"A3","distance":10,"azimuth":90,"inclination":0,"up":2,"down":1},
            {"from":"A2","to":"","distance":6,"azimuth":90,"inclination":60,"splay":true},
            {"from":"A2","to":"","distance":4,"azimuth":90,"inclination":-45,"splay":true},
            {"from":"A2","to":"","distance":5,"azimuth":0,"inclination":3,"splay":true},
            {"from":"A3","to":"A4","distance":10,"azimuth":90,"inclination":0,"up":2,"down":1}]}"#;
        let doc = cave_fixture::from_shot_list(text, ActorId(1)).unwrap();
        let p = profile_scene(&doc, "A", false).unwrap();
        let near = |a: [f64; 2], s: f64, z: f64| (a[0] - s).abs() < 1e-6 && (a[1] - z).abs() < 1e-6;
        // A2 is 10 m along the run. The 60-degree splay (6 m, heading along the run) reaches 3 m
        // further on and 6 sin 60 up: it is a ceiling point between the LRUD ones, in order.
        assert_eq!(p.ceiling.len(), 1);
        let up = 6.0 * 60f64.to_radians().sin();
        assert!(
            p.ceiling[0]
                .iter()
                .any(|c| near(*c, 10.0 + 6.0 * 60f64.to_radians().cos(), up)),
            "{:?}",
            p.ceiling
        );
        assert!(
            p.floor[0].iter().any(|c| near(
                *c,
                10.0 + 4.0 * 45f64.to_radians().cos(),
                -4.0 * 45f64.to_radians().sin()
            )),
            "{:?}",
            p.floor
        );
        // the near-level splay (3 degrees) is a tick, not part of either line; it is across the passage so s stays at the station
        assert_eq!(p.flat.len(), 1);
        assert!((p.flat[0][0] - 10.0).abs() < 1e-6);
        assert!(
            p.ceiling[0].windows(2).all(|w| w[0][0] <= w[1][0] + 1e-9),
            "lines run forward along the band"
        );
    }

    #[test]
    fn a_letter_run_starts_at_the_station_it_ties_in_at() {
        // B's name says nothing about A3; the shot that placed B1 does.
        let b = profile_scene(&cave(), "B", false).unwrap();
        assert_eq!(b.tie.as_deref(), Some("A3"));
        let labels: Vec<&str> = b.stations.iter().map(|x| x.label.as_str()).collect();
        assert_eq!(labels, ["A3", "B1", "B2"], "the tie-in station comes first");
        assert!(
            b.stations[0].s.abs() < 1e-9,
            "and sits at the start of the band"
        );
        let a = profile_scene(&cave(), "A", false).unwrap();
        assert_eq!(a.tie, None, "the main run has nothing to tie into");
    }

    #[test]
    fn the_band_unrolls_with_elevation_ceiling_and_floor() {
        let p = profile_scene(&cave(), "A", false).unwrap();
        assert_eq!(p.stations.len(), 4, "its own three, and on to B1");
        assert!(
            (p.stations[2].z - (-5.0)).abs() < 1e-9,
            "10 m at -30 degrees drops 5 m"
        );
        assert_eq!(p.ceiling.len(), 1);
        assert!(
            (p.ceiling[0][0][1] - 3.0).abs() < 1e-9 && (p.floor[0][0][1] - (-1.0)).abs() < 1e-9
        );
        assert!(p.bounds.is_some());
    }

    #[test]
    fn unknown_runs_are_none_and_sketches_come_back_on_their_own_run() {
        let mut doc = cave();
        assert!(profile_scene(&doc, "Z", false).is_none());
        let frames = profile_frames(&doc, "A", false).unwrap();
        assert_eq!(frames.len(), 3, "four stations, three frames");
        let (_, actions) = cave_draw::profile_sketch(
            &doc,
            &mut SeqIds::new(7),
            "wall",
            "A",
            &[[0.0, 0.0], [5.0, 1.0]],
            Some(vec![0.5, 1.5]),
            &frames,
        )
        .unwrap();
        doc.edit(actions).unwrap();
        let a = profile_scene(&doc, "A", false).unwrap();
        assert_eq!(a.sketches.len(), 1);
        assert_eq!(a.sketches[0].widths.as_deref(), Some(&[0.5, 1.5][..]));
        assert_eq!(a.unplaced, 0);
        for (got, want) in a.sketches[0].points.iter().zip([[0.0, 0.0], [5.0, 1.0]]) {
            assert!(
                (got[0] - want[0]).abs() < 1e-9 && (got[1] - want[1]).abs() < 1e-9,
                "placed where it was drawn"
            );
        }
        assert!(
            profile_scene(&doc, "B", false).unwrap().sketches.is_empty(),
            "sketches belong to their run"
        );
    }

    #[test]
    fn a_sketch_stays_attached_to_its_station_when_adjustment_moves_it() {
        // A loop with a vertical bust: adjusting moves the stations' elevations.
        let text = r#"{"unit":"m","name":"loop","shots":[
            {"from":"A1","to":"A2","distance":10,"azimuth":0,"inclination":0},
            {"from":"A2","to":"A3","distance":10,"azimuth":90,"inclination":0},
            {"from":"A3","to":"A4","distance":10,"azimuth":180,"inclination":0},
            {"from":"A4","to":"A1","distance":10,"azimuth":270,"inclination":5}]}"#;
        let mut doc = cave_fixture::from_shot_list(text, ActorId(1)).unwrap();
        let raw = profile_scene(&doc, "A", false).unwrap();
        let last = raw.stations.last().unwrap();
        let frames = profile_frames(&doc, "A", false).unwrap();
        let stroke = [[last.s + 0.5, last.z + 1.0], [last.s + 1.5, last.z + 1.0]];
        let (_, actions) = cave_draw::profile_sketch(
            &doc,
            &mut SeqIds::new(3),
            "wall",
            "A",
            &stroke,
            None,
            &frames,
        )
        .unwrap();
        doc.edit(actions).unwrap();

        let (before, after) = (
            profile_scene(&doc, "A", false).unwrap(),
            profile_scene(&doc, "A", true).unwrap(),
        );
        let (st0, st1) = (
            before.stations.last().unwrap(),
            after.stations.last().unwrap(),
        );
        let moved = (st1.z - st0.z).abs();
        assert!(
            moved > 0.05,
            "adjustment really moved the station ({moved:.3} m)"
        );
        let (p0, p1) = (before.sketches[0].points[0], after.sketches[0].points[0]);
        // The sketch moves with its station (turning slightly with the leg it hangs on) instead of
        // staying where it was on the page.
        let (dz_station, dz_sketch) = (st1.z - st0.z, p1[1] - p0[1]);
        assert!(
            (dz_station - dz_sketch).abs() < 0.1 * moved.max(0.05),
            "sketch moved {dz_sketch:.3}, station moved {dz_station:.3}"
        );
        let dist = |p: [f64; 2], st: &BandDot| (p[0] - st.s).hypot(p[1] - st.z);
        assert!(
            (dist(p0, st0) - dist(p1, st1)).abs() < 0.02,
            "same distance from its station"
        );
    }

    #[test]
    fn a_sketch_whose_stations_are_gone_is_counted_not_drawn() {
        let mut doc = cave();
        let frames = profile_frames(&doc, "A", false).unwrap();
        let (_, actions) = cave_draw::profile_sketch(
            &doc,
            &mut SeqIds::new(5),
            "wall",
            "A",
            &[[1.0, 0.0], [2.0, 0.0]],
            None,
            &frames,
        )
        .unwrap();
        doc.edit(actions).unwrap();
        let first = profile_scene(&doc, "A", false).unwrap();
        assert_eq!(first.sketches.len(), 1);
        // Remove every shot touching the first station, leaving the stroke hanging on a station
        // that is no longer on the band.
        let victim = doc
            .ids_of(Kind::Station)
            .into_iter()
            .find(|id| {
                doc.entity(*id)
                    .is_some_and(|e| e.text(Field::StationLabel) == "A1")
            })
            .unwrap();
        doc.edit(vec![cave_doc::Action::Remove {
            id: victim,
            kind: Kind::Station,
        }])
        .unwrap();
        let after = profile_scene(&doc, "A", false).unwrap();
        assert!(
            after.sketches.is_empty() && after.unplaced == 1,
            "not placed, and counted"
        );
    }
}
