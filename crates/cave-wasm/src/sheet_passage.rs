//! The passage for a sheet, for the browser: its floor in plan and its survey walls split over and
//! under. A thin wrapper; the rules are in `cave_scene::sheet_passage`.

use crate::{DOC, cave_filter};
use wasm_bindgen::prelude::*;

/// The open cave's passage for a sheet (adjusted positions when asked and available), with the
/// layers and trips the cave hides left out (`filter` is ignored). Returns JSON `{tris: [[[x, y] x3]],
/// tri_z: [m], tri_under: [bool], tri_covers: [bool], z_range: [lo, hi], walls: [{pts: [[x, y]],
/// under}]}`, metres east and north (empty lists with no cave open). `tri_covers` marks the upper
/// side of a crossing: a triangle lying over another passage's floor.
#[wasm_bindgen]
pub fn sheet_passage(adjusted: bool, filter: &str) -> String {
    let _ = filter; // what shows is stored in the cave
    let p = DOC.with(|d| {
        d.borrow()
            .as_ref()
            .map(|doc| cave_scene::sheet_passage(doc, adjusted, &cave_filter(doc)))
            .unwrap_or_default()
    });
    serde_json::to_string(&p).unwrap_or_else(|_| "{}".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_open_cave_gives_its_floor_and_walls_as_json() {
        crate::open_demo(include_str!(
            "../../cave-survey/tests/golden/PitfallCave.json"
        ));
        let v: serde_json::Value = serde_json::from_str(&sheet_passage(true, "")).unwrap();
        let tris = v["tris"].as_array().unwrap();
        assert!(!tris.is_empty());
        assert_eq!(tris.len(), v["tri_z"].as_array().unwrap().len());
        assert_eq!(tris.len(), v["tri_under"].as_array().unwrap().len());
        assert_eq!(tris.len(), v["tri_covers"].as_array().unwrap().len());
        assert_eq!(tris[0].as_array().unwrap().len(), 3);
        assert_eq!(v["z_range"].as_array().unwrap().len(), 2);
        let w = &v["walls"][0];
        assert!(w["pts"].is_array() && w["under"].is_boolean());
    }
}
