//! A clip's depth for the browser: a depth file is loaded once per clip (kept in this module by the clip's id), then
//! its frames are read for the Depth colour and its picks measured. Thin wrappers; the format and maths are in `cave-depth`.

use crate::DOC;
use cave_photo::place::{Placed, place_clip, survey_stations};
use cave_survey::Vec3;
use std::cell::RefCell;
use std::collections::HashMap;
use wasm_bindgen::prelude::*;

thread_local! {
    pub(crate) static FILES: RefCell<HashMap<String, cave_depth::DepthFile>> = RefCell::new(HashMap::new());
}

/// Loads a clip's depth file under `key` (the photo id), checked against the clip's SHA-256. Gives back
/// `{source, frames, width, height, video_width, video_height, rotation}` (the clip's sensor-way-up size and how it is
/// turned for showing, so the page can lay a depth frame over the clip as shown) or `error: ...`.
#[wasm_bindgen]
pub fn depth_load(key: &str, bytes: &[u8], clip_sha: &str) -> String {
    match cave_depth::read(bytes, Some(clip_sha)) {
        Ok(f) => {
            let h = &f.header;
            let out = serde_json::json!({ "source": h.source, "frames": f.len(), "width": h.width, "height": h.height, "video_width": h.video_width, "video_height": h.video_height, "rotation": h.video_rotation }).to_string();
            FILES.with(|m| m.borrow_mut().insert(key.to_string(), f));
            out
        }
        Err(e) => format!("error: {e}"),
    }
}

/// The millimetres (row by row, 0 for no reading) of the frame nearest `t` seconds; empty when there is none.
#[wasm_bindgen]
pub fn depth_frame(key: &str, t: f64) -> Vec<u16> {
    FILES.with(|m| {
        m.borrow()
            .get(key)
            .and_then(|f| f.frame_at(t).and_then(|i| f.frame(i).ok()))
            .unwrap_or_default()
    })
}

/// Which frame (0-based) is nearest `t` seconds, or -1 when there is none: the Depth colour redraws its tint only
/// when this changes (about 10 times a second), not on every animation frame.
#[wasm_bindgen]
pub fn depth_frame_index(key: &str, t: f64) -> i32 {
    FILES.with(|m| {
        m.borrow()
            .get(key)
            .and_then(|f| f.frame_at(t))
            .map_or(-1, |i| i as i32)
    })
}

/// Where depth frame `i` sits on the picture at `t` seconds: `[a, b, c, d, e, f]` in depth pixels, a canvas
/// `transform` (see `cave_depth::DepthFile::warp_at`); the identity when nothing is loaded.
#[wasm_bindgen]
pub fn depth_warp(key: &str, i: u32, t: f64) -> Vec<f64> {
    FILES.with(|m| {
        m.borrow()
            .get(key)
            .map_or([1.0, 0.0, 0.0, 1.0, 0.0, 0.0], |f| f.warp_at(i as usize, t))
            .to_vec()
    })
}

/// Measures at `t` seconds: the pick (`ax`, `ay`) and, unless `bx` is not a number, a second pick. JSON `Measure`
/// (see `cave_depth::Measure`) or `null` (no reading there, or no depth loaded).
#[wasm_bindgen]
pub fn depth_measure(key: &str, t: f64, ax: f64, ay: f64, bx: f64, by: f64) -> String {
    FILES.with(|m| {
        let b = (bx.is_finite() && by.is_finite()).then_some((bx, by));
        let out = m
            .borrow()
            .get(key)
            .and_then(|f| f.measure(t, (ax, ay), b).ok().flatten());
        serde_json::to_string(&out).unwrap_or_else(|_| "null".into())
    })
}

/// Forgets a loaded depth file.
#[wasm_bindgen]
pub fn depth_drop(key: &str) {
    FILES.with(|m| m.borrow_mut().remove(key));
}

/// Height of a hand-held phone above the station mark when a clip is placed by the compass alone, metres.
const HANDHELD_HEIGHT_M: f64 = 1.5;

/// Places the clip `key` by its depth file's cards against the cave as it is now (derived, never stored), with its
/// station's survey position.
pub(crate) fn placed(key: &str) -> Option<(Placed, Vec3)> {
    let (cards, north) = FILES.with(|m| {
        m.borrow()
            .get(key)
            .map(|f| (f.header.cards.clone(), f.header.north_aligned))
    })?;
    DOC.with(|d| {
        let slot = d.borrow();
        let doc = slot.as_ref()?;
        let e = doc.entity(key.parse().ok()?)?;
        let (stations, legs) = survey_stations(doc);
        let p = place_clip(
            &stations,
            &legs,
            e.reference(cave_doc::Field::PhotoStation),
            e.flag(cave_doc::Field::PhotoStationChosen),
            &cards,
            north,
        );
        let sid: cave_id::Id = p.place.station.as_deref()?.parse().ok()?;
        let o = stations.iter().find(|s| s.id == sid)?.pos;
        Some((p, o))
    })
}

/// The survey position of the station the clip is stored at (the standing one): where the compass places it.
fn standing_pos(key: &str) -> Option<Vec3> {
    DOC.with(|d| {
        let slot = d.borrow();
        let doc = slot.as_ref()?;
        let s = doc
            .entity(key.parse().ok()?)?
            .reference(cave_doc::Field::PhotoStation)?;
        let (stations, _) = survey_stations(doc);
        stations.iter().find(|x| x.id == s).map(|x| x.pos)
    })
}

/// The station a card-placed clip was taken at (id, label): the CURRENT card's. `None` when not placed by cards.
pub(crate) fn placed_station(key: &str) -> Option<(String, String)> {
    let (p, _) = placed(key)?;
    if !p.place.by_cards {
        return None;
    }
    Some((p.place.station?, p.place.label))
}

/// The seed a clip's thinning uses: from its id, so the same clip always keeps the same points.
pub(crate) fn seed_of(key: &str) -> u64 {
    cave_id::Id::from_name(key).as_u128() as u64
}

/// The part of clip `key` that plays (its trim span, `cave_photo::span_of`), seconds; everything when it has none or is
/// not in the cave. Depth outside it stays in the file and comes back when the span is widened.
pub(crate) fn span_of(key: &str) -> (f64, f64) {
    DOC.with(|d| {
        let slot = d.borrow();
        slot.as_ref()
            .and_then(|doc| doc.entity(crate::parse_id(key)?))
            .and_then(cave_photo::span_of)
            .map_or((f64::NEG_INFINITY, f64::INFINITY), |[a, b]| (a, b))
    })
}

/// How the clip `key` is placed: JSON `ClipPlace` (see `cave_photo::place`) with `origin` ([x, y, z]: its station's
/// survey position), `first_card` (seconds into the clip when the first card was accepted, or null) and `direction`
/// (its direction is known: by the cards, a north-aligned frame or the heading measured at the start; false with no
/// heading, as on a pitch, and then it has no points). `null` when no
/// depth is loaded for it or its station is not in the survey.
#[wasm_bindgen]
pub fn clip_place(key: &str) -> String {
    let first = FILES.with(|m| {
        m.borrow()
            .get(key)
            .and_then(|f| f.header.card_times.iter().map(|c| c.1).reduce(f64::min))
    });
    match placed(key) {
        Some((p, o)) => {
            let mut v = serde_json::to_value(&p.place).unwrap_or_default();
            v["origin"] = serde_json::json!([o.x, o.y, o.z]);
            v["first_card"] = serde_json::json!(first);
            v["direction"] = serde_json::json!(p.place.by_cards || compass_rigid(key, o).is_some());
            v.to_string()
        }
        None => "null".into(),
    }
}

/// The heading measured when the clip started (`PhotoHeading`) turned by the person's correction (`PhotoHeadingTurn`),
/// degrees true (plus the declination, as photos show it), and that correction alone (0 with no reading). A heading
/// typed for a clip with no reading (`PhotoHeadingGiven`) never counts: it is a person's guess for the list and the
/// map arrow, and depth is never placed by a guess. No reading means no bearing.
fn start_heading(key: &str) -> (Option<f64>, f64) {
    DOC.with(|d| {
        let slot = d.borrow();
        let found = slot.as_ref().and_then(|doc| {
            let id = key.parse().ok()?;
            let e = doc.entity(id)?;
            let reading = e.number(cave_doc::Field::PhotoHeading)?;
            let turn = e.number(cave_doc::Field::PhotoHeadingTurn).unwrap_or(0.0);
            let dec = cave_photo::Resolver::new(doc).info(id)?.declination;
            Some((cave_photo::display_heading(Some(reading + turn), dec), turn))
        });
        found.unwrap_or((None, 0.0))
    })
}

/// The compass placement at the standing station, as a turn-and-shift on survey axes of the capture frame: as it
/// stands in a north-aligned frame (ARKit `.gravityAndHeading`, iPhone), else turned by the heading measured when the
/// clip started (ARCore, Android). Either way the person's heading correction (`PhotoHeadingTurn`) turns it about the
/// phone: on a north-aligned frame as a turn of its north, on the other as part of the start heading. A heading typed
/// for a clip with no reading never places it ([`start_heading`]): with no north-aligned frame and no reading it is
/// `None` (no heading means no bearing, and none is invented). A clip placed by its cards never comes here: the cards
/// are authoritative and a heading correction does not move it ([`mapping_of`]).
fn compass_rigid(key: &str, origin: Vec3) -> Option<cave_depth::cards::Rigid> {
    let (north, start, forward) = FILES.with(|m| {
        m.borrow()
            .get(key)
            .map(|f| (f.header.north_aligned, f.header.start_camera, f.forward(0)))
    })?;
    let (heading, turn) = start_heading(key);
    let c = if north {
        let mut c = cave_depth::cards::from_compass(origin, start, HANDHELD_HEIGHT_M)?;
        c.turn_deg = (c.turn_deg + turn).rem_euclid(360.0);
        c
    } else {
        cave_depth::cards::from_heading(origin, start, HANDHELD_HEIGHT_M, forward?, heading?)?
    };
    Some(cave_depth::cards::Rigid::of_placement(&c))
}

/// How capture-frame points reach the survey: by the cards when they place the clip (locked; a heading correction is
/// ignored, the cards are authoritative), else by the compass in a north-aligned frame or by the start heading (faint,
/// approximate; both turned by the heading correction, [`compass_rigid`]). `None` when neither.
pub(crate) fn mapping(key: &str) -> Option<(cave_depth::cards::Rigid, Vec3, bool)> {
    let (p, origin) = placed(key)?;
    mapping_of(key, p, origin)
}

/// [`mapping`] for a placement already made.
fn mapping_of(
    key: &str,
    p: Placed,
    origin: Vec3,
) -> Option<(cave_depth::cards::Rigid, Vec3, bool)> {
    match p.rigid.filter(|_| p.place.by_cards) {
        Some(r) => Some((r, origin, false)),
        None => compass_rigid(key, origin).map(|r| (r, origin, true)),
    }
}

/// Every loaded clip placed at `station` (an id as text: the CURRENT card's station when placed by cards, else the
/// standing one) whose direction is known, merged: all their depth points (every 2nd frame, every 4th depth pixel,
/// none thinned) in absolute survey metres, how many clips gave them and how many of those are placed by the compass
/// alone (faint). Clips in id order, so the merge never depends on load order. Only each clip's trim span counts
/// (`span_of`).
pub(crate) fn station_cloud(station: &str) -> (Vec<[f64; 3]>, usize, usize) {
    let mut keys: Vec<String> = FILES.with(|m| m.borrow().keys().cloned().collect());
    keys.sort();
    let (mut pts, mut clips, mut faint) = (Vec::new(), 0, 0);
    for key in keys {
        let Some((p, origin)) = placed(&key) else {
            continue;
        };
        if p.place.station.as_deref() != Some(station) {
            continue;
        }
        let Some((r, _, dim)) = mapping_of(&key, p, origin) else {
            continue;
        };
        let cloud = FILES
            .with(|m| {
                m.borrow().get(&key).and_then(|f| {
                    let (a, b) = span_of(&key);
                    f.cloud_between(a, b, 2, 4, 1.0, seed_of(&key)).ok()
                })
            })
            .unwrap_or_default();
        clips += 1;
        faint += usize::from(dim);
        pts.extend(cloud.into_iter().map(|(q, _)| {
            let v = r.apply(cave_depth::cards::capture_to_survey(q));
            [v.x, v.y, v.z]
        }));
    }
    (pts, clips, faint)
}

/// The clip's depth points from frames up to `upto` seconds (every `every`-th frame, every `stride`-th depth pixel,
/// thinned to about `keep` of them, seeded by the clip), survey metres relative to its station, each with its distance
/// from the camera: x y z d per point. Placed by the cards when they place the clip, else by the compass pose at the
/// standing station (drawn faint: see `clip_cloud_faint`): as it stands in a north-aligned frame (iPhone), else turned
/// by the heading measured when it started (Android). Empty with no heading at all (as on a pitch): no bearing is
/// invented (CLAUDE.md, the vertical bearing trap). Only the clip's trim span counts (`span_of`).
#[wasm_bindgen]
pub fn clip_cloud(key: &str, upto: f64, every: usize, stride: usize, keep: f64) -> Vec<f32> {
    let Some((r, o, _)) = mapping(key) else {
        return Vec::new();
    };
    let pts = FILES
        .with(|m| {
            m.borrow().get(key).and_then(|f| {
                let (a, b) = span_of(key);
                f.cloud_between(a, upto.min(b), every, stride, keep, seed_of(key))
                    .ok()
            })
        })
        .unwrap_or_default();
    pts.into_iter()
        .flat_map(|(p, d)| {
            let v = r.apply(cave_depth::cards::capture_to_survey(p));
            [
                (v.x - o.x) as f32,
                (v.y - o.y) as f32,
                (v.z - o.z) as f32,
                d as f32,
            ]
        })
        .collect()
}

/// True when the clip is not placed by its cards: its points (if its direction is known) are placed by the compass alone,
/// approximate, and drawn faint.
#[wasm_bindgen]
pub fn clip_cloud_faint(key: &str) -> bool {
    mapping(key).is_none_or(|m| m.2)
}

/// The change from the compass placement to the card placement, for the 3D view's snap when the first card is
/// accepted: JSON `{yaw, shift: [x, y, z]}` acting on points relative to the station (`null` when there is nothing to snap).
#[wasm_bindgen]
pub fn clip_snap(key: &str) -> String {
    let snap = (|| {
        let (p, o) = placed(key)?;
        let cards = p.rigid.filter(|_| p.place.by_cards)?;
        // the compass placed it at the standing station; the first card moves it to where the cards put it
        let compass = compass_rigid(key, standing_pos(key)?)?;
        // delta = cards after compass⁻¹, then made relative to the station: shift' = R·o + s − o
        let d = cards.then_after(&compass.inverse());
        let ro = d.turn(o);
        Some(
            serde_json::json!({ "yaw": d.yaw, "shift": [ro.x + d.shift.x - o.x, ro.y + d.shift.y - o.y, ro.z + d.shift.z - o.z] }),
        )
    })();
    snap.map_or_else(|| "null".into(), |v| v.to_string())
}

/// The phone's path during the clip up to `upto` seconds, relative to its station: x y z per point (start first). Only
/// the clip's trim span counts (`span_of`).
#[wasm_bindgen]
pub fn clip_path(key: &str, upto: f64) -> Vec<f32> {
    let Some((r, o, _)) = mapping(key) else {
        return Vec::new();
    };
    let path = FILES
        .with(|m| m.borrow().get(key).map(|f| f.path()))
        .unwrap_or_default();
    let (a, b) = span_of(key);
    path.into_iter()
        .filter(|(t, _)| *t >= a && *t <= upto.min(b))
        .flat_map(|(_, p)| {
            let v = r.apply(cave_depth::cards::capture_to_survey(p));
            [(v.x - o.x) as f32, (v.y - o.y) as f32, (v.z - o.z) as f32]
        })
        .collect()
}

/// The clip's direction from its tracked pose when placed by cards: JSON `[[t, heading (true), tilt], …]` (no heading
/// beyond 80° of tilt), only the frames inside the clip's trim span (`span_of`); `[]` when not placed by cards (the
/// compass track stands).
#[wasm_bindgen]
pub fn clip_pose_track(key: &str) -> String {
    let Some((r, _, false)) = mapping(key) else {
        return "[]".into();
    };
    let (a, b) = span_of(key);
    let out: Vec<(f64, Option<f64>, f64)> = FILES.with(|m| {
        m.borrow()
            .get(key)
            .map(|f| {
                (0..f.len())
                    .filter(|&i| (a..=b).contains(&f.time_of(i)))
                    .filter_map(|i| {
                        let d = r.turn(cave_depth::cards::capture_to_survey(f.forward(i)?));
                        let tilt = (d.z / d.norm().max(1e-12))
                            .clamp(-1.0, 1.0)
                            .asin()
                            .to_degrees();
                        let heading =
                            (tilt.abs() <= 80.0).then(|| cave_depth::cards::bearing_deg(d.x, d.y));
                        Some((f.time_of(i), heading, tilt))
                    })
                    .collect()
            })
            .unwrap_or_default()
    });
    serde_json::to_string(&out).unwrap_or_else(|_| "[]".into())
}

#[cfg(test)]
mod tests {
    use super::*;
    use cave_depth::{Header, Lens, Source, VERSION, write};

    #[test]
    fn a_depth_file_is_loaded_once_then_read_and_measured() {
        let sha = "ab".repeat(32);
        let h = Header {
            version: VERSION,
            source: Source::Lidar,
            width: 256,
            height: 192,
            video_width: 960,
            video_height: 720,
            lens: Lens {
                fx: 200.0,
                fy: 200.0,
                cx: 128.0,
                cy: 96.0,
            },
            clip_sha: sha.clone(),
            north_aligned: true,
            start_camera: [0.0, 0.0, 0.0],
            cards: Vec::new(),
            card_times: Vec::new(),
            posed: false,
            video_rotation: 0,
        };
        let bytes = write(&h, &[(0.0, vec![2000u16; 256 * 192])]);
        assert!(
            depth_load("k", &bytes, &"cd".repeat(32)).starts_with("error"),
            "another clip's depth is refused"
        );
        let info: serde_json::Value = serde_json::from_str(&depth_load("k", &bytes, &sha)).unwrap();
        assert_eq!(
            (info["source"].as_str(), info["frames"].as_u64()),
            (Some("lidar"), Some(1))
        );
        assert_eq!(
            (info["video_width"].as_u64(), info["rotation"].as_u64()),
            (Some(960), Some(0))
        );
        assert_eq!(depth_frame("k", 0.3).len(), 256 * 192);
        let m: serde_json::Value =
            serde_json::from_str(&depth_measure("k", 0.0, 105.0, 360.0, 855.0, 360.0)).unwrap();
        assert!((m["between"].as_f64().unwrap() - 2.0).abs() < 1e-9);
        assert!(
            depth_measure("k", 0.0, 480.0, 360.0, f64::NAN, f64::NAN).contains("\"between\":null")
        );
        depth_drop("k");
        assert_eq!(
            depth_measure("k", 0.0, 480.0, 360.0, f64::NAN, f64::NAN),
            "null"
        );
    }
    #[test]
    fn a_clip_placed_by_its_cards_lists_at_the_current_cards_station_and_its_points_are_screen_only()
     {
        assert!(
            !crate::open_demo(include_str!(
                "../../cave-survey/tests/golden/PitfallCave.json"
            ))
            .starts_with("error")
        );
        let (a, b, pa, pb) = DOC.with(|d| {
            let slot = d.borrow();
            let doc = slot.as_ref().unwrap();
            let (st, legs) = survey_stations(doc);
            let pos = |i: cave_id::Id| st.iter().find(|s| s.id == i).map(|s| s.pos);
            let &(x, y) = legs
                .iter()
                .find(|(x, y)| {
                    pos(*x)
                        .zip(pos(*y))
                        .is_some_and(|(p, q)| q.minus(p).horizontal() > 1.0)
                })
                .unwrap();
            (x, y, pos(x).unwrap(), pos(y).unwrap())
        });
        let sha = "ab".repeat(32);
        // the clip is stored at b (the session's station); its CURRENT card is on a, FORWARD on b, in a north-aligned frame
        // shifted from the survey (so the compass placement and the card placement differ)
        let r: serde_json::Value = serde_json::from_str(&crate::photos::photo_add(&serde_json::json!({"ext": "mov", "sha": sha, "size": 5, "station": b.to_string(), "seconds": 3.0}).to_string(), "photos")).unwrap();
        let pid = r["id"].as_str().unwrap().to_string();
        let off = Vec3::new(0.4, -0.3, 0.0);
        let cap = |p: Vec3| [p.x + off.x, p.z + off.z, -(p.y + off.y)];
        let card = |id: u32, p: Vec3| cave_depth::cards::CardSeen {
            id,
            word: String::new(),
            point: cap(p),
            corners: Vec::new(),
            sightings: 12,
            spread_m: 0.01,
        };
        let eye = Vec3::new(pa.x, pa.y, pa.z + 1.5);
        let h = Header {
            version: VERSION,
            source: Source::Lidar,
            width: 256,
            height: 192,
            video_width: 960,
            video_height: 720,
            lens: Lens {
                fx: 200.0,
                fy: 200.0,
                cx: 128.0,
                cy: 96.0,
            },
            clip_sha: sha.clone(),
            north_aligned: true,
            start_camera: cap(eye),
            cards: vec![card(2, pa), card(12, pb)],
            card_times: vec![(2, 1.0), (12, 1.4)],
            posed: true,
            video_rotation: 0,
        };
        let c = cap(eye);
        let pose: [f32; 12] = [
            1.0,
            0.0,
            0.0,
            c[0] as f32,
            0.0,
            1.0,
            0.0,
            c[1] as f32,
            0.0,
            0.0,
            1.0,
            c[2] as f32,
        ];
        let bytes = cave_depth::write_posed(
            &h,
            &[
                (0.5, pose, vec![2000u16; 256 * 192]),
                (2.0, pose, vec![2000u16; 256 * 192]),
            ],
        );
        let layers = |dxf: &str| dxf.matches("\nLAYER\n").count();
        let sheet = crate::sheets::sheet_new("check", "ANSI B -- 17 x 11", false, 0.0, 0.0, 0.0);
        let before = (
            crate::sheets::sheet_render(&sheet, -1),
            layers(&crate::save_dxf(true)),
        );
        assert!(!depth_load(&pid, &bytes, &sha).starts_with("error"));
        let place: serde_json::Value = serde_json::from_str(&clip_place(&pid)).unwrap();
        assert_eq!(
            (place["by_cards"].as_bool(), place["station"].as_str()),
            (Some(true), Some(a.to_string().as_str())),
            "the CURRENT card's station"
        );
        assert_eq!(place["first_card"], 1.0);
        let list: Vec<serde_json::Value> =
            serde_json::from_str(&crate::photos::photo_list()).unwrap();
        assert_eq!(
            list.iter().find(|p| p["id"] == pid.as_str()).unwrap()["station"],
            a.to_string()
        );
        assert!(
            !clip_cloud_faint(&pid),
            "placed by cards: locked to the survey"
        );
        let early = clip_cloud(&pid, 0.6, 1, 64, 1.0);
        let all = clip_cloud(&pid, 2.5, 1, 64, 1.0);
        assert!(
            !early.is_empty() && all.len() > early.len(),
            "the cloud fills in as the clip plays"
        );
        assert!(
            clip_cloud(&pid, 2.5, 1, 64, 0.1).len() < all.len(),
            "thinned by default"
        );
        let snap: serde_json::Value = serde_json::from_str(&clip_snap(&pid)).unwrap();
        assert!(
            snap["yaw"].as_f64().unwrap().abs() < 1e-9,
            "both north-aligned: the snap is a shift"
        );
        // the compass put the phone 1.5 m above b; the cards put it 1.5 m above a: the snap moves the one onto the other
        let moved = pa.minus(pb);
        for (k, v) in [moved.x, moved.y, moved.z].into_iter().enumerate() {
            assert!(
                (snap["shift"][k].as_f64().unwrap() - v).abs() < 1e-6,
                "from the standing station to the CURRENT card's: {snap}"
            );
        }
        assert_eq!(
            clip_path(&pid, 2.5).len(),
            6,
            "two posed frames, x y z each"
        );
        assert_eq!(
            serde_json::from_str::<Vec<serde_json::Value>>(&clip_pose_track(&pid))
                .unwrap()
                .len(),
            2
        );
        assert_eq!(
            (
                crate::sheets::sheet_render(&sheet, -1),
                layers(&crate::save_dxf(true))
            ),
            before,
            "depth points are never printed or exported"
        );

        // the same recording with no cards: placed at the standing station by the compass, no points in the survey
        let sha2 = "cd".repeat(32);
        let r2: serde_json::Value = serde_json::from_str(&crate::photos::photo_add(&serde_json::json!({"ext": "mov", "sha": sha2, "size": 5, "station": b.to_string(), "seconds": 3.0}).to_string(), "photos")).unwrap();
        let pid2 = r2["id"].as_str().unwrap().to_string();
        let h2 = Header {
            clip_sha: sha2.clone(),
            cards: Vec::new(),
            card_times: Vec::new(),
            ..h
        };
        let bytes2 = cave_depth::write_posed(
            &h2,
            &[
                (0.5, pose, vec![2000u16; 256 * 192]),
                (2.0, pose, vec![2000u16; 256 * 192]),
            ],
        );
        assert!(!depth_load(&pid2, &bytes2, &sha2).starts_with("error"));
        let place2: serde_json::Value = serde_json::from_str(&clip_place(&pid2)).unwrap();
        assert_eq!(place2["by_cards"].as_bool(), Some(false));
        assert_eq!(place2["direction"].as_bool(), Some(true));
        let compass = clip_cloud(&pid2, 2.5, 1, 64, 1.0);
        assert_eq!(
            compass.len(),
            all.len(),
            "placed by the compass: the same points, placed at the standing station"
        );
        assert!(clip_cloud_faint(&pid2), "placed by the compass: faint");
        // the compass puts the phone 1.5 m above b, the cards 1.5 m above a: relative to its own station each cloud
        // sits the same way (both frames north-aligned), so the two agree point for point
        for (k, (c, d)) in compass.chunks(4).zip(all.chunks(4)).enumerate() {
            for i in 0..4 {
                assert!(
                    (c[i] - d[i]).abs() < 1e-3,
                    "point {k}: compass and cards agree relative to the station ({c:?} vs {d:?})"
                );
            }
        }
        assert!(
            !clip_cloud(&pid, 2.5, 1, 64, 1.0).is_empty() && !clip_cloud_faint(&pid),
            "the card-placed clip is unchanged"
        );

        // a recording whose frame is not north-aligned (Android): turned by the heading measured when it started.
        // The phone read 90° (magnetic) with the camera looking along capture −z, so capture "north" is survey east.
        let unaligned = |sha: &str, heading: Option<f64>| {
            let r: serde_json::Value = serde_json::from_str(&crate::photos::photo_add(&serde_json::json!({"ext": "mov", "sha": sha, "size": 5, "station": b.to_string(), "seconds": 3.0, "heading": heading, "tilt": 0.0}).to_string(), "photos")).unwrap();
            let pid = r["id"].as_str().unwrap().to_string();
            let h = Header {
                clip_sha: sha.to_string(),
                north_aligned: false,
                cards: Vec::new(),
                card_times: Vec::new(),
                ..h2.clone()
            };
            let bytes = cave_depth::write_posed(
                &h,
                &[
                    (0.5, pose, vec![2000u16; 256 * 192]),
                    (2.0, pose, vec![2000u16; 256 * 192]),
                ],
            );
            assert!(!depth_load(&pid, &bytes, sha).starts_with("error"));
            pid
        };
        let pid4 = unaligned(&"12".repeat(32), Some(90.0));
        let place4: serde_json::Value = serde_json::from_str(&clip_place(&pid4)).unwrap();
        assert_eq!(place4["direction"].as_bool(), Some(true));
        let turned = clip_cloud(&pid4, 2.5, 1, 64, 1.0);
        assert!(
            clip_cloud_faint(&pid4),
            "placed by the start heading: faint"
        );
        assert_eq!(turned.len(), all.len());
        let dec = DOC
            .with(|d| cave_photo::declination_at(d.borrow().as_ref().unwrap(), b).unwrap_or(0.0));
        let (s, c) = (-dec).to_radians().sin_cos(); // the north-aligned cloud turned clockwise by 90° + declination
        for (k, (t, n)) in turned.chunks(4).zip(all.chunks(4)).enumerate() {
            // the north-aligned cloud has the camera looking north; turning bearings by 90°+dec: (x, y) -> (y, -x) then by dec
            let (x, y) = (n[1] as f64, -(n[0] as f64));
            let want = (x * c - y * s, x * s + y * c);
            assert!(
                (t[0] as f64 - want.0).abs() < 1e-3
                    && (t[1] as f64 - want.1).abs() < 1e-3
                    && (t[2] - n[2]).abs() < 1e-3,
                "point {k}: turned by the start heading ({t:?} vs {n:?}, declination {dec})"
            );
        }

        // no heading at all (a pitch) and no north: nothing is placed, no bearing invented
        let pid3 = unaligned(&"ef".repeat(32), None);
        let place3: serde_json::Value = serde_json::from_str(&clip_place(&pid3)).unwrap();
        assert_eq!(place3["direction"].as_bool(), Some(false));
        assert!(
            clip_cloud(&pid3, 2.5, 1, 64, 1.0).is_empty(),
            "no heading measured: no cloud rather than a made-up direction"
        );
        assert!(clip_path(&pid3, 2.5).is_empty());
        // a heading typed for it (it has no reading) is a guess for the list, never a placement
        assert_eq!(
            crate::photos::photo_set_heading_given(&pid3, 90.0, "photos"),
            "ok"
        );
        let place3: serde_json::Value = serde_json::from_str(&clip_place(&pid3)).unwrap();
        assert_eq!(
            place3["direction"].as_bool(),
            Some(false),
            "a typed heading never places depth"
        );
        assert!(clip_cloud(&pid3, 2.5, 1, 64, 1.0).is_empty());

        // a person's heading correction turns the compass placement on both paths, about the phone
        let clip_with = |sha: &str, heading: f64, north: bool, cards: bool| {
            let r: serde_json::Value = serde_json::from_str(&crate::photos::photo_add(&serde_json::json!({"ext": "mov", "sha": sha, "size": 5, "station": b.to_string(), "seconds": 3.0, "heading": heading, "tilt": 0.0}).to_string(), "photos")).unwrap();
            let pid = r["id"].as_str().unwrap().to_string();
            let h = Header {
                clip_sha: sha.to_string(),
                north_aligned: north,
                cards: if cards {
                    vec![card(2, pa), card(12, pb)]
                } else {
                    Vec::new()
                },
                card_times: if cards {
                    vec![(2, 1.0), (12, 1.4)]
                } else {
                    Vec::new()
                },
                ..h2.clone()
            };
            let bytes = cave_depth::write_posed(
                &h,
                &[
                    (0.5, pose, vec![2000u16; 256 * 192]),
                    (2.0, pose, vec![2000u16; 256 * 192]),
                ],
            );
            assert!(!depth_load(&pid, &bytes, sha).starts_with("error"));
            pid
        };
        let same = |x: &[f32], y: &[f32], what: &str| {
            assert_eq!(x.len(), y.len(), "{what}");
            for (k, (p, q)) in x.chunks(4).zip(y.chunks(4)).enumerate() {
                assert!(
                    (0..3).all(|i| (p[i] - q[i]).abs() < 1e-3),
                    "{what}, point {k}: {p:?} vs {q:?}"
                );
            }
        };
        // iPhone (north-aligned): a turn of 90° turns its north; the cloud is the unturned one turned clockwise by 90°
        let pid5 = clip_with(&"34".repeat(32), 0.0, true, false);
        same(
            &clip_cloud(&pid5, 2.5, 1, 64, 1.0),
            &compass,
            "north-aligned with a reading and no turn: as before",
        );
        assert_eq!(
            crate::photos::photo_set_heading_turn(&pid5, 90.0, "photos"),
            "ok"
        );
        let want: Vec<f32> = compass
            .chunks(4)
            .flat_map(|n| [n[1], -n[0], n[2], n[3]])
            .collect();
        same(
            &clip_cloud(&pid5, 2.5, 1, 64, 1.0),
            &want,
            "north-aligned: turned by the correction",
        );
        // Android (start heading): a reading of 0° turned by 90° places it as a reading of 90° does
        let pid6 = clip_with(&"56".repeat(32), 0.0, false, false);
        assert_eq!(
            crate::photos::photo_set_heading_turn(&pid6, 90.0, "photos"),
            "ok"
        );
        same(
            &clip_cloud(&pid6, 2.5, 1, 64, 1.0),
            &turned,
            "start heading: the correction is part of it",
        );
        // placed by its cards: the cards are authoritative, a heading correction does not move it
        let pid7 = clip_with(&"78".repeat(32), 10.0, true, true);
        let before7 = clip_cloud(&pid7, 2.5, 1, 64, 1.0);
        assert!(!clip_cloud_faint(&pid7));
        assert_eq!(
            crate::photos::photo_set_heading_turn(&pid7, 45.0, "photos"),
            "ok"
        );
        same(
            &clip_cloud(&pid7, 2.5, 1, 64, 1.0),
            &before7,
            "card-placed: the turn is ignored",
        );
    }

    /// A clip like a real LiDAR recording: `n` posed frames 0.1 s apart (10 a second), 256×192, a rough wall 1–3 m away
    /// with a few millimetres of sensor noise and some holes (so the frames deflate to tens of kB, as real ones do),
    /// the camera turning slowly. Placed by two cards on Pitfall Cave. Gives the photo id and the file's bytes.
    fn lidar_clip(n: usize, sha: &str) -> (String, Vec<u8>) {
        assert!(
            !crate::open_demo(include_str!(
                "../../cave-survey/tests/golden/PitfallCave.json"
            ))
            .starts_with("error")
        );
        let (b, pa, pb) = DOC.with(|d| {
            let slot = d.borrow();
            let doc = slot.as_ref().unwrap();
            let (st, legs) = survey_stations(doc);
            let pos = |i: cave_id::Id| st.iter().find(|s| s.id == i).map(|s| s.pos);
            let &(x, y) = legs
                .iter()
                .find(|(x, y)| {
                    pos(*x)
                        .zip(pos(*y))
                        .is_some_and(|(p, q)| q.minus(p).horizontal() > 1.0)
                })
                .unwrap();
            (y, pos(x).unwrap(), pos(y).unwrap())
        });
        let r: serde_json::Value = serde_json::from_str(&crate::photos::photo_add(&serde_json::json!({"ext": "mov", "sha": sha, "size": 5, "station": b.to_string(), "seconds": n as f64 / 10.0}).to_string(), "photos")).unwrap();
        let pid = r["id"].as_str().unwrap().to_string();
        let cap = |p: Vec3| [p.x, p.z, -p.y];
        let card = |id: u32, p: Vec3| cave_depth::cards::CardSeen {
            id,
            word: String::new(),
            point: cap(p),
            corners: Vec::new(),
            sightings: 12,
            spread_m: 0.01,
        };
        let c = cap(Vec3::new(pa.x, pa.y, pa.z + 1.5));
        let h = Header {
            version: VERSION,
            source: Source::Lidar,
            width: 256,
            height: 192,
            video_width: 1920,
            video_height: 1440,
            lens: Lens {
                fx: 210.0,
                fy: 210.0,
                cx: 128.0,
                cy: 96.0,
            },
            clip_sha: sha.to_string(),
            north_aligned: true,
            start_camera: c,
            cards: vec![card(2, pa), card(12, pb)],
            card_times: vec![(2, 1.0), (12, 1.4)],
            posed: true,
            video_rotation: 90,
        };
        let mut seed = 0x2545_F491_4F6C_DD1Du64;
        let mut rnd = move || {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            seed
        };
        let frames: Vec<(f64, [f32; 12], Vec<u16>)> = (0..n)
            .map(|i| {
                let a = i as f32 * 0.01;
                let (s, co) = a.sin_cos();
                let pose = [
                    co,
                    0.0,
                    s,
                    c[0] as f32,
                    0.0,
                    1.0,
                    0.0,
                    c[1] as f32,
                    -s,
                    0.0,
                    co,
                    c[2] as f32,
                ];
                let mm = (0..256 * 192)
                    .map(|k| {
                        let (u, v) = ((k % 256) as f64, (k / 256) as f64);
                        let r = rnd();
                        if r % 211 == 0 {
                            return 0;
                        }
                        let wall =
                            2000.0 + 700.0 * ((u + i as f64 * 2.0) / 23.0).sin() * (v / 17.0).cos();
                        ((wall as i64 / 4) * 4 + if (r >> 8) % 4 == 0 { 4 } else { 0 }) as u16
                    })
                    .collect();
                (i as f64 / 10.0, pose, mm)
            })
            .collect();
        (pid, cave_depth::write_posed(&h, &frames))
    }

    /// What the desktop app is sent (the tube, which triangles of it are hidden, the patches) is the passage the browser
    /// draws, on a cave where a clip changed it.
    #[test]
    fn the_passage_in_parts_is_the_whole_passage() {
        let sha = "cd".repeat(32);
        let (pid, bytes) = lidar_clip(6, &sha);
        assert!(!depth_load(&pid, &bytes, &sha).starts_with("error"));
        crate::void::void_begin("all", true, "{}", 0.10);
        while !crate::void::step_with("all", 64, &cave_void::crew::Alone).3 {}
        for mode in ["surface", "source", "trip", "depth"] {
            let whole = crate::void::void_mesh("all", mode);
            let tube = crate::native::tube("all");
            let (hidden, patches) = crate::native::patches("all", mode);
            assert!(!patches[0].is_empty(), "the clip changed the passage");
            assert!(hidden.contains(&1) && hidden.contains(&0));
            assert_eq!(hidden.len() * 9, tube.buffers[0].len());
            let join = |b: usize| -> Vec<f32> {
                let kept = tube.buffers[b].chunks(9).zip(&hidden);
                let kept = kept.filter(|(_, h)| **h == 0).flat_map(|(t, _)| t);
                kept.chain(&patches[b]).copied().collect()
            };
            assert!(join(0) == whole.positions);
            assert!(join(1) == whole.normals);
            assert!(join(2) == whole.colors);
        }
    }

    /// Timings for a 30 s LiDAR clip (300 frames). `cargo test -p cave-wasm --release -- --ignored --nocapture clip_timings`.
    #[test]
    #[ignore]
    fn clip_timings() {
        use std::time::Instant;
        let sha = "ef".repeat(32);
        let (pid, bytes) = lidar_clip(300, &sha);
        let ms = |t: Instant| t.elapsed().as_secs_f64() * 1000.0;
        println!("depth file: {:.1} MB", bytes.len() as f64 / 1e6);
        let t = Instant::now();
        let f = cave_depth::read(&bytes, Some(&sha)).unwrap();
        println!("cave_depth::read: {:.2} ms", ms(t));
        let t = Instant::now();
        for i in 0..f.len() {
            std::hint::black_box(f.frame(i).unwrap());
        }
        println!("frame(i) average: {:.3} ms", ms(t) / f.len() as f64);
        assert!(!depth_load(&pid, &bytes, &sha).starts_with("error"));
        // the Depth colour while the clip plays: one call per screen refresh (60 a second) for the whole 30 s
        let t = Instant::now();
        for k in 0..1800 {
            std::hint::black_box(depth_frame(&pid, k as f64 / 60.0));
        }
        println!(
            "depth_frame while playing, 1800 calls: {:.1} ms total, {:.3} ms each",
            ms(t),
            ms(t) / 1800.0
        );
        let t = Instant::now();
        let place = clip_place(&pid);
        println!("clip_place: {:.2} ms", ms(t));
        assert!(place.contains("\"by_cards\":true"), "{place}");
        for upto in [1.0, 5.0, 15.0, 30.0, f64::INFINITY] {
            let t = Instant::now();
            let n = clip_cloud(&pid, upto, 2, 4, 0.15).len() / 4;
            println!("clip_cloud upto={upto}: {:.2} ms ({n} points)", ms(t));
        }
        // playback: a call about every 0.25 s of the clip (cloudOf's key), 30 s
        let t = Instant::now();
        for k in 1..=120 {
            std::hint::black_box(clip_cloud(&pid, k as f64 * 0.25, 2, 4, 0.15));
        }
        println!("playback, 120 calls (0.25 s apart): {:.1} ms total", ms(t));
    }

    #[test]
    fn a_trimmed_clip_shows_only_the_depth_inside_its_span() {
        let sha = "cd".repeat(32);
        let (pid, bytes) = lidar_clip(30, &sha);
        assert!(!depth_load(&pid, &bytes, &sha).starts_with("error"));
        let all = clip_cloud(&pid, f64::INFINITY, 1, 8, 1.0).len();
        assert!(all > 0);
        assert_eq!(clip_path(&pid, f64::INFINITY).len(), 30 * 3);
        assert_eq!(
            serde_json::from_str::<Vec<serde_json::Value>>(&clip_pose_track(&pid))
                .unwrap()
                .len(),
            30
        );
        assert_eq!(
            crate::photos::photo_set_trim(&pid, 1.0, 2.0, "photos"),
            "ok"
        );
        let some = clip_cloud(&pid, f64::INFINITY, 1, 8, 1.0).len();
        assert!(some > 0 && some < all, "{some} of {all}");
        assert_eq!(
            clip_path(&pid, f64::INFINITY).len(),
            11 * 3,
            "the frames from 1.0 to 2.0 s"
        );
        assert_eq!(
            serde_json::from_str::<Vec<serde_json::Value>>(&clip_pose_track(&pid))
                .unwrap()
                .len(),
            11,
            "the pose track keeps to the span too"
        );
        assert!(crate::undo("photos"));
        assert_eq!(
            clip_cloud(&pid, f64::INFINITY, 1, 8, 1.0).len(),
            all,
            "widened again: the points come back"
        );
        depth_drop(&pid);
    }
}
