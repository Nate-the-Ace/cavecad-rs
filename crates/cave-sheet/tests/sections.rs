//! Section grid sheets: section viewframes, their cells, and laying them out at one scale.

use cave_sheet::Shape;
use cave_sheet::sheetset::*;
use cave_sheet::title::{Link, Value, Values};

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
            layers: Default::default(),
            trips: Default::default(),
            clip: vec![],
            label: "A7".into(),
            label_at: String::new(),
            shows: "section:abc".into(),
            extra: Default::default(),
        }],
        pieces: vec![],
        values: Values::new(),
        band: true,
        auto: None,
        extra: Default::default(),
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
        filled: &Default::default(),
        skip: &[],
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
fn every_cell_shares_one_scale_and_none_overlap() {
    let mut s = boxes(10, 1.0, 1.5, 2.0, 0.5);
    s[3].extent = [3.0, 1.0, 9.0, 1.0]; // one tall canyon
    let sheets = make(&s, 10.0);
    let frames: Vec<&Viewframe> = sheets.iter().flat_map(|d| &d.frames).collect();
    assert_eq!(frames.len(), 10);
    assert!(frames.iter().all(|f| f.feet_per_inch == 10.0));
    for d in &sheets {
        let area = default_rect(d).unwrap();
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
        first[1].rect[0] > first[0].rect[0] && (first[1].rect[1] - first[0].rect[1]).abs() < 1e-9,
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
        best_section_scale(
            &small,
            ansi_b(),
            false,
            false,
            true,
            &Values::new(),
            &Default::default()
        ),
        10.0
    );
    let mut tall = small.clone();
    tall[0].extent = [2.0, 2.0, 40.0, 1.0];
    let fpi = best_section_scale(
        &tall,
        ansi_b(),
        false,
        false,
        true,
        &Values::new(),
        &Default::default(),
    );
    assert!(fpi > 10.0, "a 41 m canyon cannot be 1\"=10'");
    let sheets = make(&tall, fpi);
    let d = &sheets[0];
    assert_first_three_share_a_row(d);
}

fn assert_first_three_share_a_row(d: &SheetDef) {
    let f = &d.frames;
    assert!(f.len() >= 3, "fewer than three cells");
    assert!(
        (f[0].rect[1] - f[1].rect[1]).abs() < 1e-9 && (f[0].rect[1] - f[2].rect[1]).abs() < 1e-9,
        "first three cells are not in one row"
    );
    assert!(f[0].rect[0] < f[1].rect[0] && f[1].rect[0] < f[2].rect[0]);
}

#[test]
fn best_fit_with_a_long_title_still_leaves_three_columns() {
    let mut values = Values::new();
    for id in [
        "location",
        "surveyedBy",
        "cartographyBy",
        "caveName",
        "sheetNumber",
        "notes",
    ] {
        values.insert(
            id.to_string(),
            Value {
                text: "a long line of title text that wraps onto several lines ".repeat(3),
                link: Link::Manual,
            },
        );
    }
    let s = boxes(12, 1.0, 1.0, 2.0, 1.0);
    let fpi = best_section_scale(
        &s,
        ansi_b(),
        false,
        false,
        true,
        &values,
        &Default::default(),
    );
    let sheets = generate_sections(&SectionGen {
        sections: &s,
        paper: ansi_b(),
        turned: false,
        feet_per_inch: fpi,
        group: "sections-1",
        values: &values,
        hidden: &[],
        title: true,
        filled: &Default::default(),
        skip: &[],
    });
    let d = &sheets[0];
    assert_first_three_share_a_row(d);
    let area = default_rect(d).unwrap();
    for f in &d.frames {
        let c = cell(f);
        assert!(
            c[0] >= area[0] - 1e-9
                && c[1] >= area[1] - 1e-9
                && c[2] <= area[2] + 1e-9
                && c[3] <= area[3] + 1e-9,
            "cell outside the drawing area"
        );
    }
}

#[test]
fn a_section_too_tall_for_any_scale_gets_the_coarsest() {
    let s = boxes(1, 1.0, 1.0, 1000.0, 1000.0);
    let fpi = best_section_scale(
        &s,
        cave_sheet::papers()[0].name,
        false,
        false,
        true,
        &Values::new(),
        &Default::default(),
    );
    assert_eq!(fpi, 500.0);
}

#[test]
fn a_long_label_shrinks_to_fit_its_cell() {
    let mut d = section_sheet(&[]);
    d.frames[0].rect = [2.0, 3.0, 5.5, 5.0];
    d.frames[0].label = "X".repeat(40);
    let r = render(&d, &Context::default()).unwrap();
    let (h, len) = r
        .shapes
        .iter()
        .find_map(|s| match s {
            Shape::Text { h, s, .. } if s.starts_with('X') => {
                Some((*h, s.chars().count() as f64 * h * cave_sheet::CHAR_WIDTH))
            }
            _ => None,
        })
        .expect("no label");
    assert!(h < cave_sheet::TEXT.body, "label not shrunk: {h}");
    let width = 3.5 + 2.0 * CELL_PAD;
    assert!(len <= width, "label {len} wider than cell {width}");
}

#[test]
fn a_nan_scale_makes_no_sheets() {
    assert!(make(&boxes(3, 1.0, 1.0, 2.0, 1.0), f64::NAN).is_empty());
}

#[test]
fn a_section_grid_sheet_has_no_corner_sheet_name() {
    let s: Vec<SectionBox> = (0..3)
        .map(|i| SectionBox {
            station: format!("id{i}"),
            label: format!("A{i}"),
            extent: [1.0, 1.0, 1.5, 0.5],
        })
        .collect();
    let sheets = make(&s, 10.0);
    let r = render(&sheets[0], &Context::default()).unwrap();
    assert!(
        !r.shapes
            .iter()
            .any(|sh| matches!(sh, Shape::Text { s, .. } if s.starts_with("SHEET ")))
    );
}

#[test]
fn a_second_section_grid_names_its_sheets_apart_from_the_first() {
    use cave_sheet::sheetset::section_sheet_name;
    assert_eq!(section_sheet_name("sections-1", 3), "Sections 3");
    assert_eq!(section_sheet_name("sections-2", 3), "Sections 2.3");
    assert_eq!(section_sheet_name("odd", 1), "Sections 1");
}

#[test]
fn each_cell_is_sized_to_its_own_section() {
    let mut s = boxes(6, 1.0, 1.5, 2.0, 0.5);
    s[3].extent = [3.0, 1.0, 9.0, 1.0]; // one tall canyon
    let sheets = make(&s, 10.0);
    let f: Vec<&Viewframe> = sheets.iter().flat_map(|d| &d.frames).collect();
    let h = |v: &Viewframe| v.rect[3] - v.rect[1];
    let w = |v: &Viewframe| v.rect[2] - v.rect[0];
    // a small section's frame holds just its own reach at the scale, not the canyon's
    let k = 3.280839895013123 / 10.0;
    let e = 2.0 * CELL_EDGE; // room round the reach for the width of the lines
    assert!(
        (h(f[0]) - 2.5 * k - e).abs() < 1e-9,
        "small cell height {}",
        h(f[0])
    );
    assert!(
        (w(f[0]) - 2.5 * k - e).abs() < 1e-9,
        "small cell width {}",
        w(f[0])
    );
    assert!(
        (h(f[3]) - 10.0 * k - e).abs() < 1e-9,
        "canyon cell height {}",
        h(f[3])
    );
    // centred on its own reach
    assert_eq!(f[0].center, [0.25, 0.75]);
    assert_eq!(f[3].center, [-1.0, 4.0]);
    // cells in one row keep their labels on one line
    let row: Vec<&&Viewframe> = f
        .iter()
        .filter(|v| (v.rect[1] - f[0].rect[1]).abs() < 1e-9)
        .collect();
    assert!(
        row.len() >= 4,
        "first row should hold the canyon and its neighbours"
    );
}

#[test]
fn small_sections_pack_more_to_a_sheet_than_one_size_cells_would() {
    let mut s = boxes(30, 1.0, 1.0, 1.5, 0.5);
    s[0].extent = [2.0, 2.0, 9.0, 1.0];
    let sheets = make(&s, 10.0);
    assert_eq!(
        sheets.len(),
        1,
        "30 small cells and one canyon fit one B sheet"
    );
}

#[test]
fn a_title_block_is_as_narrow_as_its_words() {
    use cave_sheet::{TITLE_INCHES, TITLE_MIN_INCHES, Title, title_width};
    let short = Title {
        name: "Pit",
        lines: &["Sheet: 1".to_string()],
    };
    assert_eq!(title_width(&short), TITLE_MIN_INCHES);
    let long_line = "x".repeat(400);
    let long = Title {
        name: "Pitfall Cave",
        lines: std::slice::from_ref(&long_line),
    };
    assert_eq!(title_width(&long), TITLE_INCHES);
    let mid = Title {
        name: "Pitfall Cave",
        lines: &["Surveyed by: A. Caver, B. Caver".to_string()],
    };
    let w = title_width(&mid);
    assert!(w > TITLE_MIN_INCHES && w < TITLE_INCHES, "{w}");
}

#[test]
fn cells_fill_the_space_beside_the_title_block_without_touching_it() {
    // the notebook's words make the drawn title block wider and taller than the stored ones alone
    let filled: std::collections::BTreeMap<String, String> = [
        ("caveName", "A Rather Long Cave Name"),
        ("surveyedBy", "A. Caver, B. Caver, C. Caver, D. Caver"),
        ("length", "2,458 ft"),
        ("depth", "143 ft"),
    ]
    .into_iter()
    .map(|(k, v)| (k.to_string(), v.to_string()))
    .collect();
    let s = boxes(200, 1.0, 1.0, 1.5, 0.5);
    let sheets = generate_sections(&SectionGen {
        sections: &s,
        paper: ansi_b(),
        turned: false,
        feet_per_inch: 10.0,
        group: "sections-1",
        values: &Values::new(),
        hidden: &[],
        title: true,
        filled: &filled,
        skip: &[],
    });
    let d = &sheets[0];
    // how high the furniture's rows reach (the band an older version kept clear)
    let band_top = banded_rect(d, &effective_values(d, &filled)).unwrap()[1];
    let r = render(
        d,
        &Context {
            filled: filled.clone(),
            ..Default::default()
        },
    )
    .unwrap();
    // the title block's box is the first rectangle after the margin box that is not a cell border
    let cells: Vec<[f64; 4]> = d.frames.iter().map(cell).collect();
    let title = r
        .shapes
        .iter()
        .skip(1)
        .find_map(|sh| match sh {
            Shape::Rect { a, b }
                if !cells
                    .iter()
                    .any(|c| (c[0] - a[0]).abs() < 1e-9 && (c[1] - a[1]).abs() < 1e-9) =>
            {
                Some([a[0], a[1], b[0], b[1]])
            }
            _ => None,
        })
        .expect("no title block");
    assert!(
        cells.iter().any(|c| c[1] < band_top - 1e-9),
        "no cell beside the title block"
    );
    for c in &cells {
        let apart = c[2] <= title[0] + 1e-9
            || title[2] <= c[0] + 1e-9
            || c[3] <= title[1] + 1e-9
            || title[3] <= c[1] + 1e-9;
        assert!(apart, "cell {c:?} on the title block {title:?}");
    }
}

#[test]
fn new_sheets_skip_the_numbers_of_kept_sheets() {
    let s = boxes(40, 3.0, 3.0, 4.5, 1.5);
    let sheets = generate_sections(&SectionGen {
        sections: &s,
        paper: ansi_b(),
        turned: false,
        feet_per_inch: 10.0,
        group: "sections-1",
        values: &Values::new(),
        hidden: &[],
        title: true,
        filled: &Default::default(),
        skip: &[2],
    });
    assert!(sheets.len() >= 2);
    assert_eq!(sheets[0].name, "Sections 1");
    assert_eq!(sheets[1].name, "Sections 3");
    assert_eq!(sheets[1].id, generated_id("sections-1", "S3"));
}

#[test]
fn a_long_station_label_fits_inside_its_cell() {
    let mut s = boxes(3, 0.3, 0.3, 0.5, 0.2);
    s[1].label = "UPPERWESTMAZEJUNCTION".into();
    let sheets = make(&s, 20.0);
    let d = &sheets[0];
    let r = render(d, &Context::default()).unwrap();
    for f in &d.frames {
        let c = cell(f);
        let (at, h) = r
            .shapes
            .iter()
            .find_map(|sh| match sh {
                Shape::Text { at, h, s } if *s == f.label => Some((*at, *h)),
                _ => None,
            })
            .expect("no label");
        let len = f.label.chars().count() as f64 * h * cave_sheet::CHAR_WIDTH;
        assert!(
            at[0] >= c[0] - 1e-9 && at[0] + len <= c[2] + 1e-9,
            "{} runs past its cell: {at:?} + {len} vs {c:?}",
            f.label
        );
    }
}
