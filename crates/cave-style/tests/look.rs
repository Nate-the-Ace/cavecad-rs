//! Map Style looks (spec 2026-12-22-map-style-design): defaults on white paper, presets, overrides held to range.

use cave_style::{
    KindLook, Overrides, PALETTE, PRESETS, PX_PER_MM, PartLook, Rgb, default_look, family_key,
    preset, style, symbol_look,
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
        },
    );
    let l = o.apply("ledge", base.clone());
    assert_eq!(l.color.hex(), "#ff0000");
    assert_eq!(l.weight_mm, 3.0);
    assert_eq!(l.opacity, 0.0);
    assert_eq!(l.linetype, base.linetype, "an unknown linetype is ignored");
    assert!(l.mask && !base.mask, "mask switched on");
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
