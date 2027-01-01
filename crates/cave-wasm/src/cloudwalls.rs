//! Wall guides from the clips at a station for the browser: every loaded clip placed at the station is merged
//! (`depth::station_cloud`) and cut per view by `cave-cloudwalls`, each in the coordinates its panel draws in.
//! Derived and never stored; the maths is in `cave-cloudwalls`.

use crate::DOC;
use cave_cloudwalls::{Cut, Polyline, plan_walls, profile_walls, section_outline};
use cave_doc::Document;
use serde::Serialize;
use wasm_bindgen::prelude::*;

/// Distance between the Profile guide's bins along the axis, metres.
const PROFILE_STEP_M: f64 = 0.25;

/// The guides of one station (see [`station_clip_walls`]).
#[derive(Debug, Default, Serialize)]
struct Walls {
    plan: Vec<Polyline>,
    profile: Vec<Polyline>,
    profile_run: Option<String>,
    profile_by_run: Vec<(String, Vec<Polyline>)>,
    section: Option<Polyline>,
    clips: usize,
    faint: usize,
}

/// Wall guides from every loaded clip placed at `station_id` (cards or compass), merged, cut `height` above the
/// station and `thickness` thick, for the views named in `views` (JSON, e.g. `["plan","profile","section"]`).
/// JSON `{plan, profile, profile_run, profile_by_run, section, clips, faint}` or `error: ...`:
/// - `plan`: polylines in survey metres (x east, y north), absolute.
/// - `profile`: polylines in the Profile band's own `[s, z]` (distance along the run, elevation) of `profile_run`, the
///   first run (survey order) whose band holds the station; `profile_by_run` gives `[run, polylines]` for every run
///   holding it, so the panel draws the list of the run it shows. The axis is `profile_axes`' `along` at the station
///   (a pitch takes the nearest band leg's, as the panel places it).
/// - `section`: `[across, up]` metres from the station in the Section panel's own plane (`section_frame`'s right and
///   up, as `section_at` flattens its outline; a pitch's plane is level, `up` meaning north), or `null`.
///
/// Positions are the adjusted ones. Only clips whose depth is loaded (`depth_load`) count; a clip with no known
/// direction (no cards, no north, no heading) gives no points: no bearing is invented.
#[wasm_bindgen]
pub fn station_clip_walls(station_id: &str, height: f64, thickness: f64, views: &str) -> String {
    let views: Vec<String> = match serde_json::from_str(views) {
        Ok(v) => v,
        Err(e) => return format!("error: views: {e}"),
    };
    let (points, clips, faint) = crate::depth::station_cloud(station_id);
    DOC.with(|d| {
        let slot = d.borrow();
        let Some(doc) = slot.as_ref() else {
            return "error: no cave open".to_string();
        };
        let mut out = walls(doc, station_id, &points, height, thickness, &views);
        out.clips = clips;
        out.faint = faint;
        serde_json::to_string(&out).unwrap_or_else(|e| format!("error: {e}"))
    })
}

/// The guides from `points` (absolute survey metres) at `station` for each named view.
fn walls(
    doc: &Document,
    station: &str,
    points: &[[f64; 3]],
    height: f64,
    thickness: f64,
    views: &[String],
) -> Walls {
    let mut out = Walls::default();
    let Ok(id) = station.parse::<cave_id::Id>() else {
        return out;
    };
    let (stations, _) = cave_photo::place::survey_stations(doc);
    let Some(pos) = stations.iter().find(|s| s.id == id).map(|s| s.pos) else {
        return out;
    };
    if points.is_empty() {
        return out;
    }
    let at = [pos.x, pos.y, pos.z];
    let want = |v: &str| views.iter().any(|x| x == v);
    if want("plan") {
        out.plan = plan_walls(points, at, &Cut { height, thickness });
    }
    if want("profile") {
        for run in cave_scene::profiles(doc, true) {
            let Some(axis) = cave_scene::profile_axes(doc, &run.key, true)
                .and_then(|a| a.into_iter().find(|a| a.id == station))
            else {
                continue;
            };
            let lines = profile_walls(points, at, axis.along, PROFILE_STEP_M)
                .into_iter()
                .map(|mut l| {
                    for p in &mut l.points {
                        *p = [axis.s + p[0], axis.z + p[1]];
                    }
                    l
                })
                .collect();
            out.profile_by_run.push((run.key, lines));
        }
        if let Some((key, lines)) = out.profile_by_run.first() {
            out.profile_run = Some(key.clone());
            out.profile = lines.clone();
        }
    }
    if want("section")
        && let Some((r, u)) = cave_scene::section_frame(doc, true, id)
    {
        // into the panel's frame: (right, forward, up), forward = up × right, so the slab is across `forward`
        let f = [
            u[1] * r[2] - u[2] * r[1],
            u[2] * r[0] - u[0] * r[2],
            u[0] * r[1] - u[1] * r[0],
        ];
        let dot = |a: [f64; 3], b: [f64; 3]| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
        let local: Vec<[f64; 3]> = points
            .iter()
            .map(|p| {
                let w = [p[0] - at[0], p[1] - at[1], p[2] - at[2]];
                [dot(w, r), dot(w, f), dot(w, u)]
            })
            .collect();
        // normal +forward: across is +right, z is up; the panel's [right, up]
        out.section = section_outline(&local, [0.0; 3], [0.0, 1.0], thickness);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use cave_depth::{Header, Lens, Source, VERSION, write_posed};
    use cave_survey::Vec3;

    fn open(json: &str) {
        assert!(!crate::open_demo(json).starts_with("error"));
    }

    /// Survey stations (id, position) of the open cave.
    fn stations() -> Vec<(cave_id::Id, Vec3, String)> {
        DOC.with(|d| {
            let slot = d.borrow();
            let (st, _) = cave_photo::place::survey_stations(slot.as_ref().unwrap());
            st.into_iter().map(|s| (s.id, s.pos, s.label)).collect()
        })
    }

    fn with_doc<R>(f: impl FnOnce(&Document) -> R) -> R {
        DOC.with(|d| f(d.borrow().as_ref().unwrap()))
    }

    /// A compass-placed clip at `station`: north-aligned, the phone 1.5 m above the mark looking north at a flat wall
    /// `mm` away, two frames. Gives the photo id.
    fn wall_clip(station: cave_id::Id, at: Vec3, sha: &str, mm: u16) -> String {
        let r: serde_json::Value = serde_json::from_str(&crate::photos::photo_add(&serde_json::json!({"ext": "mov", "sha": sha, "size": 5, "station": station.to_string(), "seconds": 3.0}).to_string(), "photos")).unwrap();
        let pid = r["id"].as_str().unwrap().to_string();
        let c = [at.x, at.z + 1.5, -at.y];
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
            clip_sha: sha.to_string(),
            north_aligned: true,
            start_camera: c,
            cards: Vec::new(),
            card_times: Vec::new(),
            posed: true,
            video_rotation: 0,
        };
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
        let bytes = write_posed(
            &h,
            &[
                (0.5, pose, vec![mm; 256 * 192]),
                (2.0, pose, vec![mm; 256 * 192]),
            ],
        );
        assert!(!crate::depth::depth_load(&pid, &bytes, sha).starts_with("error"));
        pid
    }

    fn walls_of(station: cave_id::Id, views: &str) -> serde_json::Value {
        let s = station_clip_walls(&station.to_string(), 1.0, 0.3, views);
        serde_json::from_str(&s).unwrap_or_else(|_| panic!("{s}"))
    }

    #[test]
    fn two_clips_at_one_station_are_merged_and_give_walls_where_they_stand() {
        open(include_str!(
            "../../cave-survey/tests/golden/PitfallCave.json"
        ));
        let st = stations();
        let (id, pos, _) = st[3].clone();
        let other = st[5].0;
        let a = wall_clip(id, pos, &"a1".repeat(32), 2000);
        let one = crate::depth::station_cloud(&id.to_string()).0.len();
        wall_clip(id, pos, &"a2".repeat(32), 2000); // a second look at the same wall
        wall_clip(other, st[5].1, &"a3".repeat(32), 2000); // another station's: not merged
        let (merged, clips, faint) = crate::depth::station_cloud(&id.to_string());
        assert!(
            merged.len() > one,
            "both clips' points: {} vs {one}",
            merged.len()
        );
        assert_eq!((clips, faint), (2, 2), "compass placed: both faint");

        let w = walls_of(id, r#"["plan","profile","section"]"#);
        assert_eq!(
            (w["clips"].as_u64(), w["faint"].as_u64()),
            (Some(2), Some(2))
        );
        let plan = w["plan"].as_array().unwrap();
        assert!(!plan.is_empty(), "plan walls found: {w}");
        // every plan vertex lies on the wall 2 m north of the station (absolute survey x, y)
        for line in plan {
            for p in line["points"].as_array().unwrap() {
                let (x, y) = (p[0].as_f64().unwrap(), p[1].as_f64().unwrap());
                let dy = y - pos.y;
                assert!(
                    (dy - 2.0).abs() < 0.05,
                    "plan vertex ({x}, {y}) is {dy} m north of the station"
                );
                assert!((x - pos.x).abs() < 2.0);
            }
        }
        assert!(
            !w["profile"].as_array().unwrap().is_empty(),
            "profile guides: {w}"
        );
        assert!(w["profile_run"].is_string());
        // the profile is in the band's [s, z]: elevations near the station's
        for line in w["profile"].as_array().unwrap() {
            for p in line["points"].as_array().unwrap() {
                let z = p[1].as_f64().unwrap();
                assert!(
                    (z - pos.z).abs() < 4.0,
                    "band elevation {z} vs station {}",
                    pos.z
                );
            }
        }
        // only the views asked for
        let plan_only = walls_of(id, r#"["plan"]"#);
        assert!(
            plan_only["profile"].as_array().unwrap().is_empty() && plan_only["section"].is_null()
        );
        crate::depth::depth_drop(&a);
        assert_eq!(walls_of(id, r#"["plan"]"#)["clips"].as_u64(), Some(1));
        assert!(station_clip_walls(&id.to_string(), 1.0, 0.3, "plan").starts_with("error"));
    }

    #[test]
    fn a_station_with_no_clips_gives_nothing() {
        open(include_str!(
            "../../cave-survey/tests/golden/PitfallCave.json"
        ));
        let (id, _, _) = stations()[1].clone();
        let w = walls_of(id, r#"["plan","profile","section"]"#);
        assert_eq!(
            (w["clips"].as_u64(), w["faint"].as_u64()),
            (Some(0), Some(0))
        );
        assert!(w["plan"].as_array().unwrap().is_empty());
        assert!(w["profile"].as_array().unwrap().is_empty());
        assert!(w["section"].is_null());
    }

    /// A shaft of radius `r` round the station, from 3 m below to 3 m above it.
    fn shaft(at: Vec3, r: f64) -> Vec<[f64; 3]> {
        let mut out = Vec::new();
        for k in 0..120 {
            let z = at.z - 3.0 + k as f64 * 0.05;
            for i in 0..180 {
                let a = i as f64 * std::f64::consts::TAU / 180.0;
                out.push([at.x + r * a.cos(), at.y + r * a.sin(), z]);
            }
        }
        out
    }

    #[test]
    fn a_pitch_station_gets_no_invented_bearing() {
        open(include_str!(
            "../../cave-survey/tests/golden/PlumblinePit.json"
        ));
        // a station only on plumb legs (a pitch): no horizontal leg of its own
        let pitch = with_doc(|doc| {
            let ex = cave_survey::extract(doc);
            let (st, legs) = cave_photo::place::survey_stations(doc);
            let pos = |i: cave_id::Id| st.iter().find(|s| s.id == i).unwrap().pos;
            st.iter()
                .find(|s| {
                    let mine: Vec<_> = legs
                        .iter()
                        .filter(|(a, b)| *a == s.id || *b == s.id)
                        .collect();
                    !mine.is_empty()
                        && mine
                            .iter()
                            .all(|(a, b)| pos(*b).minus(pos(*a)).horizontal() < 1e-6)
                })
                .map(|s| (s.id, s.pos))
                .unwrap_or_else(|| {
                    panic!("no pitch station in Plumbline Pit ({} legs)", ex.legs.len())
                })
        });
        let (id, at) = pitch;
        let points = shaft(at, 1.5);
        let views: Vec<String> = ["plan", "profile", "section"].map(String::from).to_vec();
        let w = with_doc(|doc| walls(doc, &id.to_string(), &points, 1.0, 0.3, &views));
        // plan: a closed ring round the shaft, no direction chosen
        assert_eq!(w.plan.len(), 1, "{:?}", w.plan);
        assert!(w.plan[0].closed);
        for p in &w.plan[0].points {
            let r = (p[0] - at.x).hypot(p[1] - at.y);
            assert!((r - 1.5).abs() < 0.1, "ring radius {r}");
        }
        // section: the panel's plane at a pitch is level (up means north): the shaft's ring, round the station
        let frame = with_doc(|doc| cave_scene::section_frame(doc, true, id)).unwrap();
        assert!(
            frame.0[2].abs() < 1e-9 && frame.1[2].abs() < 1e-9,
            "level plane: {frame:?}"
        );
        let s = w.section.expect("a section ring");
        for p in &s.points {
            assert!((p[0].hypot(p[1]) - 1.5).abs() < 0.1, "section vertex {p:?}");
        }
        // profile: along the axis the Profile panel already uses at this station, nothing new
        for (run, lines) in &w.profile_by_run {
            let axis = with_doc(|doc| cave_scene::profile_axes(doc, run, true))
                .unwrap()
                .into_iter()
                .find(|a| a.id == id.to_string())
                .unwrap();
            let want = profile_walls(&points, [at.x, at.y, at.z], axis.along, PROFILE_STEP_M);
            assert_eq!(lines.len(), want.len());
            for (l, m) in lines.iter().zip(&want) {
                for (p, q) in l.points.iter().zip(&m.points) {
                    assert!(
                        (p[0] - axis.s - q[0]).abs() < 1e-9 && (p[1] - axis.z - q[1]).abs() < 1e-9
                    );
                }
            }
        }
        // and through the door: nothing loaded at this station, so nothing at all
        assert_eq!(walls_of(id, r#"["plan"]"#)["clips"].as_u64(), Some(0));
    }
}
