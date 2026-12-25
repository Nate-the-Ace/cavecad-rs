//! What the survey says about one station, for the station tab: where it is in the survey (kind of
//! place, legs, trips, elevation), the passage dimensions (LRUD) and the notes written there, each
//! with the thing that holds it so an edit goes to the right place, whether it is a benchmark, the team's lead mark,
//! and, for a fixed station only, where it is fixed (read-only; nothing here ever takes a coordinate).

use crate::station_rows;
use cave_doc::{Document, Field};
use cave_draw::{ShotEdit, Walls, note_sources, shot_now, walls_at, walls_source};
use cave_id::Id;
use serde::Serialize;
use std::collections::{HashMap, HashSet};

/// One note and where it is kept.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct NoteField {
    /// The shot or trip the note is written on (an id as text); what `set_note` edits.
    pub source: String,
    /// What it is written on: `shot A4 -> A5`, or `trip opening note`.
    pub on: String,
    /// The words.
    pub text: String,
}

/// A station's walls as the survey holds them (metres).
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct WallsOut {
    /// Left.
    pub left: Option<f64>,
    /// Right.
    pub right: Option<f64>,
    /// Up.
    pub up: Option<f64>,
    /// Down.
    pub down: Option<f64>,
    /// Open left.
    pub left_open: bool,
    /// Open right.
    pub right_open: bool,
    /// Open up.
    pub up_open: bool,
    /// Open down.
    pub down_open: bool,
    /// Near reading to the left: a ledge short of the full extent.
    pub left_near: Option<f64>,
    /// Near reading to the right: a ledge short of the full extent.
    pub right_near: Option<f64>,
    /// Near reading above: a ledge short of the full extent.
    pub up_near: Option<f64>,
    /// Near reading below: a ledge short of the full extent.
    pub down_near: Option<f64>,
    /// Where they are kept: `shot A4 -> A5` or `trip opening row`.
    pub on: String,
}

/// Everything the station tab shows.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct StationDetail {
    /// The station's id as text.
    pub id: String,
    /// Its label.
    pub label: String,
    /// Kinds of place it is (`lead`, `junction`, ...).
    pub kinds: Vec<&'static str>,
    /// Legs that touch it.
    pub degree: usize,
    /// Trips that surveyed it, by position (0 first).
    pub trips: Vec<usize>,
    /// Elevation in metres.
    pub z: Option<f64>,
    /// Why it is flagged, in words.
    pub flags: Vec<String>,
    /// An agreed benchmark.
    pub benchmark: bool,
    /// The walls, or `None` when no shot touches the station.
    pub walls: Option<WallsOut>,
    /// The notes written there.
    pub notes: Vec<NoteField>,
    /// The team's own note on the station (what the Note reads and writes when no survey note is written there).
    pub team_note: String,
    /// The team's mark: `open`, `assigned`, `pushed`, `closed`, `not a lead` (empty: none).
    pub status: String,
    /// Who has the lead.
    pub assigned: String,
    /// Where a fixed station is fixed (east, north, elevation; metres), when all three are set.
    pub fixed: Option<[f64; 3]>,
}

fn label_of(doc: &Document, id: Option<Id>) -> String {
    id.and_then(|i| doc.entity(i))
        .map(|e| e.text(Field::StationLabel))
        .unwrap_or_default()
}

fn describe_shot(doc: &Document, shot: Id) -> String {
    match doc.entity(shot) {
        Some(e) => format!(
            "shot {} -> {}",
            label_of(doc, e.reference(Field::ShotFrom)),
            label_of(doc, e.reference(Field::ShotTo))
        ),
        None => String::new(),
    }
}

/// The detail of one station, or `None` when there is no such station.
pub fn station_detail(doc: &Document, use_adjustment: bool, station: Id) -> Option<StationDetail> {
    let e = doc.entity(station)?;
    let sid = station.to_string();
    let row = station_rows(doc, use_adjustment, "")
        .into_iter()
        .find(|r| r.id == sid);
    let walls = walls_source(doc, station).map(|src| {
        let w: Walls = walls_at(doc, src);
        WallsOut {
            left: w.left,
            right: w.right,
            up: w.up,
            down: w.down,
            left_open: w.left_open,
            right_open: w.right_open,
            up_open: w.up_open,
            down_open: w.down_open,
            left_near: w.left_near,
            right_near: w.right_near,
            up_near: w.up_near,
            down_near: w.down_near,
            on: if src.trip {
                "trip opening row".to_string()
            } else {
                describe_shot(doc, src.entity)
            },
        }
    });
    let notes = note_sources(doc, station)
        .into_iter()
        .map(|(source, text)| NoteField {
            on: match doc.entity(source).map(|s| s.kind()) {
                Some(cave_doc::Kind::Trip) => "trip opening note".to_string(),
                _ => describe_shot(doc, source),
            },
            source: source.to_string(),
            text,
        })
        .collect();
    Some(StationDetail {
        id: sid,
        label: e.text(Field::StationLabel),
        kinds: row.as_ref().map(|r| r.kinds.clone()).unwrap_or_default(),
        degree: row.as_ref().map_or(0, |r| r.degree),
        trips: row.as_ref().map(|r| r.trips.clone()).unwrap_or_default(),
        z: row.as_ref().and_then(|r| r.z),
        flags: row.as_ref().map(|r| r.flags.clone()).unwrap_or_default(),
        benchmark: e.flag(Field::StationBenchmark),
        walls,
        notes,
        team_note: e.text(Field::StationTeamNote),
        status: e.text(Field::StationStatus),
        assigned: e.text(Field::StationAssigned),
        fixed: match (
            e.number(Field::StationFixedX),
            e.number(Field::StationFixedY),
            e.number(Field::StationFixedZ),
        ) {
            (Some(x), Some(y), Some(z)) => Some([x, y, z]),
            _ => None,
        },
    })
}

/// Everything the shot tab shows: a leg between stations, or a splay.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct ShotDetail {
    /// The shot's id as text.
    pub id: String,
    /// True for a splay (a wall hit aimed from a station).
    pub splay: bool,
    /// The station it starts at.
    pub from: String,
    /// The station it ends at (empty for a splay).
    pub to: String,
    /// Trip it was surveyed on, by position (0 first).
    pub trip: usize,
    /// The trip's name.
    pub trip_name: String,
    /// What was measured.
    pub distance: Option<f64>,
    /// Bearing.
    pub azimuth: Option<f64>,
    /// Inclination.
    pub inclination: Option<f64>,
    /// Back bearing.
    pub back_azimuth: Option<f64>,
    /// Back inclination.
    pub back_inclination: Option<f64>,
    /// Left out of the plotted map.
    pub exclude_from_plot: bool,
    /// Left out of everything.
    pub exclude_from_all: bool,
    /// Held as measured in the adjustment.
    pub no_adjust: bool,
    /// The note written on it.
    pub note: String,
    /// Why the survey cannot use it, in words (empty when it is used).
    pub problem: String,
    /// The trip it belongs to (an id as text; empty for none).
    pub trip_id: String,
    /// Left out of length totals.
    pub exclude_from_length: bool,
    /// The notes record no bearing for it (a plumbed pitch).
    pub azimuth_omitted: bool,
    /// The class the instrument gave it (`feature`, `ridge`, `generic`, `backsight`; empty for none).
    pub class: String,
    /// Its own declination (degrees), when it has one.
    pub declination: Option<f64>,
    /// The declination its bearing was reduced with: its own, else its trip's, else none.
    pub applied_declination: Option<f64>,
    /// Where a splay taken in a sweep sits in it.
    pub sweep: Option<SweepInfo>,
}

/// Where a splay taken in a sweep (an instrument's scan mode) sits in it.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct SweepInfo {
    /// The sweep, as `ShotSweep` holds it (its first shot's id).
    pub first: String,
    /// Its place in the sweep, 1 first, in survey order.
    pub index: usize,
    /// How many splays the sweep has.
    pub count: usize,
    /// The station it was taken at.
    pub at: String,
}

/// Every sweep's members in survey order, keyed by `ShotSweep` (one scan of the shots). Only sweeps whose key is in
/// `wanted` are collected.
fn sweep_members(doc: &Document, wanted: &HashSet<String>) -> HashMap<String, Vec<Id>> {
    let mut members: HashMap<String, Vec<(f64, Id)>> = HashMap::new();
    if wanted.is_empty() {
        return HashMap::new();
    }
    for id in doc.ids_of(cave_doc::Kind::Shot) {
        let Some(x) = doc.entity(id) else { continue };
        let key = x.text(Field::ShotSweep);
        if wanted.contains(&key) {
            let order = x.number(Field::ShotOrder).unwrap_or(f64::MAX);
            members.entry(key).or_default().push((order, id));
        }
    }
    members
        .into_iter()
        .map(|(k, mut v)| {
            v.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
            (k, v.into_iter().map(|m| m.1).collect())
        })
        .collect()
}

fn sweep_key(doc: &Document, shot: Id) -> Option<String> {
    let first = doc.entity(shot)?.text(Field::ShotSweep);
    (!first.is_empty()).then_some(first)
}

fn sweep_in(doc: &Document, shot: Id, members: &HashMap<String, Vec<Id>>) -> Option<SweepInfo> {
    let e = doc.entity(shot)?;
    let first = sweep_key(doc, shot)?;
    let list = members.get(&first).map(Vec::as_slice).unwrap_or(&[]);
    Some(SweepInfo {
        index: list.iter().position(|m| *m == shot).map_or(1, |i| i + 1),
        count: list.len(),
        at: label_of(doc, e.reference(Field::ShotFrom)),
        first,
    })
}

/// The details of several shots at once (a selection), in the order asked; `None` where there is no such shot. The
/// sweeps they belong to are gathered in one scan of the shots, not one per shot.
pub fn shot_details(doc: &Document, shots: &[Id]) -> Vec<Option<ShotDetail>> {
    let wanted: HashSet<String> = shots.iter().filter_map(|s| sweep_key(doc, *s)).collect();
    let members = sweep_members(doc, &wanted);
    shots
        .iter()
        .map(|s| detail_with(doc, *s, &members))
        .collect()
}

/// The detail of one shot, or `None` when there is no such shot.
pub fn shot_detail(doc: &Document, shot: Id) -> Option<ShotDetail> {
    let wanted: HashSet<String> = sweep_key(doc, shot).into_iter().collect();
    detail_with(doc, shot, &sweep_members(doc, &wanted))
}

fn detail_with(doc: &Document, shot: Id, members: &HashMap<String, Vec<Id>>) -> Option<ShotDetail> {
    let e = doc
        .entity(shot)
        .filter(|e| e.kind() == cave_doc::Kind::Shot)?;
    let now: ShotEdit = shot_now(doc, shot)?;
    let trip_ref = e.reference(Field::ShotTrip);
    let mut trips: Vec<(f64, Id)> = doc
        .ids_of(cave_doc::Kind::Trip)
        .into_iter()
        .map(|t| {
            (
                doc.entity(t)
                    .and_then(|x| x.number(Field::TripOrder))
                    .unwrap_or(f64::MAX),
                t,
            )
        })
        .collect();
    trips.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
    let trip = trip_ref
        .and_then(|r| trips.iter().position(|t| t.1 == r))
        .unwrap_or(0);
    let problem = if e.flag(Field::ShotExcludeFromAll) {
        "Left out of everything".to_string()
    } else if !e.flag(Field::ShotSplay)
        && (e.reference(Field::ShotFrom).is_none() || e.reference(Field::ShotTo).is_none())
    {
        "A station is missing".to_string()
    } else if e.number(Field::ShotDistance).is_none() {
        "No distance".to_string()
    } else if !e.flag(Field::ShotAzimuthOmitted)
        && e.number(Field::ShotAzimuth).is_none()
        && e.number(Field::ShotBackAzimuth).is_none()
    {
        "No bearing".to_string()
    } else {
        String::new()
    };
    Some(ShotDetail {
        id: shot.to_string(),
        splay: e.flag(Field::ShotSplay),
        from: label_of(doc, e.reference(Field::ShotFrom)),
        to: label_of(doc, e.reference(Field::ShotTo)),
        trip,
        trip_name: trip_ref
            .and_then(|t| doc.entity(t))
            .map(|t| t.text(Field::TripName))
            .unwrap_or_default(),
        distance: now.distance,
        azimuth: now.azimuth,
        inclination: now.inclination,
        back_azimuth: now.back_azimuth,
        back_inclination: now.back_inclination,
        exclude_from_plot: now.exclude_from_plot,
        exclude_from_all: now.exclude_from_all,
        no_adjust: now.no_adjust,
        note: e.text(Field::ShotNote),
        problem,
        trip_id: trip_ref.map(|t| t.to_string()).unwrap_or_default(),
        exclude_from_length: e.flag(Field::ShotExcludeFromLength),
        azimuth_omitted: e.flag(Field::ShotAzimuthOmitted),
        class: e.text(Field::ShotClass),
        declination: e.number(Field::ShotDeclination),
        applied_declination: e.number(Field::ShotDeclination).or_else(|| {
            trip_ref
                .and_then(|t| doc.entity(t))
                .and_then(|t| t.number(Field::TripDeclination))
        }),
        sweep: sweep_in(doc, shot, members),
    })
}
