//! LiDAR shots from CaveCAD Capture, attached to stations. They behave like image attachments: a shot is an entry in the
//! cave (a stable id, a reference to a `.cvcap` file in the package's `lidar/` folder, and the facts from the file's header),
//! and the file itself is never in the cave file. A missing or changed file is a status (`cave_oplog::check_asset`), not a
//! corrupt cave. Pure rules, no file access.
//!
//! **Which station a shot stands over follows Capture's own contract** (`apps/capture-ios/CAVECAD-CONTRACT.md`, `cave_capture::place`),
//! so CaveCAD and the phone agree:
//! - a shot with a `station_id` is matched by that id **only**, never by its label;
//! - a shot *waiting for its station* (empty `station_id`, the label was typed before the cave had it) is matched by its typed
//!   label, ignoring case and spaces, and the **first station in survey order wins a tie**;
//! - that match is **derived each time** from the header facts kept on the entry, never written to it, so a waiting shot is placed
//!   as soon as a station carrying its label exists.
//!
//! Where the shot sits (the turn and shift that put its capture frame into the survey: compass, or the CURRENT/FORWARD/REAR
//! station cards chained to the neighbouring shots) is derived too, from the file's header and the survey, by the Capture
//! crate's rules; it is never stored. What is stored, as authored, is a person's override: the station they chose
//! (`LidarStation`) and a hand-set pose (`LidarPose`).

use cave_doc::{Action, Document, Field, Kind, Value};
use cave_id::Id;
use cave_survey::{extract, resolve};
use serde::Deserialize;
use std::collections::BTreeMap;

/// Glyph id of the CURRENT card (on the station the rig stands over).
pub const CARD_CURRENT: u32 = 2;
/// Glyph id of the FORWARD card (on the next station).
pub const CARD_FORWARD: u32 = 12;
/// Glyph id of the REAR card (on the previous station).
pub const CARD_REAR: u32 = 26;

/// Where a shot's file is, relative to the package folder.
pub fn path_of(shot_id: &str) -> String {
    format!("lidar/{shot_id}.cvcap")
}

/// The stable id of the cave object for a Capture shot: the same on every device, so attaching one shot twice is one object.
pub fn entity_id(shot_id: &str) -> Id {
    Id::from_name(&format!("lidar-shot|{shot_id}"))
}

/// A station label as matched against a typed one: lower case, every space removed (`" A 7"` and `"zz9"` are the same station).
pub fn label_key(label: &str) -> String {
    label
        .chars()
        .filter(|c| !c.is_whitespace())
        .flat_map(char::to_lowercase)
        .collect()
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

/// A station card (CURRENT, FORWARD or REAR) the phone saw while scanning.
#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct Card {
    /// The glyph id (2 CURRENT, 12 FORWARD, 26 REAR).
    pub id: u32,
    /// The printed word.
    #[serde(default)]
    pub word: String,
    /// Its centre in the capture frame, metres.
    #[serde(default)]
    pub point: [f64; 3],
    /// How many frames saw it.
    #[serde(default)]
    pub sightings: u32,
    /// How far the centre wandered between sightings, metres.
    #[serde(default)]
    pub spread_m: f64,
}

/// The compass at the start of a compass shot.
#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
pub struct Compass {
    /// True north (false: magnetic).
    pub true_north: bool,
    /// iOS's heading accuracy, degrees; negative when invalid.
    pub accuracy_deg: f64,
}

/// What a Capture file's header says (the `header` object of its JSON), the parts this crate uses. Capture's own crate
/// (`cave-capture`) reads the rest (taps, passes, keyframes) when it derives where the shot sits.
#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct Header {
    /// The shot's own id (1-100 of `A-Z a-z 0-9 _ . : -`).
    pub shot_id: String,
    /// The cave it was taken for.
    #[serde(default)]
    pub cave_id: String,
    /// The station the rig stood over, by id; empty for a shot waiting for its station.
    #[serde(default)]
    pub station_id: String,
    /// That station's label; for a waiting shot, the label as typed.
    #[serde(default)]
    pub station_label: String,
    /// When it was taken, milliseconds since 1970.
    pub captured_at_ms: f64,
    /// The phone model.
    #[serde(default)]
    pub device: String,
    /// Height of the phone above the station mark, metres.
    #[serde(default)]
    pub instrument_height_m: f64,
    /// The compass, for a compass shot.
    #[serde(default)]
    pub compass: Option<Compass>,
    /// The station cards seen during the scan.
    #[serde(default)]
    pub cards: Vec<Card>,
}

impl Header {
    /// A shot waiting for its station: taken over a typed label the cave did not have yet.
    pub fn is_waiting(&self) -> bool {
        self.station_id.is_empty()
    }

    /// The card with this glyph id, if the phone saw it.
    pub fn card(&self, glyph: u32) -> Option<&Card> {
        self.cards.iter().find(|c| c.id == glyph)
    }
}

#[derive(Deserialize)]
struct Wire {
    header: Header,
}

/// Reads the header JSON of a `.cvcap` file (`{"header": {...}, ...}`; the rest of the JSON is Capture's and is ignored here).
/// `cave_id`: when given, a header for another cave is refused.
pub fn parse_header(json: &str, cave_id: Option<&str>) -> Result<Header, LidarError> {
    let mut h = serde_json::from_str::<Wire>(json)
        .map_err(|e| LidarError::BadHeader(e.to_string()))?
        .header;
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
    let cut = |s: &mut String| *s = s.chars().take(200).collect();
    cut(&mut h.station_id);
    cut(&mut h.station_label);
    cut(&mut h.device);
    h.captured_at_ms = h.captured_at_ms.trunc();
    Ok(h)
}

/// The stations of the cave in survey order (the order the survey reaches them: what breaks a tie between equal labels).
pub fn survey_order(doc: &Document) -> Vec<(Id, String)> {
    let ex = extract(doc);
    let r = resolve(&ex.legs, &ex.fixed);
    let mut placed: Vec<_> = r.stations.iter().collect();
    placed.sort_by_key(|(_, p)| p.seq);
    placed
        .into_iter()
        .map(|(id, _)| {
            (
                *id,
                doc.entity(*id)
                    .map(|e| e.text(Field::StationLabel))
                    .unwrap_or_default(),
            )
        })
        .collect()
}

/// Which station a header's shot stands over, as Capture resolves it. `None` when the cave does not have it (yet).
pub fn resolve_header(order: &[(Id, String)], station_id: &str, station_label: &str) -> Option<Id> {
    if !station_id.is_empty() {
        // a shot with a station id is matched by id only
        let id = station_id.parse::<Id>().ok()?;
        return order.iter().any(|(s, _)| *s == id).then_some(id);
    }
    let want = label_key(station_label);
    if want.is_empty() {
        return None;
    }
    // a waiting shot: its typed label, ignoring case and spaces; the first station in survey order wins a tie
    order
        .iter()
        .find(|(_, l)| label_key(l) == want)
        .map(|(s, _)| *s)
}

fn text(id: Id, field: Field, v: &str) -> Action {
    Action::Set {
        id,
        field,
        value: Value::Text(v.into()),
    }
}

/// The actions that attach a shot: create its object (or update the one a device already attached) and record the file's
/// identity (`sha`, `size`) and what the header says about the station, time and device. Nothing about *which station* is written:
/// that is derived from the header facts every time ([`Resolver`]), so a waiting shot finds its station when one appears.
/// Safe to repeat and to run on two devices: the object's id comes from the shot id, so the result is one object.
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
    let mut set_text = |f: Field, v: &str| {
        if existing.map(|e| e.text(f)).as_deref() != Some(v) {
            out.push(text(id, f, v));
        }
    };
    set_text(Field::LidarSha, sha);
    set_text(Field::LidarHeaderStation, &h.station_id);
    set_text(Field::LidarStationLabel, &h.station_label);
    set_text(Field::LidarDevice, &h.device);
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
    out
}

/// A person puts a shot on a station (or, with `None`, takes their choice back: the header decides again).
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

/// Answers "which station is this shot at" for a cave, with the survey order worked out once.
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

    /// The station a shot stands over: the one a person chose, else the one its header names (see the module docs). `None`
    /// while it waits, or when its station is gone from the cave.
    pub fn station_of(&self, shot: Id) -> Option<Id> {
        let e = self
            .doc
            .entity(shot)
            .filter(|e| e.kind() == Kind::LidarShot)?;
        let in_cave = |s: Id| self.order.iter().any(|(o, _)| *o == s).then_some(s);
        match e.reference(Field::LidarStation) {
            Some(chosen) => in_cave(chosen),
            None => resolve_header(
                &self.order,
                &e.text(Field::LidarHeaderStation),
                &e.text(Field::LidarStationLabel),
            ),
        }
    }

    /// The shots at a station, oldest first.
    pub fn shots_at(&self, station: Id) -> Vec<Id> {
        let mut v: Vec<(f64, Id)> = self
            .doc
            .ids_of(Kind::LidarShot)
            .into_iter()
            .filter(|s| self.station_of(*s) == Some(station))
            .map(|s| {
                (
                    self.doc
                        .entity(s)
                        .and_then(|e| e.number(Field::LidarCapturedAt))
                        .unwrap_or(0.0),
                    s,
                )
            })
            .collect();
        v.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
        v.into_iter().map(|x| x.1).collect()
    }

    /// Shots with no station: waiting for one, or whose station is gone (so a removed station never leaves a shot floating).
    pub fn unplaced(&self) -> Vec<Id> {
        self.doc
            .ids_of(Kind::LidarShot)
            .into_iter()
            .filter(|s| self.station_of(*s).is_none())
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use cave_doc::ActorId;

    const REAL: &str = include_str!("../tests/fixtures/capture-header-A2.json");

    fn cave() -> Document {
        let path = format!(
            "{}/../cave-survey/tests/golden/PlumblinePit.json",
            env!("CARGO_MANIFEST_DIR")
        );
        cave_fixture::from_shot_list(&std::fs::read_to_string(path).unwrap(), ActorId(1)).unwrap()
    }

    fn header(shot: &str, station_id: &str, label: &str, at: u64) -> String {
        format!(
            r#"{{"header":{{"shot_id":"{shot}","cave_id":"c1","station_id":"{station_id}","station_label":"{label}","captured_at_ms":{at},"device":"iPhone"}}}}"#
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

    fn station(doc: &Document, label: &str) -> Id {
        survey_order(doc)
            .into_iter()
            .find(|(_, l)| l == label)
            .unwrap()
            .0
    }

    #[test]
    fn a_real_capture_header_from_the_phone_is_read() {
        // the header of a scan taken on 2026-11-22 (station label A2, glyph cards CURRENT, FORWARD and REAR seen)
        let h = parse_header(REAL, None).unwrap();
        assert_eq!(h.shot_id, "188bed09-3d95-48c0-ae27-27fb48823382");
        assert!(h.is_waiting(), "taken over a typed label: no station id");
        assert_eq!(
            (
                h.station_label.as_str(),
                h.device.as_str(),
                h.instrument_height_m
            ),
            ("A2", "iPhone18,2", 0.3)
        );
        assert_eq!(
            h.compass,
            Some(Compass {
                true_north: true,
                accuracy_deg: 10.0
            })
        );
        let words: Vec<(u32, &str)> = h.cards.iter().map(|c| (c.id, c.word.as_str())).collect();
        assert_eq!(
            words,
            vec![
                (CARD_CURRENT, "CURRENT"),
                (CARD_FORWARD, "FORWARD"),
                (CARD_REAR, "REAR")
            ]
        );
        assert!(h.card(CARD_CURRENT).unwrap().sightings > 3);
        assert_eq!(h.captured_at_ms, 1795381582818.0);
    }

    #[test]
    fn the_real_scan_lands_on_station_a2_by_its_typed_label() {
        let mut doc = cave(); // a cave with stations A1, A2, A3, A4
        let a2 = station(&doc, "A2");
        let h = parse_header(REAL, None).unwrap();
        go!(doc, attach(&doc, &h, &"ab".repeat(32), 17_209_735));
        let shot = entity_id(&h.shot_id);
        let r = Resolver::new(&doc);
        assert_eq!(r.station_of(shot), Some(a2));
        assert_eq!(r.shots_at(a2), vec![shot]);
        assert!(r.unplaced().is_empty());
        // the entry holds the reference and the header facts, nothing of the 17 MB
        let e = doc.entity(shot).unwrap();
        assert_eq!(
            (
                e.text(Field::LidarPath).as_str(),
                e.number(Field::LidarSize)
            ),
            (
                "lidar/188bed09-3d95-48c0-ae27-27fb48823382.cvcap",
                Some(17_209_735.0)
            )
        );
        // attaching again changes nothing
        assert!(attach(&doc, &h, &"ab".repeat(32), 17_209_735).is_empty());
    }

    #[test]
    fn a_waiting_shot_is_placed_when_a_station_with_its_label_appears() {
        let mut doc = cave();
        let h = parse_header(&header("w1", "", " Z Z 9 ", 1), None).unwrap();
        go!(doc, attach(&doc, &h, &"11".repeat(32), 1));
        assert_eq!(
            Resolver::new(&doc).unplaced(),
            vec![entity_id("w1")],
            "no station ZZ9 yet: waiting"
        );
        // a station labelled zz9 is added to the survey (a new leg from A4)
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
            Resolver::new(&doc).station_of(entity_id("w1")),
            Some(zz9),
            "case and spaces ignored; derived, nothing was rewritten"
        );
    }

    #[test]
    fn a_station_id_is_matched_by_id_only_and_a_label_tie_goes_to_the_first_in_survey_order() {
        let mut doc = cave();
        let order = survey_order(&doc);
        let (first, second) = (order[0].0, order[1].0);
        // a shot with a station id that is not in the cave does NOT fall back to its label
        let ghost = parse_header(
            &header("g1", &Id::from_name("not-in-cave").to_string(), "A2", 1),
            None,
        )
        .unwrap();
        go!(doc, attach(&doc, &ghost, &"22".repeat(32), 1));
        assert_eq!(Resolver::new(&doc).station_of(entity_id("g1")), None);
        // two stations with one label: the first in survey order wins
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
        go!(
            doc,
            attach(
                &doc,
                &parse_header(&header("t1", "", "Dup", 2), None).unwrap(),
                &"33".repeat(32),
                1
            )
        );
        assert_eq!(Resolver::new(&doc).station_of(entity_id("t1")), Some(first));
        // by id it is that station, whatever the label says
        let by_id = parse_header(&header("i1", &second.to_string(), "DUP", 3), None).unwrap();
        go!(doc, attach(&doc, &by_id, &"44".repeat(32), 1));
        assert_eq!(
            Resolver::new(&doc).station_of(entity_id("i1")),
            Some(second)
        );
    }

    #[test]
    fn a_persons_choice_overrides_and_survives_re_attaching() {
        let mut doc = cave();
        let (a1, a3) = (station(&doc, "A1"), station(&doc, "A3"));
        let h = parse_header(&header("p1", &a1.to_string(), "", 1), None).unwrap();
        go!(doc, attach(&doc, &h, &"55".repeat(32), 9));
        go!(doc, place(&doc, entity_id("p1"), Some(a3)).unwrap());
        assert_eq!(Resolver::new(&doc).station_of(entity_id("p1")), Some(a3));
        // Capture re-uploads the shot (a new file): attaching again updates the file's identity, not the person's choice
        go!(doc, attach(&doc, &h, &"66".repeat(32), 10));
        assert_eq!(
            doc.entity(entity_id("p1")).unwrap().text(Field::LidarSha),
            "66".repeat(32)
        );
        assert_eq!(Resolver::new(&doc).station_of(entity_id("p1")), Some(a3));
        // taking the choice back lets the header decide again
        go!(doc, place(&doc, entity_id("p1"), None).unwrap());
        assert_eq!(Resolver::new(&doc).station_of(entity_id("p1")), Some(a1));
        // pose and removal; several shots at one station
        let pose: BTreeMap<String, String> = [("rotation".into(), "90".into())].into();
        go!(doc, set_pose(&doc, entity_id("p1"), pose.clone()).unwrap());
        assert_eq!(
            doc.entity(entity_id("p1")).unwrap().map(Field::LidarPose),
            pose
        );
        go!(
            doc,
            attach(
                &doc,
                &parse_header(&header("p2", &a1.to_string(), "", 5), None).unwrap(),
                &"77".repeat(32),
                1
            )
        );
        assert_eq!(Resolver::new(&doc).shots_at(a1).len(), 2);
        go!(doc, remove(&doc, entity_id("p2")).unwrap());
        assert_eq!(Resolver::new(&doc).shots_at(a1), vec![entity_id("p1")]);
        assert!(place(&doc, entity_id("nope"), None).is_err());
    }

    #[test]
    fn renaming_a_station_keeps_its_shots() {
        let mut doc = cave();
        let a2 = station(&doc, "A2");
        go!(
            doc,
            attach(
                &doc,
                &parse_header(&header("r1", &a2.to_string(), "old", 1), None).unwrap(),
                &"88".repeat(32),
                1
            )
        );
        go!(
            doc,
            vec![Action::Set {
                id: a2,
                field: Field::StationLabel,
                value: Value::Text("renamed".into())
            }]
        );
        assert_eq!(
            Resolver::new(&doc).shots_at(a2),
            vec![entity_id("r1")],
            "by id: the shot follows a rename"
        );
    }

    #[test]
    fn a_header_is_checked() {
        assert_eq!(
            parse_header(&header("s", "", "", 1), Some("other")),
            Err(LidarError::WrongCave)
        );
        assert_eq!(
            parse_header(&header("../x", "", "", 1), None),
            Err(LidarError::BadShotId)
        );
        assert_eq!(
            parse_header(&header("", "", "", 1), None),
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
    }

    #[test]
    fn two_devices_attaching_the_same_shot_agree() {
        let base = cave();
        let h = parse_header(REAL, None).unwrap();
        let mut a = Document::from_json(&base.to_json(), ActorId(10)).unwrap();
        let mut b = Document::from_json(&base.to_json(), ActorId(20)).unwrap();
        go!(a, attach(&a, &h, &"99".repeat(32), 9));
        go!(b, attach(&b, &h, &"99".repeat(32), 9));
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
