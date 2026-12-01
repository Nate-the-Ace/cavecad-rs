//! LiDAR shots from CaveCAD Capture, attached to stations. They behave like image attachments: a shot is an entry in the
//! cave (a stable id, a reference to a `.cvcap` file in the package's `lidar/` folder, and the settings that say where it
//! sits), and the file itself is never in the cave file. A missing or changed file is a status (`cave_oplog::check_asset`),
//! not a corrupt cave. Pure rules, no file access.
//!
//! Capture writes, in each file's header, the shot id, the cave id, the station it was taken at (the station's id, and its
//! label as shown) and when and on what. Attaching reads that header and writes ops; a shot with no usable station waits
//! (`station` empty) until a person places it, and placing is one more `set`.

use cave_doc::{Action, Document, Field, Kind, Value};
use cave_id::Id;
use serde::Deserialize;
use std::collections::BTreeMap;

/// Where a shot's file is, relative to the package folder.
pub fn path_of(shot_id: &str) -> String {
    format!("lidar/{shot_id}.cvcap")
}

/// The stable id of the cave object for a Capture shot: the same on every device, so attaching one shot twice is one object.
pub fn entity_id(shot_id: &str) -> Id {
    Id::from_name(&format!("lidar-shot|{shot_id}"))
}

/// Why a header was not usable.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LidarError {
    /// The header text is not the JSON Capture writes.
    BadHeader(String),
    /// The shot id is empty, too long, or has characters that are not safe in a path.
    BadShotId,
    /// The file belongs to another cave.
    WrongCave,
}

impl std::fmt::Display for LidarError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            LidarError::BadHeader(e) => write!(f, "this is not a CaveCAD Capture shot ({e})"),
            LidarError::BadShotId => write!(f, "the shot has no usable id"),
            LidarError::WrongCave => write!(f, "this shot was taken for another cave"),
        }
    }
}

impl std::error::Error for LidarError {}

/// What a Capture file's header says (the `header` object of its JSON).
#[derive(Clone, Debug, PartialEq)]
pub struct Header {
    /// The shot's own id (1-100 of `A-Z a-z 0-9 _ . : -`).
    pub shot_id: String,
    /// The cave it was taken for.
    pub cave_id: String,
    /// The station's id as Capture was given it, or empty.
    pub station_id: String,
    /// The station's label as shown, or empty.
    pub station_label: String,
    /// When it was taken, milliseconds since 1970.
    pub captured_at_ms: f64,
    /// The device, or empty.
    pub device: String,
}

#[derive(Deserialize)]
struct Wire {
    header: WireHeader,
}

#[derive(Deserialize)]
struct WireHeader {
    shot_id: String,
    #[serde(default)]
    cave_id: String,
    #[serde(default)]
    station_id: String,
    #[serde(default)]
    station_label: String,
    captured_at_ms: f64,
    #[serde(default)]
    device: String,
}

/// Reads the header JSON of a `.cvcap` file (`{"header": {...}, ...}`; the rest of the JSON is Capture's and is ignored here).
/// `cave_id`: when given, a header for another cave is refused.
pub fn parse_header(json: &str, cave_id: Option<&str>) -> Result<Header, LidarError> {
    let w: Wire = serde_json::from_str(json).map_err(|e| LidarError::BadHeader(e.to_string()))?;
    let h = w.header;
    let safe = |c: char| c.is_ascii_alphanumeric() || matches!(c, '_' | '.' | ':' | '-');
    if h.shot_id.is_empty()
        || h.shot_id.len() > 100
        || !h.shot_id.chars().all(safe)
        || h.shot_id.starts_with('.')
    {
        return Err(LidarError::BadShotId);
    }
    if !h.captured_at_ms.is_finite() {
        return Err(LidarError::BadHeader("no time".into()));
    }
    if cave_id.is_some_and(|c| c != h.cave_id) {
        return Err(LidarError::WrongCave);
    }
    let cut = |s: String| s.chars().take(200).collect::<String>();
    Ok(Header {
        shot_id: h.shot_id,
        cave_id: h.cave_id,
        station_id: cut(h.station_id),
        station_label: cut(h.station_label),
        captured_at_ms: h.captured_at_ms.trunc(),
        device: cut(h.device),
    })
}

/// Which station a header's shot belongs at.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Resolution {
    /// The station, found by its id (the right way) or by its one matching label.
    Station(Id),
    /// The header names no station (a shot taken before it was placed).
    NoStation,
    /// Its label matches several stations in the cave: a person decides.
    Ambiguous(Vec<Id>),
    /// It names a station this cave does not have.
    Unknown,
}

fn label_of(doc: &Document, id: Id) -> String {
    doc.entity(id)
        .map(|e| e.text(Field::StationLabel))
        .unwrap_or_default()
}

/// Finds the station a header means. By id first (stations are named by id, labels are display text); only when the id is
/// empty or not in the cave does the label decide, and only when it matches exactly one station.
pub fn resolve(doc: &Document, h: &Header) -> Resolution {
    if let Ok(id) = h.station_id.parse::<Id>()
        && doc.entity(id).is_some_and(|e| e.kind() == Kind::Station)
    {
        return Resolution::Station(id);
    }
    if h.station_label.is_empty() && h.station_id.is_empty() {
        return Resolution::NoStation;
    }
    let want = h.station_label.trim();
    if want.is_empty() {
        return Resolution::Unknown;
    }
    let found: Vec<Id> = doc
        .ids_of(Kind::Station)
        .into_iter()
        .filter(|id| label_of(doc, *id).trim() == want)
        .collect();
    match found.len() {
        0 => Resolution::Unknown,
        1 => Resolution::Station(found[0]),
        _ => Resolution::Ambiguous(found),
    }
}

fn text(id: Id, field: Field, v: &str) -> Action {
    Action::Set {
        id,
        field,
        value: Value::Text(v.into()),
    }
}

/// The actions that attach a shot: create its object (or update the one a device already attached), record the file's identity
/// (`sha`, `size`) and what the header said, and set its station when there is one to set. Safe to repeat and to run on two
/// devices: the object's id comes from the shot id, so the result is one object.
///
/// When the object already exists (the shot is attached again after it was placed on a station in Capture, which gives a new
/// file), the station is only changed if the header now names a different station than it did last time; a station a person
/// chose here is not undone by an unrelated re-attach.
pub fn attach(doc: &Document, h: &Header, sha: &str, size: u64) -> Vec<Action> {
    let id = entity_id(&h.shot_id);
    let existing = doc.entity(id).filter(|e| e.kind() == Kind::LidarShot);
    let mut out = Vec::new();
    if existing.is_none() {
        out.push(Action::Create {
            id,
            kind: Kind::LidarShot,
        });
        out.push(text(id, Field::LidarShotId, &h.shot_id));
        out.push(text(id, Field::LidarPath, &path_of(&h.shot_id)));
    }
    let now = |f: Field| existing.map(|e| e.text(f));
    let mut set_text = |f: Field, v: &str| {
        if now(f).as_deref() != Some(v) {
            out.push(text(id, f, v));
        }
    };
    set_text(Field::LidarSha, sha);
    set_text(Field::LidarStationLabel, &h.station_label);
    set_text(Field::LidarDevice, &h.device);
    let header_changed = existing.is_none_or(|e| e.text(Field::LidarHeaderStation) != h.station_id);
    set_text(Field::LidarHeaderStation, &h.station_id);
    for (f, v) in [
        (Field::LidarSize, size as f64),
        (Field::LidarCapturedAt, h.captured_at_ms),
    ] {
        if existing.and_then(|e| e.number(f)) != Some(v) {
            out.push(Action::Set {
                id,
                field: f,
                value: Value::Number(Some(v)),
            });
        }
    }
    if header_changed
        && let Resolution::Station(st) = resolve(doc, h)
        && existing.and_then(|e| e.reference(Field::LidarStation)) != Some(st)
    {
        out.push(Action::Set {
            id,
            field: Field::LidarStation,
            value: Value::Ref(Some(st)),
        });
    }
    out
}

/// A person puts a shot on a station (or, with `None`, takes it off: it waits again). Nothing else about the shot changes.
pub fn place(doc: &Document, shot: Id, station: Option<Id>) -> Result<Vec<Action>, String> {
    doc.entity(shot)
        .filter(|e| e.kind() == Kind::LidarShot)
        .ok_or("no such LiDAR shot")?;
    if let Some(s) = station {
        doc.entity(s)
            .filter(|e| e.kind() == Kind::Station)
            .ok_or("no such station")?;
    }
    Ok(vec![Action::Set {
        id: shot,
        field: Field::LidarStation,
        value: Value::Ref(station),
    }])
}

/// Moves, turns or scales a shot at its station (`x`, `y`, `z`, `rotation`, `scale`, as text numbers). One `set` of the whole pose.
pub fn set_pose(
    doc: &Document,
    shot: Id,
    pose: BTreeMap<String, String>,
) -> Result<Vec<Action>, String> {
    doc.entity(shot)
        .filter(|e| e.kind() == Kind::LidarShot)
        .ok_or("no such LiDAR shot")?;
    Ok(vec![Action::Set {
        id: shot,
        field: Field::LidarPose,
        value: Value::Map(pose),
    }])
}

/// Takes a shot out of the cave (the file in the package is left alone).
pub fn remove(doc: &Document, shot: Id) -> Result<Vec<Action>, String> {
    doc.entity(shot)
        .filter(|e| e.kind() == Kind::LidarShot)
        .ok_or("no such LiDAR shot")?;
    Ok(vec![Action::Remove {
        id: shot,
        kind: Kind::LidarShot,
    }])
}

/// The shots attached to a station, oldest first.
pub fn shots_at(doc: &Document, station: Id) -> Vec<Id> {
    let mut v: Vec<(f64, Id)> = doc
        .ids_of(Kind::LidarShot)
        .into_iter()
        .filter(|id| {
            doc.entity(*id)
                .and_then(|e| e.reference(Field::LidarStation))
                == Some(station)
        })
        .map(|id| {
            (
                doc.entity(id)
                    .and_then(|e| e.number(Field::LidarCapturedAt))
                    .unwrap_or(0.0),
                id,
            )
        })
        .collect();
    v.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
    v.into_iter().map(|x| x.1).collect()
}

/// Shots waiting for a station, or whose station is gone from the cave (so a deleted station never leaves a shot floating).
pub fn unplaced(doc: &Document) -> Vec<Id> {
    doc.ids_of(Kind::LidarShot)
        .into_iter()
        .filter(|id| {
            match doc
                .entity(*id)
                .and_then(|e| e.reference(Field::LidarStation))
            {
                None => true,
                Some(st) => doc.entity(st).is_none_or(|e| e.kind() != Kind::Station),
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use cave_doc::ActorId;

    fn cave() -> Document {
        let path = format!(
            "{}/../cave-survey/tests/golden/PitfallCave.json",
            env!("CARGO_MANIFEST_DIR")
        );
        cave_fixture::from_shot_list(&std::fs::read_to_string(path).unwrap(), ActorId(1)).unwrap()
    }

    fn header(shot: &str, station_id: &str, label: &str) -> String {
        format!(
            r#"{{"header":{{"shot_id":"{shot}","cave_id":"c1","station_id":"{station_id}","station_label":"{label}","captured_at_ms":1700000000123.9,"device":"iPhone 15 Pro"}},"cards":[1,2],"passes":[]}}"#
        )
    }

    /// Works out actions against the document, then applies them as one edit (nothing when there are none).
    macro_rules! go {
        ($doc:ident, $actions:expr $(,)?) => {{
            let actions: Vec<Action> = $actions;
            if !actions.is_empty() {
                $doc.edit(actions).unwrap();
            }
        }};
    }

    #[test]
    fn a_header_is_read_and_checked() {
        let h = parse_header(&header("shot-1", "abc", "A1"), Some("c1")).unwrap();
        assert_eq!(
            (
                h.shot_id.as_str(),
                h.station_label.as_str(),
                h.captured_at_ms,
                h.device.as_str()
            ),
            ("shot-1", "A1", 1700000000123.0, "iPhone 15 Pro")
        );
        assert_eq!(
            parse_header(&header("shot-1", "", ""), Some("other")),
            Err(LidarError::WrongCave)
        );
        assert_eq!(
            parse_header(&header("../x", "", ""), None),
            Err(LidarError::BadShotId)
        );
        assert_eq!(
            parse_header(&header("", "", ""), None),
            Err(LidarError::BadShotId)
        );
        assert!(matches!(
            parse_header("not json", None),
            Err(LidarError::BadHeader(_))
        ));
        assert!(matches!(
            parse_header(r#"{"header":{"shot_id":"a"}}"#, None),
            Err(LidarError::BadHeader(_))
        ));
        // a header with no station is fine: the shot waits
        assert_eq!(
            parse_header(&header("s", "", ""), None).unwrap().station_id,
            ""
        );
    }

    #[test]
    fn a_shot_attaches_to_the_station_its_header_names() {
        let mut doc = cave();
        let st = doc.ids_of(Kind::Station)[3];
        let h = parse_header(
            &header("shot-1", &st.to_string(), "whatever it was called"),
            None,
        )
        .unwrap();
        assert_eq!(
            resolve(&doc, &h),
            Resolution::Station(st),
            "by id, whatever the label says"
        );
        go!(doc, attach(&doc, &h, &"ab".repeat(32), 12_345_678));
        let shot = entity_id("shot-1");
        let e = doc.entity(shot).unwrap();
        assert_eq!(e.kind(), Kind::LidarShot);
        assert_eq!(
            (
                e.text(Field::LidarPath).as_str(),
                e.number(Field::LidarSize),
                e.text(Field::LidarDevice).as_str()
            ),
            ("lidar/shot-1.cvcap", Some(12_345_678.0), "iPhone 15 Pro")
        );
        assert_eq!(shots_at(&doc, st), vec![shot]);
        assert!(unplaced(&doc).is_empty());
        // attaching the same shot again changes nothing
        assert!(attach(&doc, &h, &"ab".repeat(32), 12_345_678).is_empty());
    }

    #[test]
    fn the_label_is_only_a_fallback_and_must_match_one_station() {
        let mut doc = cave();
        let stations = doc.ids_of(Kind::Station);
        let label = label_of(&doc, stations[5]);
        let by_label = parse_header(&header("s-label", "", &label), None).unwrap();
        // matches exactly one station in this cave? then it attaches
        let same: Vec<Id> = stations
            .iter()
            .copied()
            .filter(|i| label_of(&doc, *i) == label)
            .collect();
        if same.len() == 1 {
            assert_eq!(resolve(&doc, &by_label), Resolution::Station(stations[5]));
        }
        // two stations with one label: not guessed
        doc.edit(vec![
            Action::Set {
                id: stations[0],
                field: Field::StationLabel,
                value: Value::Text("DUP".into()),
            },
            Action::Set {
                id: stations[1],
                field: Field::StationLabel,
                value: Value::Text("DUP".into()),
            },
        ])
        .unwrap();
        let dup = parse_header(&header("s-dup", "", "DUP"), None).unwrap();
        assert!(matches!(resolve(&doc, &dup), Resolution::Ambiguous(v) if v.len() == 2));
        go!(doc, attach(&doc, &dup, &"cd".repeat(32), 10));
        assert_eq!(
            unplaced(&doc),
            vec![entity_id("s-dup")],
            "kept, waiting for a person"
        );
        // a person places it
        go!(
            doc,
            place(&doc, entity_id("s-dup"), Some(stations[1])).unwrap(),
        );
        assert!(unplaced(&doc).is_empty());
        // unknown station and no station
        assert_eq!(
            resolve(&doc, &parse_header(&header("a", "", "NOPE"), None).unwrap()),
            Resolution::Unknown
        );
        assert_eq!(
            resolve(&doc, &parse_header(&header("b", "", ""), None).unwrap()),
            Resolution::NoStation
        );
    }

    #[test]
    fn renaming_or_removing_a_station_is_safe() {
        let mut doc = cave();
        let st = doc.ids_of(Kind::Station)[2];
        let h = parse_header(&header("shot-r", &st.to_string(), "old"), None).unwrap();
        go!(doc, attach(&doc, &h, &"ef".repeat(32), 1));
        go!(
            doc,
            vec![Action::Set {
                id: st,
                field: Field::StationLabel,
                value: Value::Text("renamed".into()),
            }],
        );
        assert_eq!(
            shots_at(&doc, st),
            vec![entity_id("shot-r")],
            "stations are named by id: the shot follows a rename"
        );
        go!(
            doc,
            vec![Action::Remove {
                id: st,
                kind: Kind::Station,
            }],
        );
        assert_eq!(
            unplaced(&doc),
            vec![entity_id("shot-r")],
            "a removed station leaves the shot waiting, not floating"
        );
    }

    #[test]
    fn a_replaced_shot_follows_the_header_but_not_over_a_persons_choice() {
        let mut doc = cave();
        let st = doc.ids_of(Kind::Station);
        // taken with no station, attached waiting
        go!(
            doc,
            attach(
                &doc,
                &parse_header(&header("s1", "", ""), None).unwrap(),
                &"11".repeat(32),
                5,
            ),
        );
        assert_eq!(unplaced(&doc).len(), 1);
        // placed on a station in Capture: a new file, same shot id, header now names the station
        let placed = parse_header(&header("s1", &st[4].to_string(), "x"), None).unwrap();
        go!(doc, attach(&doc, &placed, &"22".repeat(32), 6));
        assert_eq!(shots_at(&doc, st[4]), vec![entity_id("s1")]);
        assert_eq!(
            doc.entity(entity_id("s1")).unwrap().text(Field::LidarSha),
            "22".repeat(32),
            "the new file's identity"
        );
        // a person moves it to another station here; re-attaching the same header must not undo that
        go!(doc, place(&doc, entity_id("s1"), Some(st[7])).unwrap());
        go!(doc, attach(&doc, &placed, &"22".repeat(32), 6));
        assert_eq!(shots_at(&doc, st[7]), vec![entity_id("s1")]);
        // several shots can be at one station
        go!(
            doc,
            attach(
                &doc,
                &parse_header(&header("s2", &st[7].to_string(), ""), None).unwrap(),
                &"33".repeat(32),
                7,
            ),
        );
        assert_eq!(shots_at(&doc, st[7]).len(), 2);
        // pose and removal
        let pose: BTreeMap<String, String> =
            [("rotation".into(), "90".into()), ("z".into(), "1.5".into())].into();
        go!(doc, set_pose(&doc, entity_id("s1"), pose.clone()).unwrap(),);
        assert_eq!(
            doc.entity(entity_id("s1")).unwrap().map(Field::LidarPose),
            pose
        );
        go!(doc, remove(&doc, entity_id("s2")).unwrap());
        assert_eq!(shots_at(&doc, st[7]).len(), 1);
        assert!(place(&doc, entity_id("nope"), None).is_err());
    }

    #[test]
    fn two_devices_attaching_the_same_shot_agree() {
        let base = cave();
        let st = base.ids_of(Kind::Station)[1];
        let h = parse_header(&header("same", &st.to_string(), ""), None).unwrap();
        let mut a = Document::from_json(&base.to_json(), ActorId(10)).unwrap();
        let mut b = Document::from_json(&base.to_json(), ActorId(20)).unwrap();
        go!(a, attach(&a, &h, &"44".repeat(32), 9));
        go!(b, attach(&b, &h, &"44".repeat(32), 9));
        for op in a.take_outbox() {
            b.apply(&op).unwrap();
        }
        for op in b.take_outbox() {
            a.apply(&op).unwrap();
        }
        assert_eq!(a, b);
        assert_eq!(a.ids_of(Kind::LidarShot).len(), 1, "one object, not two");
    }
}
