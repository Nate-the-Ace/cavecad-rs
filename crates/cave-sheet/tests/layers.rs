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

fn edit(json: &str) -> FrameEdit {
    serde_json::from_str(json).unwrap()
}

fn placed(d: &SheetDef, id: &str) -> Placed {
    let r = render(d, &Context::default()).unwrap();
    r.frames.into_iter().find(|f| f.id == id).unwrap()
}

/// What an older frame's kinds stand for, as `cave_layers::layers_from_hidden` gives it (a stand-in here: the
/// layer of `wall` is `L-wall`, a symbol's is its family's).
fn to_layers(kind: &str) -> Vec<String> {
    if kind.starts_with("sym-") {
        vec!["L-symfam".into()]
    } else {
        vec![format!("L-{kind}")]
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
    assert_eq!(d.frames[1].layers["L-wall"].show, Some(false));
    assert!(d.frames[0].layers.is_empty(), "the main frame is untouched");
    assert_eq!(placed(&d, "d").layers["L-wall"].show, Some(false));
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
    let l = &d.frames[1].layers["L-wall"];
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
    assert_eq!(d.frames[1].layers["L-wall"].color, None);
    assert_eq!(d.frames[1].layers["L-wall"].weight, Some(0.5));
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
    assert_eq!(before["L-wall"].show, Some(false));
    assert_eq!(before["L-symfam"].show, Some(false));
    assert!(
        !before.contains_key("L-lrud"),
        "a cell switch is not a layer"
    );
    assert!(convert_hidden(&mut d.frames[1], &to_layers));
    assert_eq!(d.frames[1].hidden, vec!["lrud".to_string()]);
    assert_eq!(
        d.frames[1].layers, before,
        "what shows is the same after the rewrite"
    );
    assert!(!convert_hidden(&mut d.frames[1], &to_layers), "once only");
    // an explicit VP Show wins over an old hide
    let mut f = sheet().frames[1].clone();
    f.hidden = vec!["wall".into()];
    f.layers.insert(
        "L-wall".into(),
        FrameLayer {
            show: Some(true),
            ..Default::default()
        },
    );
    assert_eq!(effective_layers(&f, &to_layers)["L-wall"].show, Some(true));
}

#[test]
fn serde_round_trip_keeps_unknown_keys() {
    let json = r##"{"id":"d","rect":[1,1,2,2],"center":[0,0],"feet_per_inch":20,"future":7,
        "layers":{"L":{"show":false,"color":"#112233","glow":true}},"trips":{"T":false}}"##;
    let f: Viewframe = serde_json::from_str(json).unwrap();
    assert_eq!(f.extra["future"], 7);
    assert_eq!(f.layers["L"].extra["glow"], true);
    let back: serde_json::Value = serde_json::to_value(&f).unwrap();
    assert_eq!(back["future"], 7);
    assert_eq!(back["layers"]["L"]["glow"], true);
    assert_eq!(back["layers"]["L"]["color"], "#112233");
    assert_eq!(back["trips"]["T"], false);
    // a frame with no overrides writes no keys for them (older readers see the sheet as before)
    let plain: serde_json::Value = serde_json::to_value(&sheet().frames[0]).unwrap();
    assert!(plain.get("layers").is_none() && plain.get("trips").is_none());
    // an edit merging another part keeps the unknown one
    let mut d = sheet();
    d.frames[1] = f;
    edit_frame(&mut d, "d", &edit(r#"{"layers":{"L":{"weight":0.3}}}"#)).unwrap();
    assert_eq!(d.frames[1].layers["L"].extra["glow"], true);
}

#[test]
fn hide_except_hides_in_every_other_frame() {
    let mut d = sheet();
    let mut third = d.frames[1].clone();
    third.id = "e".into();
    d.frames.push(third);
    hide_except(&mut d, "d", &["L-wall".into()]).unwrap();
    assert!(
        d.frames[1].layers.is_empty(),
        "the current frame is left as it is"
    );
    assert_eq!(d.frames[0].layers["L-wall"].show, Some(false));
    assert_eq!(d.frames[2].layers["L-wall"].show, Some(false));
    assert_eq!(
        hide_except(&mut d, "nope", &["L".into()]),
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
    remove_overrides(&mut d, Some("d"), &["L-wall".into()]).unwrap();
    assert!(!d.frames[1].layers.contains_key("L-wall"));
    assert!(d.frames[1].layers.contains_key("L-pit"));
    assert!(d.frames[0].layers.contains_key("L-wall"), "here only");
    remove_overrides(&mut d, None, &["L-wall".into()]).unwrap();
    assert!(!d.frames[0].layers.contains_key("L-wall"), "everywhere");
    remove_overrides(&mut d, None, &[]).unwrap();
    assert!(
        d.frames.iter().all(|f| f.layers.is_empty()),
        "no layers named: all of them"
    );
    assert_eq!(
        remove_overrides(&mut d, Some("nope"), &[]),
        Err(SheetError::NoFrame)
    );
}
