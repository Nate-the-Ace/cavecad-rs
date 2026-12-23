//! Sheet words and ink (spec 2026-12-23-sheet-words-ink-design): words kinds' font, italic, case, spacing and size, line
//! kinds' taper, the sheet's hand ink, a word's own font and italic, copy look and use for kind.

use cave_doc::{ActorId, Document, Field, Value};
use cave_draw::test_support::{frames, last_feature, two_station_cave};
use cave_draw::{
    DrawError, SHEET_KIND, apply_own_preset, apply_preset, clear_kind_look, copy_item_look,
    copy_stroke_fields, item_look_text, item_look_to_kind, map_line, map_style, set_item_look,
    set_kind_look, set_sheet_look, set_stroke_style,
};
use cave_id::{Id, SeqIds};
use cave_style::{Case, Font, preset_or_default, resolve_sheet_look, style};

fn copy_of(base: &Document, actor: u64) -> Document {
    let mut d = Document::new(ActorId(actor));
    for op in base.snapshot() {
        d.apply(&op).unwrap();
    }
    d
}

fn kind(doc: &mut Document, k: &str, part: &str, value: &str) {
    let acts =
        set_kind_look(doc, k, part, value).unwrap_or_else(|e| panic!("{k}.{part}={value}: {e:?}"));
    doc.edit(acts).unwrap();
}

fn item(doc: &mut Document, id: Id, part: &str, value: &str) {
    let acts =
        set_item_look(doc, id, part, value).unwrap_or_else(|e| panic!("{part}={value}: {e:?}"));
    doc.edit(acts).unwrap();
}

fn draw(doc: &mut Document, ids: u64, kind: &str) -> Id {
    let (made, acts) = map_line(
        doc,
        &mut SeqIds::new(ids),
        kind,
        &[[0.0, 0.0], [5.0, 0.0]],
        None,
        &frames(),
    )
    .unwrap();
    doc.edit(acts).unwrap();
    assert_eq!(last_feature(doc), made);
    made
}

fn look_of(doc: &Document, id: Id) -> String {
    item_look_text(doc.entity(id).unwrap())
}

/// The resolved look of palette kind `k` in `doc`.
fn resolved(doc: &Document, k: &str) -> cave_style::KindLook {
    let o = map_style(doc);
    let p = preset_or_default(&o.preset);
    let s = style(k);
    o.apply(k, p.kind_look(k, cave_style::default_look(s), s.ink))
}

#[test]
fn words_and_taper_parts_round_trip() {
    let mut doc = Document::new(ActorId(1));
    kind(&mut doc, "name", "font", "serif");
    kind(&mut doc, "name", "italic", "on");
    kind(&mut doc, "name", "case", "small");
    kind(&mut doc, "name", "spacing", "0.25");
    kind(&mut doc, "name", "size", "14");
    kind(&mut doc, "wall", "taper", "2.5");
    let o = map_style(&doc);
    let n = &o.kinds["name"];
    assert_eq!(n.font, Some(Font::Serif));
    assert_eq!(n.italic, Some(true));
    assert_eq!(n.case, Some(Case::Small));
    assert_eq!(n.spacing_em, Some(0.25));
    assert_eq!(n.size_pt, Some(14.0));
    assert_eq!(o.kinds["wall"].taper_mm, Some(2.5));
    let l = resolved(&doc, "name");
    assert_eq!((l.font, l.italic, l.case), (Font::Serif, true, Case::Small));
    assert_eq!((l.spacing_em, l.size_pt), (0.25, 14.0));
    assert_eq!(resolved(&doc, "wall").taper_mm, 2.5);
    // stored as written, so the same value again writes nothing
    assert_eq!(
        cave_draw::blobs::get(&doc, "style.name.italic").as_deref(),
        Some("1")
    );
    assert!(
        set_kind_look(&doc, "name", "italic", "1")
            .unwrap()
            .is_empty()
    );
    assert!(
        set_kind_look(&doc, "name", "size", "14.0")
            .unwrap()
            .is_empty()
    );
    // clearing a kind clears its words and taper too
    doc.edit(clear_kind_look(&doc, "name")).unwrap();
    doc.edit(clear_kind_look(&doc, "wall")).unwrap();
    assert!(map_style(&doc).kinds.is_empty());
    assert!(cave_draw::blobs::list(&doc, "style.").is_empty());
}

#[test]
fn bad_words_values_are_refused_and_numbers_held_to_range() {
    let mut doc = Document::new(ActorId(1));
    for (part, v) in [
        ("font", "Comic Sans"),
        ("font", "Serif"),
        ("italic", "maybe"),
        ("case", "lower"),
        ("spacing", "wide"),
        ("size", "NaN"),
        ("taper", ""),
    ] {
        assert!(
            matches!(
                set_kind_look(&doc, "text", part, v),
                Err(DrawError::BadStyle)
            ),
            "{part}={v}"
        );
    }
    kind(&mut doc, "text", "spacing", "3");
    kind(&mut doc, "text", "size", "1");
    kind(&mut doc, "wall", "taper", "-4");
    let o = map_style(&doc);
    assert_eq!(o.kinds["text"].spacing_em, Some(1.0));
    assert_eq!(o.kinds["text"].size_pt, Some(4.0));
    assert_eq!(o.kinds["wall"].taper_mm, Some(0.0));
    // a stored value out of range (an older, newer or damaged file) reads back held; an unreadable one unset
    for (k, v) in [
        ("style.text.size", "400"),
        ("style.text.spacing", "-1"),
        ("style.wall.taper", "99"),
        ("style.text.font", "fancy"),
        ("style.text.case", "UPPER"),
    ] {
        doc.edit(cave_draw::blobs::put(&doc, k, v)).unwrap();
    }
    let o = map_style(&doc);
    assert_eq!(o.kinds["text"].size_pt, Some(40.0));
    assert_eq!(o.kinds["text"].spacing_em, Some(0.0));
    assert_eq!(o.kinds["wall"].taper_mm, Some(10.0));
    assert_eq!(o.kinds["text"].font, None);
    assert_eq!(o.kinds["text"].case, None);
}

#[test]
fn presets_carry_words_taper_and_ink() {
    let mut doc = Document::new(ActorId(1));
    let l = resolved(&doc, "text");
    assert_eq!(
        (l.font, l.italic, l.case, l.spacing_em),
        (Font::Sans, false, Case::As, 0.0)
    );
    assert!(
        !resolve_sheet_look(&map_style(&doc)).ink.on,
        "no style: no hand ink"
    );

    doc.edit(apply_preset(&doc, "Blueprint").unwrap()).unwrap();
    let l = resolved(&doc, "callout");
    assert_eq!(
        (l.font, l.case, l.spacing_em),
        (Font::Cond, Case::Upper, 0.15)
    );
    assert!(!resolve_sheet_look(&map_style(&doc)).ink.on);

    doc.edit(apply_preset(&doc, "Field sketch").unwrap())
        .unwrap();
    let l = resolved(&doc, "name");
    assert_eq!((l.font, l.italic), (Font::Serif, true));
    assert_eq!(resolved(&doc, "wall").taper_mm, 2.0);
    assert_eq!(resolved(&doc, "ledge").taper_mm, 0.0);
    let ink = resolve_sheet_look(&map_style(&doc)).ink;
    assert!(ink.on);
    assert_eq!((ink.wobble, ink.swell, ink.taper), (0.5, 0.5, 0.5));
    // the cave's own change wins over the preset's
    kind(&mut doc, "wall", "taper", "0");
    assert_eq!(resolved(&doc, "wall").taper_mm, 0.0);
}

#[test]
fn hand_ink_is_four_sheet_settings() {
    let mut doc = Document::new(ActorId(1));
    for (part, v) in [
        ("ink.on", "on"),
        ("ink.wobble", "0.8"),
        ("ink.swell", "7"),
        ("ink.taper", "-1"),
    ] {
        doc.edit(set_sheet_look(&doc, part, v).unwrap()).unwrap();
    }
    let o = map_style(&doc);
    assert!(o.kinds.is_empty(), "ink is the sheet's, never a kind");
    let ink = resolve_sheet_look(&o).ink;
    assert!(ink.on);
    assert_eq!((ink.wobble, ink.swell, ink.taper), (0.8, 1.0, 0.0));
    assert!(set_sheet_look(&doc, "ink.on", "maybe").is_err());
    assert!(set_sheet_look(&doc, "ink.glow", "1").is_err());
    assert!(
        set_sheet_look(&doc, "ink.wobble", "0.8")
            .unwrap()
            .is_empty()
    );
    // "ink" may not be a kind's name: it holds the sheet's ink
    assert!(matches!(
        set_kind_look(&doc, "ink", "color", "#ff0000"),
        Err(DrawError::BadStyle)
    ));
    assert!(clear_kind_look(&doc, "ink").is_empty());
    // an own preset carries them, filed under the sheet
    let parts = vec![
        (
            SHEET_KIND.to_string(),
            "ink.on".to_string(),
            "1".to_string(),
        ),
        (
            SHEET_KIND.to_string(),
            "ink.swell".to_string(),
            "0.2".to_string(),
        ),
        ("name".to_string(), "font".to_string(), "mono".to_string()),
        ("wall".to_string(), "taper".to_string(), "3".to_string()),
        ("ink".to_string(), "on".to_string(), "1".to_string()),
    ];
    doc.edit(apply_own_preset(&doc, "Classic ink", None, &parts).unwrap())
        .unwrap();
    let o = map_style(&doc);
    let ink = resolve_sheet_look(&o).ink;
    assert!(ink.on);
    assert_eq!(
        (ink.wobble, ink.swell),
        (0.5, 0.2),
        "the wobble went with the old style"
    );
    assert_eq!(o.kinds["name"].font, Some(Font::Mono));
    assert_eq!(o.kinds["wall"].taper_mm, Some(3.0));
    assert!(!o.kinds.contains_key("ink"), "a reserved name is skipped");
}

#[test]
fn two_people_changing_words_and_ink_at_once_converge() {
    let base = Document::new(ActorId(1));
    let (mut x, mut y) = (copy_of(&base, 2), copy_of(&base, 3));
    let ox = {
        let mut ops = x
            .edit(set_kind_look(&x, "name", "font", "serif").unwrap())
            .unwrap()
            .ops;
        ops.extend(
            x.edit(set_sheet_look(&x, "ink.on", "1").unwrap())
                .unwrap()
                .ops,
        );
        ops
    };
    let oy = {
        let mut ops = y
            .edit(set_kind_look(&y, "name", "spacing", "0.3").unwrap())
            .unwrap()
            .ops;
        ops.extend(
            y.edit(set_sheet_look(&y, "ink.wobble", "0.9").unwrap())
                .unwrap()
                .ops,
        );
        ops.extend(
            y.edit(set_kind_look(&y, "wall", "taper", "1").unwrap())
                .unwrap()
                .ops,
        );
        ops
    };
    let (mut p, mut q) = (copy_of(&base, 4), copy_of(&base, 5));
    for op in ox.iter().chain(&oy) {
        p.apply(op).unwrap();
    }
    for op in oy.iter().chain(&ox) {
        q.apply(op).unwrap();
    }
    assert_eq!(p, q, "either order gives the same cave");
    let o = map_style(&p);
    assert_eq!(o.kinds["name"].font, Some(Font::Serif));
    assert_eq!(o.kinds["name"].spacing_em, Some(0.3));
    assert_eq!(o.kinds["wall"].taper_mm, Some(1.0));
    let ink = resolve_sheet_look(&o).ink;
    assert!(ink.on && ink.wobble == 0.9);
}

#[test]
fn a_word_takes_its_own_font_and_italic() {
    let mut doc = two_station_cave();
    let id = draw(&mut doc, 700, "name");
    assert_eq!(look_of(&doc, id), ";;;;;;");
    item(&mut doc, id, "font", "cond");
    item(&mut doc, id, "italic", "1");
    let e = doc.entity(id).unwrap();
    assert_eq!(e.text(Field::FeatureFont), "cond");
    assert_eq!(e.text(Field::FeatureItalic), "1");
    assert_eq!(look_of(&doc, id), ";;;;;cond;1");
    item(&mut doc, id, "italic", "off");
    assert_eq!(look_of(&doc, id), ";;;;;cond;0");
    assert!(set_item_look(&doc, id, "italic", "0").unwrap().is_empty());
    assert!(set_item_look(&doc, id, "font", "Cond").is_err());
    assert!(set_item_look(&doc, id, "italic", "yes please").is_err());
    item(&mut doc, id, "font", "");
    item(&mut doc, id, "italic", "");
    assert_eq!(look_of(&doc, id), ";;;;;;");
}

#[test]
fn a_notes_working_view_font_and_italic_are_the_sheets_fallback() {
    let mut doc = two_station_cave();
    let id = draw(&mut doc, 700, "text");
    // slot 9 (index 8) holds the switches, slot 11 (index 10) the type face
    doc.edit(set_stroke_style(&doc, id, ";1;1;;;;1;0;i;;serif;;").unwrap())
        .unwrap();
    assert_eq!(look_of(&doc, id), ";;;;;serif;1");
    item(&mut doc, id, "font", "mono");
    item(&mut doc, id, "italic", "0");
    assert_eq!(
        look_of(&doc, id),
        ";;;;;mono;0",
        "the own values read first"
    );
    item(&mut doc, id, "font", "");
    item(&mut doc, id, "italic", "");
    assert_eq!(
        look_of(&doc, id),
        ";;;;;serif;1",
        "cleared, the fallback reads again"
    );
}

#[test]
fn copying_a_stroke_copies_its_font_and_italic() {
    let mut doc = two_station_cave();
    let id = draw(&mut doc, 700, "text");
    item(&mut doc, id, "font", "serif");
    item(&mut doc, id, "italic", "1");
    let other = draw(&mut doc, 800, "text");
    doc.edit(copy_stroke_fields(&doc, id, other).unwrap())
        .unwrap();
    assert_eq!(look_of(&doc, other), ";;;;;serif;1");
}

#[test]
fn copy_look_gives_each_target_the_own_look_by_kind_parts_as_by_kind() {
    let mut doc = two_station_cave();
    let from = draw(&mut doc, 700, "wall");
    let a = draw(&mut doc, 800, "wall");
    let b = draw(&mut doc, 900, "text");
    item(&mut doc, from, "color", "#aa0000");
    item(&mut doc, from, "weight", "0.8");
    item(&mut doc, from, "font", "mono");
    // the targets have parts of their own the source leaves By Kind: those are cleared
    for t in [a, b] {
        item(&mut doc, t, "opacity", "0.3");
        item(&mut doc, t, "italic", "1");
        item(&mut doc, t, "maskscale", "2");
    }
    let acts = copy_item_look(&doc, from, &[a, b, from]).unwrap();
    doc.edit(acts).unwrap(); // one edit: one undo step
    assert_eq!(look_of(&doc, b), "#aa0000;0.8;;;;mono;");
    assert_eq!(
        look_of(&doc, a),
        "#aa0000;0.8;;;;;1",
        "a wall is not words: its font and italic are skipped, left as they were"
    );
    for t in [a, b] {
        assert_eq!(
            doc.entity(t).unwrap().get(Field::FeatureOpacity),
            Value::Number(None)
        );
    }
    assert_eq!(
        look_of(&doc, from),
        "#aa0000;0.8;;;;mono;",
        "the source is untouched"
    );
    assert!(
        copy_item_look(&doc, from, &[a, b]).unwrap().is_empty(),
        "again: nothing"
    );
    let nobody = Id::from_name("st:nobody");
    assert!(copy_item_look(&doc, nobody, &[a]).is_err());
    assert!(copy_item_look(&doc, from, &[a, nobody]).is_err());
}

#[test]
fn use_for_kind_moves_the_own_look_to_the_kind_and_clears_the_item() {
    let mut doc = two_station_cave();
    let id = draw(&mut doc, 700, "text");
    item(&mut doc, id, "color", "#00aa00");
    item(&mut doc, id, "weight", "0.5");
    item(&mut doc, id, "mask", "1");
    item(&mut doc, id, "font", "serif");
    item(&mut doc, id, "italic", "1");
    kind(&mut doc, "text", "opacity", "0.7");
    let acts = item_look_to_kind(&doc, id).unwrap();
    doc.edit(acts).unwrap();
    assert_eq!(look_of(&doc, id), ";;;;;;", "the item is By Kind");
    let t = &map_style(&doc).kinds["text"];
    assert_eq!(t.color.map(|c| c.hex()).as_deref(), Some("#00aa00"));
    assert_eq!(t.weight_mm, Some(0.5));
    assert_eq!(t.mask, Some(true));
    assert_eq!(t.font, Some(Font::Serif));
    assert_eq!(t.italic, Some(true));
    assert_eq!(
        t.opacity,
        Some(0.7),
        "a part the item left By Kind is untouched"
    );
    assert!(
        item_look_to_kind(&doc, id).unwrap().is_empty(),
        "nothing left to move"
    );
    assert!(item_look_to_kind(&doc, Id::from_name("st:nobody")).is_err());
}
