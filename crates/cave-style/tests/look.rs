//! Map Style looks (spec 2026-12-22-map-style-design): defaults on white paper, presets, overrides held to range.

use cave_style::{
    Case, Font, Ink, KindLook, MASK_SCALE_DEFAULT, Overrides, PALETTE, PRESETS, PX_PER_MM,
    PartLook, Rgb, default_look, family_key, is_line_kind, is_words_kind, preset,
    preset_or_default, style, symbol_look,
};

const FAMILIES: &[&str] = &[
    "Survey",
    "Floor",
    "Structure",
    "Water",
    "Formations",
    "Geology",
    "Biology",
    "Archaeology",
    "Rigging",
    "Hazards",
    "Annotation",
    "Passage ends",
    "Sheet",
];

#[test]
fn colours_parse_and_print_as_lowercase_hex() {
    assert_eq!(Rgb::parse("#1565C0").unwrap().hex(), "#1565c0");
    assert_eq!(Rgb::parse(" #000000 ").unwrap(), Rgb(0, 0, 0));
    assert!(Rgb::parse("blue").is_none());
    assert!(Rgb::parse("#12345").is_none());
    assert!(Rgb::parse("#+f+f+f").is_none());
}

#[test]
fn an_unstyled_wall_is_black_ink_on_white_paper() {
    let w = default_look(style("wall"));
    assert_eq!(w.color.hex(), "#111111");
    assert!((w.weight_mm - 2.4 / PX_PER_MM).abs() < 1e-9);
    assert_eq!(w.opacity, 1.0);
    assert_eq!(w.linetype, "solid");
    assert_eq!(preset("Classic ink").unwrap().paper.hex(), "#ffffff");
}

#[test]
fn every_kind_resolves_in_range_under_every_preset() {
    let check = |l: &KindLook, what: &str| {
        assert!(
            l.weight_mm.is_finite() && (0.05..=3.0).contains(&l.weight_mm),
            "{what}"
        );
        assert!((0.0..=1.0).contains(&l.opacity), "{what}");
    };
    for p in PRESETS {
        for s in PALETTE {
            check(
                &p.look(default_look(s), s.ink),
                &format!("{} {}", p.name, s.key),
            );
        }
        for f in FAMILIES {
            let base = symbol_look(f);
            check(
                &p.look(base, cave_style::symbol_ink(f)),
                &format!("{} {}", p.name, family_key(f)),
            );
        }
    }
}

#[test]
fn overrides_apply_part_by_part_and_are_held_to_range() {
    let base = default_look(style("ledge"));
    let mut o = Overrides::default();
    assert_eq!(
        o.apply("ledge", base.clone()),
        base,
        "nothing set: the base"
    );
    o.kinds.insert(
        "ledge".into(),
        PartLook {
            color: Rgb::parse("#ff0000"),
            weight_mm: Some(9.0),
            opacity: Some(-1.0),
            linetype: Some("wiggly".into()),
            mask: Some(true),
            mask_scale: Some(9.0),
            ..PartLook::default()
        },
    );
    let l = o.apply("ledge", base.clone());
    assert_eq!(l.color.hex(), "#ff0000");
    assert_eq!(l.weight_mm, 3.0);
    assert_eq!(l.opacity, 0.0);
    assert_eq!(l.linetype, base.linetype, "an unknown linetype is ignored");
    assert!(l.mask && !base.mask, "mask switched on");
    assert_eq!(base.mask_scale, MASK_SCALE_DEFAULT);
    assert_eq!(l.mask_scale, 3.0, "a mask scale is held to at most 3");
    o.kinds.get_mut("ledge").unwrap().mask_scale = Some(0.5);
    assert_eq!(
        o.apply("ledge", base.clone()).mask_scale,
        1.0,
        "a mask is never smaller than its thing"
    );
    o.kinds.get_mut("ledge").unwrap().linetype = Some("pat:Zigzag".into());
    assert_eq!(
        o.apply("ledge", base).linetype,
        "pat:Zigzag",
        "a caver's own pattern is kept"
    );
}

#[test]
fn symbol_families_have_keys_without_spaces() {
    assert_eq!(family_key("Passage ends"), "symfam-passage-ends");
    assert_eq!(family_key("Water"), "symfam-water");
}

#[test]
fn a_kind_starts_with_a_mask_ten_percent_larger() {
    assert_eq!(MASK_SCALE_DEFAULT, 1.1);
    assert_eq!(default_look(style("wall")).mask_scale, 1.1);
    assert_eq!(symbol_look("Water").mask_scale, 1.1);
}

#[test]
fn presets_recolour_by_ink_role() {
    let base = default_look(style("wall"));
    let blue = preset("Blueprint").unwrap();
    assert_eq!(blue.look(base.clone(), Ink::Text).color.hex(), "#e8f1ff");
    assert_eq!(
        blue.look(base.clone(), Ink::Water).color.hex(),
        "#bcd4f5",
        "others"
    );
    let field = preset("Field sketch").unwrap();
    let water_base = symbol_look("Water");
    let water = field.look(water_base.clone(), Ink::Water);
    assert_eq!(
        water.color.hex(),
        "#1f6fd1",
        "no remap and no others: the base colour"
    );
    assert!((water.weight_mm - water_base.weight_mm * 1.15).abs() < 1e-9);
    assert_eq!(preset_or_default("nope").name, "Classic ink");
}

#[test]
fn mm_rounded_keeps_a_thousandth() {
    let mut look = default_look(style("wall"));
    look.weight_mm = 0.123456;
    assert_eq!(look.mm_rounded(), 0.123);
}

#[test]
fn linetype_names_round_trip() {
    use cave_style::{LINETYPES, Linetype, linetype_from_name, linetype_name};
    for lt in LINETYPES.iter().copied().chain([Linetype::Solid]) {
        assert_eq!(linetype_from_name(linetype_name(lt)), Some(lt));
    }
    for junk in ["", "Dashed", "pat:Rope", "zigzag"] {
        assert_eq!(linetype_from_name(junk), None, "{junk}");
    }
}

#[test]
fn the_sheet_look_starts_from_classic_ink_and_takes_the_caves_parts() {
    use cave_style::{DEFAULT_SHEET_LOOK, FillMode, SheetLook, Texture, resolve_sheet_look};
    assert_eq!(SheetLook::default(), DEFAULT_SHEET_LOOK);
    let mut o = Overrides::default();
    assert_eq!(
        resolve_sheet_look(&o),
        PRESETS[0].sheet,
        "no style is Classic ink"
    );
    assert_eq!(PRESETS[0].sheet, DEFAULT_SHEET_LOOK);
    o.sheet.fill_mode = Some(FillMode::Height);
    o.sheet.texture = Some(Texture::Rock);
    o.sheet.fill_opacity = Some(7.0);
    o.sheet.light = Some(200.0);
    o.sheet.soft = Some(f64::NAN);
    let l = resolve_sheet_look(&o);
    assert_eq!(l.fill_mode, FillMode::Height);
    assert_eq!(l.texture, Texture::Rock);
    assert_eq!(l.fill_opacity, 1.0);
    assert_eq!(l.overlap.light, 180);
    assert_eq!(
        l.overlap.soft, 5,
        "an unreadable softness keeps the preset's"
    );
}

#[test]
fn sheet_look_names_round_trip() {
    use cave_style::{FillMode, Texture};
    for m in FillMode::ALL {
        assert_eq!(FillMode::from_name(m.name()), Some(m));
    }
    for t in Texture::ALL {
        assert_eq!(Texture::from_name(&format!(" {} ", t.name())), Some(t));
    }
    assert_eq!(FillMode::from_name("Flat"), None);
    assert_eq!(Texture::from_name("paper"), None);
}

#[test]
fn words_and_taper_parts_apply_and_are_held_to_range() {
    let base = default_look(style("text"));
    assert_eq!(
        (base.font, base.italic, base.case),
        (Font::Sans, false, Case::As)
    );
    assert_eq!(
        (base.spacing_em, base.size_pt, base.taper_mm),
        (0.0, 9.0, 0.0)
    );
    let mut o = Overrides::default();
    o.kinds.insert(
        "text".into(),
        PartLook {
            font: Some(Font::Mono),
            italic: Some(true),
            case: Some(Case::Small),
            spacing_em: Some(5.0),
            size_pt: Some(1.0),
            taper_mm: Some(f64::NAN),
            ..PartLook::default()
        },
    );
    let l = o.apply("text", base.clone());
    assert_eq!((l.font, l.italic, l.case), (Font::Mono, true, Case::Small));
    assert_eq!(l.spacing_em, 1.0, "spacing at most 1 em");
    assert_eq!(l.size_pt, 4.0, "size at least 4 pt");
    assert_eq!(l.taper_mm, 0.0, "an unreadable taper keeps the base");
    o.kinds.get_mut("text").unwrap().taper_mm = Some(99.0);
    o.kinds.get_mut("text").unwrap().size_pt = Some(99.0);
    let l = o.apply("text", base);
    assert_eq!((l.taper_mm, l.size_pt), (10.0, 40.0));
}

#[test]
fn fonts_and_cases_read_back_their_names() {
    for f in Font::ALL {
        assert_eq!(Font::from_name(f.name()), Some(f));
        assert_eq!(Font::from_name(&format!(" {} ", f.name())), Some(f));
    }
    for c in Case::ALL {
        assert_eq!(Case::from_name(c.name()), Some(c));
    }
    assert_eq!(Font::from_name("Serif"), None);
    assert_eq!(Case::from_name("lower"), None);
}

#[test]
fn words_and_line_kinds_are_told_apart() {
    for k in ["text", "callout", "name"] {
        assert!(is_words_kind(k) && !is_line_kind(k), "{k}");
    }
    for k in ["wall", "ledge", "contour", "sketch"] {
        assert!(is_line_kind(k) && !is_words_kind(k), "{k}");
    }
    // station labels are not drawn through the Map Style; centerlines, stones and fills have no open ends to taper
    for k in [
        "label",
        "centerline",
        "centerline-behind",
        "stone",
        "fill-sand",
        "station",
        "no-such-kind",
        "",
    ] {
        assert!(!is_line_kind(k) && !is_words_kind(k), "{k}");
    }
    assert_eq!(default_look(style("name")).size_pt, 12.0);
    assert_eq!(default_look(style("label")).size_pt, 7.0);
}

#[test]
fn presets_give_words_kinds_their_words_and_walls_their_taper() {
    let text = default_look(style("text"));
    let wall = default_look(style("wall"));
    let classic = preset("Classic ink").unwrap();
    let l = classic.kind_look("text", text.clone(), Ink::Text);
    assert_eq!(
        (l.font, l.italic, l.case, l.spacing_em),
        (Font::Sans, false, Case::As, 0.0)
    );
    assert_eq!(
        classic.kind_look("wall", wall.clone(), Ink::Text).taper_mm,
        0.0
    );

    let blue = preset("Blueprint").unwrap();
    for k in ["text", "callout", "name"] {
        let l = blue.kind_look(k, default_look(style(k)), Ink::Text);
        assert_eq!(
            (l.font, l.case, l.spacing_em),
            (Font::Cond, Case::Upper, 0.15),
            "{k}"
        );
        assert_eq!(
            l.size_pt,
            default_look(style(k)).size_pt,
            "size stays the kind's"
        );
    }
    let field = preset("Field sketch").unwrap();
    let l = field.kind_look("name", default_look(style("name")), Ink::Text);
    assert_eq!((l.font, l.italic), (Font::Serif, true));
    assert_eq!(
        field.kind_look("wall", wall.clone(), Ink::Text).taper_mm,
        2.0
    );
    assert_eq!(
        field
            .kind_look("ledge", default_look(style("ledge")), Ink::Relief)
            .taper_mm,
        0.0
    );
    // a line kind keeps plain words, a words kind no taper
    let w = field.kind_look("wall", wall, Ink::Text);
    assert_eq!((w.font, w.italic), (Font::Sans, false));
    assert_eq!(field.kind_look("text", text, Ink::Text).taper_mm, 0.0);
}

#[test]
fn hand_ink_is_on_only_in_field_sketch() {
    for p in cave_style::PRESETS {
        assert_eq!(p.sheet.ink.on, p.name == "Field sketch", "{}", p.name);
        assert_eq!(
            (p.sheet.ink.wobble, p.sheet.ink.swell, p.sheet.ink.taper),
            (0.5, 0.5, 0.5)
        );
    }
}

#[test]
fn the_passage_name_is_a_words_kind_and_a_drawing_tool() {
    let s = style("name");
    assert_eq!(
        (s.key, s.label, s.layer),
        ("name", "Passage name", "CAVE-NAMES")
    );
    assert!(cave_style::DRAW_TOOLS.contains(&"name"));
    let (_, ann) = cave_style::TOOL_GROUPS
        .iter()
        .find(|(g, _)| *g == "Annotation")
        .unwrap();
    assert_eq!(*ann, ["text", "name", "callout"]);
}

#[test]
fn a_things_own_look_text_reads_each_part_and_lays_over_a_look() {
    let p = PartLook::from_item_text("#FF0000;0.5;;1;2;serif;0");
    assert_eq!(p.color.map(|c| c.hex()).as_deref(), Some("#ff0000"));
    assert_eq!(p.weight_mm, Some(0.5));
    assert_eq!(p.opacity, None);
    assert_eq!(p.mask, Some(true));
    assert_eq!(p.mask_scale, Some(2.0));
    assert_eq!(p.font, Some(Font::Serif));
    assert_eq!(p.italic, Some(false));
    assert!(PartLook::from_item_text(";;;;;;").is_empty());
    assert!(PartLook::from_item_text("").is_empty());
    assert!(PartLook::from_item_text("nope;x;y;z").is_empty());
    let base = default_look(style("wall"));
    let l = PartLook::from_item_text(";9;;;;;").over(base.clone());
    assert_eq!(
        l.weight_mm,
        cave_style::WEIGHT_RANGE_MM.1,
        "held to its range"
    );
    assert_eq!(l.color, base.color, "By Kind keeps the look under it");
    // the kind rule is the same rule
    let o = Overrides {
        kinds: [("wall".to_string(), p.clone())].into_iter().collect(),
        ..Overrides::default()
    };
    assert_eq!(o.apply("wall", base.clone()), p.over(base));
}
