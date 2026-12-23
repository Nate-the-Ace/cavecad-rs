//! The sheet look kept in the cave (spec 2026-12-23-sheet-passage-design): fill, texture and overlaps as `style.*`
//! settings, read with clamp/fallback, carried by presets.

use cave_doc::{ActorId, Document};
use cave_draw::{
    DrawError, SHEET_KIND, SHEET_PARTS, apply_own_preset, apply_preset, blobs, clear_kind_look,
    map_style, set_kind_look, set_sheet_look,
};
use cave_style::{
    DEFAULT_SHEET_LOOK, FillMode, Overrides, PRESETS, Rgb, SheetLook, Texture, preset,
    resolve_sheet_look,
};

fn copy_of(base: &Document, actor: u64) -> Document {
    let mut d = Document::new(ActorId(actor));
    for op in base.snapshot() {
        d.apply(&op).unwrap();
    }
    d
}

fn set(doc: &mut Document, part: &str, value: &str) {
    let acts = set_sheet_look(doc, part, value).unwrap_or_else(|e| panic!("{part}={value}: {e:?}"));
    doc.edit(acts).unwrap();
}

fn look(doc: &Document) -> SheetLook {
    resolve_sheet_look(&map_style(doc))
}

#[test]
fn a_cave_with_no_style_has_no_fill_and_gap_and_dashes() {
    let doc = Document::new(ActorId(1));
    let o = map_style(&doc);
    assert!(o.sheet.is_empty());
    let l = look(&doc);
    assert_eq!(l, DEFAULT_SHEET_LOOK);
    assert_eq!(l.fill_mode, FillMode::None);
    assert_eq!(l.texture, Texture::None);
    assert!(l.overlap.gap && l.overlap.dashed && !l.overlap.shadow && !l.overlap.covers);
    assert_eq!((l.overlap.light, l.overlap.soft), (315, 5));
}

#[test]
fn every_part_round_trips() {
    let mut doc = Document::new(ActorId(1));
    for (part, value) in [
        ("fill.mode", "depth"),
        ("fill.color", "#ABCDEF"),
        ("fill.opacity", "0.25"),
        ("fill.edge", "0.4"),
        ("texture", "linen"),
        ("overlap.gap", "0"),
        ("overlap.dashed", "off"),
        ("overlap.shadow", "1"),
        ("overlap.covers", "true"),
        ("overlap.light", "90"),
        ("overlap.soft", "11"),
    ] {
        set(&mut doc, part, value);
    }
    let l = look(&doc);
    assert_eq!(l.fill_mode, FillMode::Depth);
    assert_eq!(l.fill_color, Rgb(0xab, 0xcd, 0xef));
    assert_eq!((l.fill_opacity, l.edge), (0.25, 0.4));
    assert_eq!(l.texture, Texture::Linen);
    let o = l.overlap;
    assert_eq!(
        (o.gap, o.dashed, o.shadow, o.covers),
        (false, false, true, true)
    );
    assert_eq!((o.light, o.soft), (90, 11));
    // stored as the canonical text
    assert_eq!(blobs::get(&doc, "style.fill.color").unwrap(), "#abcdef");
    assert_eq!(blobs::get(&doc, "style.overlap.covers").unwrap(), "1");
    // writing back what is shown changes nothing
    assert!(
        set_sheet_look(&doc, "fill.mode", "depth")
            .unwrap()
            .is_empty()
    );
    assert!(
        set_sheet_look(&doc, "overlap.light", "90")
            .unwrap()
            .is_empty()
    );
    // a sheet setting is not a kind's look
    assert!(map_style(&doc).kinds.is_empty());
}

#[test]
fn every_texture_and_fill_mode_is_taken() {
    let mut doc = Document::new(ActorId(1));
    for t in Texture::ALL {
        set(&mut doc, "texture", t.name());
        assert_eq!(look(&doc).texture, t);
    }
    for m in FillMode::ALL {
        set(&mut doc, "fill.mode", m.name());
        assert_eq!(look(&doc).fill_mode, m);
    }
}

#[test]
fn bad_values_and_parts_are_refused_as_bad_style() {
    let doc = Document::new(ActorId(1));
    for (part, value) in [
        ("fill.mode", "rainbow"),
        ("fill.mode", "Flat"),
        ("fill.color", "blue"),
        ("fill.opacity", "lots"),
        ("fill.edge", "NaN"),
        ("texture", "velvet"),
        ("overlap.gap", "yes"),
        ("overlap.light", "inf"),
        ("overlap.soft", ""),
        ("fill", "flat"),
        ("style.fill.mode", "flat"),
        ("overlap.glow", "1"),
        ("", ""),
    ] {
        assert!(
            matches!(set_sheet_look(&doc, part, value), Err(DrawError::BadStyle)),
            "{part}={value}"
        );
    }
}

#[test]
fn numbers_set_are_held_to_range_and_light_snaps_to_a_compass_point() {
    let mut doc = Document::new(ActorId(1));
    set(&mut doc, "fill.opacity", "4");
    set(&mut doc, "fill.edge", "-2");
    set(&mut doc, "overlap.light", "-30");
    set(&mut doc, "overlap.soft", "40");
    let l = look(&doc);
    assert_eq!((l.fill_opacity, l.edge), (1.0, 0.0));
    assert_eq!((l.overlap.light, l.overlap.soft), (315, 12));
    set(&mut doc, "overlap.light", "359");
    set(&mut doc, "overlap.soft", "0.2");
    let l = look(&doc);
    assert_eq!((l.overlap.light, l.overlap.soft), (0, 1));
}

#[test]
fn bad_stored_values_fall_back_and_out_of_range_ones_are_held() {
    let mut doc = Document::new(ActorId(1));
    // as an older, newer or damaged file might have them
    for (k, v) in [
        ("style.fill.mode", "plaid"),
        ("style.fill.color", "#12"),
        ("style.fill.opacity", "9"),
        ("style.fill.edge", "nope"),
        ("style.texture", "velvet"),
        ("style.overlap.gap", "maybe"),
        ("style.overlap.light", "100"),
        ("style.overlap.soft", "-4"),
        ("style.overlap.future", "1"),
    ] {
        doc.edit(blobs::put(&doc, k, v)).unwrap();
    }
    let o = map_style(&doc);
    assert!(o.kinds.is_empty(), "sheet keys never read as kinds");
    assert_eq!(o.sheet.fill_mode, None);
    assert_eq!(o.sheet.fill_color, None);
    assert_eq!(o.sheet.edge, None);
    assert_eq!(o.sheet.texture, None);
    assert_eq!(o.sheet.gap, None);
    let l = resolve_sheet_look(&o);
    assert_eq!(l.fill_mode, DEFAULT_SHEET_LOOK.fill_mode);
    assert_eq!(l.fill_color, DEFAULT_SHEET_LOOK.fill_color);
    assert_eq!(l.fill_opacity, 1.0);
    assert_eq!(l.edge, DEFAULT_SHEET_LOOK.edge);
    assert!(l.overlap.gap);
    assert_eq!((l.overlap.light, l.overlap.soft), (90, 1));
}

#[test]
fn each_preset_carries_its_own_sheet_look() {
    let of = |name: &str| {
        resolve_sheet_look(&Overrides {
            preset: name.into(),
            ..Overrides::default()
        })
    };
    for name in ["Classic ink", "Print B&W"] {
        let l = of(name);
        assert_eq!(l.fill_mode, FillMode::None, "{name}");
        assert!(l.overlap.gap && l.overlap.dashed, "{name}");
        assert!(!l.overlap.shadow && !l.overlap.covers, "{name}");
    }
    let f = of("Field sketch");
    assert_eq!(f.fill_mode, FillMode::Flat);
    assert_eq!(f.fill_color.hex(), "#e7dcc3");
    assert_eq!((f.fill_opacity, f.edge), (0.6, 0.3));
    assert_eq!(f.texture, Texture::Grain);
    assert!(f.overlap.gap && !f.overlap.dashed && !f.overlap.shadow && !f.overlap.covers);
    let b = of("Blueprint");
    assert_eq!(b.fill_mode, FillMode::Flat);
    assert_eq!(b.fill_color.hex(), "#1d4f80");
    assert_eq!(b.fill_opacity, 0.7);
    assert!(b.overlap.covers && b.overlap.shadow && !b.overlap.gap && !b.overlap.dashed);
    assert_eq!((b.overlap.light, b.overlap.soft), (315, 5));
    // an unknown or empty preset name is Classic ink's
    assert_eq!(of("Neon"), of("Classic ink"));
    assert_eq!(of(""), DEFAULT_SHEET_LOOK);
    for p in PRESETS {
        assert_eq!(of(p.name), preset(p.name).unwrap().sheet);
    }
}

#[test]
fn a_cave_setting_wins_over_its_presets() {
    let mut doc = Document::new(ActorId(1));
    doc.edit(apply_preset(&doc, "Blueprint").unwrap()).unwrap();
    set(&mut doc, "overlap.shadow", "0");
    let l = look(&doc);
    assert!(!l.overlap.shadow, "the cave's");
    assert!(l.overlap.covers, "the preset's");
    assert_eq!(l.fill_color.hex(), "#1d4f80");
}

#[test]
fn a_preset_clears_the_sheet_settings() {
    let mut doc = Document::new(ActorId(1));
    set(&mut doc, "fill.mode", "height");
    set(&mut doc, "texture", "rock");
    doc.edit(apply_preset(&doc, "Field sketch").unwrap())
        .unwrap();
    assert!(map_style(&doc).sheet.is_empty());
    assert_eq!(look(&doc), preset("Field sketch").unwrap().sheet);
}

#[test]
fn an_own_preset_carries_the_sheet_look() {
    let mut doc = Document::new(ActorId(1));
    set(&mut doc, "texture", "grid");
    let p = |a: &str, b: &str| (SHEET_KIND.to_string(), a.to_string(), b.to_string());
    let parts = vec![
        p("fill.mode", "flat"),
        p("fill.color", "#102030"),
        p("overlap.shadow", "1"),
        p("overlap.light", "45"),
        // skipped, not refused: a bad value, a part this version does not know, a sheet part filed as a kind
        p("overlap.soft", "lots"),
        p("overlap.sparkle", "1"),
        (
            "fill".to_string(),
            "color".to_string(),
            "#ff0000".to_string(),
        ),
        (
            "wall".to_string(),
            "color".to_string(),
            "#00ff00".to_string(),
        ),
    ];
    doc.edit(apply_own_preset(&doc, "Print B&W", None, &parts).unwrap())
        .unwrap();
    let o = map_style(&doc);
    assert_eq!(o.preset, "Print B&W");
    assert_eq!(o.kinds.len(), 1, "only the wall's look");
    let l = resolve_sheet_look(&o);
    assert_eq!(l.fill_mode, FillMode::Flat);
    assert_eq!(l.fill_color.hex(), "#102030");
    assert!(l.overlap.shadow);
    assert_eq!(l.overlap.light, 45);
    assert_eq!(l.overlap.soft, 5, "the preset's");
    assert_eq!(
        l.texture,
        Texture::None,
        "the grid paper went with the old style"
    );
}

#[test]
fn kind_looks_cannot_take_the_sheet_looks_names() {
    let mut doc = Document::new(ActorId(1));
    for kind in ["fill", "overlap", "texture", SHEET_KIND] {
        assert!(matches!(
            set_kind_look(&doc, kind, "color", "#ff0000"),
            Err(DrawError::BadStyle)
        ));
    }
    set(&mut doc, "fill.color", "#123456");
    set(&mut doc, "fill.opacity", "0.3");
    assert!(
        clear_kind_look(&doc, "fill").is_empty(),
        "clearing a kind never clears the fill"
    );
    assert_eq!(look(&doc).fill_color.hex(), "#123456");
}

#[test]
fn the_sheet_parts_are_the_documented_keys() {
    assert_eq!(SHEET_PARTS.len(), 15);
    let doc = Document::new(ActorId(1));
    for part in SHEET_PARTS {
        // every listed part takes some value
        let ok = ["flat", "grain", "#000000", "0.5", "1", "90"]
            .iter()
            .any(|v| set_sheet_look(&doc, part, v).is_ok());
        assert!(ok, "{part}");
    }
}

#[test]
fn two_people_changing_fill_and_shadow_at_once_both_keep_theirs() {
    let base = Document::new(ActorId(1));
    let (mut x, mut y) = (copy_of(&base, 2), copy_of(&base, 3));
    let ox = x
        .edit(set_sheet_look(&x, "fill.mode", "flat").unwrap())
        .unwrap()
        .ops;
    let oy = y
        .edit(set_sheet_look(&y, "overlap.shadow", "1").unwrap())
        .unwrap()
        .ops;
    let (mut p, mut q) = (copy_of(&base, 4), copy_of(&base, 5));
    for op in ox.iter().chain(&oy) {
        p.apply(op).unwrap();
    }
    for op in oy.iter().chain(&ox) {
        q.apply(op).unwrap();
    }
    assert_eq!(p, q, "either order gives the same cave");
    let l = look(&p);
    assert_eq!(l.fill_mode, FillMode::Flat);
    assert!(l.overlap.shadow);
}
