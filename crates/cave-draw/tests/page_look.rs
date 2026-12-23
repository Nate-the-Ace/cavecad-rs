//! The page look kept in the cave (spec 2026-12-23-sheet-layout-design, L2 to L5): the title block, north arrow and
//! scale bar styles as `style.page.*` settings, read with fallback, carried by presets and own presets.

use cave_doc::{ActorId, Document};
use cave_draw::{
    DrawError, PAGE_KIND, PAGE_PARTS, apply_own_preset, apply_preset, blobs, clear_kind_look,
    map_style, set_kind_look, set_page_look,
};
use cave_style::{
    BarStyle, DEFAULT_PAGE_LOOK, NorthStyle, Overrides, PRESETS, PageLook, TitleStyle, preset,
    resolve_page_look, resolve_sheet_look,
};

fn copy_of(base: &Document, actor: u64) -> Document {
    let mut d = Document::new(ActorId(actor));
    for op in base.snapshot() {
        d.apply(&op).unwrap();
    }
    d
}

fn set(doc: &mut Document, part: &str, value: &str) {
    let acts = set_page_look(doc, part, value).unwrap_or_else(|e| panic!("{part}={value}: {e:?}"));
    doc.edit(acts).unwrap();
}

fn look(doc: &Document) -> PageLook {
    resolve_page_look(&map_style(doc))
}

#[test]
fn a_cave_with_no_style_has_todays_furniture() {
    let doc = Document::new(ActorId(1));
    assert!(map_style(&doc).page.is_empty());
    assert_eq!(look(&doc), DEFAULT_PAGE_LOOK);
    assert_eq!(
        (
            DEFAULT_PAGE_LOOK.title,
            DEFAULT_PAGE_LOOK.north,
            DEFAULT_PAGE_LOOK.bar
        ),
        (TitleStyle::Boxed, NorthStyle::Arrow, BarStyle::Blocks)
    );
}

#[test]
fn every_part_and_style_round_trips() {
    let mut doc = Document::new(ActorId(1));
    for &t in TitleStyle::ALL {
        set(&mut doc, "title", t.name());
        assert_eq!(look(&doc).title, t);
    }
    for &n in NorthStyle::ALL {
        set(&mut doc, "north", n.name());
        assert_eq!(look(&doc).north, n);
    }
    for &b in BarStyle::ALL {
        set(&mut doc, "bar", b.name());
        assert_eq!(look(&doc).bar, b);
    }
    set(&mut doc, "title", " banner ");
    assert_eq!(blobs::get(&doc, "style.page.title").unwrap(), "banner");
    assert!(
        set_page_look(&doc, "title", "banner").unwrap().is_empty(),
        "writing back what is shown changes nothing"
    );
    let o = map_style(&doc);
    assert!(o.kinds.is_empty(), "a page setting is not a kind's look");
    assert!(o.sheet.is_empty(), "nor the sheet look");
    assert_eq!(resolve_sheet_look(&o), cave_style::DEFAULT_SHEET_LOOK);
}

#[test]
fn bad_values_and_parts_are_refused() {
    let doc = Document::new(ActorId(1));
    for (part, value) in [
        ("title", "fancy"),
        ("title", "Boxed"),
        ("north", "compass"),
        ("bar", ""),
        ("page.title", "boxed"),
        ("legend", "1"),
        ("", "boxed"),
    ] {
        assert!(
            matches!(set_page_look(&doc, part, value), Err(DrawError::BadStyle)),
            "{part}={value}"
        );
    }
    assert_eq!(PAGE_PARTS, ["title", "north", "bar"]);
}

#[test]
fn bad_stored_values_fall_back_to_the_presets() {
    let mut doc = Document::new(ActorId(1));
    doc.edit(apply_preset(&doc, "Blueprint").unwrap()).unwrap();
    for (k, v) in [
        ("style.page.title", "scroll"),
        ("style.page.north", "ROSE"),
        ("style.page.bar", "minimal"),
        ("style.page.future", "1"),
    ] {
        doc.edit(blobs::put(&doc, k, v)).unwrap();
    }
    let o = map_style(&doc);
    assert!(o.page.is_empty() && o.kinds.is_empty());
    assert_eq!(resolve_page_look(&o), preset("Blueprint").unwrap().page);
}

#[test]
fn each_preset_carries_its_page_look() {
    let of = |name: &str| {
        resolve_page_look(&Overrides {
            preset: name.into(),
            ..Overrides::default()
        })
    };
    for name in ["Classic ink", "Print B&W", "", "Neon"] {
        assert_eq!(of(name), DEFAULT_PAGE_LOOK, "{name}");
    }
    let b = of("Blueprint");
    assert_eq!(
        (b.title, b.north, b.bar),
        (TitleStyle::Banner, NorthStyle::Rose, BarStyle::Line)
    );
    let f = of("Field sketch");
    assert_eq!(
        (f.title, f.north, f.bar),
        (TitleStyle::Minimal, NorthStyle::Minimal, BarStyle::Line)
    );
    for p in PRESETS {
        assert_eq!(of(p.name), p.page);
    }
}

#[test]
fn a_cave_setting_wins_and_a_preset_clears_it() {
    let mut doc = Document::new(ActorId(1));
    doc.edit(apply_preset(&doc, "Blueprint").unwrap()).unwrap();
    set(&mut doc, "north", "arrow");
    let l = look(&doc);
    assert_eq!(l.north, NorthStyle::Arrow, "the cave's");
    assert_eq!(l.title, TitleStyle::Banner, "the preset's");
    doc.edit(apply_preset(&doc, "Field sketch").unwrap())
        .unwrap();
    assert!(map_style(&doc).page.is_empty());
    assert_eq!(look(&doc), preset("Field sketch").unwrap().page);
}

#[test]
fn an_own_preset_carries_the_page_look() {
    let mut doc = Document::new(ActorId(1));
    set(&mut doc, "bar", "dual");
    let p = |a: &str, b: &str| (PAGE_KIND.to_string(), a.to_string(), b.to_string());
    let parts = vec![
        p("title", "minimal"),
        p("north", "rose"),
        // skipped, not refused: a bad value and a part this version does not know
        p("bar", "zigzag"),
        p("border", "double"),
    ];
    doc.edit(apply_own_preset(&doc, "Classic ink", None, &parts).unwrap())
        .unwrap();
    let o = map_style(&doc);
    assert!(o.kinds.is_empty());
    let l = resolve_page_look(&o);
    assert_eq!((l.title, l.north), (TitleStyle::Minimal, NorthStyle::Rose));
    assert_eq!(
        l.bar,
        BarStyle::Blocks,
        "the dual bar went with the old style"
    );
    assert!(blobs::get(&doc, "style.page.border").is_none());
}

#[test]
fn kind_looks_cannot_take_the_page_name() {
    let mut doc = Document::new(ActorId(1));
    assert!(matches!(
        set_kind_look(&doc, PAGE_KIND, "color", "#ff0000"),
        Err(DrawError::BadStyle)
    ));
    set(&mut doc, "title", "banner");
    assert!(clear_kind_look(&doc, PAGE_KIND).is_empty());
    assert_eq!(look(&doc).title, TitleStyle::Banner);
}

#[test]
fn two_people_changing_title_and_bar_at_once_both_keep_theirs() {
    let base = Document::new(ActorId(1));
    let (mut x, mut y) = (copy_of(&base, 2), copy_of(&base, 3));
    let ox = x
        .edit(set_page_look(&x, "title", "banner").unwrap())
        .unwrap()
        .ops;
    let oy = y
        .edit(set_page_look(&y, "bar", "dual").unwrap())
        .unwrap()
        .ops;
    let (mut p, mut q) = (copy_of(&base, 4), copy_of(&base, 5));
    for op in ox.iter().chain(&oy) {
        p.apply(op).unwrap();
    }
    for op in oy.iter().chain(&ox) {
        q.apply(op).unwrap();
    }
    assert_eq!(p, q);
    let l = look(&p);
    assert_eq!((l.title, l.bar), (TitleStyle::Banner, BarStyle::Dual));
}
