//! Sheets as data: generating a grid, drawing a sheet, and what regenerating may touch.

use cave_sheet::sheetset::*;
use cave_sheet::tile::{self, BBox, TileInput};
use cave_sheet::title::Values;
use cave_sheet::{MARGIN_INCHES, Shape, papers};

const FT: f64 = 0.3048;

fn grid(cave: BBox, fpi: f64, turned: Option<bool>) -> tile::Layout {
    let paper = papers()
        .into_iter()
        .find(|p| p.name.starts_with("ISO A3"))
        .unwrap();
    tile::layout(
        &TileInput {
            cave,
            sheet: (paper.w, paper.h),
            scale: fpi * FT,
            turned: false,
            footer_inches: 0.0,
            overlap_inches: None,
            occupied: vec![],
            shift_inches: (0.0, 0.0),
        },
        turned,
    )
}

fn a3() -> String {
    papers()
        .into_iter()
        .find(|p| p.name.starts_with("ISO A3"))
        .unwrap()
        .name
        .to_string()
}

fn make(l: &tile::Layout, fpi: f64) -> Vec<SheetDef> {
    let values = Values::new();
    generate(&Gen {
        layout: l,
        paper: &a3(),
        feet_per_inch: fpi,
        group: "plan",
        values: &values,
        bar: true,
        north: true,
        key: false,
        title: true,
    })
}

#[test]
fn each_sheets_frame_lands_on_its_tiles_map() {
    let l = grid(
        BBox {
            min_x: 0.0,
            min_y: 0.0,
            max_x: 900.0,
            max_y: 400.0,
        },
        50.0,
        Some(false),
    );
    assert!(l.tiled);
    let sheets = make(&l, 50.0);
    assert_eq!(sheets.len(), l.tiles.len());
    for (s, t) in sheets.iter().zip(&l.tiles) {
        let r = render(s, &Context::default()).unwrap();
        let f = &r.frames[0];
        // the tile's map corners land on the frame's corners
        let sw = f.to_paper(t.map.min_x, t.map.min_y);
        let ne = f.to_paper(t.map.max_x, t.map.max_y);
        assert!(
            (sw[0] - f.rect[0]).abs() < 1e-6 && (sw[1] - f.rect[1]).abs() < 1e-6,
            "{}",
            t.id
        );
        assert!(
            (ne[0] - f.rect[2]).abs() < 1e-6 && (ne[1] - f.rect[3]).abs() < 1e-6,
            "{}",
            t.id
        );
    }
    // only the first sheet has the title block; every sheet has a bar and an arrow
    assert_eq!(
        sheets
            .iter()
            .filter(|s| s.pieces.iter().any(|p| p.kind == "title"))
            .count(),
        1
    );
    assert!(
        sheets
            .iter()
            .all(|s| s.pieces.iter().any(|p| p.kind == "bar")
                && s.pieces.iter().any(|p| p.kind == "north"))
    );
}

#[test]
fn neighbours_get_match_lines_with_captions() {
    let l = grid(
        BBox {
            min_x: 0.0,
            min_y: 0.0,
            max_x: 900.0,
            max_y: 400.0,
        },
        50.0,
        Some(false),
    );
    let sheets = make(&l, 50.0);
    let first = render(&sheets[0], &Context::default()).unwrap();
    assert!(first.shapes.iter().any(|s| matches!(s, Shape::Dash { .. })));
    let text = |r: &Rendered| {
        r.shapes
            .iter()
            .filter_map(|s| match s {
                Shape::Text { s, .. } | Shape::Turned { s, .. } => Some(s.clone()),
                _ => None,
            })
            .collect::<Vec<_>>()
    };
    assert!(
        text(&first)
            .iter()
            .any(|t| t.starts_with("MATCH LINE - SEE SHEET "))
    );
    assert!(text(&first).contains(&format!("SHEET {}", sheets[0].name)));
}

#[test]
fn a_twisted_frame_turns_the_map_and_the_arrow() {
    let mut s = blank("a", "Plan", &a3(), false, [10.0, 20.0], 50.0).unwrap();
    s.frames[0].twist = 90.0;
    let r = render(&s, &Context::default()).unwrap();
    let f = &r.frames[0];
    // north (up the map) points left on the paper after a quarter turn counter-clockwise
    let o = f.to_paper(10.0, 20.0);
    let n = f.to_paper(10.0, 21.0);
    assert!(n[0] < o[0] - 1e-9 && (n[1] - o[1]).abs() < 1e-9);
    // and the arrow's shaft is horizontal
    let shaft = r.shapes.iter().find_map(|s| match s {
        Shape::Line { a, b } if (a[1] - b[1]).abs() < 1e-9 && (a[0] - b[0]).abs() > 1.0 => Some(()),
        _ => None,
    });
    assert!(shaft.is_some());
}

#[test]
fn declination_adds_a_magnetic_arm() {
    let s = blank("a", "Plan", &a3(), false, [0.0, 0.0], 50.0).unwrap();
    let words = |c: &Context| {
        render(&s, c)
            .unwrap()
            .shapes
            .iter()
            .filter_map(|x| match x {
                Shape::Text { s, .. } => Some(s.clone()),
                _ => None,
            })
            .collect::<Vec<_>>()
    };
    assert!(
        !words(&Context::default())
            .iter()
            .any(|t| t.starts_with("MN "))
    );
    let w = words(&Context {
        declination: Some(-4.5),
        ..Context::default()
    });
    assert!(w.contains(&"MN 4.5\u{b0}W".to_string()), "{w:?}");
}

#[test]
fn the_sheet_number_line_is_the_sheets_name_and_linked_fields_follow_the_notebook() {
    let mut s = blank("a", "B2", &a3(), false, [0.0, 0.0], 50.0).unwrap();
    let mut ctx = Context::default();
    ctx.filled.insert("caveName".into(), "Truitt Cave".into());
    let v = effective_values(&s, &ctx.filled);
    assert_eq!(v["sheetNumber"], "B2");
    assert_eq!(v["caveName"], "Truitt Cave");
    cave_sheet::title::edit(&mut s.values, "caveName", "Truitt");
    assert_eq!(effective_values(&s, &ctx.filled)["caveName"], "Truitt");
}

#[test]
fn regenerating_never_touches_a_sheet_a_person_changed() {
    let l = grid(
        BBox {
            min_x: 0.0,
            min_y: 0.0,
            max_x: 900.0,
            max_y: 400.0,
        },
        50.0,
        Some(false),
    );
    let mut have = make(&l, 50.0);
    // nothing to do when nothing changed
    let (ch, kept) = merge(&have, make(&l, 50.0), "plan");
    assert!(ch.is_empty() && kept.is_empty());
    // a hand edit is kept
    have[1].auto.as_mut().unwrap().edited = true;
    have[1].frames[0].twist = 12.0;
    let finer = grid(
        BBox {
            min_x: 0.0,
            min_y: 0.0,
            max_x: 900.0,
            max_y: 400.0,
        },
        30.0,
        Some(false),
    );
    let (ch, kept) = merge(&have, make(&finer, 30.0), "plan");
    assert!(kept.contains(&have[1].id));
    assert!(
        !ch.iter()
            .any(|c| matches!(c, Change::Put(s) if s.id == have[1].id))
    );
    assert!(ch.iter().any(|c| matches!(c, Change::Put(_))));
    // other groups are never removed
    let mut other = have[0].clone();
    other.id = "x-a1".into();
    other.auto.as_mut().unwrap().group = "x".into();
    let (ch, _) = merge(&[other], make(&l, 50.0), "plan");
    assert!(!ch.iter().any(|c| matches!(c, Change::Remove(_))));
}

#[test]
fn a_sheet_survives_storage() {
    let l = grid(
        BBox {
            min_x: 0.0,
            min_y: 0.0,
            max_x: 900.0,
            max_y: 400.0,
        },
        50.0,
        Some(false),
    );
    for s in make(&l, 50.0) {
        let j = serde_json::to_string(&s).unwrap();
        assert_eq!(serde_json::from_str::<SheetDef>(&j).unwrap(), s);
    }
    // an old record missing newer fields still reads
    let s: SheetDef = serde_json::from_str(r#"{"id":"a","name":"A","paper":"x"}"#).unwrap();
    assert!(s.band && s.frames.is_empty());
}

#[test]
fn furniture_stays_inside_the_margin_on_every_paper() {
    for p in papers() {
        for turned in [false, true] {
            let mut s = blank("a", "Plan", p.name, turned, [0.0, 0.0], 50.0).unwrap();
            s.values.insert(
                "surveyedBy".into(),
                cave_sheet::title::Value {
                    text: "A B, C D, E F, G H".into(),
                    link: cave_sheet::title::Link::Manual,
                },
            );
            let r = render(&s, &Context::default()).unwrap();
            assert!(
                r.warnings.is_empty(),
                "{} {turned}: {:?}",
                p.name,
                r.warnings
            );
            let m = MARGIN_INCHES;
            assert!(r.frames[0].rect[0] >= m - 1e-9 && r.frames[0].rect[3] <= r.h - m + 1e-9);
        }
    }
}

// Spec 2026-12-14-sheets-frames-registry decision 27: a key a newer version wrote is carried, never dropped.

#[test]
fn keys_from_a_newer_version_are_carried_through_load_and_save() {
    let json = r#"{"id":"x","name":"x","paper":"ANSI B -- 17 x 11","future":{"a":1},
        "frames":[{"id":"main","rect":[0.5,0.5,16.5,10.5],"center":[0,0],"feet_per_inch":50,"glow":true}],
        "pieces":[{"kind":"title","tint":"red"}],
        "auto":{"group":"g","tile":"A1","sheen":2,"matches":[{"edge":"N","to":"B","fold":1}]}}"#;
    let mut def: SheetDef = serde_json::from_str(json).unwrap();
    def.frames[0].twist = 5.0; // an edit
    let back = serde_json::to_value(&def).unwrap();
    assert_eq!(back["future"]["a"], 1);
    assert_eq!(back["frames"][0]["glow"], true);
    assert_eq!(back["frames"][0]["twist"], 5.0);
    assert_eq!(back["pieces"][0]["tint"], "red");
    assert_eq!(back["auto"]["sheen"], 2);
    assert_eq!(back["auto"]["matches"][0]["fold"], 1);
}

fn generated_sheet() -> SheetDef {
    let mut d = blank("g-A1", "A1", &a3(), false, [0.0, 0.0], 50.0).unwrap();
    d.auto = Some(Auto {
        group: "g".into(),
        tile: "A1".into(),
        edited: false,
        overlap_in: 0.0,
        matches: vec![],
        extra: Default::default(),
    });
    d
}

#[test]
fn regenerating_keeps_a_newer_versions_keys() {
    let mut stored = generated_sheet();
    stored.extra.insert("future".into(), serde_json::json!(1));
    stored.frames[0]
        .extra
        .insert("glow".into(), serde_json::json!(true));
    let (changes, _) = merge(std::slice::from_ref(&stored), vec![generated_sheet()], "g");
    assert!(
        changes.is_empty(),
        "a sheet that differs only by a newer version's keys is not rewritten"
    );
    let mut renamed = generated_sheet();
    renamed.name = "A1 (new)".into();
    let (changes, _) = merge(std::slice::from_ref(&stored), vec![renamed], "g");
    let Change::Put(s) = &changes[0] else {
        panic!("the changed sheet is rewritten")
    };
    assert_eq!(s.extra["future"], 1, "and keeps the newer keys");
    assert_eq!(s.frames[0].extra["glow"], true);
}

#[test]
fn regenerating_keeps_a_newer_versions_keys_on_the_grid_record_furniture_and_match_edges() {
    let mut stored = generated_sheet();
    let a = stored.auto.as_mut().unwrap();
    a.extra.insert("sheen".into(), serde_json::json!(2));
    a.matches.push(MatchEdge {
        edge: "E".into(),
        to: "A2".into(),
        extra: [("fold".to_string(), serde_json::json!(1))]
            .into_iter()
            .collect(),
    });
    stored.pieces[0]
        .extra
        .insert("frill".into(), serde_json::json!("lace"));
    let mut fresh = generated_sheet();
    fresh.auto.as_mut().unwrap().matches.push(MatchEdge {
        edge: "E".into(),
        to: "A2".into(),
        extra: Default::default(),
    });
    let (changes, _) = merge(std::slice::from_ref(&stored), vec![fresh.clone()], "g");
    assert!(
        changes.is_empty(),
        "differing only by a newer version's keys on auto, a piece or an edge: not rewritten"
    );
    fresh.name = "A1 (new)".into();
    let (changes, _) = merge(std::slice::from_ref(&stored), vec![fresh], "g");
    let Change::Put(s) = &changes[0] else {
        panic!("the changed sheet is rewritten")
    };
    let a = s.auto.as_ref().unwrap();
    assert_eq!(a.extra["sheen"], 2, "the grid record keeps its newer keys");
    assert_eq!(a.matches[0].extra["fold"], 1, "and so does its match edge");
    let title = s.pieces.iter().find(|p| p.kind == "title").unwrap();
    assert_eq!(
        title.extra["frill"], "lace",
        "and the piece, matched by kind"
    );
}

#[test]
fn a_wrapped_north_arrow_does_not_shrink_the_frame() {
    // the narrowest way up of the smallest paper: title, bar and north do not fit on one row
    let paper = papers()
        .into_iter()
        .min_by(|a, b| a.h.total_cmp(&b.h))
        .unwrap();
    let words = cave_sheet::Title {
        name: "Pitfall Cave",
        lines: &["Surveyed by the team".to_string()],
    };
    let wants = cave_sheet::Wants {
        title: true,
        bar: true,
        north: true,
        key: false,
        legend: false,
        legend_entries: 0,
    };
    let f = cave_sheet::furniture_for(paper.h, wants, &words);
    assert!(
        f.rows >= 2,
        "the arrow wraps to a second row on {}",
        paper.name
    );
    let m = cave_sheet::MARGIN_INCHES;
    // the quick sheet: the map takes the whole margin box, the furniture sits over it on a backing
    let s = cave_sheet::layout(&paper, true, 50.0, wants, &words);
    assert_eq!(s.map, [m, m, s.w - m, s.h - m]);
    let backs = s
        .shapes
        .iter()
        .filter(|sh| matches!(sh, cave_sheet::Shape::Back { .. }))
        .count();
    assert_eq!(backs, 3, "each piece has its paper backing");
    // a stored sheet: its main frame fills the whole margin box too
    let d = blank("s1", "Sheet 1", paper.name, true, [0.0, 0.0], 50.0).unwrap();
    let (w, h) = paper_size(&d).unwrap();
    assert_eq!(d.frames[0].rect, [m, m, w - m, h - m]);
    assert_eq!(default_rect(&d), Some([m, m, w - m, h - m]));
    // and a generated grid's sheets
    let l = grid(
        BBox {
            min_x: 0.0,
            min_y: 0.0,
            max_x: 900.0,
            max_y: 400.0,
        },
        50.0,
        Some(false),
    );
    for s in make(&l, 50.0) {
        let (w, h) = paper_size(&s).unwrap();
        assert_eq!(s.frames[0].rect, [m, m, w - m, h - m]);
        assert!(!s.band);
    }
}

// Spec 2026-12-23-sheet-passage-design C5: the key is a furniture piece packed with the others, over the map.

fn all_wants(key: bool) -> cave_sheet::Wants {
    cave_sheet::Wants {
        title: true,
        bar: true,
        north: true,
        key,
        legend: false,
        legend_entries: 0,
    }
}

fn key_words() -> (String, Vec<String>) {
    (
        "Pitfall Cave".to_string(),
        vec!["Surveyed by the team".to_string()],
    )
}

#[test]
fn the_key_packs_on_one_row_with_the_others_on_wide_paper() {
    let (name, lines) = key_words();
    let words = cave_sheet::Title {
        name: &name,
        lines: &lines,
    };
    let f = cave_sheet::furniture_for(17.0, all_wants(true), &words);
    assert_eq!(f.rows, 1, "{f:?}");
    let kinds: Vec<_> = f.pieces.iter().map(|p| p.kind).collect();
    assert_eq!(kinds, ["title", "bar", "key", "north"]);
    let key = &f.pieces[2];
    assert_eq!((key.w, key.h), cave_sheet::KEY_INCHES);
    // nothing overlaps along the row, and the arrow keeps the right margin
    for pair in f.pieces.windows(2) {
        assert!(pair[0].x + pair[0].w <= pair[1].x + 1e-9, "{pair:?}");
    }
    let usable = 17.0 - 2.0 * MARGIN_INCHES;
    let north = &f.pieces[3];
    assert!((north.x + north.w - usable).abs() < 1e-9);
    // without the key the packing is as before
    let before = cave_sheet::furniture_for(17.0, all_wants(false), &words);
    assert!(before.pieces.iter().all(|p| p.kind != "key"));
    assert_eq!(before.pieces.len(), 3);
}

#[test]
fn the_key_wraps_to_another_row_when_the_paper_is_narrow() {
    let (name, lines) = key_words();
    let words = cave_sheet::Title {
        name: &name,
        lines: &lines,
    };
    let narrow = 8.5;
    let f = cave_sheet::furniture_for(narrow, all_wants(true), &words);
    assert!(f.rows >= 2, "{f:?}");
    let usable = narrow - 2.0 * MARGIN_INCHES;
    for p in &f.pieces {
        assert!(
            p.x >= -1e-9 && p.x + p.w <= usable + 1e-9,
            "{p:?} inside the margin"
        );
    }
    assert!(f.pieces.iter().any(|p| p.kind == "key"));
}

#[test]
fn the_key_sits_over_the_map_on_a_backing() {
    let paper = papers()
        .into_iter()
        .min_by(|a, b| a.h.total_cmp(&b.h))
        .unwrap();
    let (name, lines) = key_words();
    let words = cave_sheet::Title {
        name: &name,
        lines: &lines,
    };
    let m = MARGIN_INCHES;
    for turned in [false, true] {
        let s = cave_sheet::layout(&paper, turned, 50.0, all_wants(true), &words);
        assert_eq!(
            s.map,
            [m, m, s.w - m, s.h - m],
            "the map keeps the whole margin box"
        );
        let backs = s
            .shapes
            .iter()
            .filter(|sh| matches!(sh, Shape::Back { .. }))
            .count();
        assert_eq!(backs, 4, "each piece, the key too, has its paper backing");
        let ramps: Vec<_> = s
            .shapes
            .iter()
            .filter_map(|sh| match sh {
                Shape::KeyRamp { rect, caption } => Some((*rect, caption.clone())),
                _ => None,
            })
            .collect();
        assert_eq!(ramps.len(), 1);
        let (r, caption) = &ramps[0];
        assert!((r[2] - r[0] - cave_sheet::KEY_INCHES.0).abs() < 1e-9);
        assert!((r[3] - r[1] - cave_sheet::KEY_INCHES.1).abs() < 1e-9);
        assert!(r[0] >= m - 1e-9 && r[2] <= s.w - m + 1e-9 && r[1] >= m - 1e-9);
        assert_eq!(caption, cave_sheet::KEY_CAPTION);
    }
}

#[test]
fn a_stored_sheet_with_a_key_piece_draws_it_and_frames_keep_the_margin_box() {
    let mut d = blank("s1", "Sheet 1", &a3(), false, [0.0, 0.0], 50.0).unwrap();
    d.pieces.push(PieceDef {
        kind: "key".into(),
        frame: String::new(),
        at: None,
        extra: Default::default(),
    });
    let r = render(&d, &Context::default()).unwrap();
    assert!(r.warnings.is_empty(), "{:?}", r.warnings);
    assert_eq!(
        r.shapes
            .iter()
            .filter(|s| matches!(s, Shape::KeyRamp { .. }))
            .count(),
        1
    );
    let m = MARGIN_INCHES;
    let (w, h) = paper_size(&d).unwrap();
    assert_eq!(r.frames[0].rect, [m, m, w - m, h - m]);
    // a sheet without the piece draws no key
    let plain = blank("s2", "Sheet 2", &a3(), false, [0.0, 0.0], 50.0).unwrap();
    let r = render(&plain, &Context::default()).unwrap();
    assert!(!r.shapes.iter().any(|s| matches!(s, Shape::KeyRamp { .. })));
}

#[test]
fn the_key_reads_and_writes_as_json_and_old_records_stay_as_they_were() {
    // the shape's JSON (the web draws it)
    let s = Shape::KeyRamp {
        rect: [1.0, 2.0, 3.2, 2.6],
        caption: "FLOOR ELEVATION".into(),
    };
    assert_eq!(
        serde_json::to_value(&s).unwrap(),
        serde_json::json!({"t": "keyramp", "rect": [1.0, 2.0, 3.2, 2.6], "caption": "FLOOR ELEVATION"})
    );
    // older shapes keep their JSON
    assert_eq!(
        serde_json::to_value(Shape::Back {
            a: [0.0, 0.0],
            b: [1.0, 1.0]
        })
        .unwrap(),
        serde_json::json!({"t": "back", "a": [0.0, 0.0], "b": [1.0, 1.0]})
    );
    // wants written before the key read with no key
    let w: cave_sheet::Wants =
        serde_json::from_str(r#"{"title":true,"bar":true,"north":true}"#).unwrap();
    assert_eq!(w, all_wants(false));
    let w: cave_sheet::Wants = serde_json::from_str(r#"{"key":true}"#).unwrap();
    assert!(w.key && !w.title);
    // a stored sheet without a key piece reads and writes back unchanged
    let json = r#"{"id":"x","name":"x","paper":"ANSI B -- 17 x 11",
        "pieces":[{"kind":"title"},{"kind":"bar"},{"kind":"north"}]}"#;
    let def: SheetDef = serde_json::from_str(json).unwrap();
    let kinds: Vec<_> = def.pieces.iter().map(|p| p.kind.as_str()).collect();
    assert_eq!(kinds, ["title", "bar", "north"]);
    let back = serde_json::to_value(&def).unwrap();
    assert!(
        back["pieces"]
            .as_array()
            .unwrap()
            .iter()
            .all(|p| p["kind"] != "key")
    );
    // and one with it keeps it
    let json = r#"{"id":"x","name":"x","paper":"ANSI B -- 17 x 11","pieces":[{"kind":"key"}]}"#;
    let def: SheetDef = serde_json::from_str(json).unwrap();
    assert_eq!(
        serde_json::to_value(&def).unwrap()["pieces"][0]["kind"],
        "key"
    );
}

#[test]
fn a_generated_grid_with_the_key_puts_it_on_every_sheet() {
    let l = grid(
        BBox {
            min_x: 0.0,
            min_y: 0.0,
            max_x: 900.0,
            max_y: 400.0,
        },
        50.0,
        Some(false),
    );
    let values = Values::new();
    let sheets = generate(&Gen {
        layout: &l,
        paper: &a3(),
        feet_per_inch: 50.0,
        group: "plan",
        values: &values,
        bar: true,
        north: true,
        key: true,
        title: true,
    });
    assert!(sheets.len() > 1);
    for s in &sheets {
        assert!(s.pieces.iter().any(|p| p.kind == "key"), "{}", s.name);
    }
}
