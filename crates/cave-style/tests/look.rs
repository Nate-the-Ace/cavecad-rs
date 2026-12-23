//! Map Style looks (spec 2026-12-22-map-style-design): defaults on white paper, presets, overrides held to range.

use cave_style::{
    Ink, KindLook, MASK_SCALE_DEFAULT, Overrides, PALETTE, PRESETS, PX_PER_MM, PartLook, Rgb,
    default_look, family_key, preset, preset_or_default, style, symbol_look,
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
