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

fn boxes(n: usize, l: f64, r: f64, u: f64, d: f64) -> Vec<SectionBox> {
    (0..n)
        .map(|i| SectionBox {
            station: format!("id{i}"),
            label: format!("A{i}"),
            extent: [l, r, u, d],
        })
        .collect()
}

fn ansi_b() -> &'static str {
    cave_sheet::papers()[1].name
}

fn make(sections: &[SectionBox], fpi: f64) -> Vec<SheetDef> {
    generate_sections(&SectionGen {
        sections,
        paper: ansi_b(),
        turned: false,
        feet_per_inch: fpi,
        group: "sections-1",
        values: &Values::new(),
        hidden: &[],
        title: true,
    })
}

fn cell(f: &Viewframe) -> [f64; 4] {
    [
        f.rect[0] - CELL_PAD,
        f.rect[1] - CELL_PAD - CELL_LABEL,
        f.rect[2] + CELL_PAD,
        f.rect[3] + CELL_PAD,
    ]
}

#[test]
fn every_cell_shares_one_scale_and_one_centre_and_none_overlap() {
    let mut s = boxes(10, 1.0, 1.5, 2.0, 0.5);
    s[3].extent = [3.0, 1.0, 9.0, 1.0]; // one tall canyon
    let sheets = make(&s, 10.0);
    let frames: Vec<&Viewframe> = sheets.iter().flat_map(|d| &d.frames).collect();
    assert_eq!(frames.len(), 10);
    assert!(
        frames
            .iter()
            .all(|f| f.feet_per_inch == 10.0 && f.center == frames[0].center)
    );
    for d in &sheets {
        let area = default_rect(d, &effective_values(d, &Default::default())).unwrap();
        for (i, a) in d.frames.iter().enumerate() {
            let ca = cell(a);
            assert!(
                ca[0] >= area[0] - 1e-9
                    && ca[1] >= area[1] - 1e-9
                    && ca[2] <= area[2] + 1e-9
                    && ca[3] <= area[3] + 1e-9,
                "cell outside {ca:?} {area:?}"
            );
            for b in &d.frames[i + 1..] {
                let cb = cell(b);
                let apart = ca[2] <= cb[0] + 1e-9
                    || cb[2] <= ca[0] + 1e-9
                    || ca[3] <= cb[1] + 1e-9
                    || cb[3] <= ca[1] + 1e-9;
                assert!(apart, "{} overlaps {}", a.label, b.label);
            }
        }
    }
}

#[test]
fn cells_fill_row_by_row_and_spill_to_a_second_sheet() {
    // 6 m square cells are about 2 in across at 1"=10': 40 of them overflow one B sheet
    let s = boxes(40, 3.0, 3.0, 4.5, 1.5);
    let sheets = make(&s, 10.0);
    assert!(sheets.len() >= 2, "expected overflow, got {}", sheets.len());
    assert_eq!(sheets[1].id, generated_id("sections-1", "S2"));
    assert_eq!(sheets[1].name, "Sections 2");
    let first = &sheets[0].frames;
    assert_eq!(first[0].label, "A0");
    assert!(
        first[1].rect[0] > first[0].rect[0] && (first[1].rect[3] - first[0].rect[3]).abs() < 1e-9,
        "second cell is not to the right"
    );
    let labels: Vec<&str> = sheets
        .iter()
        .flat_map(|d| d.frames.iter().map(|f| f.label.as_str()))
        .collect();
    let want: Vec<String> = (0..40).map(|i| format!("A{i}")).collect();
    assert_eq!(labels, want.iter().map(|s| s.as_str()).collect::<Vec<_>>());
    assert!(sheets[0].pieces.iter().any(|p| p.kind == "title"));
    assert!(!sheets[1].pieces.iter().any(|p| p.kind == "title"));
    assert!(sheets.iter().all(|d| {
        d.pieces.iter().any(|p| p.kind == "bar") && !d.pieces.iter().any(|p| p.kind == "north")
    }));
}

#[test]
fn best_fit_is_the_most_detailed_scale_that_leaves_three_columns() {
    let small = boxes(6, 1.0, 1.0, 2.0, 1.0);
    assert_eq!(
        best_section_scale(&small, ansi_b(), false, false, true),
        10.0
    );
    let mut tall = small.clone();
    tall[0].extent = [2.0, 2.0, 30.0, 1.0];
    let fpi = best_section_scale(&tall, ansi_b(), false, false, true);
    assert!(fpi > 10.0, "a 31 m canyon cannot be 1\"=10'");
    let sheets = make(&tall, fpi);
    let d = &sheets[0];
    let area = default_rect(d, &effective_values(d, &Default::default())).unwrap();
    let (cw, _) = section_cell(&tall, fpi);
    assert!(((area[2] - area[0] + CELL_GAP) / (cw + CELL_GAP)).floor() >= 3.0);
}
