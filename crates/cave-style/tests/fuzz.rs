//! A fuzzer for Map Style's parts: colours read from text, a cave's changes laid over a look, the presets, and the sheet
//! look (fill, texture, overlaps). Whatever junk comes in (bad hex, NaN, huge numbers, odd linetypes), nothing panics
//! and every look that comes out is in range.
//! Replay a failure with `FUZZ_SEED=<seed> cargo test -p cave-style --test fuzz`.

use cave_style::{
    Case, FillMode, Font, KindLook, MASK_SCALE_RANGE, Overrides, PALETTE, PRESETS, PartLook, Rgb,
    SIZE_RANGE_PT, SOFT_RANGE, SPACING_RANGE_EM, SheetLook, SheetParts, TAPER_RANGE_MM, Texture,
    WEIGHT_RANGE_MM, default_look, family_key, known_linetype, resolve_sheet_look, symbol_look,
};
use std::panic::{AssertUnwindSafe, catch_unwind};

struct Rng(u64);
impl Rng {
    fn next(&mut self) -> u64 {
        self.0 = self
            .0
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        self.0 >> 33
    }
    fn below(&mut self, n: usize) -> usize {
        (self.next() as usize) % n.max(1)
    }
    fn coin(&mut self) -> bool {
        self.below(2) == 0
    }
    fn unit(&mut self) -> f64 {
        self.next() as f64 / (1u64 << 31) as f64
    }
    fn pick<'a, T>(&mut self, xs: &'a [T]) -> &'a T {
        &xs[self.below(xs.len())]
    }
}

fn seed() -> u64 {
    std::env::var("FUZZ_SEED")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(20261223)
}

const JUNK: &[&str] = &[
    "",
    " ",
    "\t\n",
    "#",
    "#12345",
    "#1234567",
    "#GGGGGG",
    "#+f+f+f",
    "# fffff",
    "#-fffff",
    "#abcdef",
    "#ABCDEF",
    " #aBcDeF ",
    "abcdef",
    "##abcdef",
    "#ééé",
    "#éabcd",
    "#\u{1F600}ab",
    "\u{200F}#abcdef",
    "#abc\0ef",
    "\0",
    "NaN",
    "inf",
    "-inf",
    "1e309",
    "-0",
    "0.0000001",
    "9999999",
    "-5",
    "1,5",
    "0x10",
    "a.b",
    ".",
    "style.",
    ";",
    "solid",
    "pat:",
    "pat: ",
    "pat:Mine",
    "PAT:x",
    "Solid",
    "dashed ",
];

/// A string to throw at a parser: listed junk, valid hex, printable ASCII, lossy bytes or something very long.
fn junk(rng: &mut Rng) -> String {
    match rng.below(7) {
        0 | 1 => rng.pick(JUNK).to_string(),
        2 => {
            let digits = b"0123456789abcdefABCDEF";
            let mut s = String::from(if rng.coin() { "#" } else { " #" });
            for _ in 0..6 {
                s.push(*rng.pick(digits) as char);
            }
            s
        }
        3 => (0..rng.below(12))
            .map(|_| (b' ' + rng.below(95) as u8) as char)
            .collect(),
        4 => {
            let bytes: Vec<u8> = (0..rng.below(12)).map(|_| rng.next() as u8).collect();
            String::from_utf8_lossy(&bytes).into_owned()
        }
        5 => {
            let mut s = String::from("#");
            s.push_str(&"f".repeat(rng.below(10_000)));
            s
        }
        _ => format!("{}{}", rng.pick(JUNK), rng.pick(JUNK)),
    }
}

fn number(rng: &mut Rng) -> f64 {
    match rng.below(12) {
        0 => f64::NAN,
        1 => f64::INFINITY,
        2 => f64::NEG_INFINITY,
        3 => 0.0,
        4 => -0.0,
        5 => f64::MIN_POSITIVE / 4.0, // subnormal
        6 => f64::MAX,
        7 => f64::MIN,
        8 => -f64::MIN_POSITIVE / 4.0,
        _ => rng.unit() * 20.0 - 10.0,
    }
}

fn maybe<T>(rng: &mut Rng, f: impl FnOnce(&mut Rng) -> T) -> Option<T> {
    rng.coin().then(|| f(rng))
}

fn part_look(rng: &mut Rng) -> PartLook {
    PartLook {
        color: maybe(rng, |r| Rgb(r.next() as u8, r.next() as u8, r.next() as u8)),
        weight_mm: maybe(rng, number),
        opacity: maybe(rng, number),
        linetype: maybe(rng, junk),
        mask: maybe(rng, Rng::coin),
        mask_scale: maybe(rng, number),
        font: maybe(rng, |r| *r.pick(&Font::ALL)),
        italic: maybe(rng, Rng::coin),
        case: maybe(rng, |r| *r.pick(&Case::ALL)),
        spacing_em: maybe(rng, number),
        size_pt: maybe(rng, |r| number(r) * 5.0),
        taper_mm: maybe(rng, number),
    }
}

fn within(rng: &mut Rng, (lo, hi): (f64, f64)) -> f64 {
    lo + rng.unit() * (hi - lo)
}

/// A built-in look in range: a palette kind's, a symbol family's, or one with random in-range values.
fn base_look(rng: &mut Rng) -> KindLook {
    match rng.below(3) {
        0 => default_look(rng.pick(PALETTE)),
        1 => symbol_look(&junk(rng)),
        _ => KindLook {
            color: Rgb(rng.next() as u8, rng.next() as u8, rng.next() as u8),
            weight_mm: WEIGHT_RANGE_MM.0 + rng.unit() * (WEIGHT_RANGE_MM.1 - WEIGHT_RANGE_MM.0),
            opacity: rng.unit(),
            linetype: rng
                .pick(&[
                    "solid", "dashed", "longdash", "sparse", "dashdot", "pat:Mine",
                ])
                .to_string(),
            mask: rng.coin(),
            mask_scale: MASK_SCALE_RANGE.0 + rng.unit() * (MASK_SCALE_RANGE.1 - MASK_SCALE_RANGE.0),
            font: *rng.pick(&Font::ALL),
            italic: rng.coin(),
            case: *rng.pick(&Case::ALL),
            spacing_em: within(rng, SPACING_RANGE_EM),
            size_pt: within(rng, SIZE_RANGE_PT),
            taper_mm: within(rng, TAPER_RANGE_MM),
        },
    }
}

/// Why `l` is out of range, or `None` when it is fine.
fn out_of_range(l: &KindLook) -> Option<&'static str> {
    if !(l.weight_mm.is_finite() && (WEIGHT_RANGE_MM.0..=WEIGHT_RANGE_MM.1).contains(&l.weight_mm))
    {
        return Some("weight");
    }
    if !(0.0..=1.0).contains(&l.opacity) {
        return Some("opacity");
    }
    if !(MASK_SCALE_RANGE.0..=MASK_SCALE_RANGE.1).contains(&l.mask_scale) {
        return Some("mask scale");
    }
    if !known_linetype(&l.linetype) {
        return Some("linetype");
    }
    let held = |x: f64, (lo, hi): (f64, f64)| x.is_finite() && (lo..=hi).contains(&x);
    if !held(l.spacing_em, SPACING_RANGE_EM) {
        return Some("spacing");
    }
    if !held(l.size_pt, SIZE_RANGE_PT) {
        return Some("size");
    }
    if !held(l.taper_mm, TAPER_RANGE_MM) {
        return Some("taper");
    }
    None
}

#[test]
fn a_colour_read_from_junk_never_panics_and_round_trips() {
    let seed = seed();
    let mut rng = Rng(seed);
    let (mut read, mut refused) = (0, 0);
    for case in 0..3000 {
        let text = junk(&mut rng);
        let out = catch_unwind(AssertUnwindSafe(|| {
            let c = Rgb::parse(&text)?;
            let hex = c.hex();
            assert_eq!(hex.len(), 7, "{hex}");
            assert!(hex.starts_with('#'));
            assert!(
                hex[1..]
                    .bytes()
                    .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b)),
                "{hex}"
            );
            assert_eq!(Rgb::parse(&hex), Some(c), "{hex} reads back");
            Some(c)
        }));
        match out {
            Ok(Some(_)) => read += 1,
            Ok(None) => refused += 1,
            Err(_) => panic!("case {case} (seed {seed}) failed on {text:?}"),
        }
        // the neighbours of a colour never panic either
        let _ = known_linetype(&text);
        let _ = family_key(&text);
    }
    assert!(read > 0 && refused > 0, "{read} read, {refused} refused");
}

#[test]
fn overrides_from_junk_always_give_a_look_in_range() {
    let seed = seed();
    let mut rng = Rng(seed);
    let keys = ["wall", "ledge", "symfam-water", "", "a.b", "\u{1F600}"];
    for case in 0..3000 {
        let mut o = Overrides::default();
        for _ in 0..rng.below(4) {
            o.kinds
                .insert(rng.pick(&keys).to_string(), part_look(&mut rng));
        }
        let key = rng.pick(&keys).to_string();
        let base = base_look(&mut rng);
        let out = catch_unwind(AssertUnwindSafe(|| o.apply(&key, base.clone())));
        let what =
            format!("case {case} (seed {seed}): key {key:?}, base {base:?}, overrides {o:?}");
        let look = out.unwrap_or_else(|_| panic!("{what} panicked"));
        if let Some(bad) = out_of_range(&look) {
            panic!("{what} gave {bad} out of range: {look:?}");
        }
        if !o.kinds.contains_key(&key) {
            assert_eq!(look, base, "{what}: no change for the key keeps the base");
        }
    }
}

#[test]
fn every_preset_keeps_a_look_in_range() {
    let seed = seed();
    let mut rng = Rng(seed);
    for case in 0..2000 {
        let base = base_look(&mut rng);
        let ink = rng.pick(PALETTE).ink;
        let key = if rng.coin() {
            rng.pick(PALETTE).key.to_string()
        } else {
            junk(&mut rng)
        };
        for p in PRESETS {
            let out = catch_unwind(AssertUnwindSafe(|| p.look(base.clone(), ink)));
            let what = format!("case {case} (seed {seed}): {} on {base:?}", p.name);
            let look = out.unwrap_or_else(|_| panic!("{what} panicked"));
            if let Some(bad) = out_of_range(&look) {
                panic!("{what} gave {bad} out of range: {look:?}");
            }
            let out = catch_unwind(AssertUnwindSafe(|| p.kind_look(&key, base.clone(), ink)));
            let what = format!(
                "case {case} (seed {seed}): {} for {key:?} on {base:?}",
                p.name
            );
            let look = out.unwrap_or_else(|_| panic!("{what} panicked"));
            if let Some(bad) = out_of_range(&look) {
                panic!("{what} gave {bad} out of range: {look:?}");
            }
        }
    }
}

fn sheet_parts(rng: &mut Rng) -> SheetParts {
    SheetParts {
        fill_mode: maybe(rng, |r| *r.pick(&FillMode::ALL)),
        fill_color: maybe(rng, |r| Rgb(r.next() as u8, r.next() as u8, r.next() as u8)),
        fill_opacity: maybe(rng, number),
        edge: maybe(rng, number),
        texture: maybe(rng, |r| *r.pick(&Texture::ALL)),
        gap: maybe(rng, Rng::coin),
        dashed: maybe(rng, Rng::coin),
        shadow: maybe(rng, Rng::coin),
        covers: maybe(rng, Rng::coin),
        light: maybe(rng, |r| if r.coin() { number(r) } else { number(r) * 1e3 }),
        soft: maybe(rng, |r| if r.coin() { number(r) } else { number(r) * 3.0 }),
        ink_on: maybe(rng, Rng::coin),
        ink_wobble: maybe(rng, number),
        ink_swell: maybe(rng, number),
        ink_taper: maybe(rng, number),
    }
}

/// Why a sheet look is out of range, or `None` when it is fine.
fn sheet_out_of_range(l: &SheetLook) -> Option<&'static str> {
    if !(l.fill_opacity.is_finite() && (0.0..=1.0).contains(&l.fill_opacity)) {
        return Some("fill opacity");
    }
    if !(l.edge.is_finite() && (0.0..=1.0).contains(&l.edge)) {
        return Some("edge");
    }
    if !l.overlap.light.is_multiple_of(45) || l.overlap.light > 315 {
        return Some("light");
    }
    if !(SOFT_RANGE.0..=SOFT_RANGE.1).contains(&l.overlap.soft) {
        return Some("soft");
    }
    for (x, name) in [
        (l.ink.wobble, "ink wobble"),
        (l.ink.swell, "ink swell"),
        (l.ink.taper, "ink taper"),
    ] {
        if !(x.is_finite() && (0.0..=1.0).contains(&x)) {
            return Some(name);
        }
    }
    None
}

#[test]
fn a_sheet_look_from_junk_is_always_in_range() {
    let seed = seed();
    let mut rng = Rng(seed);
    for case in 0..5000 {
        let o = Overrides {
            preset: if rng.coin() {
                rng.pick(PRESETS).name.to_string()
            } else {
                junk(&mut rng)
            },
            sheet: sheet_parts(&mut rng),
            ..Overrides::default()
        };
        let what = format!("case {case} (seed {seed}): {o:?}");
        let look = catch_unwind(AssertUnwindSafe(|| resolve_sheet_look(&o)))
            .unwrap_or_else(|_| panic!("{what} panicked"));
        if let Some(bad) = sheet_out_of_range(&look) {
            panic!("{what} gave {bad} out of range: {look:?}");
        }
        // a part the cave set wins; one it did not keeps the preset's
        let base = cave_style::preset_or_default(&o.preset).sheet;
        assert_eq!(
            look.fill_mode,
            o.sheet.fill_mode.unwrap_or(base.fill_mode),
            "{what}"
        );
        assert_eq!(
            look.texture,
            o.sheet.texture.unwrap_or(base.texture),
            "{what}"
        );
        assert_eq!(
            look.overlap.gap,
            o.sheet.gap.unwrap_or(base.overlap.gap),
            "{what}"
        );
    }
}

/// Every preset's own sheet look is in range.
#[test]
fn every_preset_has_a_sheet_look_in_range() {
    for p in PRESETS {
        assert_eq!(sheet_out_of_range(&p.sheet), None, "{}", p.name);
    }
}

/// The light and softness helpers never panic on any number and always land in range.
#[test]
fn light_and_softness_from_any_number_land_in_range() {
    let seed = seed();
    let mut rng = Rng(seed);
    for _ in 0..5000 {
        let x = if rng.coin() {
            number(&mut rng)
        } else {
            number(&mut rng) * 1e6
        };
        if let Some(l) = cave_style::snap_light(x) {
            assert!(l.is_multiple_of(45) && l <= 315, "{x} -> {l}");
        } else {
            assert!(!x.is_finite());
        }
        if let Some(s) = cave_style::clamp_soft(x) {
            assert!((SOFT_RANGE.0..=SOFT_RANGE.1).contains(&s), "{x} -> {s}");
        }
        if let Some(u) = cave_style::clamp_unit(x) {
            assert!((0.0..=1.0).contains(&u), "{x} -> {u}");
        }
    }
}
