//! Map Style kept in the cave (spec 2026-12-22-map-style-design): `style.*` settings and per-item fields as ops.

use cave_doc::{ActorId, Document, Field, Value};
use cave_draw::test_support::{frames, last_feature, two_station_cave};
use cave_draw::{
    DrawError, apply_own_preset, apply_preset, clear_kind_look, copy_stroke_fields, item_look_text,
    map_line, map_style, set_item_look, set_kind_look, set_paper, set_stroke_style,
};
use cave_id::SeqIds;
use cave_style::Rgb;

fn part(kind: &str, part: &str, value: &str) -> (String, String, String) {
    (kind.into(), part.into(), value.into())
}

fn copy_of(base: &Document, actor: u64) -> Document {
    let mut d = Document::new(ActorId(actor));
    for op in base.snapshot() {
        d.apply(&op).unwrap();
    }
    d
}

/// A cave with two stations and one wall drawn on the Map.
fn cave_with_line() -> (Document, cave_id::Id) {
    let mut doc = two_station_cave();
    let (made, acts) = map_line(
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
    assert_eq!(id, made);
    (doc, id)
}

#[test]
fn kind_and_pattern_names_are_held_to_64_characters() {
    let doc = Document::new(ActorId(1));
    let name = |n: usize| "k".repeat(n);
    assert_eq!(cave_draw::MAX_STYLE_NAME, 64);
    assert!(set_kind_look(&doc, &name(64), "color", "#ff0000").is_ok());
    assert!(set_kind_look(&doc, &name(65), "color", "#ff0000").is_err());
    let pat = |n: usize| format!("pat:{}", "p".repeat(n));
    assert!(set_kind_look(&doc, "wall", "linetype", &pat(64)).is_ok());
    assert!(set_kind_look(&doc, "wall", "linetype", &pat(65)).is_err());
    // an own preset skips a part it may not take
    let parts = vec![
        (name(65), "color".to_string(), "#ff0000".to_string()),
        ("wall".to_string(), "linetype".to_string(), pat(65)),
    ];
    let mut doc = doc;
    doc.edit(apply_own_preset(&doc, "Classic ink", None, &parts).unwrap())
        .unwrap();
    assert!(map_style(&doc).kinds.is_empty());
}

#[test]
fn a_cave_with_no_style_reads_empty_overrides() {
    let doc = Document::new(ActorId(1));
    let o = map_style(&doc);
    assert_eq!(o.preset, "");
    assert!(o.paper.is_none() && o.kinds.is_empty());
}

#[test]
fn kind_parts_round_trip_and_bad_values_read_as_unset() {
    let mut doc = Document::new(ActorId(1));
    doc.edit(set_kind_look(&doc, "wall", "color", "#FF0000").unwrap())
        .unwrap();
    doc.edit(set_kind_look(&doc, "wall", "weight", "0.7").unwrap())
        .unwrap();
    doc.edit(set_paper(&doc, "#f3ecd9").unwrap()).unwrap();
    let o = map_style(&doc);
    let w = &o.kinds["wall"];
    assert_eq!(w.color, Some(Rgb(255, 0, 0)));
    assert_eq!(w.weight_mm, Some(0.7));
    assert_eq!(o.paper.unwrap().hex(), "#f3ecd9");
    assert!(set_kind_look(&doc, "wall", "color", "red").is_err());
    assert!(set_kind_look(&doc, "wall", "glow", "1").is_err());
    // a stored value this version cannot read reads as unset
    doc.edit(cave_draw::blobs::put(&doc, "style.wall.opacity", "lots"))
        .unwrap();
    assert_eq!(map_style(&doc).kinds["wall"].opacity, None);
    doc.edit(clear_kind_look(&doc, "wall")).unwrap();
    assert!(!map_style(&doc).kinds.contains_key("wall"));
}

#[test]
fn a_preset_replaces_the_whole_style_in_one_edit() {
    let mut doc = Document::new(ActorId(1));
    doc.edit(set_kind_look(&doc, "ledge", "opacity", "0.5").unwrap())
        .unwrap();
    doc.edit(set_paper(&doc, "#000000").unwrap()).unwrap();
    let acts = apply_preset(&doc, "Blueprint").unwrap();
    doc.edit(acts).unwrap();
    let o = map_style(&doc);
    assert_eq!(o.preset, "Blueprint");
    assert!(o.paper.is_none() && o.kinds.is_empty());
    assert!(matches!(
        apply_preset(&doc, "Neon"),
        Err(DrawError::BadStyle)
    ));
}

#[test]
fn an_item_takes_its_own_look_and_goes_back_to_by_kind() {
    let (mut doc, id) = cave_with_line();
    doc.edit(set_item_look(&doc, id, "weight", "0.6").unwrap())
        .unwrap();
    doc.edit(set_item_look(&doc, id, "color", "#00AA00").unwrap())
        .unwrap();
    assert_eq!(
        doc.entity(id).unwrap().get(Field::FeatureWeight),
        Value::Number(Some(0.6))
    );
    assert_eq!(item_look_text(doc.entity(id).unwrap()), "#00aa00;0.6;;;;;");
    doc.edit(set_item_look(&doc, id, "weight", "9").unwrap())
        .unwrap();
    assert_eq!(
        doc.entity(id).unwrap().get(Field::FeatureWeight),
        Value::Number(Some(3.0))
    );
    doc.edit(set_item_look(&doc, id, "weight", "").unwrap())
        .unwrap();
    assert_eq!(
        doc.entity(id).unwrap().get(Field::FeatureWeight),
        Value::Number(None)
    );
}

#[test]
fn an_items_mask_scale_is_held_to_its_range() {
    let (mut doc, id) = cave_with_line();
    doc.edit(set_item_look(&doc, id, "maskscale", "1.25").unwrap())
        .unwrap();
    assert_eq!(item_look_text(doc.entity(id).unwrap()), ";;;;1.25;;");
    doc.edit(set_item_look(&doc, id, "maskscale", "5").unwrap())
        .unwrap();
    assert_eq!(
        doc.entity(id).unwrap().get(Field::FeatureMaskScale),
        Value::Number(Some(3.0))
    );
    doc.edit(set_item_look(&doc, id, "maskscale", "").unwrap())
        .unwrap();
    assert_eq!(item_look_text(doc.entity(id).unwrap()), ";;;;;;");
    doc.edit(set_kind_look(&doc, "label", "maskscale", "0.5").unwrap())
        .unwrap();
    assert_eq!(map_style(&doc).kinds["label"].mask_scale, Some(1.0));
}

#[test]
fn a_notes_own_colour_wins_over_its_old_style_colour_on_sheets() {
    let (mut doc, id) = cave_with_line();
    // the old place for a note's colour: slot 12 (index 11) of the style text
    doc.edit(set_stroke_style(&doc, id, ";1;1;;;;1;0;;;;#ff0000;").unwrap())
        .unwrap();
    assert_eq!(
        item_look_text(doc.entity(id).unwrap()),
        "#ff0000;;;;;;",
        "the old colour still reads"
    );
    let style = doc.entity(id).unwrap().text(Field::FeatureStyle);
    let acts = set_item_look(&doc, id, "color", "#0000ff").unwrap();
    assert_eq!(
        acts.len(),
        1,
        "only the colour field; the working views' style text stays"
    );
    doc.edit(acts).unwrap();
    let e = doc.entity(id).unwrap();
    assert_eq!(e.text(Field::FeatureColor), "#0000ff");
    assert_eq!(e.text(Field::FeatureStyle), style, "style text untouched");
    assert_eq!(
        item_look_text(e),
        "#0000ff;;;;;;",
        "the own colour reads first"
    );
    doc.edit(set_item_look(&doc, id, "color", "").unwrap())
        .unwrap();
    assert_eq!(
        item_look_text(doc.entity(id).unwrap()),
        "#ff0000;;;;;;",
        "cleared, the old colour reads again"
    );
}

#[test]
fn a_mask_is_by_kind_on_or_off_and_a_leaders_backing_reads_as_mask() {
    let (mut doc, id) = cave_with_line();
    doc.edit(set_kind_look(&doc, "label", "mask", "1").unwrap())
        .unwrap();
    assert_eq!(map_style(&doc).kinds["label"].mask, Some(true));
    // the old paper backing: flag f in slot 9 (index 8) of the style text
    doc.edit(set_stroke_style(&doc, id, ";1;1;;;;1;0;f;;;;").unwrap())
        .unwrap();
    assert_eq!(
        item_look_text(doc.entity(id).unwrap()),
        ";;;1;;;",
        "old backing reads as mask on"
    );
    doc.edit(set_item_look(&doc, id, "mask", "0").unwrap())
        .unwrap();
    let e = doc.entity(id).unwrap();
    assert_eq!(e.text(Field::FeatureMask), "0");
    assert_eq!(
        e.text(Field::FeatureStyle),
        ";1.00;1.00;;;;1.00;0.0;f",
        "the backing flag stays for the working views"
    );
    assert_eq!(item_look_text(e), ";;;0;;;");
    doc.edit(set_item_look(&doc, id, "mask", "1").unwrap())
        .unwrap();
    assert_eq!(item_look_text(doc.entity(id).unwrap()), ";;;1;;;");
    doc.edit(set_item_look(&doc, id, "mask", "").unwrap())
        .unwrap();
    assert_eq!(
        item_look_text(doc.entity(id).unwrap()),
        ";;;1;;;",
        "By Kind again, the old backing reads as mask on"
    );
    assert!(set_item_look(&doc, id, "mask", "maybe").is_err());
}

#[test]
fn copying_a_strokes_fields_copies_its_own_look() {
    let (mut doc, id) = cave_with_line();
    let mut acts = set_item_look(&doc, id, "color", "#123456").unwrap();
    acts.extend(set_item_look(&doc, id, "weight", "0.4").unwrap());
    acts.extend(set_item_look(&doc, id, "opacity", "0.5").unwrap());
    acts.extend(set_item_look(&doc, id, "mask", "1").unwrap());
    acts.extend(set_item_look(&doc, id, "maskscale", "2").unwrap());
    acts.extend(set_item_look(&doc, id, "font", "serif").unwrap());
    acts.extend(set_item_look(&doc, id, "italic", "1").unwrap());
    doc.edit(acts).unwrap();
    let (other, made) = map_line(
        &doc,
        &mut SeqIds::new(800),
        "wall",
        &[[1.0, 1.0], [4.0, 1.0]],
        None,
        &frames(),
    )
    .unwrap();
    doc.edit(made).unwrap();
    doc.edit(copy_stroke_fields(&doc, id, other).unwrap())
        .unwrap();
    assert_eq!(
        item_look_text(doc.entity(other).unwrap()),
        "#123456;0.4;0.5;1;2;serif;1"
    );
}

#[test]
fn two_people_changing_colour_and_weight_at_once_both_keep_theirs() {
    let base = Document::new(ActorId(1));
    let (mut x, mut y) = (copy_of(&base, 2), copy_of(&base, 3));
    let ox = x
        .edit(set_kind_look(&x, "wall", "color", "#ff0000").unwrap())
        .unwrap()
        .ops;
    let oy = y
        .edit(set_kind_look(&y, "wall", "weight", "0.8").unwrap())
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
    let w = &map_style(&p).kinds["wall"];
    assert_eq!((w.color, w.weight_mm), (Some(Rgb(255, 0, 0)), Some(0.8)));
}

#[test]
fn an_own_preset_keeps_values_the_cave_already_had() {
    let mut doc = Document::new(ActorId(1));
    doc.edit(set_paper(&doc, "#112233").unwrap()).unwrap();
    doc.edit(set_kind_look(&doc, "wall", "color", "#ff0000").unwrap())
        .unwrap();
    doc.edit(set_kind_look(&doc, "pit", "opacity", "0.3").unwrap())
        .unwrap();
    let acts = apply_own_preset(
        &doc,
        "Blueprint",
        Some("#112233"),
        &[
            part("wall", "color", "#00ff00"),
            part("ledge", "weight", "0.5"),
        ],
    )
    .unwrap();
    doc.edit(acts).unwrap(); // one action list, one edit
    let o = map_style(&doc);
    assert_eq!(o.preset, "Blueprint");
    assert_eq!(o.paper, Some(Rgb(0x11, 0x22, 0x33)));
    assert_eq!(
        o.kinds.len(),
        2,
        "pit's change is gone, nothing else is kept"
    );
    assert_eq!(o.kinds["wall"].color, Some(Rgb(0, 255, 0)));
    assert_eq!(o.kinds["ledge"].weight_mm, Some(0.5));
    assert_eq!(
        cave_draw::blobs::list(&doc, "style.").len(),
        4,
        "preset, paper, wall colour and ledge weight only"
    );
}

#[test]
fn an_own_preset_with_a_value_already_stored_keeps_it() {
    let mut doc = Document::new(ActorId(1));
    doc.edit(set_kind_look(&doc, "wall", "weight", "0.7").unwrap())
        .unwrap();
    let acts = apply_own_preset(&doc, "Blueprint", None, &[part("wall", "weight", "0.7")]).unwrap();
    doc.edit(acts).unwrap();
    assert_eq!(map_style(&doc).kinds["wall"].weight_mm, Some(0.7));
    // applying the same again changes nothing
    assert!(
        apply_own_preset(&doc, "Blueprint", None, &[part("wall", "weight", "0.7")])
            .unwrap()
            .is_empty()
    );
}

#[test]
fn an_unchanged_item_look_writes_nothing() {
    let (mut doc, id) = cave_with_line();
    for p in cave_draw::ITEM_LOOK_PARTS {
        assert!(
            set_item_look(&doc, id, p, "").unwrap().is_empty(),
            "clearing a clear {p}"
        );
    }
    doc.edit(set_item_look(&doc, id, "weight", "0.123456").unwrap())
        .unwrap();
    assert_eq!(
        doc.entity(id).unwrap().get(Field::FeatureWeight),
        Value::Number(Some(0.123)),
        "rounded like a kind's value"
    );
    assert!(
        set_item_look(&doc, id, "weight", "0.123")
            .unwrap()
            .is_empty()
    );
    doc.edit(set_item_look(&doc, id, "color", "#00aa00").unwrap())
        .unwrap();
    assert!(
        set_item_look(&doc, id, "color", "#00AA00")
            .unwrap()
            .is_empty()
    );
    doc.edit(set_item_look(&doc, id, "mask", "1").unwrap())
        .unwrap();
    assert!(set_item_look(&doc, id, "mask", "on").unwrap().is_empty());
    doc.edit(set_item_look(&doc, id, "maskscale", "1.5").unwrap())
        .unwrap();
    assert!(
        set_item_look(&doc, id, "maskscale", "1.5")
            .unwrap()
            .is_empty()
    );
}

#[test]
fn stored_numbers_out_of_range_read_back_held_to_their_range() {
    let mut doc = Document::new(ActorId(1));
    // as an older, newer or damaged file might have them
    doc.edit(cave_draw::blobs::put(&doc, "style.wall.weight", "99"))
        .unwrap();
    doc.edit(cave_draw::blobs::put(&doc, "style.wall.opacity", "4.87"))
        .unwrap();
    doc.edit(cave_draw::blobs::put(&doc, "style.wall.maskscale", "-5"))
        .unwrap();
    let w = &map_style(&doc).kinds["wall"];
    assert_eq!(w.weight_mm, Some(3.0));
    assert_eq!(w.opacity, Some(1.0));
    assert_eq!(w.mask_scale, Some(1.0));
}
