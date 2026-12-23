//! Page layout (spec 2026-12-23-sheet-layout-design): the legend piece, the title block / north arrow / scale bar
//! styles, and placing profile and inset frames.

use cave_sheet::sheetset::{
    self, Context, FrameEdit, INSET_LABEL, PROFILE_LABEL, PieceDef, SheetDef, SheetError,
    Viewframe, add_inset_frame, add_profile_frame, largest_free_rect,
};
use cave_sheet::*;

const PAPER: &str = "ANSI B -- 17 x 11";

fn wants(legend: bool, entries: u8) -> Wants {
    Wants {
        title: true,
        bar: true,
        north: true,
        key: false,
        legend,
        legend_entries: entries,
    }
}

fn words() -> (String, Vec<String>) {
    (
        "Pitfall Cave".to_string(),
        vec![
            "Surveyed 2026".to_string(),
            "Drawn by the survey team".to_string(),
        ],
    )
}

fn sheet() -> SheetDef {
    let mut def = sheetset::blank("s1", "Sheet 1", PAPER, false, [10.0, 5.0], 50.0).unwrap();
    def.pieces.push(PieceDef {
        kind: "legend".into(),
        frame: String::new(),
        at: None,
        extra: Default::default(),
    });
    def
}

fn overlaps(a: [f64; 4], b: [f64; 4]) -> bool {
    a[0] < b[2] - 1e-9 && a[2] > b[0] + 1e-9 && a[1] < b[3] - 1e-9 && a[3] > b[1] + 1e-9
}

fn inside(r: [f64; 4], outer: [f64; 4]) -> bool {
    r[0] >= outer[0] - 1e-9
        && r[1] >= outer[1] - 1e-9
        && r[2] <= outer[2] + 1e-9
        && r[3] <= outer[3] + 1e-9
}

fn margin_box(def: &SheetDef) -> [f64; 4] {
    sheetset::default_rect(def).unwrap()
}

// ---- the legend piece ----

#[test]
fn the_legend_is_packed_with_the_other_pieces_sized_by_its_entries() {
    for (entries, rows) in [(0u8, 1u8), (1, 1), (2, 1), (3, 2), (7, 4), (12, 6), (40, 6)] {
        assert_eq!(legend_rows(entries), rows, "{entries}");
        let f = furniture(17.0, wants(true, entries), 1.0);
        let p = f
            .pieces
            .iter()
            .find(|p| p.kind == "legend")
            .expect("a legend");
        let (w, h) = legend_size(entries);
        assert_eq!((p.w, p.h), (w, h));
        assert!((p.h - (LEGEND_HEAD + f64::from(rows) * LEGEND_ROW + 0.08)).abs() < 1e-12);
        assert_eq!(
            f.pieces.last().unwrap().kind,
            "north",
            "the arrow still goes last"
        );
    }
    let without = furniture(17.0, wants(false, 9), 1.0);
    assert!(without.pieces.iter().all(|p| p.kind != "legend"));
}

#[test]
fn a_legend_fits_inside_the_margin_on_every_paper() {
    for paper in papers() {
        for turned in [false, true] {
            let w = if turned { paper.h } else { paper.w };
            let h = if turned { paper.w } else { paper.h };
            let f = furniture(w, wants(true, 12), 1.2);
            for p in &f.pieces {
                assert!(
                    sheetset::piece_fits(p, w, h),
                    "{} {} {turned}",
                    paper.name,
                    p.kind
                );
            }
            // pieces in a row never overlap
            for a in &f.pieces {
                for b in &f.pieces {
                    if a.kind != b.kind {
                        assert!(
                            !overlaps(
                                [a.x, a.y, a.x + a.w, a.y + a.h],
                                [b.x, b.y, b.x + b.w, b.y + b.h]
                            ),
                            "{} {} and {}",
                            paper.name,
                            a.kind,
                            b.kind
                        );
                    }
                }
            }
        }
    }
}

#[test]
fn the_legend_draws_its_box_and_a_placeholder_the_web_fills() {
    let (name, lines) = words();
    let title = Title {
        name: &name,
        lines: &lines,
    };
    let paper = papers().into_iter().find(|p| p.name == PAPER).unwrap();
    let s = layout_styled(
        &paper,
        false,
        50.0,
        wants(true, 5),
        &title,
        &PageLook::default(),
    );
    let legend = s
        .shapes
        .iter()
        .find_map(|sh| match sh {
            Shape::Legend {
                rect,
                caption,
                cols,
                rows,
            } => Some((*rect, caption.clone(), *cols, *rows)),
            _ => None,
        })
        .expect("a legend placeholder");
    assert_eq!(legend.1, LEGEND_CAPTION);
    assert_eq!((legend.2, legend.3), (2, 3));
    let json = serde_json::to_value(&s.shapes).unwrap();
    let l = json
        .as_array()
        .unwrap()
        .iter()
        .find(|v| v["t"] == "legend")
        .unwrap();
    assert_eq!(l["rect"].as_array().unwrap().len(), 4);
    assert_eq!(l["cols"], 2);
    assert_eq!(l["rows"], 3);
}

#[test]
fn a_stored_sheets_legend_is_sized_by_the_context() {
    let def = sheet();
    let small = sheetset::render(
        &def,
        &Context {
            legend_entries: 2,
            ..Context::default()
        },
    )
    .unwrap();
    let big = sheetset::render(
        &def,
        &Context {
            legend_entries: 12,
            ..Context::default()
        },
    )
    .unwrap();
    let rows = |r: &sheetset::Rendered| {
        r.shapes
            .iter()
            .find_map(|s| match s {
                Shape::Legend { rows, .. } => Some(*rows),
                _ => None,
            })
            .unwrap()
    };
    assert_eq!((rows(&small), rows(&big)), (1, 6));
    assert!(
        small.warnings.is_empty() && big.warnings.is_empty(),
        "{:?}",
        big.warnings
    );
}

// ---- the styles ----

/// Every point a shape reaches (a text's far end estimated from its length).
fn reach(s: &Shape) -> Vec<[f64; 2]> {
    let text = |at: [f64; 2], h: f64, s: &str| {
        vec![
            at,
            [at[0] + s.chars().count() as f64 * h * CHAR_WIDTH, at[1] + h],
        ]
    };
    match s {
        Shape::Line { a, b }
        | Shape::Rect { a, b }
        | Shape::Back { a, b }
        | Shape::Dash { a, b } => vec![*a, *b],
        Shape::Fill { pts } => pts.clone(),
        Shape::Text { at, h, s } | Shape::Styled { at, h, s, .. } => text(*at, *h, s),
        Shape::Turned { at, .. } => vec![*at],
        Shape::KeyRamp { rect, .. } | Shape::Legend { rect, .. } => {
            vec![[rect[0], rect[1]], [rect[2], rect[3]]]
        }
    }
}

fn styled_piece(kind: &str, page: &PageLook, declination: Option<f64>) -> (Piece, Vec<Shape>) {
    let (name, lines) = words();
    let title = Title {
        name: &name,
        lines: &lines,
    };
    let f = furniture_styled(17.0, wants(true, 6), &title, page);
    let p = f.pieces.iter().find(|p| p.kind == kind).unwrap().clone();
    let mut out = Vec::new();
    piece_shapes(
        &mut out,
        &p,
        [MARGIN_INCHES, MARGIN_INCHES],
        &title,
        50.0,
        &North {
            twist: 0.0,
            declination,
        },
        page,
    );
    (p, out)
}

fn all_inside(p: &Piece, shapes: &[Shape], tol: f64) {
    let (x, y) = (MARGIN_INCHES + p.x, MARGIN_INCHES + p.y);
    for s in shapes {
        for pt in reach(s) {
            assert!(
                pt[0] >= x - tol
                    && pt[0] <= x + p.w + tol
                    && pt[1] >= y - tol
                    && pt[1] <= y + p.h + tol,
                "{} {s:?} leaves its box {:?}",
                p.kind,
                [x, y, x + p.w, y + p.h]
            );
        }
    }
}

#[test]
fn every_style_draws_something_inside_its_piece() {
    for &title in TitleStyle::ALL {
        for &north in NorthStyle::ALL {
            for &bar in BarStyle::ALL {
                let page = PageLook { title, north, bar };
                for kind in ["title", "bar", "north", "legend"] {
                    let (p, shapes) = styled_piece(kind, &page, None);
                    assert!(!shapes.is_empty(), "{kind} {page:?}");
                    all_inside(&p, &shapes, 0.1);
                }
            }
        }
    }
}

#[test]
fn the_default_look_is_todays_sheet() {
    let (name, lines) = words();
    let title = Title {
        name: &name,
        lines: &lines,
    };
    for paper in papers() {
        for turned in [false, true] {
            let w = wants(false, 0);
            let a = layout(&paper, turned, 50.0, w, &title);
            let b = layout_styled(&paper, turned, 50.0, w, &title, &PageLook::default());
            assert_eq!(a, b);
            let f = furniture_for(a.w, w, &title);
            assert_eq!(f, furniture_styled(a.w, w, &title, &PageLook::default()));
            assert!(
                !a.shapes
                    .iter()
                    .any(|s| matches!(s, Shape::Styled { .. } | Shape::Legend { .. }))
            );
        }
    }
    assert_eq!(PageLook::default(), cave_style::DEFAULT_PAGE_LOOK);
}

#[test]
fn a_banner_runs_the_whole_width_in_paper_coloured_words() {
    let page = PageLook {
        title: TitleStyle::Banner,
        ..PageLook::default()
    };
    let (p, shapes) = styled_piece("title", &page, None);
    assert!((p.w - (17.0 - 2.0 * MARGIN_INCHES)).abs() < 1e-9);
    assert_eq!(p.h, BANNER_INCHES);
    assert!(
        matches!(shapes[0], Shape::Fill { .. }),
        "the dark strip first"
    );
    let words: Vec<&Shape> = shapes
        .iter()
        .filter(|s| matches!(s, Shape::Styled { paper: true, .. }))
        .collect();
    assert_eq!(words.len(), 2, "the name and the joined lines");
    if let Shape::Styled { s, .. } = words[1] {
        assert!(s.contains("SURVEYED 2026") || s.contains("Surveyed 2026"));
        assert!(s.contains('\u{b7}'));
    }
    // the banner takes the bottom row; the rest stack above it
    let (name, lines) = words_owned();
    let title = Title {
        name: &name,
        lines: &lines,
    };
    let f = furniture_styled(17.0, wants(true, 4), &title, &page);
    let t = f.pieces.iter().find(|p| p.kind == "title").unwrap();
    assert_eq!(t.y, 0.0);
    assert!(
        f.pieces
            .iter()
            .filter(|p| p.kind != "title")
            .all(|p| p.y >= t.h)
    );
}

fn words_owned() -> (String, Vec<String>) {
    words()
}

#[test]
fn a_minimal_title_is_words_only_with_a_serif_name() {
    let page = PageLook {
        title: TitleStyle::Minimal,
        ..PageLook::default()
    };
    let (_, shapes) = styled_piece("title", &page, None);
    assert!(
        !shapes
            .iter()
            .any(|s| matches!(s, Shape::Rect { .. } | Shape::Fill { .. })),
        "no box"
    );
    assert!(
        matches!(&shapes[0], Shape::Styled { serif: true, paper: false, s, .. } if s == "Pitfall Cave")
    );
}

#[test]
fn the_north_styles_differ_and_only_the_arrow_has_the_magnetic_arm() {
    let of = |north| {
        styled_piece(
            "north",
            &PageLook {
                north,
                ..PageLook::default()
            },
            Some(4.0),
        )
        .1
    };
    let says = |shapes: &[Shape], words: &str| {
        shapes
            .iter()
            .any(|s| matches!(s, Shape::Text { s, .. } if s.contains(words)))
    };
    let arrow = of(NorthStyle::Arrow);
    assert!(says(&arrow, "MN 4.0"));
    let rose = of(NorthStyle::Rose);
    assert!(says(&rose, "N") && !says(&rose, "MN"));
    assert_eq!(
        rose.iter()
            .filter(|s| matches!(s, Shape::Fill { .. }))
            .count(),
        4,
        "four cardinal spikes"
    );
    let minimal = of(NorthStyle::Minimal);
    assert_eq!(minimal.len(), 2, "one line and N");
    assert!(matches!(minimal[0], Shape::Line { .. }));
}

#[test]
fn the_bar_styles_line_and_dual() {
    let line = styled_piece(
        "bar",
        &PageLook {
            bar: BarStyle::Line,
            ..PageLook::default()
        },
        None,
    )
    .1;
    assert!(
        !line.iter().any(|s| matches!(s, Shape::Fill { .. })),
        "no blocks"
    );
    assert!(
        line.iter()
            .any(|s| matches!(s, Shape::Text { s, .. } if s.starts_with("SCALE:")))
    );
    let dual = styled_piece(
        "bar",
        &PageLook {
            bar: BarStyle::Dual,
            ..PageLook::default()
        },
        None,
    )
    .1;
    let ends: Vec<&str> = dual
        .iter()
        .filter_map(|s| match s {
            Shape::Text { s, .. } if s.starts_with("0\u{2013}") => Some(s.as_str()),
            _ => None,
        })
        .collect();
    assert_eq!(ends.len(), 2, "{ends:?}");
    assert!(
        ends[0].ends_with(" FT") && ends[1].ends_with(" M"),
        "{ends:?}"
    );
    assert_eq!(
        dual.iter()
            .filter(|s| matches!(s, Shape::Rect { .. }))
            .count(),
        2
    );
    // the metric half matches what a metric bar of that length counts
    let m = bar_steps(50.0, true, 2.4);
    assert!(ends[1].contains(&format!("{} M", m.per_block * f64::from(m.blocks))));
}

#[test]
fn bar_for_is_bar_steps_at_the_full_length() {
    for s in scales() {
        assert_eq!(
            bar_for(s.feet_per_inch),
            bar_steps(s.feet_per_inch, s.metric, BAR.length)
        );
    }
}

#[test]
fn a_stored_sheet_draws_in_the_contexts_page_look() {
    let def = sheet();
    let page = PageLook {
        title: TitleStyle::Banner,
        north: NorthStyle::Rose,
        bar: BarStyle::Dual,
    };
    let r = sheetset::render(
        &def,
        &Context {
            page,
            legend_entries: 4,
            ..Context::default()
        },
    )
    .unwrap();
    assert!(
        r.shapes
            .iter()
            .any(|s| matches!(s, Shape::Styled { paper: true, .. }))
    );
    assert!(r.warnings.is_empty(), "{:?}", r.warnings);
    let plain = sheetset::render(&def, &Context::default()).unwrap();
    assert!(
        !plain
            .shapes
            .iter()
            .any(|s| matches!(s, Shape::Styled { .. }))
    );
}

// ---- free room and new frames ----

#[test]
fn an_empty_page_is_free_all_over() {
    let def = sheetset::blank("s", "S", PAPER, false, [0.0, 0.0], 50.0).unwrap();
    let r = largest_free_rect(&def, &[]).unwrap();
    let m = margin_box(&def);
    assert!(inside(r, m));
    assert!(r[2] - r[0] > m[2] - m[0] - FREE_STEP_TOL && r[3] - r[1] > m[3] - m[1] - FREE_STEP_TOL);
}

const FREE_STEP_TOL: f64 = sheetset::FREE_STEP + 1e-9;

#[test]
fn a_busy_page_leaves_the_biggest_gap() {
    let mut def = sheetset::blank("s", "S", PAPER, false, [0.0, 0.0], 50.0).unwrap();
    // a detail frame over the right half, and furniture along the bottom
    def.frames.push(frame("detail", [8.5, 0.5, 16.5, 10.5], ""));
    let furniture = [[0.5, 0.5, 8.0, 2.0]];
    let r = largest_free_rect(&def, &furniture).unwrap();
    assert!(inside(r, margin_box(&def)));
    assert!(!overlaps(r, [8.5, 0.5, 16.5, 10.5]) && !overlaps(r, furniture[0]));
    assert!(r[0] - 0.5 < 0.2 && r[3] > 10.3, "the upper left: {r:?}");
    assert!(
        r[1] >= 2.0 + sheetset::FREE_GAP - 1e-9,
        "keeps clear of the furniture"
    );
    // a full page has nowhere
    let full = [[0.0, 0.0, 17.0, 11.0]];
    assert_eq!(largest_free_rect(&def, &full), None);
}

fn frame(id: &str, rect: [f64; 4], shows: &str) -> Viewframe {
    Viewframe {
        id: id.into(),
        rect,
        center: [0.0, 0.0],
        feet_per_inch: 50.0,
        twist: 0.0,
        locked: false,
        hidden: Vec::new(),
        layers: Default::default(),
        trips: Default::default(),
        clip: Vec::new(),
        label: String::new(),
        label_at: String::new(),
        shows: shows.into(),
        extra: Default::default(),
    }
}

#[test]
fn a_profile_goes_in_the_free_room_at_the_main_scale() {
    let mut def = sheetset::blank("s", "S", PAPER, false, [0.0, 0.0], 40.0).unwrap();
    let blocked = [[0.5, 0.5, 9.0, 10.5]]; // the cave drawn on the left
    let id = add_profile_frame(&mut def, "A", [0.0, -30.0, 120.0, 0.0], &blocked).unwrap();
    assert_eq!(id, "profile-1");
    let f = def.frames.iter().find(|f| f.id == id).unwrap();
    assert_eq!(f.shows, "profile:A");
    assert_eq!(f.label, PROFILE_LABEL);
    assert_eq!(f.feet_per_inch, 40.0);
    assert_eq!(f.center, [60.0, -15.0]);
    assert!(sheetset::is_profile(f) && !sheetset::is_plan(f));
    assert!(inside(f.rect, margin_box(&def)));
    assert!(!overlaps(f.rect, blocked[0]));
    // a second one keeps clear of the first
    let id2 = add_profile_frame(&mut def, "B", [0.0, 0.0, 40.0, 10.0], &blocked).unwrap();
    assert_eq!(id2, "profile-2");
    let (a, b) = (def.frames[1].rect, def.frames[2].rect);
    assert!(!overlaps(a, b) && inside(b, margin_box(&def)));
    assert_eq!(
        add_profile_frame(&mut def, " ", [0.0; 4], &[]),
        Err(SheetError::NotProfile)
    );
    assert_eq!(
        add_profile_frame(&mut def, "A", [f64::NAN, 0.0, 1.0, 1.0], &[]),
        Err(SheetError::BadNumber)
    );
}

#[test]
fn a_profile_on_a_full_page_goes_in_the_lower_right_quarter() {
    let mut def = sheetset::blank("s", "S", PAPER, false, [0.0, 0.0], 50.0).unwrap();
    let id = add_profile_frame(
        &mut def,
        "A",
        [0.0, 0.0, 10_000.0, 10_000.0],
        &[[0.0, 0.0, 17.0, 11.0]],
    )
    .unwrap();
    let f = def.frames.iter().find(|f| f.id == id).unwrap();
    let m = margin_box(&def);
    let quarter = [(m[0] + m[2]) / 2.0, m[1], m[2], (m[1] + m[3]) / 2.0];
    assert!(inside(f.rect, quarter), "{:?}", f.rect);
}

#[test]
fn an_inset_goes_in_a_free_top_corner_a_fifth_of_the_page_wide() {
    let mut def = sheetset::blank("s", "S", PAPER, false, [0.0, 0.0], 50.0).unwrap();
    def.frames[0].twist = 30.0;
    let id = add_inset_frame(&mut def, [-100.0, -40.0, 300.0, 60.0], &[]).unwrap();
    let f = def.frames.iter().find(|f| f.id == id).unwrap().clone();
    let m = margin_box(&def);
    assert_eq!(f.label, INSET_LABEL);
    assert!(sheetset::is_inset(&f));
    assert!(((f.rect[2] - f.rect[0]) - (m[2] - m[0]) * sheetset::INSET_SHARE).abs() < 1e-9);
    assert_eq!([f.rect[2], f.rect[3]], [m[2], m[3]], "top right");
    assert_eq!(f.twist, 30.0, "turned like the main frame");
    assert_eq!(f.center, [100.0, 10.0]);
    // the whole cave fits: its turned box at the frame's scale is inside the frame
    let k = FT_PER_M / f.feet_per_inch;
    let (c, s) = (30f64.to_radians().cos(), 30f64.to_radians().sin());
    let (cw, ch) = (400.0 * c + 100.0 * s, 400.0 * s + 100.0 * c);
    assert!(cw * k <= f.rect[2] - f.rect[0] + 1e-9 && ch * k <= f.rect[3] - f.rect[1] + 1e-9);
    // with the top right taken, the next goes top left
    let id2 = add_inset_frame(&mut def, [0.0, 0.0, 10.0, 10.0], &[]).unwrap();
    let g = def.frames.iter().find(|f| f.id == id2).unwrap();
    assert_eq!([g.rect[0], g.rect[3]], [m[0], m[3]], "top left");
    assert!(!overlaps(f.rect, g.rect));
}

#[test]
fn adding_frames_marks_a_generated_sheet_as_changed_by_hand() {
    let mut def = sheetset::blank("s", "S", PAPER, false, [0.0, 0.0], 50.0).unwrap();
    def.auto = Some(sheetset::Auto {
        group: "g".into(),
        tile: "A1".into(),
        edited: false,
        overlap_in: 0.0,
        matches: Vec::new(),
        extra: Default::default(),
    });
    add_inset_frame(&mut def, [0.0, 0.0, 10.0, 10.0], &[]).unwrap();
    assert!(def.auto.as_ref().unwrap().edited);
}

#[test]
fn a_profile_frames_run_is_a_frame_setting() {
    let mut def = sheetset::blank("s", "S", PAPER, false, [0.0, 0.0], 50.0).unwrap();
    let id = add_profile_frame(&mut def, "A", [0.0, 0.0, 10.0, 5.0], &[]).unwrap();
    let e = FrameEdit {
        run: Some("B2".into()),
        ..FrameEdit::default()
    };
    sheetset::edit_frame(&mut def, &id, &e).unwrap();
    assert_eq!(
        sheetset::profile_run(def.frames.iter().find(|f| f.id == id).unwrap()),
        Some("B2")
    );
    assert_eq!(
        sheetset::edit_frame(&mut def, "main", &e),
        Err(SheetError::NotProfile)
    );
    let blank = FrameEdit {
        run: Some(" ".into()),
        ..FrameEdit::default()
    };
    assert_eq!(
        sheetset::edit_frame(&mut def, &id, &blank),
        Err(SheetError::NotProfile)
    );
    // the run comes in as JSON like the other frame settings
    let e: FrameEdit = serde_json::from_str(r#"{"run": "C"}"#).unwrap();
    sheetset::edit_frame(&mut def, &id, &e).unwrap();
    assert_eq!(
        def.frames.iter().find(|f| f.id == id).unwrap().shows,
        "profile:C"
    );
}

#[test]
fn profile_and_inset_frames_render_with_their_labels_and_old_sheets_still_read() {
    let mut def = sheet();
    add_profile_frame(&mut def, "A", [0.0, 0.0, 30.0, 10.0], &[]).unwrap();
    add_inset_frame(&mut def, [0.0, 0.0, 30.0, 30.0], &[]).unwrap();
    let r = sheetset::render(&def, &Context::default()).unwrap();
    let shows: Vec<&str> = r.frames.iter().map(|f| f.shows.as_str()).collect();
    assert_eq!(shows, ["", "profile:A", "inset"]);
    for label in [PROFILE_LABEL, INSET_LABEL] {
        assert!(
            r.shapes
                .iter()
                .any(|s| matches!(s, Shape::Text { s, .. } if s == label))
        );
    }
    // round trip, and a sheet from before (no legend piece, no shows) reads the same as ever
    let text = serde_json::to_string(&def).unwrap();
    assert_eq!(serde_json::from_str::<SheetDef>(&text).unwrap(), def);
    let old = r#"{"id":"o","name":"Old","paper":"ANSI B -- 17 x 11","frames":[{"id":"main","rect":[0.5,0.5,16.5,10.5],"center":[0,0],"feet_per_inch":50}],"pieces":[{"kind":"title"},{"kind":"north"}]}"#;
    let o: SheetDef = serde_json::from_str(old).unwrap();
    assert!(sheetset::is_plan(&o.frames[0]));
    assert!(sheetset::render(&o, &Context::default()).is_some());
    // a newer version's frame kind and piece kind are carried and skipped
    let newer = old
        .replace(
            r#""feet_per_inch":50}"#,
            r#""feet_per_inch":50,"shows":"cutaway:x","glow":1}"#,
        )
        .replace(r#"{"kind":"north"}"#, r#"{"kind":"compass-card","tilt":2}"#);
    let n: SheetDef = serde_json::from_str(&newer).unwrap();
    assert_eq!(n.frames[0].shows, "cutaway:x");
    assert!(!sheetset::is_plan(&n.frames[0]) && !sheetset::is_profile(&n.frames[0]));
    assert!(serde_json::to_string(&n).unwrap().contains("compass-card"));
    assert!(sheetset::render(&n, &Context::default()).is_some());
    // quick-sheet wants from before the legend
    let w: Wants =
        serde_json::from_str(r#"{"title":true,"bar":true,"north":true,"key":false}"#).unwrap();
    assert!(!w.legend && w.legend_entries == 0);
}

#[test]
fn adding_frames_is_the_same_wherever_it_is_done() {
    // two devices holding the same sheet: each add is worked out from the sheet alone, so the same adds give the
    // same sheet on both, in either order the ids come out the same and nothing overlaps
    let base = sheet();
    let blocked = [[0.5, 0.5, 6.0, 4.0]];
    let run = |order: &[&str]| {
        let mut d = base.clone();
        for step in order {
            match *step {
                "profile" => {
                    add_profile_frame(&mut d, "A", [0.0, -20.0, 80.0, 0.0], &blocked).unwrap();
                }
                _ => {
                    add_inset_frame(&mut d, [0.0, 0.0, 50.0, 30.0], &blocked).unwrap();
                }
            }
        }
        d
    };
    let a = run(&["profile", "inset"]);
    assert_eq!(a, run(&["profile", "inset"]), "deterministic");
    let b = run(&["inset", "profile"]);
    let ids = |d: &SheetDef| {
        let mut v: Vec<String> = d.frames.iter().map(|f| f.id.clone()).collect();
        v.sort();
        v
    };
    assert_eq!(ids(&a), ids(&b));
    for d in [&a, &b] {
        let m = margin_box(d);
        for f in &d.frames[1..] {
            assert!(inside(f.rect, m), "{}", f.id);
            assert!(!overlaps(f.rect, blocked[0]), "{}", f.id);
        }
        assert!(!overlaps(d.frames[1].rect, d.frames[2].rect));
    }
}

#[test]
fn a_profile_frame_given_another_run_is_centred_on_its_band() {
    let mut def = sheetset::blank("s", "S", PAPER, false, [0.0, 0.0], 50.0).unwrap();
    let id = add_profile_frame(&mut def, "A", [0.0, 0.0, 10.0, 5.0], &[]).unwrap();
    let frame = |d: &sheetset::SheetDef| d.frames.iter().find(|f| f.id == id).unwrap().clone();
    let rect = frame(&def).rect;
    let e = FrameEdit {
        run: Some("B".into()),
        run_band: Some([100.0, -20.0, 140.0, 0.0]),
        ..FrameEdit::default()
    };
    sheetset::edit_frame(&mut def, &id, &e).unwrap();
    assert_eq!(frame(&def).center, [120.0, -10.0], "the new run's middle");
    assert_eq!(
        frame(&def).rect,
        rect,
        "the frame stays where it is on the paper"
    );
    // the same run again leaves a panned view alone
    def.frames.iter_mut().find(|f| f.id == id).unwrap().center = [1.0, 2.0];
    sheetset::edit_frame(&mut def, &id, &e).unwrap();
    assert_eq!(frame(&def).center, [1.0, 2.0]);
    // the band is never read from JSON
    let j: FrameEdit = serde_json::from_str(r#"{"run": "C", "run_band": [0, 0, 2, 2]}"#).unwrap();
    assert_eq!(j.run_band, None);
}

#[test]
fn pieces_go_on_and_off_one_at_a_time() {
    let mut def = sheetset::blank("s", "S", PAPER, false, [0.0, 0.0], 50.0).unwrap();
    def.auto = Some(sheetset::Auto {
        group: "g".into(),
        tile: "A1".into(),
        edited: false,
        overlap_in: 0.0,
        matches: Vec::new(),
        extra: Default::default(),
    });
    let count = |d: &sheetset::SheetDef, k: &str| d.pieces.iter().filter(|p| p.kind == k).count();
    for k in ["legend", "key"] {
        sheetset::set_piece(&mut def, k, true).unwrap();
        assert_eq!(count(&def, k), 1);
        sheetset::set_piece(&mut def, k, true).unwrap();
        assert_eq!(count(&def, k), 1, "on twice is one piece");
    }
    assert!(def.auto.as_ref().unwrap().edited);
    let before = def.pieces.len();
    sheetset::set_piece(&mut def, "legend", false).unwrap();
    sheetset::set_piece(&mut def, "legend", false).unwrap();
    assert_eq!(count(&def, "legend"), 0);
    assert_eq!(def.pieces.len(), before - 1, "only the legend went");
    assert_eq!(
        sheetset::set_piece(&mut def, "station", true),
        Err(SheetError::UnknownPiece)
    );
}
