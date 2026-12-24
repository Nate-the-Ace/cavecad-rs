//! Viewframes override layers like AutoCAD viewports (spec 2026-12-23-layers-design, "Viewframe overrides"): VP Show
//! and the VP look per layer in one frame only, trip overrides, an older sheet's hidden kinds read as VP Show off and
//! rewritten on the frame's next edit, "Hide in all viewframes except current" and "Remove viewport overrides".

use cave_sheet::sheetset::*;

const B: &str = "ANSI B -- 17 x 11";

/// A sheet with its main frame and a detail frame.
fn sheet() -> SheetDef {
    let mut d = blank("s1", "Sheet 1", B, false, [10.0, 20.0], 50.0).unwrap();
    let mut detail = d.frames[0].clone();
    detail.id = "d".into();
    detail.rect = [12.0, 6.0, 16.0, 9.0];
    d.frames.push(detail);
    d
}

fn main_id(d: &SheetDef) -> String {
    d.frames[0].id.clone()
}

/// The id a short name in these tests stands for (`L-wall`, `T1`...): override keys must be ids.
fn k(name: &str) -> String {
    cave_id::Id::from_name(name).to_string()
}

/// `json` with each quoted short name (and `"<trip>|<layer>"` pair) written as its id.
fn ids(json: &str) -> String {
    let mut out = json.to_string();
    out = out.replace("\"T2|L-wall\"", &format!("\"{}|{}\"", k("T2"), k("L-wall")));
    for n in ["L-symfam", "L-wall", "L-pit", "T1", "T2", "L", "T"] {
        out = out.replace(&format!("\"{n}\""), &format!("\"{}\"", k(n)));
    }
    out
}

fn edit(json: &str) -> FrameEdit {
    serde_json::from_str(&ids(json)).unwrap()
}

fn placed(d: &SheetDef, id: &str) -> Placed {
    let r = render(d, &Context::default()).unwrap();
    r.frames.into_iter().find(|f| f.id == id).unwrap()
}

/// What an older frame's kinds stand for, as `cave_layers::layers_from_hidden` gives it (a stand-in here: the
/// layer of `wall` is `L-wall`, a symbol's is its family's).
fn to_layers(kind: &str) -> Vec<String> {
    if kind.starts_with("sym-") {
        vec![k("L-symfam")]
    } else {
        vec![k(&format!("L-{kind}"))]
    }
}

#[test]
fn vp_show_off_hides_a_layer_in_one_frame_only() {
    let mut d = sheet();
    let m = main_id(&d);
    edit_frame(
        &mut d,
        "d",
        &edit(r#"{"layers":{"L-wall":{"show":false}}}"#),
    )
    .unwrap();
    assert_eq!(d.frames[1].layers[&k("L-wall")].show, Some(false));
    assert!(d.frames[0].layers.is_empty(), "the main frame is untouched");
    assert_eq!(placed(&d, "d").layers[&k("L-wall")].show, Some(false));
    assert!(placed(&d, &m).layers.is_empty());
    // shown again: the override goes, nothing is left behind
    edit_frame(&mut d, "d", &edit(r#"{"layers":{"L-wall":{"show":null}}}"#)).unwrap();
    assert!(d.frames[1].layers.is_empty());
}

#[test]
fn vp_colour_changes_that_frame_only() {
    let mut d = sheet();
    edit_frame(
        &mut d,
        "d",
        &edit(r##"{"layers":{"L-wall":{"color":"#FF0000","weight":0.5,"opacity":0.4,"linetype":"dash"}}}"##),
    )
    .unwrap();
    let l = &d.frames[1].layers[&k("L-wall")];
    assert_eq!(l.color.as_deref(), Some("#ff0000"));
    assert_eq!(
        (l.weight, l.opacity, l.linetype.as_deref()),
        (Some(0.5), Some(0.4), Some("dash"))
    );
    assert_eq!(l.show, None, "a look override leaves VP Show alone");
    assert!(d.frames[0].layers.is_empty());
    // one part cleared keeps the rest; the whole layer cleared with null or {}
    edit_frame(
        &mut d,
        "d",
        &edit(r#"{"layers":{"L-wall":{"color":null}}}"#),
    )
    .unwrap();
    assert_eq!(d.frames[1].layers[&k("L-wall")].color, None);
    assert_eq!(d.frames[1].layers[&k("L-wall")].weight, Some(0.5));
    edit_frame(&mut d, "d", &edit(r#"{"layers":{"L-wall":{}}}"#)).unwrap();
    assert!(d.frames[1].layers.is_empty());
}

#[test]
fn bad_override_parts_are_refused_and_change_nothing() {
    let mut d = sheet();
    let before = d.clone();
    for bad in [
        r#"{"layers":{"L":{"color":"red"}}}"#,
        r#"{"layers":{"L":{"weight":0}}}"#,
        r#"{"layers":{"L":{"weight":-1}}}"#,
        r#"{"layers":{"L":{"opacity":2}}}"#,
        r#"{"layers":{"L":{"show":"no"}}}"#,
        r#"{"layers":{"L":{"linetype":" "}}}"#,
    ] {
        assert!(
            matches!(
                edit_frame(&mut d, "d", &edit(bad)),
                Err(SheetError::BadOverride(_))
            ),
            "{bad}"
        );
    }
    assert_eq!(d, before);
}

#[test]
fn trip_overrides_merge() {
    let mut d = sheet();
    edit_frame(
        &mut d,
        "d",
        &edit(r#"{"trips":{"T1":false,"T2|L-wall":false}}"#),
    )
    .unwrap();
    assert_eq!(d.frames[1].trips.len(), 2);
    edit_frame(
        &mut d,
        "d",
        &edit(r#"{"trips":{"T1":true,"T2|L-wall":null}}"#),
    )
    .unwrap();
    assert!(
        d.frames[1].trips.is_empty(),
        "true or null clears the override"
    );
}

#[test]
fn an_old_hidden_wall_renders_the_same_and_converts_on_edit() {
    // an older sheet: the detail hides drawn walls and a symbol; a section cell's own switch stays a switch
    let mut d = sheet();
    d.frames[1].hidden = vec!["wall".into(), "sym-stalactite".into(), "lrud".into()];
    let before = effective_layers(&d.frames[1], &to_layers);
    assert_eq!(before[&k("L-wall")].show, Some(false));
    assert_eq!(before[&k("L-symfam")].show, Some(false));
    assert!(
        !before.contains_key(&k("L-lrud")),
        "a cell switch is not a layer"
    );
    assert!(convert_hidden(&mut d.frames[1], &to_layers));
    assert_eq!(d.frames[1].hidden, vec!["lrud".to_string()]);
    assert_eq!(
        d.frames[1].layers.map, before,
        "what shows is the same after the rewrite"
    );
    assert!(!convert_hidden(&mut d.frames[1], &to_layers), "once only");
    // an explicit VP Show wins over an old hide
    let mut f = sheet().frames[1].clone();
    f.hidden = vec!["wall".into()];
    f.layers.insert(
        k("L-wall"),
        FrameLayer {
            show: Some(true),
            ..Default::default()
        },
    );
    assert_eq!(
        effective_layers(&f, &to_layers)[&k("L-wall")].show,
        Some(true)
    );
}

#[test]
fn serde_round_trip_keeps_unknown_keys() {
    let json = r##"{"id":"d","rect":[1,1,2,2],"center":[0,0],"feet_per_inch":20,"future":7,
        "layers":{"L":{"show":false,"color":"#112233","glow":true}},"trips":{"T":false}}"##;
    let f: Viewframe = serde_json::from_str(&ids(json)).unwrap();
    assert_eq!(f.extra["future"], 7);
    assert_eq!(f.layers[&k("L")].extra["glow"], true);
    let back: serde_json::Value = serde_json::to_value(&f).unwrap();
    assert_eq!(back["future"], 7);
    assert_eq!(back["layers"][&k("L")]["glow"], true);
    assert_eq!(back["layers"][&k("L")]["color"], "#112233");
    assert_eq!(back["trips"][&k("T")], false);
    // a frame with no overrides writes no keys for them (older readers see the sheet as before)
    let plain: serde_json::Value = serde_json::to_value(&sheet().frames[0]).unwrap();
    assert!(plain.get("layers").is_none() && plain.get("trips").is_none());
    // an edit merging another part keeps the unknown one
    let mut d = sheet();
    d.frames[1] = f;
    edit_frame(&mut d, "d", &edit(r#"{"layers":{"L":{"weight":0.3}}}"#)).unwrap();
    assert_eq!(d.frames[1].layers[&k("L")].extra["glow"], true);
}

#[test]
fn hide_except_hides_in_every_other_frame() {
    let mut d = sheet();
    let mut third = d.frames[1].clone();
    third.id = "e".into();
    d.frames.push(third);
    let s = d.id.clone();
    let mut defs = vec![d];
    hide_except(&mut defs, &s, "d", &[k("L-wall")]).unwrap();
    let d = &defs[0];
    assert!(
        d.frames[1].layers.is_empty(),
        "the current frame is left as it is"
    );
    assert_eq!(d.frames[0].layers[&k("L-wall")].show, Some(false));
    assert_eq!(d.frames[2].layers[&k("L-wall")].show, Some(false));
    assert_eq!(
        hide_except(&mut defs, &s, "nope", &[k("L")]),
        Err(SheetError::NoFrame)
    );
}

#[test]
fn remove_overrides_here_or_everywhere() {
    let mut d = sheet();
    let m = main_id(&d);
    for f in [m.as_str(), "d"] {
        edit_frame(
            &mut d,
            f,
            &edit(r##"{"layers":{"L-wall":{"show":false,"color":"#ff0000"},"L-pit":{"show":false}}}"##),
        )
        .unwrap();
    }
    let s = d.id.clone();
    let mut defs = vec![d];
    remove_overrides(&mut defs, Some((&s, "d")), &[k("L-wall")]).unwrap();
    let d = &defs[0];
    assert!(!d.frames[1].layers.contains_key(&k("L-wall")));
    assert!(d.frames[1].layers.contains_key(&k("L-pit")));
    assert!(d.frames[0].layers.contains_key(&k("L-wall")), "here only");
    remove_overrides(&mut defs, None, &[k("L-wall")]).unwrap();
    let d = &defs[0];
    assert!(!d.frames[0].layers.contains_key(&k("L-wall")), "everywhere");
    remove_overrides(&mut defs, None, &[]).unwrap();
    let d = &defs[0];
    assert!(
        d.frames.iter().all(|f| f.layers.is_empty()),
        "no layers named: all of them"
    );
    assert_eq!(
        remove_overrides(&mut defs, Some((&s, "nope")), &[]),
        Err(SheetError::NoFrame)
    );
}

#[test]
fn hide_except_and_remove_everywhere_reach_every_sheet() {
    // Nathan, 2026-12-23: "Every sheet"
    let a = sheet();
    let mut b = sheet();
    b.id = "s2".into();
    let mut defs = vec![a, b];
    hide_except(&mut defs, "s1", "d", &[k("L-wall")]).unwrap();
    assert!(
        defs[0].frames[1].layers.is_empty(),
        "the current frame only is left"
    );
    assert_eq!(defs[0].frames[0].layers[&k("L-wall")].show, Some(false));
    for f in &defs[1].frames {
        assert_eq!(
            f.layers[&k("L-wall")].show,
            Some(false),
            "the other sheet's frame with the same id too"
        );
    }
    // here: just the current frame of the current sheet
    remove_overrides(&mut defs, Some(("s2", "d")), &[k("L-wall")]).unwrap();
    assert!(defs[1].frames[1].layers.is_empty());
    assert!(!defs[1].frames[0].layers.is_empty());
    assert!(!defs[0].frames[0].layers.is_empty());
    // everywhere: every frame of every sheet
    remove_overrides(&mut defs, None, &[k("L-wall")]).unwrap();
    assert!(
        defs.iter()
            .flat_map(|d| &d.frames)
            .all(|f| f.layers.is_empty())
    );
    assert_eq!(
        hide_except(&mut defs, "nope", "d", &[k("L")]),
        Err(SheetError::NoFrame)
    );
}

#[test]
fn override_keys_must_be_ids() {
    let mut d = sheet();
    let before = d.clone();
    for bad in [
        r#"{"layers":{"wall":{"show":false}}}"#,
        r#"{"trips":{"trip one":false}}"#,
        r#"{"trips":{"T1|wall":false}}"#,
        r#"{"trips":{"T1|L|L":false}}"#,
    ] {
        assert!(
            matches!(
                edit_frame(&mut d, "d", &edit(bad)),
                Err(SheetError::BadKey(_))
            ),
            "{bad}"
        );
    }
    assert_eq!(d, before);
    let s = d.id.clone();
    let mut defs = vec![d];
    assert!(matches!(
        hide_except(&mut defs, &s, "d", &["wall".into()]),
        Err(SheetError::BadKey(_))
    ));
    assert!(matches!(
        remove_overrides(&mut defs, None, &["wall".into()]),
        Err(SheetError::BadKey(_))
    ));
    assert_eq!(defs[0], before);
}

#[test]
fn removing_a_layers_overrides_takes_its_trip_overrides_too() {
    let mut d = sheet();
    edit_frame(
        &mut d,
        "d",
        &edit(r#"{"layers":{"L-wall":{"show":false}},"trips":{"T1":false,"T2|L-wall":false}}"#),
    )
    .unwrap();
    let s = d.id.clone();
    let mut defs = vec![d];
    remove_overrides(&mut defs, Some((&s, "d")), &[k("L-wall")]).unwrap();
    let f = &defs[0].frames[1];
    assert!(f.layers.is_empty());
    assert!(
        !f.trips
            .contains_key(&format!("{}|{}", k("T2"), k("L-wall"))),
        "the trip on that layer goes"
    );
    assert_eq!(
        f.trips.get(&k("T1")),
        Some(&false),
        "a whole-trip override stays"
    );
    // every layer: the whole trip map goes
    remove_overrides(&mut defs, Some((&s, "d")), &[]).unwrap();
    assert!(defs[0].frames[1].trips.is_empty());
}

#[test]
fn override_entries_of_another_shape_are_carried() {
    // a newer version wrote a layer override as a list and a trip override as words
    let json = r##"{"id":"d","rect":[1,1,2,2],"center":[0,0],"feet_per_inch":20,
        "layers":{"L":{"show":false},"L-wall":["dim",2],"L-pit":{"show":"half"}},
        "trips":{"T":false,"T1":"faded"}}"##;
    let f: Viewframe = serde_json::from_str(&ids(json)).expect("the sheet still reads");
    assert_eq!(f.layers[&k("L")].show, Some(false), "a good entry is read");
    assert_eq!(f.layers.len(), 1);
    assert_eq!(f.layers.raw.len(), 2);
    assert_eq!(f.trips.get(&k("T")), Some(&false));
    assert_eq!(f.trips.raw[&k("T1")], "faded");
    let back = serde_json::to_value(&f).unwrap();
    assert_eq!(
        back["layers"][&k("L-wall")],
        serde_json::json!(["dim", 2]),
        "carried verbatim"
    );
    assert_eq!(back["layers"][&k("L-pit")]["show"], "half");
    assert_eq!(back["trips"][&k("T1")], "faded");
    // an edit of a carried layer replaces it with what is set now
    let mut d = sheet();
    d.frames[1] = f;
    edit_frame(
        &mut d,
        "d",
        &edit(r#"{"layers":{"L-wall":{"show":false}}}"#),
    )
    .unwrap();
    assert_eq!(d.frames[1].layers[&k("L-wall")].show, Some(false));
    assert!(!d.frames[1].layers.raw.contains_key(&k("L-wall")));
    // a whole field that is not a map at all reads as no overrides, and is carried back as it was
    let odd = r#"{"id":"d","rect":[1,1,2,2],"center":[0,0],"feet_per_inch":20,"layers":[1,2],"trips":"all"}"#;
    let f: Viewframe = serde_json::from_str(odd).unwrap();
    assert!(f.layers.map.is_empty() && f.trips.map.is_empty());
    let back = serde_json::to_value(&f).unwrap();
    assert_eq!(
        back["layers"],
        serde_json::json!([1, 2]),
        "carried, never dropped"
    );
    assert_eq!(back["trips"], "all");
    // a set: the entries are written beside the carried value (never read as an override), and read back so
    let mut d = sheet();
    d.frames[1] = f;
    edit_frame(&mut d, "d", &edit(r#"{"layers":{"L":{"show":false}}}"#)).unwrap();
    let back = serde_json::to_value(&d.frames[1]).unwrap();
    assert_eq!(back["layers"][&k("L")]["show"], false);
    assert_eq!(
        back["layers"][CARRIED_KEY],
        serde_json::json!([1, 2]),
        "carried beside"
    );
    assert_eq!(
        back["trips"], "all",
        "the field not edited is still carried in place"
    );
    let again: Viewframe = serde_json::from_value(back).unwrap();
    assert_eq!(again.layers.len(), 1, "the carried value is no override");
    assert_eq!(again.layers.whole, Some(serde_json::json!([1, 2])));
    // removing that single override writes the old value back in place
    d.frames[1] = again;
    edit_frame(&mut d, "d", &edit(r#"{"layers":{"L":null}}"#)).unwrap();
    assert_eq!(
        serde_json::to_value(&d.frames[1]).unwrap()["layers"],
        serde_json::json!([1, 2])
    );
    // hide_except into it, then Remove all overrides: still carried
    let s = d.id.clone();
    let mut other = d.frames[1].clone();
    other.id = "e".into();
    d.frames.push(other);
    let mut defs = vec![d];
    hide_except(&mut defs, &s, "d", &[k("L-wall")]).unwrap();
    let back = serde_json::to_value(&defs[0].frames[2]).unwrap();
    assert_eq!(back["layers"][&k("L-wall")]["show"], false);
    assert_eq!(back["layers"][CARRIED_KEY], serde_json::json!([1, 2]));
    remove_overrides(&mut defs, None, &[]).unwrap();
    for f in &defs[0].frames[1..] {
        let back = serde_json::to_value(f).unwrap();
        assert_eq!(
            back["layers"],
            serde_json::json!([1, 2]),
            "not ours to drop"
        );
        assert_eq!(back["trips"], "all");
    }
    // an older frame's kinds rewritten as layers keep it too
    let mut f = defs[0].frames[1].clone();
    f.hidden = vec!["wall".into()];
    assert!(convert_hidden(&mut f, &to_layers));
    let back = serde_json::to_value(&f).unwrap();
    assert_eq!(back["layers"][&k("L-wall")]["show"], false);
    assert_eq!(back["layers"][CARRIED_KEY], serde_json::json!([1, 2]));
    // an explicit null is carried as well
    let nul = r#"{"id":"d","rect":[1,1,2,2],"center":[0,0],"feet_per_inch":20,"layers":null}"#;
    let f: Viewframe = serde_json::from_str(nul).unwrap();
    assert!(f.layers.map.is_empty());
    let back = serde_json::to_value(&f).unwrap();
    assert!(
        back.get("layers").is_some_and(|v| v.is_null()),
        "null written back"
    );
}

#[test]
fn clear_vp_show_puts_a_layer_back() {
    let mut d = sheet();
    edit_frame(
        &mut d,
        "d",
        &edit(r##"{"layers":{"L-wall":{"show":false},"L-pit":{"show":false,"color":"#ff0000"}}}"##),
    )
    .unwrap();
    assert!(clear_vp_show(&mut d.frames[1], &[k("L-wall"), k("L-pit")]));
    assert!(
        !d.frames[1].layers.contains_key(&k("L-wall")),
        "left with nothing: gone"
    );
    assert_eq!(d.frames[1].layers[&k("L-pit")].show, None);
    assert!(!clear_vp_show(&mut d.frames[1], &[k("L-wall")]));
}
