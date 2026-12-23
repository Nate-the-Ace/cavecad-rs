//! A fuzzer for Map Style kept in the cave: kind looks, paper and presets as `style.*` settings, corrupt or newer
//! settings, and a drawn thing's own look. Whatever junk comes in, nothing panics, refusals are `BadStyle`, accepted
//! edits apply, every look (and the sheet look: fill, texture, overlaps) read back is in range, and two people's edits
//! converge in either order.
//! Replay a failure with `FUZZ_SEED=<seed> cargo test -p cave-draw --test map_style_fuzz`.

use cave_doc::{ActorId, Document, Field, Op};
use cave_draw::test_support::{frames, last_feature, two_station_cave};
use cave_draw::{
    DrawError, ITEM_LOOK_PARTS, LOOK_PARTS, SHEET_KIND, SHEET_PARTS, apply_own_preset,
    apply_preset, blobs, clear_kind_look, item_look_text, item_look_to_kind, map_line, map_style,
    set_item_look, set_kind_look, set_paper, set_sheet_look, set_stroke_style,
};
use cave_id::{Id, SeqIds};
use cave_style::{
    Case, FillMode, Font, KindLook, MASK_SCALE_RANGE, Overrides, PALETTE, PRESETS, Rgb,
    SIZE_RANGE_PT, SOFT_RANGE, SPACING_RANGE_EM, SheetLook, TAPER_RANGE_MM, Texture,
    WEIGHT_RANGE_MM, default_look, known_linetype, preset_or_default, resolve_sheet_look,
};
use std::collections::BTreeMap;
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
    "#abcdef",
    "#ABCDEF",
    " #aBcDeF ",
    "é",
    "\u{1F600}",
    "\u{200F}#abcdef",
    "\0",
    "NaN",
    "inf",
    "-inf",
    "1e309",
    "-1e309",
    "-0",
    "0.0000001",
    "9999999",
    "-5",
    "1,5",
    "0x10",
    "99",
    "0.5",
    "2",
    "a.b",
    ".",
    "style.",
    ";",
    "on",
    "off",
    "true",
    "false",
    "1",
    "0",
    "solid",
    "dashed",
    "pat:",
    "pat:Mine",
    "Solid",
    "Blueprint",
    "Classic ink",
];

const KINDS: &[&str] = &[
    "wall",
    "text",
    "name",
    "label",
    "ink",
    "ledge",
    "pit",
    "symfam-water",
    "",
    "a.b",
    ".",
    "style.",
    ";",
    " wall",
    "wall ",
    "é",
    "\u{1F600}",
    "\0",
];

fn junk(rng: &mut Rng) -> String {
    match rng.below(7) {
        0..=2 => rng.pick(JUNK).to_string(),
        3 => (0..rng.below(12))
            .map(|_| (b' ' + rng.below(95) as u8) as char)
            .collect(),
        4 => {
            let bytes: Vec<u8> = (0..rng.below(12)).map(|_| rng.next() as u8).collect();
            String::from_utf8_lossy(&bytes).into_owned()
        }
        5 => {
            if rng.below(10) == 0 {
                "9".repeat(10_000)
            } else {
                format!("{}", rng.unit() * 20.0 - 10.0)
            }
        }
        _ => format!("{}{}", rng.pick(JUNK), rng.pick(JUNK)),
    }
}

fn kind(rng: &mut Rng) -> String {
    if rng.below(4) == 0 {
        junk(rng)
    } else {
        rng.pick(KINDS).to_string()
    }
}

fn part(rng: &mut Rng) -> String {
    match rng.below(6) {
        0 => rng
            .pick(&["glow", "", "Color", "weight ", "mask_scale"])
            .to_string(),
        1 => junk(rng),
        _ => rng.pick(&LOOK_PARTS).to_string(),
    }
}

/// A value that suits `part` about half the time and is junk otherwise.
fn value(rng: &mut Rng, part: &str) -> String {
    if rng.coin() {
        return junk(rng);
    }
    match part {
        "color" => format!("#{:06x}", rng.next() & 0xff_ffff),
        "linetype" => rng
            .pick(&[
                "solid", "dashed", "longdash", "sparse", "dashdot", "pat:Mine",
            ])
            .to_string(),
        "mask" | "italic" => rng.pick(&["1", "0", "on", "off"]).to_string(),
        "font" => rng
            .pick(&["sans", "serif", "mono", "cond", "Serif", " mono "])
            .to_string(),
        "case" => rng
            .pick(&["as", "upper", "small", "UPPER", "lower"])
            .to_string(),
        "size" => format!("{}", rng.unit() * 60.0 - 10.0),
        "taper" => format!("{}", rng.unit() * 16.0 - 3.0),
        _ => format!("{}", rng.unit() * 8.0 - 2.0),
    }
}

/// A sheet-look part: a listed one most of the time, else a near miss or junk.
fn sheet_part(rng: &mut Rng) -> String {
    match rng.below(6) {
        0 => rng
            .pick(&[
                "fill",
                "overlap.",
                "style.texture",
                "fill.Mode",
                "overlap.glow",
                "ink",
                "ink.On",
                "",
            ])
            .to_string(),
        1 => junk(rng),
        _ => rng.pick(&SHEET_PARTS).to_string(),
    }
}

/// A value that suits the sheet-look `part` about half the time and is junk otherwise.
fn sheet_value(rng: &mut Rng, part: &str) -> String {
    if rng.coin() {
        return junk(rng);
    }
    match part {
        "fill.mode" => rng.pick(&FillMode::ALL).name().to_string(),
        "texture" => rng.pick(&Texture::ALL).name().to_string(),
        "fill.color" => format!("#{:06x}", rng.next() & 0xff_ffff),
        "overlap.gap" | "overlap.dashed" | "overlap.shadow" | "overlap.covers" | "ink.on" => {
            rng.pick(&["1", "0", "on", "off", "true"]).to_string()
        }
        "overlap.light" => format!("{}", rng.unit() * 1000.0 - 500.0),
        "overlap.soft" => format!("{}", rng.unit() * 30.0 - 5.0),
        _ => format!("{}", rng.unit() * 4.0 - 1.0),
    }
}

/// Why a sheet look is out of range, or `None` when it is fine.
fn sheet_out_of_range(l: &SheetLook) -> Option<&'static str> {
    if !in_range(l.fill_opacity, (0.0, 1.0)) {
        return Some("fill opacity");
    }
    if !in_range(l.edge, (0.0, 1.0)) {
        return Some("edge");
    }
    if !l.overlap.light.is_multiple_of(45) || l.overlap.light > 315 {
        return Some("light");
    }
    if !(SOFT_RANGE.0..=SOFT_RANGE.1).contains(&l.overlap.soft) {
        return Some("soft");
    }
    if ![l.ink.wobble, l.ink.swell, l.ink.taper]
        .iter()
        .all(|x| in_range(*x, (0.0, 1.0)))
    {
        return Some("ink strength");
    }
    None
}

fn preset_name(rng: &mut Rng) -> String {
    if rng.coin() {
        rng.pick(PRESETS).name.to_string()
    } else {
        junk(rng)
    }
}

/// Why a look is out of range, or `None` when it is fine.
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
    if !in_range(l.spacing_em, SPACING_RANGE_EM) {
        return Some("spacing");
    }
    if !in_range(l.size_pt, SIZE_RANGE_PT) {
        return Some("size");
    }
    if !in_range(l.taper_mm, TAPER_RANGE_MM) {
        return Some("taper");
    }
    None
}

fn in_range(x: f64, r: (f64, f64)) -> bool {
    x.is_finite() && (r.0..=r.1).contains(&x)
}

/// Every stored part of `o` held to its range, or why not.
fn stored_parts_problem(o: &Overrides) -> Option<String> {
    for (k, p) in &o.kinds {
        if p.weight_mm.is_some_and(|w| !in_range(w, WEIGHT_RANGE_MM)) {
            return Some(format!("{k}: weight {:?}", p.weight_mm));
        }
        if p.opacity.is_some_and(|x| !in_range(x, (0.0, 1.0))) {
            return Some(format!("{k}: opacity {:?}", p.opacity));
        }
        if p.mask_scale.is_some_and(|x| !in_range(x, MASK_SCALE_RANGE)) {
            return Some(format!("{k}: mask scale {:?}", p.mask_scale));
        }
        if p.linetype.as_deref().is_some_and(|l| !known_linetype(l)) {
            return Some(format!("{k}: linetype {:?}", p.linetype));
        }
        for (name, v, r) in [
            ("spacing", p.spacing_em, SPACING_RANGE_EM),
            ("size", p.size_pt, SIZE_RANGE_PT),
            ("taper", p.taper_mm, TAPER_RANGE_MM),
        ] {
            if v.is_some_and(|x| !in_range(x, r)) {
                return Some(format!("{k}: {name} {v:?}"));
            }
        }
    }
    None
}

/// Every palette kind resolved through the cave's preset and changes is in range, or why not.
fn resolved_problem(o: &Overrides) -> Option<String> {
    let p = preset_or_default(&o.preset);
    for s in PALETTE {
        let look = o.apply(s.key, p.kind_look(s.key, default_look(s), s.ink));
        if let Some(bad) = out_of_range(&look) {
            return Some(format!(
                "{} resolves with {bad} out of range: {look:?}",
                s.key
            ));
        }
    }
    for k in o.kinds.keys() {
        let look = o.apply(k, p.look(default_look(&PALETTE[0]), PALETTE[0].ink));
        if let Some(bad) = out_of_range(&look) {
            return Some(format!("{k:?} resolves with {bad} out of range: {look:?}"));
        }
    }
    let sheet = resolve_sheet_look(o);
    if let Some(bad) = sheet_out_of_range(&sheet) {
        return Some(format!("the sheet look has {bad} out of range: {sheet:?}"));
    }
    None
}

fn copy_of(base: &Document, actor: u64) -> Document {
    let mut d = Document::new(ActorId(actor));
    for op in base.snapshot() {
        d.apply(&op).unwrap();
    }
    d
}

/// A cave with two stations and one wall drawn on the Map.
fn cave_with_line() -> (Document, Id) {
    let mut doc = two_station_cave();
    let (_, acts) = map_line(
        &doc,
        &mut SeqIds::new(700),
        "wall",
        &[[0.0, 0.0], [5.0, 0.0]],
        None,
        &frames(),
    )
    .unwrap();
    doc.edit(acts).unwrap();
    let id = last_feature(&doc);
    (doc, id)
}

/// One random style step against `doc`, described for a failure message.
type Step = (String, Result<Vec<cave_doc::Action>, DrawError>);

fn style_step(rng: &mut Rng, doc: &Document) -> Step {
    match rng.below(6) {
        5 => {
            let p = sheet_part(rng);
            let v = sheet_value(rng, &p);
            let what = format!("set_sheet_look({p:?}, {v:?})");
            (what, set_sheet_look(doc, &p, &v))
        }
        0 => {
            let (k, p) = (kind(rng), part(rng));
            let v = value(rng, &p);
            let what = format!("set_kind_look({k:?}, {p:?}, {v:?})");
            (what, set_kind_look(doc, &k, &p, &v))
        }
        1 => {
            let k = kind(rng);
            (
                format!("clear_kind_look({k:?})"),
                Ok(clear_kind_look(doc, &k)),
            )
        }
        2 => {
            let v = value(rng, "color");
            (format!("set_paper({v:?})"), set_paper(doc, &v))
        }
        3 => {
            let n = preset_name(rng);
            (format!("apply_preset({n:?})"), apply_preset(doc, &n))
        }
        _ => {
            let n = preset_name(rng);
            let paper = rng.coin().then(|| value(rng, "color"));
            let parts: Vec<(String, String, String)> = (0..rng.below(6))
                .map(|_| {
                    if rng.below(3) == 0 {
                        let p = sheet_part(rng);
                        let v = sheet_value(rng, &p);
                        return (SHEET_KIND.to_string(), p, v);
                    }
                    let (k, p) = (kind(rng), part(rng));
                    let v = value(rng, &p);
                    (k, p, v)
                })
                .collect();
            let what = format!("apply_own_preset({n:?}, {paper:?}, {parts:?})");
            (what, apply_own_preset(doc, &n, paper.as_deref(), &parts))
        }
    }
}

fn item_step(rng: &mut Rng, doc: &Document, id: Id) -> Step {
    let p = if rng.below(5) == 0 {
        part(rng)
    } else {
        rng.pick(&ITEM_LOOK_PARTS).to_string()
    };
    let v = if rng.below(6) == 0 {
        String::new()
    } else {
        value(rng, &p)
    };
    let what = format!("set_item_look({p:?}, {v:?})");
    (what, set_item_look(doc, id, &p, &v))
}

#[test]
fn random_style_edits_never_panic_and_stay_in_range() {
    let seed = seed();
    let mut rng = Rng(seed);
    let (mut applied, mut refused) = (0, 0);
    for run in 0..200 {
        let mut doc = Document::new(ActorId(1));
        let mut history: Vec<String> = Vec::new();
        for step in 0..30 {
            let out = catch_unwind(AssertUnwindSafe(|| {
                let (what, res) = style_step(&mut rng, &doc);
                history.push(what);
                let ok = match res {
                    Ok(acts) => {
                        if let Err(e) = doc.edit(acts) {
                            return Err(format!("accepted actions did not apply: {e:?}"));
                        }
                        true
                    }
                    Err(DrawError::BadStyle) => false,
                    Err(e) => return Err(format!("refused with {e:?}, not BadStyle")),
                };
                let o = map_style(&doc);
                if let Some(p) = stored_parts_problem(&o).or_else(|| resolved_problem(&o)) {
                    return Err(p);
                }
                Ok(ok)
            }));
            let fail = |why: &str| {
                panic!("run {run} step {step} (seed {seed}): {why}\nsteps: {history:#?}")
            };
            match out {
                Ok(Ok(true)) => applied += 1,
                Ok(Ok(false)) => refused += 1,
                Ok(Err(why)) => fail(&why),
                Err(_) => fail("panicked"),
            }
        }
    }
    assert!(
        applied > 0 && refused > 0,
        "{applied} applied, {refused} refused"
    );
}

fn raw_key(rng: &mut Rng) -> String {
    match rng.below(9) {
        8 => format!("style.{}", sheet_part(rng)),
        0 => "style.preset".into(),
        1 => "style.paper".into(),
        2 => format!("style..{}", part(rng)),
        3 => format!("style.{}.{}.{}", kind(rng), part(rng), part(rng)),
        4 => format!("style.{}", junk(rng)),
        5 => format!(
            "style.wall.{}",
            rng.pick(&["glow", "shadow", "weight2", ""])
        ),
        _ => format!("style.{}.{}", kind(rng), part(rng)),
    }
}

/// Writes 1-12 raw `style.*` settings (junk keys and values) into a fresh cave; returns the cave and what is stored.
fn corrupt_cave(rng: &mut Rng) -> (Document, BTreeMap<String, String>, Vec<(String, String)>) {
    let mut doc = Document::new(ActorId(1));
    let mut stored = BTreeMap::new();
    let mut writes = Vec::new();
    for _ in 0..1 + rng.below(12) {
        let k = raw_key(rng);
        let rest = k.strip_prefix("style.").unwrap_or("");
        let v = if SHEET_PARTS.contains(&rest) {
            sheet_value(rng, rest)
        } else {
            let p = k.rsplit('.').next().unwrap_or("").to_string();
            value(rng, &p)
        };
        doc.edit(blobs::put(&doc, &k, &v)).unwrap();
        writes.push((k.clone(), v.clone()));
        if v.is_empty() {
            stored.remove(&k);
        } else {
            stored.insert(k, v);
        }
    }
    (doc, stored, writes)
}

#[test]
fn corrupt_or_newer_settings_read_as_unset_and_resolve_in_range() {
    let seed = seed();
    let mut rng = Rng(seed);
    for case in 0..1500 {
        let (doc, stored, writes) = corrupt_cave(&mut rng);
        let out = catch_unwind(AssertUnwindSafe(|| {
            let o = map_style(&doc);
            if let Some(p) = resolved_problem(&o) {
                return Err(p);
            }
            if o.paper != stored.get("style.paper").and_then(|t| Rgb::parse(t)) {
                return Err(format!("paper {:?}", o.paper));
            }
            // each value read back is what its stored text says, held to its range and rounded to 0.001, and only
            // when that text is readable
            let held = |t: &str, (lo, hi): (f64, f64)| {
                t.trim()
                    .parse::<f64>()
                    .ok()
                    .filter(|n| n.is_finite())
                    .map(|n| (n.clamp(lo, hi) * 1000.0).round() / 1000.0)
            };
            for (key, text) in &stored {
                let rest = &key["style.".len()..];
                if rest == "texture"
                    || rest.starts_with("fill.")
                    || rest.starts_with("overlap.")
                    || rest.starts_with("ink.")
                {
                    continue; // the sheet look, never a kind: checked in range by resolved_problem
                }
                let Some((kind, part)) = rest.rsplit_once('.') else {
                    continue;
                };
                let p = o.kinds.get(kind).cloned().unwrap_or_default();
                let fine = match part {
                    "color" => p.color == Rgb::parse(text),
                    "weight" => p.weight_mm == held(text, WEIGHT_RANGE_MM),
                    "opacity" => p.opacity == held(text, (0.0, 1.0)),
                    "maskscale" => p.mask_scale == held(text, MASK_SCALE_RANGE),
                    "spacing" => p.spacing_em == held(text, SPACING_RANGE_EM),
                    "size" => p.size_pt == held(text, SIZE_RANGE_PT),
                    "taper" => p.taper_mm == held(text, TAPER_RANGE_MM),
                    "font" => p.font == Font::from_name(text),
                    "case" => p.case == Case::from_name(text),
                    "italic" => {
                        p.italic
                            == match text.trim() {
                                "1" => Some(true),
                                "0" => Some(false),
                                _ => None,
                            }
                    }
                    "linetype" => {
                        p.linetype.as_deref() == Some(text.trim()).filter(|l| known_linetype(l))
                    }
                    "mask" => {
                        p.mask
                            == match text.trim() {
                                "1" => Some(true),
                                "0" => Some(false),
                                _ => None,
                            }
                    }
                    _ => true,
                };
                if !fine {
                    return Err(format!("{key} = {text:?} read back as {p:?}"));
                }
            }
            Ok(())
        }));
        match out {
            Ok(Ok(())) => {}
            Ok(Err(why)) => panic!("case {case} (seed {seed}): {why}\nwrites: {writes:#?}"),
            Err(_) => panic!("case {case} (seed {seed}) panicked\nwrites: {writes:#?}"),
        }
    }
}

#[test]
fn junk_sheet_looks_never_panic_and_refuse_only_as_bad_style() {
    let seed = seed();
    let mut rng = Rng(seed);
    let (mut applied, mut refused) = (0, 0);
    let mut doc = Document::new(ActorId(1));
    for case in 0..4000 {
        let p = sheet_part(&mut rng);
        let v = sheet_value(&mut rng, &p);
        let out = catch_unwind(AssertUnwindSafe(|| {
            let ok = match set_sheet_look(&doc, &p, &v) {
                Ok(acts) => {
                    doc.edit(acts)
                        .map_err(|e| format!("accepted actions did not apply: {e:?}"))?;
                    // what was set reads back, and setting it again changes nothing
                    let again = set_sheet_look(&doc, &p, &v)
                        .map_err(|e| format!("refused the second time: {e:?}"))?;
                    if !again.is_empty() {
                        return Err("setting the same value again wrote something".into());
                    }
                    true
                }
                Err(DrawError::BadStyle) => false,
                Err(e) => return Err(format!("refused with {e:?}, not BadStyle")),
            };
            let o = map_style(&doc);
            if !o.kinds.is_empty() {
                return Err(format!("a sheet setting read as a kind: {:?}", o.kinds));
            }
            if let Some(bad) = sheet_out_of_range(&resolve_sheet_look(&o)) {
                return Err(format!("{bad} out of range"));
            }
            Ok(ok)
        }));
        match out {
            Ok(Ok(true)) => applied += 1,
            Ok(Ok(false)) => refused += 1,
            Ok(Err(why)) => {
                panic!("case {case} (seed {seed}): set_sheet_look({p:?}, {v:?}): {why}")
            }
            Err(_) => panic!("case {case} (seed {seed}): set_sheet_look({p:?}, {v:?}) panicked"),
        }
    }
    assert!(
        applied > 0 && refused > 0,
        "{applied} applied, {refused} refused"
    );
}

#[test]
fn corrupt_settings_never_read_back_out_of_range() {
    let seed = seed();
    let mut rng = Rng(seed);
    for case in 0..1500 {
        let (doc, _, writes) = corrupt_cave(&mut rng);
        let o = catch_unwind(AssertUnwindSafe(|| map_style(&doc)))
            .unwrap_or_else(|_| panic!("case {case} (seed {seed}) panicked\nwrites: {writes:#?}"));
        if let Some(p) = stored_parts_problem(&o) {
            panic!("case {case} (seed {seed}): {p}\nwrites: {writes:#?}");
        }
    }
}

/// Why `text` is not a well-formed item look (`#rrggbb;mm;opacity;mask;maskscale;font;italic`), or `None`.
fn item_text_problem(text: &str) -> Option<String> {
    let slots: Vec<&str> = text.split(';').collect();
    if slots.len() != 7 {
        return Some(format!("{} slots", slots.len()));
    }
    let c = slots[0];
    let hex_ok = c.len() == 7
        && c.starts_with('#')
        && c[1..]
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b));
    if !c.is_empty() && !hex_ok {
        return Some(format!("colour {c:?}"));
    }
    for (i, r) in [(1, WEIGHT_RANGE_MM), (2, (0.0, 1.0)), (4, MASK_SCALE_RANGE)] {
        let s = slots[i];
        if !s.is_empty() && !s.parse::<f64>().is_ok_and(|x| in_range(x, r)) {
            return Some(format!("slot {i} {s:?}"));
        }
    }
    if !["", "0", "1"].contains(&slots[3]) {
        return Some(format!("mask {:?}", slots[3]));
    }
    if !slots[5].is_empty() && Font::from_name(slots[5]).is_none_or(|f| f.name() != slots[5]) {
        return Some(format!("font {:?}", slots[5]));
    }
    if !["", "0", "1"].contains(&slots[6]) {
        return Some(format!("italic {:?}", slots[6]));
    }
    None
}

/// A line style text: mostly the shape `normalize_style` reads (12 slots), with junk slipped in.
fn style_text(rng: &mut Rng) -> String {
    if rng.below(5) == 0 {
        return junk(rng);
    }
    let mut slots: Vec<String> = vec![
        rng.pick(&["", "solid", "dashed", "pat:Mine"]).to_string(),
        "1".into(),
        "1".into(),
        "".into(),
        "".into(),
        "".into(),
        "1".into(),
        "0".into(),
        rng.pick(&["", "f", "bf", "fu", "b", "i", "fi"]).to_string(),
        "".into(),
        rng.pick(&["", "serif", "mono"]).to_string(),
        if rng.coin() {
            format!("#{:06x}", rng.next() & 0xff_ffff)
        } else {
            String::new()
        },
        "".into(),
    ];
    slots.truncate(1 + rng.below(slots.len()));
    for _ in 0..rng.below(3) {
        let i = rng.below(slots.len());
        slots[i] = junk(rng);
    }
    slots.join(";")
}

#[test]
fn junk_item_looks_never_panic_and_read_back_well_formed() {
    let seed = seed();
    let mut rng = Rng(seed);
    let (base, id) = cave_with_line();
    let nobody = Id::from_name("st:nobody");
    let (mut applied, mut styled) = (0, 0);
    for run in 0..100 {
        let mut doc = base.clone();
        let mut history: Vec<String> = Vec::new();
        for step in 0..20 {
            let out = catch_unwind(AssertUnwindSafe(|| {
                match rng.below(6) {
                    0 => {
                        let t = style_text(&mut rng);
                        history.push(format!("set_stroke_style({t:?})"));
                        if let Ok(acts) = set_stroke_style(&doc, id, &t) {
                            doc.edit(acts)
                                .map_err(|e| format!("style did not apply: {e:?}"))?;
                            styled += 1;
                        }
                    }
                    1 => {
                        let p = part(&mut rng);
                        let v = value(&mut rng, &p);
                        history.push(format!("set_item_look(nobody, {p:?}, {v:?})"));
                        match set_item_look(&doc, nobody, &p, &v) {
                            Err(DrawError::NoStations) => {}
                            other => return Err(format!("a bad id gave {other:?}")),
                        }
                    }
                    _ => {
                        let (what, res) = item_step(&mut rng, &doc, id);
                        history.push(what);
                        match res {
                            Ok(acts) => {
                                let style = |d: &Document| {
                                    d.entity(id).map(|e| e.text(Field::FeatureStyle))
                                };
                                let before = style(&doc);
                                doc.edit(acts)
                                    .map_err(|e| format!("accepted look did not apply: {e:?}"))?;
                                if style(&doc) != before {
                                    return Err("an own-look edit changed the style text".into());
                                }
                                applied += 1;
                            }
                            Err(DrawError::BadStyle) => {}
                            Err(e) => return Err(format!("refused with {e:?}, not BadStyle")),
                        }
                    }
                }
                let e = doc.entity(id).ok_or("the line is gone")?;
                let text = item_look_text(e);
                if let Some(p) = item_text_problem(&text) {
                    return Err(format!("item look {text:?}: {p}"));
                }
                // the old-style colour and backing paths never panic on whatever style is there
                let _ = set_item_look(&doc, id, "color", &value(&mut rng, "color"));
                let _ = set_item_look(&doc, id, "mask", &value(&mut rng, "mask"));
                let _ = set_item_look(&doc, id, "font", &value(&mut rng, "font"));
                let _ = set_item_look(&doc, id, "italic", &value(&mut rng, "italic"));
                // use for kind never panics, and leaves the fields By Kind
                if rng.below(8) == 0 {
                    history.push("item_look_to_kind".into());
                    let acts = item_look_to_kind(&doc, id)
                        .map_err(|e| format!("use for kind refused: {e:?}"))?;
                    doc.edit(acts)
                        .map_err(|e| format!("use for kind did not apply: {e:?}"))?;
                    let e = doc.entity(id).ok_or("the line is gone")?;
                    for f in [
                        Field::FeatureColor,
                        Field::FeatureMask,
                        Field::FeatureFont,
                        Field::FeatureItalic,
                    ] {
                        if !e.text(f).is_empty() {
                            return Err(format!("use for kind left {f:?} set"));
                        }
                    }
                }
                Ok(())
            }));
            let fail = |why: &str| {
                panic!("run {run} step {step} (seed {seed}): {why}\nsteps: {history:#?}")
            };
            match out {
                Ok(Ok(())) => {}
                Ok(Err(why)) => fail(&why),
                Err(_) => fail("panicked"),
            }
        }
    }
    assert!(
        applied > 0 && styled > 0,
        "{applied} looks, {styled} styles"
    );
}

/// 1-5 random edits that are accepted, made on `doc`; their ops.
fn actor_edits(rng: &mut Rng, doc: &mut Document, id: Id, log: &mut Vec<String>) -> Vec<Op> {
    let mut ops = Vec::new();
    let want = 1 + rng.below(5);
    let mut made = 0;
    for _ in 0..200 {
        if made == want {
            break;
        }
        let (what, res) = if rng.below(3) == 0 {
            item_step(rng, doc, id)
        } else {
            style_step(rng, doc)
        };
        if let Ok(acts) = res {
            log.push(what);
            ops.extend(doc.edit(acts).unwrap().ops);
            made += 1;
        }
    }
    ops
}

#[test]
fn two_people_styling_at_once_converge_in_either_order() {
    let seed = seed();
    let mut rng = Rng(seed);
    let (cave, id) = cave_with_line();
    for case in 0..300 {
        // a shared base that already has some style
        let mut base = copy_of(&cave, 1);
        let mut log = Vec::new();
        actor_edits(&mut rng, &mut base, id, &mut log);
        let (mut x, mut y) = (copy_of(&base, 2), copy_of(&base, 3));
        let (mut lx, mut ly) = (Vec::new(), Vec::new());
        let ox = actor_edits(&mut rng, &mut x, id, &mut lx);
        let oy = actor_edits(&mut rng, &mut y, id, &mut ly);
        let what = format!("case {case} (seed {seed}): base {log:#?}\nx {lx:#?}\ny {ly:#?}");
        let out = catch_unwind(AssertUnwindSafe(|| {
            let (mut p, mut q) = (copy_of(&base, 4), copy_of(&base, 5));
            for op in ox.iter().chain(&oy) {
                p.apply(op).map_err(|e| format!("x then y: {e:?}"))?;
            }
            for op in oy.iter().chain(&ox) {
                q.apply(op).map_err(|e| format!("y then x: {e:?}"))?;
            }
            if p != q {
                return Err("the two orders give different caves".to_string());
            }
            let (sp, sq) = (map_style(&p), map_style(&q));
            if sp != sq {
                return Err(format!("map styles differ: {sp:?} vs {sq:?}"));
            }
            let (ip, iq) = (
                item_look_text(p.entity(id).unwrap()),
                item_look_text(q.entity(id).unwrap()),
            );
            if ip != iq {
                return Err(format!("item looks differ: {ip:?} vs {iq:?}"));
            }
            Ok(())
        }));
        match out {
            Ok(Ok(())) => {}
            Ok(Err(why)) => panic!("{what}\n{why}"),
            Err(_) => panic!("{what}\npanicked"),
        }
    }
}
