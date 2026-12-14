//! Station photos: a photo is an entry in the cave (a stable id, the path of its picture in the package's `images/`
//! folder, the picture's size and SHA-256, and what the phone measured), tied to a station. The picture itself is never
//! in the cave file: a missing or changed picture is a status, not damage. Pure rules, no file or clock access.
//!
//! **Which station a photo is at follows the shared station rule** (`cave-survey`):
//! - a photo with `PhotoStation` is matched by that id only, never by a label;
//! - a photo with only `PhotoStationLabel` (taken before its station existed) is matched by that label, ignoring case
//!   and spaces, and the first station in survey order wins a tie;
//! - that match is derived each time and never written back, so the photo lands as soon as the station exists.
//!
//! Moving a photo sets `PhotoStation` and clears `PhotoStationLabel`. The heading people see is the stored magnetic
//! heading plus the declination at the station, worked out when shown; a missing heading stays missing (a pitch has no
//! bearing, and nothing may invent one).

use cave_doc::{Action, Document, Entity, Field, Kind, Value};
use cave_id::Id;
use cave_survey::{label_key, survey_order};
use serde::Serialize;
use std::collections::HashMap;

pub mod place;
pub mod settings;

pub use settings::{
    MIN_SPAN, heading_of, is_time, poster_of, set_heading_given, set_heading_turn, set_mute,
    set_poster, set_taken_at, set_tilt_given, set_tilt_turn, set_trim, set_trip, span_of, tilt_of,
    turn_heading, turn_tilt, wrap_turn,
};

/// The package folder photos are kept in (`cave-folder`'s `IMAGES`).
pub const FOLDER: &str = "images";
/// The largest picture kept, in bytes (the same as a scan page).
pub const MAX_BYTES: u64 = 25 * 1024 * 1024;
/// The picture types a photo may be, by extension (lower case).
pub const EXTENSIONS: [&str; 6] = ["jpg", "jpeg", "png", "heic", "heif", "webp"];
/// The video types a clip may be, by extension (lower case): what phone cameras record.
pub const VIDEO_EXTENSIONS: [&str; 2] = ["mp4", "mov"];
/// The largest clip kept, in bytes.
pub const MAX_CLIP_BYTES: u64 = 100 * 1024 * 1024;
/// The longest clip kept, in seconds (the phone apps' recorder stops itself there).
pub const MAX_CLIP_SECONDS: f64 = 30.0;
/// How far over [`MAX_CLIP_SECONDS`] a clip may read: a recorder's own stop rounds a little over.
const CLIP_SLACK: f64 = 0.5;
/// A heading is kept only while the camera points within this many degrees of level: straight up or down has no bearing.
pub const MAX_TILT_FOR_HEADING: f64 = 80.0;

/// True for a clip's extension (`mp4`, `mov`, any case).
pub fn is_clip_ext(ext: &str) -> bool {
    VIDEO_EXTENSIONS.contains(&ext.to_ascii_lowercase().as_str())
}

/// Why a photo edit was refused.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PhotoError {
    /// The file is not one of [`EXTENSIONS`] or [`VIDEO_EXTENSIONS`].
    BadType,
    /// The file is larger than [`MAX_BYTES`] (a still) or [`MAX_CLIP_BYTES`] (a clip).
    TooBig,
    /// A clip longer than [`MAX_CLIP_SECONDS`].
    TooLong,
    /// A clip without its length, or a still with one.
    BadLength,
    /// The SHA-256 is not 64 lower-case hex characters.
    BadSha,
    /// Neither a station nor a station label was given.
    NoStation,
    /// No such station in the cave.
    NotAStation,
    /// No such photo in the cave.
    NotAPhoto,
    /// No such trip in the cave.
    NotATrip,
    /// The photo is not a clip (only a clip with depth takes measurements).
    NotAClip,
    /// No such measurement.
    NotAMeasure,
    /// A measurement outside its clip's time, or with a pick that is not a number.
    BadMeasure,
    /// A correction of a heading or tilt the photo has no reading of (that would invent one).
    NoReading,
    /// A heading or tilt typed as given for a photo that has a reading (it takes a correction instead).
    HasReading,
    /// A time that is not ISO 8601 as the app writes it.
    BadTime,
    /// A trim span shorter than [`MIN_SPAN`].
    BadTrim,
    /// A trim whose In is after its Out.
    TrimOrder,
    /// A measurement at a time outside the clip's trim span.
    OutsideSpan,
    /// A turn that is not a number.
    BadAngle,
}

impl std::fmt::Display for PhotoError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            PhotoError::BadType => {
                "that is not a photo or a clip (JPEG, PNG, HEIC, WebP, MP4 or MOV)"
            }
            PhotoError::TooBig => {
                "the file is too large (a photo up to 25 MB, a clip up to 100 MB)"
            }
            PhotoError::TooLong => "the clip is over 30 seconds",
            PhotoError::BadLength => "a clip needs its length, and a photo has none",
            PhotoError::BadSha => "the photo's fingerprint is not valid",
            PhotoError::NoStation => "a photo needs a station",
            PhotoError::NotAStation => "no such station",
            PhotoError::NotAPhoto => "no such photo",
            PhotoError::NotATrip => "no such trip",
            PhotoError::NotAClip => "only a clip takes measurements",
            PhotoError::NotAMeasure => "no such measurement",
            PhotoError::BadMeasure => "that measurement is outside the clip",
            PhotoError::NoReading => "it has no reading to correct: press Type one… first",
            PhotoError::HasReading => "it has a reading: a typed value corrects it",
            PhotoError::BadTime => "not a date and time",
            PhotoError::BadTrim => "the trimmed clip must last at least a tenth of a second",
            PhotoError::TrimOrder => "the trim's In is after its Out",
            PhotoError::OutsideSpan => "that time is outside the clip's trimmed part",
            PhotoError::BadAngle => "not a number of degrees",
        })
    }
}

impl std::error::Error for PhotoError {}

/// The photo or clip extension a file name or path ends in, lower case (`IMG_1.HEIC` gives `heic`); `None` for any other file.
pub fn extension_of(name: &str) -> Option<String> {
    let ext = name.rsplit_once('.')?.1.to_ascii_lowercase();
    (EXTENSIONS.contains(&ext.as_str()) || is_clip_ext(&ext)).then_some(ext)
}

/// Where a photo's picture is, relative to the package folder: `images/<photo id>.<ext>`.
pub fn path_of(photo: Id, ext: &str) -> String {
    format!("{FOLDER}/{photo}.{}", ext.to_ascii_lowercase())
}

/// What is known about a photo when it is added.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct NewPhoto {
    /// The picture's extension (`jpg`, `heic`, ...).
    pub ext: String,
    /// SHA-256 of the picture, lower-case hex.
    pub sha: String,
    /// Its size in bytes.
    pub size: u64,
    /// The station it is tied to, when the cave has it.
    pub station: Option<Id>,
    /// The station's label as typed, kept only when `station` is `None` (taken before the station existed).
    pub label: String,
    /// The trip it was taken on, when known.
    pub trip: Option<Id>,
    /// The caption (may be empty).
    pub caption: String,
    /// Degrees magnetic, as measured.
    pub heading: Option<f64>,
    /// Degrees above (+) or below (-) level.
    pub tilt: Option<f64>,
    /// When it was taken (ISO 8601); display only.
    pub taken_at: String,
    /// A clip's length in seconds; `None` for a still.
    pub seconds: Option<f64>,
}

fn station_entity(doc: &Document, s: Id) -> Result<&Entity, PhotoError> {
    doc.entity(s)
        .filter(|e| e.kind() == Kind::Station)
        .ok_or(PhotoError::NotAStation)
}

fn photo_entity(doc: &Document, p: Id) -> Result<&Entity, PhotoError> {
    doc.entity(p)
        .filter(|e| e.kind() == Kind::Photo)
        .ok_or(PhotoError::NotAPhoto)
}

fn set(id: Id, field: Field, value: Value) -> Action {
    Action::Set { id, field, value }
}

/// Where a retaken picture goes: `images/<photo id>-<first 8 hex of its SHA-256>.<ext>`, so the picture it replaces stays
/// in the package and an undo of the retake brings it back.
pub fn retake_path(photo: Id, sha: &str, ext: &str) -> String {
    let mark: String = sha.chars().take(8).collect();
    format!("{FOLDER}/{photo}-{mark}.{}", ext.to_ascii_lowercase())
}

/// The file's extension (lower case) when its type, size, length (a clip's) and SHA-256 are acceptable.
fn check_picture(p: &NewPhoto) -> Result<String, PhotoError> {
    let ext = p.ext.to_ascii_lowercase();
    let clip = is_clip_ext(&ext);
    if !clip && !EXTENSIONS.contains(&ext.as_str()) {
        return Err(PhotoError::BadType);
    }
    if p.size > if clip { MAX_CLIP_BYTES } else { MAX_BYTES } {
        return Err(PhotoError::TooBig);
    }
    match (clip, p.seconds) {
        (true, Some(s)) if s.is_finite() && s > 0.0 => {
            if s > MAX_CLIP_SECONDS + CLIP_SLACK {
                return Err(PhotoError::TooLong);
            }
        }
        (false, None) => {}
        _ => return Err(PhotoError::BadLength),
    }
    if p.sha.len() != 64
        || !p
            .sha
            .chars()
            .all(|c| c.is_ascii_digit() || ('a'..='f').contains(&c))
    {
        return Err(PhotoError::BadSha);
    }
    Ok(ext)
}

/// Heading and tilt as kept: finite, tilt within ±90°, heading 0 to 360 and none beyond [`MAX_TILT_FOR_HEADING`].
fn aim(p: &NewPhoto) -> (Option<f64>, Option<f64>) {
    let tilt = p
        .tilt
        .filter(|t| t.is_finite())
        .map(|t| t.clamp(-90.0, 90.0));
    let heading = p
        .heading
        .filter(|h| h.is_finite() && tilt.is_none_or(|t| t.abs() <= MAX_TILT_FOR_HEADING))
        .map(|h| h.rem_euclid(360.0));
    (heading, tilt)
}

/// The actions that replace a photo's picture (Retake): the same photo, station and caption, with the new picture's
/// path ([`retake_path`]), identity, time and the camera's aim. Checked like [`add`]. The photo's trip is kept. A
/// clip's saved measurements are removed in the same edit: their picks were on the old picture (an undo brings both
/// back together).
pub fn retake(doc: &Document, photo: Id, p: &NewPhoto) -> Result<Vec<Action>, PhotoError> {
    photo_entity(doc, photo)?;
    let ext = check_picture(p)?;
    let (heading, tilt) = aim(p);
    let taken: String = p.taken_at.chars().take(40).collect();
    let stale: Vec<Id> = measures_of(doc, photo)
        .iter()
        .filter_map(|m| m.id.parse().ok())
        .collect();
    let mut out = remove_measures(doc, &stale)?;
    out.extend([
        set(
            photo,
            Field::PhotoPath,
            Value::Text(retake_path(photo, &p.sha, &ext)),
        ),
        set(photo, Field::PhotoSha, Value::Text(p.sha.clone())),
        set(photo, Field::PhotoSize, Value::Number(Some(p.size as f64))),
        set(photo, Field::PhotoHeading, Value::Number(heading)),
        set(photo, Field::PhotoTilt, Value::Number(tilt)),
        set(photo, Field::PhotoTakenAt, Value::Text(taken)),
        set(photo, Field::PhotoSeconds, Value::Number(p.seconds)),
    ]);
    // the trim, poster and corrections were for the old picture's time and readings (mute, a preference, stays)
    let e = photo_entity(doc, photo)?;
    for f in [
        Field::PhotoTrimIn,
        Field::PhotoTrimOut,
        Field::PhotoPoster,
        Field::PhotoHeadingTurn,
        Field::PhotoTiltTurn,
        Field::PhotoHeadingGiven,
        Field::PhotoTiltGiven,
    ] {
        if e.number(f).is_some() {
            out.push(set(photo, f, Value::Number(None)));
        }
    }
    Ok(out)
}

/// The actions that add the photo `photo` (an id from the app's id source): its object, the path of its picture, the
/// picture's identity, its station (by id, or by the typed label while the cave lacks it) and what the phone measured.
/// A tilt beyond [`MAX_TILT_FOR_HEADING`] keeps no heading.
pub fn add(doc: &Document, photo: Id, p: &NewPhoto) -> Result<Vec<Action>, PhotoError> {
    let ext = check_picture(p)?;
    if let Some(s) = p.station {
        station_entity(doc, s)?;
    }
    if let Some(trip) = p.trip {
        doc.entity(trip)
            .filter(|e| e.kind() == Kind::Trip)
            .ok_or(PhotoError::NotATrip)?;
    }
    let label = p.label.trim();
    if p.station.is_none() && label.is_empty() {
        return Err(PhotoError::NoStation);
    }
    let (heading, tilt) = aim(p);
    let mut out = vec![
        Action::Create {
            id: photo,
            kind: Kind::Photo,
        },
        set(photo, Field::PhotoPath, Value::Text(path_of(photo, &ext))),
        set(photo, Field::PhotoSha, Value::Text(p.sha.clone())),
        set(photo, Field::PhotoSize, Value::Number(Some(p.size as f64))),
    ];
    match p.station {
        Some(s) => out.push(set(photo, Field::PhotoStation, Value::Ref(Some(s)))),
        None => out.push(set(
            photo,
            Field::PhotoStationLabel,
            Value::Text(label.into()),
        )),
    }
    if p.trip.is_some() {
        out.push(set(photo, Field::PhotoTrip, Value::Ref(p.trip)));
    }
    if p.seconds.is_some() {
        out.push(set(photo, Field::PhotoSeconds, Value::Number(p.seconds)));
    }
    if !p.caption.trim().is_empty() {
        out.push(set(
            photo,
            Field::PhotoCaption,
            Value::Text(p.caption.trim().into()),
        ));
    }
    if heading.is_some() {
        out.push(set(photo, Field::PhotoHeading, Value::Number(heading)));
    }
    if tilt.is_some() {
        out.push(set(photo, Field::PhotoTilt, Value::Number(tilt)));
    }
    if !p.taken_at.is_empty() {
        let taken: String = p.taken_at.chars().take(40).collect();
        out.push(set(photo, Field::PhotoTakenAt, Value::Text(taken)));
    }
    Ok(out)
}

/// Moves photos to a station: each gets `PhotoStation` and loses any waiting label. A photo already there is left.
pub fn move_to(doc: &Document, photos: &[Id], station: Id) -> Result<Vec<Action>, PhotoError> {
    station_entity(doc, station)?;
    let mut out = Vec::new();
    for &p in photos {
        let e = photo_entity(doc, p)?;
        if e.reference(Field::PhotoStation) != Some(station) {
            out.push(set(p, Field::PhotoStation, Value::Ref(Some(station))));
        }
        if !e.text(Field::PhotoStationLabel).is_empty() {
            out.push(set(p, Field::PhotoStationLabel, Value::Text(String::new())));
        }
        if !e.flag(Field::PhotoStationChosen) {
            out.push(set(p, Field::PhotoStationChosen, Value::Flag(true))); // a person's choice: cards never overrule it
        }
    }
    Ok(out)
}

/// Sets a photo's caption (trimmed); nothing when it is already that.
pub fn set_caption(doc: &Document, photo: Id, text: &str) -> Result<Vec<Action>, PhotoError> {
    let e = photo_entity(doc, photo)?;
    let text = text.trim();
    Ok(if e.text(Field::PhotoCaption) == text {
        Vec::new()
    } else {
        vec![set(photo, Field::PhotoCaption, Value::Text(text.into()))]
    })
}

/// Takes photos out of the cave (their pictures stay in the package, so an undo brings them back whole).
pub fn remove(doc: &Document, photos: &[Id]) -> Result<Vec<Action>, PhotoError> {
    photos
        .iter()
        .map(|&p| {
            photo_entity(doc, p)?;
            Ok(Action::Remove {
                id: p,
                kind: Kind::Photo,
            })
        })
        .collect()
}

/// A saved measurement as the app lists it. The distance is never stored: the app works it out from the depth file.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct MeasureInfo {
    /// Its id.
    pub id: String,
    /// The clip it is on.
    pub photo: String,
    /// Seconds into the clip.
    pub at: f64,
    /// The first pick, clip pixels.
    pub a: [f64; 2],
    /// The second pick, or `None` for a distance from the camera.
    pub b: Option<[f64; 2]>,
    /// The person's words for it.
    pub label: String,
    /// Its time is inside the clip's trim span ([`span_of`]). One saved before a trim, or on another device while this
    /// one trimmed, can fall outside: it is kept (widening the span brings it back) but not shown on the clip.
    pub in_span: bool,
}

/// How far a measurement's time may sit past an end of the trim span, seconds: a frame's time against a rounded end.
const SPAN_SLACK: f64 = 0.01;

/// True when `at` seconds is inside `span` (with [`SPAN_SLACK`]).
fn in_span(span: Option<[f64; 2]>, at: f64) -> bool {
    span.is_none_or(|[a, b]| at >= a - SPAN_SLACK && at <= b + SPAN_SLACK)
}

fn measure_entity(doc: &Document, m: Id) -> Result<&Entity, PhotoError> {
    doc.entity(m)
        .filter(|e| e.kind() == Kind::ClipMeasure)
        .ok_or(PhotoError::NotAMeasure)
}

/// The actions that save a measurement `id` on the clip `photo`: the time and the one or two picks (clip pixels),
/// with the person's words for it. The distance is derived from the depth file, never stored. A time outside the
/// clip's trim span is refused ([`PhotoError::OutsideSpan`]): measuring uses the span.
pub fn add_measure(
    doc: &Document,
    id: Id,
    photo: Id,
    at: f64,
    a: cave_geom::Point,
    b: Option<cave_geom::Point>,
    label: &str,
) -> Result<Vec<Action>, PhotoError> {
    let clip = photo_entity(doc, photo)?;
    let seconds = clip
        .number(Field::PhotoSeconds)
        .ok_or(PhotoError::NotAClip)?;
    let finite = |p: &cave_geom::Point| p.x.is_finite() && p.y.is_finite();
    if !at.is_finite()
        || at < 0.0
        || at > seconds + CLIP_SLACK
        || !finite(&a)
        || b.as_ref().is_some_and(|p| !finite(p))
    {
        return Err(PhotoError::BadMeasure);
    }
    if !in_span(span_of(clip), at) {
        return Err(PhotoError::OutsideSpan);
    }
    Ok(vec![
        Action::Create {
            id,
            kind: Kind::ClipMeasure,
        },
        set(id, Field::MeasurePhoto, Value::Ref(Some(photo))),
        set(id, Field::MeasureAt, Value::Number(Some(at))),
        set(id, Field::MeasureA, Value::Point(Some(a))),
        set(id, Field::MeasureB, Value::Point(b)),
        set(id, Field::MeasureLabel, Value::Text(label.trim().into())),
    ])
}

/// Sets a measurement's words (trimmed); nothing when unchanged.
pub fn set_measure_label(doc: &Document, id: Id, label: &str) -> Result<Vec<Action>, PhotoError> {
    let e = measure_entity(doc, id)?;
    let label = label.trim();
    Ok(if e.text(Field::MeasureLabel) == label {
        Vec::new()
    } else {
        vec![set(id, Field::MeasureLabel, Value::Text(label.into()))]
    })
}

/// Takes measurements out of the cave.
pub fn remove_measures(doc: &Document, ids: &[Id]) -> Result<Vec<Action>, PhotoError> {
    ids.iter()
        .map(|&m| {
            measure_entity(doc, m)?;
            Ok(Action::Remove {
                id: m,
                kind: Kind::ClipMeasure,
            })
        })
        .collect()
}

/// A clip's saved measurements, by time (none when the clip itself is gone).
pub fn measures_of(doc: &Document, photo: Id) -> Vec<MeasureInfo> {
    let Ok(clip) = photo_entity(doc, photo) else {
        return Vec::new();
    };
    let span = span_of(clip);
    let xy = |p: Option<cave_geom::Point>| p.map(|p| [p.x, p.y]);
    let mut v: Vec<MeasureInfo> = doc
        .ids_of(Kind::ClipMeasure)
        .into_iter()
        .filter_map(|m| {
            let e = doc.entity(m)?;
            (e.reference(Field::MeasurePhoto) == Some(photo)).then(|| MeasureInfo {
                id: m.to_string(),
                photo: photo.to_string(),
                in_span: in_span(span, e.number(Field::MeasureAt).unwrap_or(0.0)),
                at: e.number(Field::MeasureAt).unwrap_or(0.0),
                a: xy(e.point(Field::MeasureA)).unwrap_or([0.0, 0.0]),
                b: xy(e.point(Field::MeasureB)),
                label: e.text(Field::MeasureLabel),
            })
        })
        .collect();
    v.sort_by(|a, b| a.at.total_cmp(&b.at).then_with(|| a.id.cmp(&b.id)));
    v
}

/// The first leg (by `ShotOrder`, then id) arriving at a station, else the first leaving it. Splays are not legs.
fn first_leg(doc: &Document, station: Id) -> Option<Id> {
    let legs: Vec<(f64, Id, bool)> = doc
        .ids_of(Kind::Shot)
        .into_iter()
        .filter_map(|id| {
            let e = doc.entity(id)?;
            if e.flag(Field::ShotSplay) {
                return None;
            }
            let arrives = e.reference(Field::ShotTo) == Some(station);
            let leaves = e.reference(Field::ShotFrom) == Some(station);
            (arrives || leaves)
                .then(|| (e.number(Field::ShotOrder).unwrap_or(f64::MAX), id, arrives))
        })
        .collect();
    let first = |arriving: bool| {
        legs.iter()
            .filter(|l| l.2 == arriving)
            .min_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)))
            .map(|l| l.1)
    };
    first(true).or_else(|| first(false))
}

/// The trip that reached a station: the trip of its [first leg](first_leg). What a photo added on the desktop is tied to.
pub fn trip_at(doc: &Document, station: Id) -> Option<Id> {
    doc.entity(first_leg(doc, station)?)?
        .reference(Field::ShotTrip)
}

/// The declination at a station: of its first leg (by `ShotOrder`, then id, arriving before leaving); the leg's own
/// `ShotDeclination` when it has one, else its trip's. `None` when nothing says.
pub fn declination_at(doc: &Document, station: Id) -> Option<f64> {
    let leg = doc.entity(first_leg(doc, station)?)?;
    if let Some(d) = leg.number(Field::ShotDeclination) {
        return Some(d);
    }
    doc.entity(leg.reference(Field::ShotTrip)?)?
        .number(Field::TripDeclination)
}

/// The heading people see: magnetic plus declination, 0 to 360. A missing heading stays missing.
pub fn display_heading(magnetic: Option<f64>, declination: Option<f64>) -> Option<f64> {
    magnetic.map(|h| (h + declination.unwrap_or(0.0)).rem_euclid(360.0))
}

/// Which way a photo looks in the three views (spec "Direction in the views"). Angles are degrees; the Profile's is
/// counter-clockwise from "forward along the profile", the Cross Section's vector is (across to the right, up).
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct ViewDirection {
    /// The Map: the true heading, or `None`.
    pub map: Option<f64>,
    /// The Profile: the angle in its plane (tilt only, ±90, when the forward part is not known), or `None`.
    pub profile: Option<f64>,
    /// How much of the view lies in the Profile's plane (0 to 1): the line's length.
    pub profile_len: f64,
    /// The Cross Section: `[across, up]`, or `None`.
    pub section: Option<[f64; 2]>,
    /// How much it looks down the passage (+1) or back toward the viewer (−1); `None` when not known.
    pub along: Option<f64>,
}

/// Projects a true heading `h` and tilt `t` into the three views, with `passage` the passage's true bearing at the
/// station. Profile angle `atan2(sin t, cos t·cos(h−P))`, Cross Section `(cos t·sin(h−P), sin t)`, along
/// `cos t·cos(h−P)`. Without a heading or a passage bearing (a pitch has none) only the tilt is shown there: nothing
/// invents a bearing.
pub fn view_direction(
    heading: Option<f64>,
    tilt: Option<f64>,
    passage: Option<f64>,
) -> ViewDirection {
    let t = tilt.map(f64::to_radians);
    match (heading, passage) {
        (Some(h), Some(p)) => {
            let t = t.unwrap_or(0.0);
            let dh = (h - p).to_radians();
            let fwd = t.cos() * dh.cos();
            ViewDirection {
                map: Some(h),
                profile: Some(t.sin().atan2(fwd).to_degrees()),
                profile_len: fwd.hypot(t.sin()),
                section: Some([t.cos() * dh.sin(), t.sin()]),
                along: Some(fwd),
            }
        }
        _ => ViewDirection {
            map: heading,
            profile: t.map(|t| if t >= 0.0 { 90.0 } else { -90.0 }),
            profile_len: t.map_or(0.0, |t| t.sin().abs()),
            section: t.map(|t| [0.0, t.sin()]),
            along: None,
        },
    }
}

/// The true bearing (degrees, 0 to 360) of a plan direction `[east, north]`, or `None` for a zero vector.
pub fn bearing_of(along: [f64; 2]) -> Option<f64> {
    (along[0].hypot(along[1]) > 1e-9)
        .then(|| along[0].atan2(along[1]).to_degrees().rem_euclid(360.0))
}

/// [`view_direction`] for a Profile band: its "forward" is the way the band runs at the station (`along`, the plan
/// direction in which the band's distance grows, `cave_scene::BandAxis::along`), which may be against the first leg.
/// The Map, Cross Section and `along` parts keep the passage bearing. The pitch rule holds: without a passage bearing
/// (`passage` is `None`) the Profile shows the tilt only, whatever the band says.
pub fn view_direction_on_band(
    heading: Option<f64>,
    tilt: Option<f64>,
    passage: Option<f64>,
    along: Option<[f64; 2]>,
) -> ViewDirection {
    let mut v = view_direction(heading, tilt, passage);
    if let (Some(_), Some(band)) = (passage, along.and_then(bearing_of)) {
        let p = view_direction(heading, tilt, Some(band));
        v.profile = p.profile;
        v.profile_len = p.profile_len;
    }
    v
}

/// The passage's true bearing at a station: its first leg's azimuth plus the declination there. `None` for a pitch
/// (inclination steeper than 80°), an omitted azimuth or no leg: a pitch has no bearing.
pub fn passage_bearing(doc: &Document, station: Id) -> Option<f64> {
    let e = doc.entity(first_leg(doc, station)?)?;
    if e.flag(Field::ShotAzimuthOmitted)
        || e.number(Field::ShotInclination)
            .is_some_and(|i| i.abs() > 80.0)
    {
        return None;
    }
    let az = e.number(Field::ShotAzimuth)?;
    Some((az + declination_at(doc, station).unwrap_or(0.0)).rem_euclid(360.0))
}

/// What the app shows about one photo.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct PhotoInfo {
    /// The photo's id.
    pub id: String,
    /// Where the picture is in the package: `images/<id>.<ext>`.
    pub path: String,
    /// The station it is at, or `None` while it waits (or its station is gone).
    pub station: Option<String>,
    /// That station's label, or the label it waits for.
    pub station_label: String,
    /// No station yet.
    pub waiting: bool,
    /// The caption.
    pub caption: String,
    /// Degrees magnetic as measured.
    pub heading: Option<f64>,
    /// The heading shown: with the declination at its station.
    pub shown_heading: Option<f64>,
    /// The declination added for the heading shown: its trip's (`PhotoTrip`) when that trip has one, else the one at its
    /// station (`None`: none known; the heading is shown as measured).
    pub declination: Option<f64>,
    /// The trip it was taken on, or `None`.
    pub trip: Option<String>,
    /// Who took it (`PhotoBy`, as the caver it stands for now: crates/cave-team `photo_by`), or `None`.
    pub by: Option<String>,
    /// Their name, or empty.
    pub by_name: String,
    /// Degrees above (+) or below (-) level.
    pub tilt: Option<f64>,
    /// When it was taken (display only).
    pub taken_at: String,
    /// A clip's length in seconds; `None` for a still.
    pub seconds: Option<f64>,
    /// SHA-256 of the picture when it was added.
    pub sha: String,
    /// Its size in bytes when it was added.
    pub size: u64,
    /// A person's correction of the measured heading, degrees (0: none).
    pub heading_turn: f64,
    /// The heading a person typed for a photo with no reading, degrees magnetic, or `None`.
    pub heading_given: Option<f64>,
    /// A person's correction of the measured tilt, degrees (0: none).
    pub tilt_turn: f64,
    /// The tilt a person typed for a photo with no reading, or `None`.
    pub tilt_given: Option<f64>,
    /// The tilt shown: the reading with its correction, or the one typed ([`tilt_of`]).
    pub shown_tilt: Option<f64>,
    /// A clip's trim start as set, seconds (`None`: its start).
    pub trim_in: Option<f64>,
    /// A clip's trim end as set, seconds (`None`: its end).
    pub trim_out: Option<f64>,
    /// A clip's poster frame as set, seconds (`None`: the middle of the span).
    pub poster: Option<f64>,
    /// The part of a clip that plays, `[in, out]` seconds ([`span_of`]); `None` for a still.
    pub span: Option<[f64; 2]>,
    /// The poster frame shown ([`poster_of`]); `None` for a still.
    pub poster_at: Option<f64>,
    /// The clip plays without sound.
    pub mute: bool,
}

/// Answers "which station is this photo at" for a cave, with the survey order worked out once.
pub struct Resolver<'a> {
    doc: &'a Document,
    order: Vec<(Id, String)>,
}

impl<'a> Resolver<'a> {
    /// For this cave as it is now.
    pub fn new(doc: &'a Document) -> Self {
        Resolver {
            doc,
            order: survey_order(doc),
        }
    }

    /// The station a label names now: the first in survey order whose label matches, ignoring case and spaces.
    pub fn by_label(&self, label: &str) -> Option<Id> {
        let want = label_key(label);
        if want.is_empty() {
            return None;
        }
        self.order
            .iter()
            .find(|(_, l)| label_key(l) == want)
            .map(|(s, _)| *s)
    }

    /// The station a photo is at: its `PhotoStation` when that station is in the cave (by id only), else the station its
    /// waiting label names. `None` while it waits.
    pub fn station_of(&self, photo: Id) -> Option<Id> {
        let e = photo_entity(self.doc, photo).ok()?;
        match e.reference(Field::PhotoStation) {
            Some(s) => station_entity(self.doc, s).ok().map(|_| s),
            None => self.by_label(&e.text(Field::PhotoStationLabel)),
        }
    }

    /// The photos at a station, by id (wall-clock time never orders anything: `PhotoTakenAt` is display only).
    pub fn photos_at(&self, station: Id) -> Vec<Id> {
        let mut v: Vec<Id> = self
            .doc
            .ids_of(Kind::Photo)
            .into_iter()
            .filter(|p| self.station_of(*p) == Some(station))
            .collect();
        v.sort();
        v
    }

    /// Photos with no station: waiting for one, or whose station is gone.
    pub fn unplaced(&self) -> Vec<Id> {
        self.doc
            .ids_of(Kind::Photo)
            .into_iter()
            .filter(|p| self.station_of(*p).is_none())
            .collect()
    }

    /// What the app shows about a photo, or `None` when it is not a photo of this cave.
    pub fn info(&self, photo: Id) -> Option<PhotoInfo> {
        let e = photo_entity(self.doc, photo).ok()?;
        let station = self.station_of(photo);
        let heading = e.number(Field::PhotoHeading);
        let station_label = match station {
            Some(s) => self
                .doc
                .entity(s)
                .map(|st| st.text(Field::StationLabel))
                .unwrap_or_default(),
            None => e.text(Field::PhotoStationLabel),
        };
        // the trip it was taken on says first (its own declination); else the station's
        let declination = e
            .reference(Field::PhotoTrip)
            .and_then(|t| self.doc.entity(t))
            .and_then(|t| t.number(Field::TripDeclination))
            .or_else(|| station.and_then(|s| declination_at(self.doc, s)));
        let by = cave_team::photo_by(self.doc, photo);
        Some(PhotoInfo {
            id: photo.to_string(),
            path: e.text(Field::PhotoPath),
            station: station.map(|s| s.to_string()),
            station_label,
            waiting: station.is_none(),
            caption: e.text(Field::PhotoCaption),
            heading,
            shown_heading: display_heading(heading_of(e), declination),
            declination,
            trip: e.reference(Field::PhotoTrip).map(|t| t.to_string()),
            by: by.map(|c| c.to_string()),
            by_name: by
                .and_then(|c| self.doc.entity(c))
                .map(|c| c.text(Field::CaverName))
                .unwrap_or_default(),
            tilt: e.number(Field::PhotoTilt),
            taken_at: e.text(Field::PhotoTakenAt),
            seconds: e.number(Field::PhotoSeconds),
            sha: e.text(Field::PhotoSha),
            size: e.number(Field::PhotoSize).unwrap_or(0.0) as u64,
            heading_turn: e.number(Field::PhotoHeadingTurn).unwrap_or(0.0),
            heading_given: e.number(Field::PhotoHeadingGiven),
            tilt_turn: e.number(Field::PhotoTiltTurn).unwrap_or(0.0),
            tilt_given: e.number(Field::PhotoTiltGiven),
            shown_tilt: tilt_of(e),
            trim_in: e.number(Field::PhotoTrimIn),
            trim_out: e.number(Field::PhotoTrimOut),
            poster: e.number(Field::PhotoPoster),
            span: span_of(e),
            poster_at: poster_of(e),
            mute: e.flag(Field::PhotoMute),
        })
    }

    /// Every photo of the cave: by station in survey order (by id at each), then the ones with no station. The time a
    /// photo was taken never orders it (a phone's clock is display metadata).
    pub fn list(&self) -> Vec<PhotoInfo> {
        let seq: HashMap<String, usize> = self
            .order
            .iter()
            .enumerate()
            .map(|(i, (s, _))| (s.to_string(), i))
            .collect();
        let rank = |p: &PhotoInfo| {
            p.station
                .as_ref()
                .and_then(|s| seq.get(s).copied())
                .unwrap_or(usize::MAX)
        };
        let mut v: Vec<PhotoInfo> = self
            .doc
            .ids_of(Kind::Photo)
            .into_iter()
            .filter_map(|p| self.info(p))
            .collect();
        v.sort_by(|a, b| rank(a).cmp(&rank(b)).then_with(|| a.id.cmp(&b.id)));
        v
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_photo_names_who_took_it() {
        use cave_doc::{Action, ActorId, Document, Field, Kind, Value};
        let mut doc = Document::new(ActorId(1));
        let (photo, trip) = (
            cave_id::Id::from_name("test-photo-by"),
            cave_id::Id::from_name("test-trip-by"),
        );
        doc.edit(vec![
            Action::Create {
                id: trip,
                kind: Kind::Trip,
            },
            Action::Create {
                id: photo,
                kind: Kind::Photo,
            },
            Action::Set {
                id: photo,
                field: Field::PhotoPath,
                value: Value::Text("images/x.jpg".into()),
            },
        ])
        .unwrap();
        let a = cave_team::add_member(&doc, trip, "Ana Ruiz").unwrap();
        doc.edit(a).unwrap();
        let ana = cave_team::caver_id("Ana Ruiz").unwrap();
        let a = cave_team::set_photo_by(&doc, &[photo], Some(ana)).unwrap();
        doc.edit(a).unwrap();
        let info = crate::Resolver::new(&doc).info(photo).unwrap();
        assert_eq!(
            (info.by, info.by_name.as_str()),
            (Some(ana.to_string()), "Ana Ruiz")
        );
    }

    use super::*;
    use cave_doc::{Action, ActorId, Document, Field, Kind, Value};
    use cave_id::Id;
    use cave_survey::survey_order;

    fn cave() -> Document {
        let path = format!(
            "{}/../cave-survey/tests/golden/PlumblinePit.json",
            env!("CARGO_MANIFEST_DIR")
        );
        cave_fixture::from_shot_list(&std::fs::read_to_string(path).unwrap(), ActorId(1)).unwrap()
    }

    /// Applies actions as one edit (nothing when there are none).
    macro_rules! go {
        ($doc:ident, $actions:expr $(,)?) => {{
            let actions: Vec<Action> = $actions;
            if !actions.is_empty() {
                $doc.edit(actions).unwrap();
            }
        }};
    }

    fn station(doc: &Document, label: &str) -> Id {
        survey_order(doc)
            .into_iter()
            .find(|(_, l)| l == label)
            .unwrap()
            .0
    }

    fn at(station: Option<Id>, label: &str) -> NewPhoto {
        NewPhoto {
            ext: "jpg".into(),
            sha: "ab".repeat(32),
            size: 1000,
            station,
            label: label.into(),
            ..NewPhoto::default()
        }
    }

    fn close(a: Option<f64>, b: f64) -> bool {
        a.is_some_and(|a| (a - b).abs() < 1e-9)
    }

    #[test]
    fn the_projection_into_the_three_views() {
        // looking down the passage, level: straight ahead in the Profile, away (⊗) in the Cross Section
        let d = view_direction(Some(40.0), Some(0.0), Some(40.0));
        assert!(close(d.map, 40.0) && close(d.profile, 0.0) && (d.profile_len - 1.0).abs() < 1e-9);
        assert!(
            close(d.along, 1.0)
                && d.section
                    .is_some_and(|s| s[0].abs() < 1e-9 && s[1].abs() < 1e-9)
        );
        // looking back up the passage: 180° in the Profile, toward the viewer (⊙)
        let d = view_direction(Some(220.0), Some(0.0), Some(40.0));
        assert!(close(d.profile, 180.0) && close(d.along, -1.0));
        // looking across to the right, tilted up 30°: across in the Cross Section, straight up in the Profile's plane
        let d = view_direction(Some(130.0), Some(30.0), Some(40.0));
        let s = d.section.unwrap();
        assert!(
            (s[0] - 30f64.to_radians().cos()).abs() < 1e-9
                && (s[1] - 0.5).abs() < 1e-9
                && close(d.along, 0.0)
        );
        assert!(
            close(d.profile, 90.0),
            "the forward part is zero: the Profile sees only the tilt"
        );
        // tilted up 30° down the passage
        assert!(close(
            view_direction(Some(40.0), Some(30.0), Some(40.0)).profile,
            30.0
        ));
    }

    #[test]
    fn the_profile_projects_along_the_band_whichever_way_it_runs() {
        // The first leg runs north (passage 0°); the camera looks north, 20° up.
        let north = view_direction_on_band(Some(0.0), Some(20.0), Some(0.0), Some([0.0, 1.0]));
        assert!(
            (north.profile.unwrap() - 20.0).abs() < 1e-9,
            "{:?}",
            north.profile
        );
        // The same station on a band that runs south (its distance grows southward): the photo looks back along it.
        let south = view_direction_on_band(Some(0.0), Some(20.0), Some(0.0), Some([0.0, -1.0]));
        assert!(
            (south.profile.unwrap() - 160.0).abs() < 1e-9,
            "{:?}",
            south.profile
        );
        assert!((south.profile_len - 1.0).abs() < 1e-9);
        // Map and Cross Section are not the band's business.
        assert_eq!(
            (south.map, south.section, south.along),
            (north.map, north.section, north.along)
        );
        // A band running east, a camera looking east: forward.
        let east = view_direction_on_band(Some(90.0), Some(0.0), Some(0.0), Some([1.0, 0.0]));
        assert!(east.profile.unwrap().abs() < 1e-9);
        assert_eq!(bearing_of([0.0, -1.0]), Some(180.0));
        assert_eq!(bearing_of([0.0, 0.0]), None);
    }

    #[test]
    fn on_a_band_a_pitch_still_shows_tilt_only() {
        // No passage bearing (a pitch): the band's direction does not invent one.
        for along in [Some([0.0, 1.0]), Some([0.0, -1.0]), None] {
            let d = view_direction_on_band(Some(120.0), Some(-60.0), None, along);
            assert_eq!(d.profile, Some(-90.0));
            assert_eq!(d, view_direction(Some(120.0), Some(-60.0), None));
        }
    }

    #[test]
    fn a_pitch_with_no_bearing_shows_tilt_only_and_invents_nothing() {
        let d = view_direction(None, Some(-88.0), Some(40.0));
        assert!(d.map.is_none() && d.along.is_none());
        assert!(close(d.profile, -90.0) && (d.profile_len - 88f64.to_radians().sin()).abs() < 1e-9);
        assert!(
            d.section
                .is_some_and(|s| s[0] == 0.0 && (s[1] + 88f64.to_radians().sin()).abs() < 1e-9)
        );
        let d = view_direction(Some(120.0), Some(-60.0), None);
        assert!(
            close(d.map, 120.0) && close(d.profile, -90.0) && d.along.is_none(),
            "no passage bearing: tilt only in the Profile and Section"
        );
        let none = view_direction(None, None, Some(40.0));
        assert!(none.map.is_none() && none.profile.is_none() && none.section.is_none());
    }

    #[test]
    fn plumbline_pits_vertical_legs_have_no_passage_bearing() {
        let doc = cave(); // Plumbline Pit
        let mut vertical = 0;
        for (s, _) in survey_order(&doc) {
            let leg = first_leg(&doc, s).and_then(|l| doc.entity(l));
            let steep = leg
                .and_then(|e| e.number(Field::ShotInclination))
                .is_some_and(|i| i.abs() > 80.0);
            if steep {
                vertical += 1;
                assert_eq!(passage_bearing(&doc, s), None, "a pitch has no bearing");
            } else if leg.is_some_and(|e| {
                e.number(Field::ShotAzimuth).is_some() && !e.flag(Field::ShotAzimuthOmitted)
            }) {
                assert!(passage_bearing(&doc, s).is_some());
            }
        }
        assert!(vertical > 0, "Plumbline Pit has pitches");
    }

    #[test]
    fn a_photo_follows_its_station_by_id_not_its_label() {
        let mut doc = cave();
        let a2 = station(&doc, "A2");
        let p = Id::from_name("photo-id");
        go!(doc, add(&doc, p, &at(Some(a2), "ignored")).unwrap());
        assert_eq!(
            doc.entity(p).unwrap().text(Field::PhotoStationLabel),
            "",
            "a photo with a station keeps no label"
        );
        go!(
            doc,
            vec![Action::Set {
                id: a2,
                field: Field::StationLabel,
                value: Value::Text("renamed".into())
            }]
        );
        let r = Resolver::new(&doc);
        assert_eq!(r.station_of(p), Some(a2));
        assert_eq!(r.photos_at(a2), vec![p]);
        assert_eq!(r.info(p).unwrap().station_label, "renamed");
    }

    #[test]
    fn a_waiting_photo_lands_when_its_labelled_station_appears() {
        let mut doc = cave();
        let p = Id::from_name("photo-wait");
        go!(doc, add(&doc, p, &at(None, " Z Z 9 ")).unwrap());
        assert_eq!(
            Resolver::new(&doc).unplaced(),
            vec![p],
            "no station ZZ9 yet: waiting"
        );
        let info = Resolver::new(&doc).info(p).unwrap();
        assert!(info.waiting && info.station.is_none());
        assert_eq!(info.station_label, "Z Z 9");
        let a4 = station(&doc, "A4");
        let zz9 = Id::from_name("test-zz9");
        let leg = Id::from_name("test-leg");
        go!(
            doc,
            vec![
                Action::Create {
                    id: zz9,
                    kind: Kind::Station
                },
                Action::Set {
                    id: zz9,
                    field: Field::StationLabel,
                    value: Value::Text("zz9".into())
                },
                Action::Create {
                    id: leg,
                    kind: Kind::Shot
                },
                Action::Set {
                    id: leg,
                    field: Field::ShotFrom,
                    value: Value::Ref(Some(a4))
                },
                Action::Set {
                    id: leg,
                    field: Field::ShotTo,
                    value: Value::Ref(Some(zz9))
                },
                Action::Set {
                    id: leg,
                    field: Field::ShotDistance,
                    value: Value::Number(Some(5.0))
                },
                Action::Set {
                    id: leg,
                    field: Field::ShotAzimuth,
                    value: Value::Number(Some(90.0))
                },
                Action::Set {
                    id: leg,
                    field: Field::ShotInclination,
                    value: Value::Number(Some(0.0))
                },
            ]
        );
        assert_eq!(
            Resolver::new(&doc).station_of(p),
            Some(zz9),
            "case and spaces ignored; derived, nothing was written"
        );
        assert_eq!(doc.entity(p).unwrap().reference(Field::PhotoStation), None);
    }

    #[test]
    fn a_label_tie_goes_to_the_first_station_in_survey_order() {
        let mut doc = cave();
        let order = survey_order(&doc);
        let (first, second) = (order[0].0, order[1].0);
        go!(
            doc,
            vec![
                Action::Set {
                    id: first,
                    field: Field::StationLabel,
                    value: Value::Text("DUP".into())
                },
                Action::Set {
                    id: second,
                    field: Field::StationLabel,
                    value: Value::Text("dup".into())
                },
            ]
        );
        let p = Id::from_name("photo-tie");
        go!(doc, add(&doc, p, &at(None, " Dup ")).unwrap());
        assert_eq!(Resolver::new(&doc).station_of(p), Some(first));
        assert_eq!(Resolver::new(&doc).by_label("dUP"), Some(first));
    }

    #[test]
    fn moving_a_photo_ties_it_to_the_station_and_clears_the_waiting_label() {
        let mut doc = cave();
        let a4 = station(&doc, "A4");
        let p = Id::from_name("photo-move");
        go!(doc, add(&doc, p, &at(None, "not yet")).unwrap());
        go!(doc, move_to(&doc, &[p], a4).unwrap());
        let e = doc.entity(p).unwrap();
        assert_eq!(
            (
                e.reference(Field::PhotoStation),
                e.text(Field::PhotoStationLabel)
            ),
            (Some(a4), String::new())
        );
        assert_eq!(Resolver::new(&doc).station_of(p), Some(a4));
        assert!(
            move_to(&doc, &[p], a4).unwrap().is_empty(),
            "already there: nothing to do"
        );
        go!(doc, set_caption(&doc, p, "  the squeeze ").unwrap());
        assert_eq!(
            doc.entity(p).unwrap().text(Field::PhotoCaption),
            "the squeeze"
        );
        go!(doc, remove(&doc, &[p]).unwrap());
        assert!(doc.entity(p).is_none());
        assert_eq!(move_to(&doc, &[p], a4), Err(PhotoError::NotAPhoto));
    }

    #[test]
    fn the_heading_shown_adds_the_trips_declination_and_a_missing_one_stays_missing() {
        let mut doc = cave();
        let a2 = station(&doc, "A2");
        let trip = Id::from_name("test-trip");
        let mut acts = vec![
            Action::Create {
                id: trip,
                kind: Kind::Trip,
            },
            Action::Set {
                id: trip,
                field: Field::TripDeclination,
                value: Value::Number(Some(4.0)),
            },
        ];
        for leg in doc.ids_of(Kind::Shot) {
            let e = doc.entity(leg).unwrap();
            if e.reference(Field::ShotTo) == Some(a2) || e.reference(Field::ShotFrom) == Some(a2) {
                acts.push(Action::Set {
                    id: leg,
                    field: Field::ShotTrip,
                    value: Value::Ref(Some(trip)),
                });
                acts.push(Action::Set {
                    id: leg,
                    field: Field::ShotDeclination,
                    value: Value::Number(None),
                });
            }
        }
        go!(doc, acts);
        assert_eq!(declination_at(&doc, a2), Some(4.0));
        assert_eq!(display_heading(Some(358.0), Some(4.0)), Some(2.0));
        assert_eq!(display_heading(Some(10.0), None), Some(10.0));
        assert_eq!(display_heading(None, Some(4.0)), None);
        let p = Id::from_name("photo-dec");
        go!(
            doc,
            add(
                &doc,
                p,
                &NewPhoto {
                    heading: Some(358.0),
                    tilt: Some(-5.0),
                    ..at(Some(a2), "")
                }
            )
            .unwrap()
        );
        let info = Resolver::new(&doc).info(p).unwrap();
        assert_eq!(
            (info.heading, info.shown_heading, info.tilt),
            (Some(358.0), Some(2.0), Some(-5.0))
        );
        // Taken on a later trip with its own declination: that trip's, not the first leg's.
        let (later, plain) = (Id::from_name("later-trip"), Id::from_name("plain-trip"));
        go!(
            doc,
            vec![
                Action::Create {
                    id: later,
                    kind: Kind::Trip
                },
                Action::Set {
                    id: later,
                    field: Field::TripDeclination,
                    value: Value::Number(Some(-3.0))
                },
                Action::Create {
                    id: plain,
                    kind: Kind::Trip
                },
            ]
        );
        for (name, trip, shown, dec) in [
            ("photo-later", later, 355.0, -3.0),
            ("photo-plain", plain, 2.0, 4.0),
        ] {
            let q = Id::from_name(name);
            go!(
                doc,
                add(
                    &doc,
                    q,
                    &NewPhoto {
                        heading: Some(358.0),
                        trip: Some(trip),
                        ..at(Some(a2), "")
                    }
                )
                .unwrap()
            );
            let info = Resolver::new(&doc).info(q).unwrap();
            assert_eq!(
                (info.shown_heading, info.declination),
                (Some(shown), Some(dec)),
                "{name}"
            );
        }
    }

    #[test]
    fn a_photo_down_a_pitch_keeps_its_tilt_and_never_an_invented_bearing() {
        let mut doc = cave();
        let a3 = station(&doc, "A3");
        let p = Id::from_name("photo-pitch");
        go!(
            doc,
            add(
                &doc,
                p,
                &NewPhoto {
                    heading: Some(120.0),
                    tilt: Some(-88.0),
                    ..at(Some(a3), "")
                }
            )
            .unwrap()
        );
        let info = Resolver::new(&doc).info(p).unwrap();
        assert_eq!(
            (info.heading, info.shown_heading, info.tilt),
            (None, None, Some(-88.0))
        );
        let q = Id::from_name("photo-nosensor");
        go!(doc, add(&doc, q, &at(Some(a3), "")).unwrap());
        let info = Resolver::new(&doc).info(q).unwrap();
        assert_eq!(
            (info.heading, info.tilt),
            (None, None),
            "no sensor: nothing measured, nothing invented"
        );
    }

    #[test]
    fn an_add_is_checked() {
        let doc = cave();
        let a1 = station(&doc, "A1");
        let id = Id::from_name("photo-bad");
        assert_eq!(
            add(
                &doc,
                id,
                &NewPhoto {
                    ext: "gif".into(),
                    ..at(Some(a1), "")
                }
            ),
            Err(PhotoError::BadType)
        );
        assert_eq!(
            add(
                &doc,
                id,
                &NewPhoto {
                    size: MAX_BYTES + 1,
                    ..at(Some(a1), "")
                }
            ),
            Err(PhotoError::TooBig)
        );
        assert_eq!(
            add(
                &doc,
                id,
                &NewPhoto {
                    sha: "XYZ".into(),
                    ..at(Some(a1), "")
                }
            ),
            Err(PhotoError::BadSha)
        );
        assert_eq!(add(&doc, id, &at(None, "  ")), Err(PhotoError::NoStation));
        assert_eq!(
            add(&doc, id, &at(Some(id), "")),
            Err(PhotoError::NotAStation)
        );
        let ok = add(
            &doc,
            id,
            &NewPhoto {
                ext: "HEIC".into(),
                ..at(Some(a1), "")
            },
        )
        .unwrap();
        assert!(ok.contains(&Action::Set {
            id,
            field: Field::PhotoPath,
            value: Value::Text(format!("images/{id}.heic"))
        }));
        assert_eq!(FOLDER, cave_folder::IMAGES);
        assert_eq!(extension_of("IMG_0042.HEIC").as_deref(), Some("heic"));
        assert_eq!(extension_of("notes.txt"), None);
    }

    #[test]
    fn two_devices_editing_one_photo_agree() {
        let base = cave();
        let (a2, a3) = (station(&base, "A2"), station(&base, "A3"));
        let mut a = Document::from_json(&base.to_json(), ActorId(10)).unwrap();
        let mut b = Document::from_json(&base.to_json(), ActorId(20)).unwrap();
        let p = Id::from_name("photo-merge");
        go!(a, add(&a, p, &at(Some(a2), "")).unwrap());
        for op in a.take_outbox() {
            b.apply(&op).unwrap();
        }
        go!(a, set_caption(&a, p, "squeeze").unwrap());
        go!(b, move_to(&b, &[p], a3).unwrap());
        let (oa, ob) = (a.take_outbox(), b.take_outbox());
        for op in &ob {
            a.apply(op).unwrap();
        }
        for op in &oa {
            b.apply(op).unwrap();
        }
        assert_eq!(a, b);
        let r = Resolver::new(&a);
        assert_eq!(r.station_of(p), Some(a3));
        assert_eq!(r.info(p).unwrap().caption, "squeeze");
    }

    #[test]
    fn the_list_goes_by_station_in_survey_order_then_waiting_photos() {
        let mut doc = cave();
        let (a1, a3) = (station(&doc, "A1"), station(&doc, "A3"));
        let (p1, p2, p3) = (
            Id::from_name("l1"),
            Id::from_name("l2"),
            Id::from_name("l3"),
        );
        go!(doc, add(&doc, p1, &at(None, "later")).unwrap());
        go!(doc, add(&doc, p2, &at(Some(a3), "")).unwrap());
        go!(doc, add(&doc, p3, &at(Some(a1), "")).unwrap());
        let ids: Vec<String> = Resolver::new(&doc)
            .list()
            .into_iter()
            .map(|i| i.id)
            .collect();
        assert_eq!(ids, vec![p3.to_string(), p2.to_string(), p1.to_string()]);
    }

    #[test]
    fn the_time_a_photo_was_taken_never_orders_it() {
        let mut doc = cave();
        let a1 = station(&doc, "A1");
        let mut ps = [Id::from_name("t1"), Id::from_name("t2")];
        ps.sort();
        // the photo with the smaller id says it was taken later (a phone's clock is wrong, or another device's)
        for (p, when) in ps
            .iter()
            .zip(["2026-12-11T12:00:00Z", "2026-01-01T00:00:00Z"])
        {
            let new = NewPhoto {
                taken_at: when.into(),
                ..at(Some(a1), "")
            };
            go!(doc, add(&doc, *p, &new).unwrap());
        }
        let r = Resolver::new(&doc);
        assert_eq!(r.photos_at(a1), ps.to_vec(), "by id");
        let ids: Vec<String> = r.list().into_iter().map(|i| i.id).collect();
        assert_eq!(ids, ps.map(|p| p.to_string()).to_vec(), "by id");
    }

    #[test]
    fn a_retake_replaces_the_picture_of_the_same_photo_and_keeps_the_old_one_for_undo() {
        let mut doc = cave();
        let a2 = station(&doc, "A2");
        let p = Id::from_name("photo-retake");
        go!(
            doc,
            add(
                &doc,
                p,
                &NewPhoto {
                    caption: "flowstone".into(),
                    ..at(Some(a2), "")
                }
            )
            .unwrap()
        );
        let first = doc.entity(p).unwrap().text(Field::PhotoPath);
        let sha2 = "cd".repeat(32);
        go!(
            doc,
            retake(
                &doc,
                p,
                &NewPhoto {
                    ext: "heic".into(),
                    sha: sha2.clone(),
                    size: 2000,
                    tilt: Some(5.0),
                    ..NewPhoto::default()
                }
            )
            .unwrap()
        );
        let info = Resolver::new(&doc).info(p).unwrap();
        assert_eq!(info.path, format!("images/{p}-cdcdcdcd.heic"));
        assert_ne!(info.path, first, "the old picture keeps its own name");
        assert_eq!(
            (
                info.sha,
                info.size,
                info.tilt,
                info.caption.as_str(),
                info.station
            ),
            (sha2, 2000, Some(5.0), "flowstone", Some(a2.to_string()))
        );
        assert_eq!(doc.ids_of(Kind::Photo).len(), 1, "the same photo");
        assert_eq!(
            retake(&doc, Id::from_name("nope"), &at(None, "x")),
            Err(PhotoError::NotAPhoto)
        );
    }

    #[test]
    fn a_clip_is_a_photo_with_a_length() {
        let mut doc = cave();
        let a4 = station(&doc, "A4");
        let c = Id::from_name("clip-1");
        let clip = |seconds: Option<f64>, size: u64| NewPhoto {
            ext: "MOV".into(),
            seconds,
            size,
            ..at(Some(a4), "")
        };
        go!(
            doc,
            add(&doc, c, &clip(Some(24.2), 38 * 1024 * 1024)).unwrap()
        );
        let info = Resolver::new(&doc).info(c).unwrap();
        assert_eq!(
            (info.path, info.seconds),
            (format!("images/{c}.mov"), Some(24.2))
        );
        let x = Id::from_name("clip-x");
        assert_eq!(add(&doc, x, &clip(Some(31.0), 5)), Err(PhotoError::TooLong));
        assert_eq!(
            add(&doc, x, &clip(Some(30.4), 5)).map(|_| ()),
            Ok(()),
            "a recorder's stop at 30 s reads a little over"
        );
        assert_eq!(add(&doc, x, &clip(None, 5)), Err(PhotoError::BadLength));
        assert_eq!(
            add(&doc, x, &clip(Some(10.0), MAX_CLIP_BYTES + 1)),
            Err(PhotoError::TooBig)
        );
        assert_eq!(
            add(
                &doc,
                x,
                &NewPhoto {
                    seconds: Some(3.0),
                    ..at(Some(a4), "")
                }
            ),
            Err(PhotoError::BadLength),
            "a still has no length"
        );
        assert_eq!(extension_of("IMG_0001.MOV").as_deref(), Some("mov"));
        go!(
            doc,
            retake(
                &doc,
                c,
                &NewPhoto {
                    ext: "jpg".into(),
                    sha: "ef".repeat(32),
                    size: 3,
                    ..NewPhoto::default()
                }
            )
            .unwrap()
        );
        assert_eq!(
            Resolver::new(&doc).info(c).unwrap().seconds,
            None,
            "retaken as a still: no longer a clip"
        );
    }

    #[test]
    fn a_photo_keeps_the_trip_it_was_taken_on() {
        let mut doc = cave();
        let a2 = station(&doc, "A2");
        let trip = Id::from_name("trip-photo");
        let mut acts = vec![Action::Create {
            id: trip,
            kind: Kind::Trip,
        }];
        for leg in doc.ids_of(Kind::Shot) {
            if doc.entity(leg).unwrap().reference(Field::ShotTo) == Some(a2) {
                acts.push(Action::Set {
                    id: leg,
                    field: Field::ShotTrip,
                    value: Value::Ref(Some(trip)),
                });
            }
        }
        go!(doc, acts);
        assert_eq!(
            trip_at(&doc, a2),
            Some(trip),
            "the trip of the leg that reached the station"
        );
        let p = Id::from_name("photo-trip");
        go!(
            doc,
            add(
                &doc,
                p,
                &NewPhoto {
                    trip: Some(trip),
                    ..at(Some(a2), "")
                }
            )
            .unwrap()
        );
        assert_eq!(
            doc.entity(p).unwrap().reference(Field::PhotoTrip),
            Some(trip)
        );
        assert_eq!(
            Resolver::new(&doc).info(p).unwrap().trip,
            Some(trip.to_string())
        );
        go!(
            doc,
            retake(
                &doc,
                p,
                &NewPhoto {
                    ext: "jpg".into(),
                    sha: "ef".repeat(32),
                    size: 3,
                    ..NewPhoto::default()
                }
            )
            .unwrap()
        );
        assert_eq!(
            doc.entity(p).unwrap().reference(Field::PhotoTrip),
            Some(trip),
            "a retake keeps the trip"
        );
        let q = Id::from_name("photo-notrip");
        go!(doc, add(&doc, q, &at(Some(a2), "")).unwrap());
        assert_eq!(
            Resolver::new(&doc).info(q).unwrap().trip,
            None,
            "no trip given: none stored"
        );
        assert_eq!(
            add(
                &doc,
                Id::from_name("photo-badtrip"),
                &NewPhoto {
                    trip: Some(a2),
                    ..at(Some(a2), "")
                }
            ),
            Err(PhotoError::NotATrip)
        );
    }
    #[test]
    fn measurements_live_on_a_clip() {
        let mut doc = cave();
        let a4 = station(&doc, "A4");
        let clip = Id::from_name("depth-clip");
        go!(
            doc,
            add(
                &doc,
                clip,
                &NewPhoto {
                    ext: "mov".into(),
                    seconds: Some(24.0),
                    ..at(Some(a4), "")
                }
            )
            .unwrap()
        );
        let still = Id::from_name("depth-still");
        go!(doc, add(&doc, still, &at(Some(a4), "")).unwrap());
        let (m1, m2) = (Id::from_name("m1"), Id::from_name("m2"));
        let pa = cave_geom::Point::new(105.0, 360.0);
        let pb = cave_geom::Point::new(855.0, 360.0);
        go!(
            doc,
            add_measure(&doc, m2, clip, 11.0, pa, Some(pb), " chamber ").unwrap()
        );
        go!(doc, add_measure(&doc, m1, clip, 4.0, pa, None, "").unwrap());
        let list = measures_of(&doc, clip);
        assert_eq!(
            list.iter().map(|m| m.id.clone()).collect::<Vec<_>>(),
            vec![m1.to_string(), m2.to_string()],
            "by time"
        );
        assert_eq!(
            (list[1].label.as_str(), list[1].b),
            ("chamber", Some([855.0, 360.0]))
        );
        assert_eq!(
            add_measure(&doc, Id::from_name("x"), still, 1.0, pa, None, ""),
            Err(PhotoError::NotAClip)
        );
        assert_eq!(
            add_measure(&doc, Id::from_name("x"), clip, 40.0, pa, None, ""),
            Err(PhotoError::BadMeasure)
        );
        assert_eq!(
            add_measure(
                &doc,
                Id::from_name("x"),
                clip,
                1.0,
                cave_geom::Point::new(f64::NAN, 1.0),
                None,
                ""
            ),
            Err(PhotoError::BadMeasure)
        );
        go!(doc, set_measure_label(&doc, m1, "pool").unwrap());
        assert_eq!(measures_of(&doc, clip)[0].label, "pool");
        assert!(measures_of(&doc, clip).iter().all(|m| m.in_span));
        // trimmed to 6–20 s: the one at 4 s is kept but flagged outside, and a new one there is refused
        go!(doc, set_trim(&doc, clip, Some(6.0), Some(20.0)).unwrap());
        assert_eq!(
            measures_of(&doc, clip)
                .iter()
                .map(|m| m.in_span)
                .collect::<Vec<_>>(),
            vec![false, true]
        );
        assert_eq!(
            add_measure(&doc, Id::from_name("x"), clip, 4.0, pa, None, ""),
            Err(PhotoError::OutsideSpan)
        );
        assert_eq!(
            add_measure(&doc, Id::from_name("x"), clip, 21.0, pa, None, ""),
            Err(PhotoError::OutsideSpan)
        );
        assert!(add_measure(&doc, Id::from_name("x"), clip, 6.0, pa, None, "").is_ok());
        assert!(add_measure(&doc, Id::from_name("x"), clip, 20.0, pa, None, "").is_ok());
        go!(doc, set_trim(&doc, clip, None, None).unwrap());
        assert!(
            measures_of(&doc, clip).iter().all(|m| m.in_span),
            "widened: it is back"
        );
        let mut retaken = doc.clone();
        let again = NewPhoto {
            ext: "mov".into(),
            sha: "cd".repeat(32),
            seconds: Some(20.0),
            ..at(Some(a4), "")
        };
        go!(retaken, retake(&retaken, clip, &again).unwrap());
        assert!(
            measures_of(&retaken, clip).is_empty() && retaken.entity(m1).is_none(),
            "a retake takes the old picture's measurements with it"
        );
        go!(doc, remove(&doc, &[clip]).unwrap());
        assert!(
            measures_of(&doc, clip).is_empty(),
            "a removed clip lists none"
        );
        assert!(
            doc.entity(m1).is_some(),
            "but they stay, so an undo brings them back with it"
        );
        go!(doc, remove_measures(&doc, &[m1]).unwrap());
        assert!(doc.entity(m1).is_none());
        assert_eq!(
            set_measure_label(&doc, m1, "x"),
            Err(PhotoError::NotAMeasure)
        );
    }
}
