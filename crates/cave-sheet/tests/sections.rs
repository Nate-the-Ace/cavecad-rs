//! Section grid sheets: section viewframes, their cells, and laying them out at one scale.

use cave_sheet::Shape;
use cave_sheet::sheetset::*;
use cave_sheet::title::Values;

fn section_sheet(hidden: &[&str]) -> SheetDef {
    SheetDef {
        id: "s".into(),
        name: "Sections 1".into(),
        paper: cave_sheet::papers()[1].name.to_string(),
        turned: false,
        frames: vec![Viewframe {
            id: "s-a7".into(),
            rect: [2.0, 3.0, 4.0, 6.0],
            center: [0.0, 0.0],
            feet_per_inch: 10.0,
            twist: 0.0,
            locked: false,
            hidden: hidden.iter().map(|s| s.to_string()).collect(),
            clip: vec![],
            label: "A7".into(),
            shows: "section:abc".into(),
        }],
        pieces: vec![],
        values: Values::new(),
        band: true,
        auto: None,
    }
}

#[test]
fn an_old_sheet_without_shows_reads_as_a_map_frame() {
    let json = r#"{"id":"x","name":"x","paper":"ANSI B -- 17 x 11","frames":[{"id":"main","rect":[0.5,0.5,16.5,10.5],"center":[0,0],"feet_per_inch":50}]}"#;
    let def: SheetDef = serde_json::from_str(json).unwrap();
    assert_eq!(def.frames[0].shows, "");
}

#[test]
fn a_section_cell_has_a_border_and_a_label_below() {
    let r = render(&section_sheet(&[]), &Context::default()).unwrap();
    assert_eq!(r.frames[0].shows, "section:abc");
    let border = Shape::Rect {
        a: [2.0 - CELL_PAD, 3.0 - CELL_PAD - CELL_LABEL],
        b: [4.0 + CELL_PAD, 6.0 + CELL_PAD],
    };
    assert!(r.shapes.contains(&border), "no cell border");
    let label = r.shapes.iter().find_map(|s| match s {
        Shape::Text { at, s, .. } if s == "A7" => Some(*at),
        _ => None,
    });
    let at = label.expect("no label");
    assert!(
        at[1] < 3.0 && at[1] > 3.0 - CELL_PAD - CELL_LABEL,
        "label not under the frame: {at:?}"
    );
}

#[test]
fn cell_extras_can_be_hidden() {
    let r = render(&section_sheet(&["border", "label"]), &Context::default()).unwrap();
    assert!(
        !r.shapes
            .iter()
            .any(|s| matches!(s, Shape::Text { s, .. } if s == "A7"))
    );
    let border = Shape::Rect {
        a: [2.0 - CELL_PAD, 3.0 - CELL_PAD - CELL_LABEL],
        b: [4.0 + CELL_PAD, 6.0 + CELL_PAD],
    };
    assert!(!r.shapes.contains(&border));
}
