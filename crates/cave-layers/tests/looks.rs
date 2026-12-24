//! Looks resolve through layers: a thing's own look, then a viewframe's override, then its layer's look; a default
//! layer's look is the kind look the Map Style has always resolved, so caves with no layer of their own are unchanged.

use cave_doc::{Action, ActorId, Document, Field, Kind, Value};
use cave_id::Id;
use cave_layers::*;
use cave_style::PartLook;

fn run(d: &mut Document, f: impl FnOnce(&Document) -> Result<Vec<Action>, LayerError>) {
    let actions = f(d).unwrap();
    if !actions.is_empty() {
        d.edit(actions).unwrap();
    }
}

fn feature(d: &mut Document, name: &str, ty: &str) -> Id {
    let id = Id::from_name(name);
    d.edit(vec![
        Action::Create {
            id,
            kind: Kind::Feature,
        },
        Action::Set {
            id,
            field: Field::FeatureType,
            value: Value::Text(ty.into()),
        },
        Action::Set {
            id,
            field: Field::FeatureView,
            value: Value::Text("map".into()),
        },
    ])
    .unwrap();
    id
}

fn look_of_layer(d: &Document, layer: Id) -> cave_style::KindLook {
    layer_looks(d)
        .into_iter()
        .find(|l| l.id == layer)
        .expect("the layer has a look")
        .look
}

#[test]
fn an_own_layers_colour_overrides_the_kinds() {
    let mut d = Document::new(ActorId(1));
    let (a, b) = (feature(&mut d, "a", "wall"), feature(&mut d, "b", "wall"));
    run(&mut d, |d| {
        set_look(d, default_layer_id("wall"), "color", "#123456")
    });
    let l = Id::from_name("upper");
    run(&mut d, |d| new_from(d, &[a], "Upper", l));
    run(&mut d, |d| set_look(d, l, "color", "#00ff00"));
    assert_eq!(thing_look(&d, a, None).unwrap().color.hex(), "#00ff00");
    // the other wall stays on Walls, in the kind's look
    assert_eq!(thing_look(&d, b, None).unwrap().color.hex(), "#123456");
    let own = layer_looks(&d).into_iter().find(|x| x.id == l).unwrap();
    assert!(own.own);
    assert_eq!(own.kind, None);
    assert_eq!(own.look.color.hex(), "#00ff00");
}

#[test]
fn an_objects_own_colour_still_wins_over_its_layer_and_a_frame_sits_between() {
    let mut d = Document::new(ActorId(1));
    let a = feature(&mut d, "a", "wall");
    let l = Id::from_name("upper");
    run(&mut d, |d| new_from(d, &[a], "Upper", l));
    run(&mut d, |d| set_look(d, l, "color", "#00ff00"));
    run(&mut d, |d| set_look(d, l, "weight", "0.9"));
    let frame = PartLook {
        color: cave_style::Rgb::parse("#0000ff"),
        opacity: Some(0.5),
        ..PartLook::default()
    };
    // a viewframe's override wins over the layer
    let framed = thing_look(&d, a, Some(&frame)).unwrap();
    assert_eq!(framed.color.hex(), "#0000ff");
    assert_eq!(framed.opacity, 0.5);
    assert_eq!(framed.weight_mm, 0.9);
    // the thing's own look wins over both
    d.edit(vec![Action::Set {
        id: a,
        field: Field::FeatureColor,
        value: Value::Text("#ff0000".into()),
    }])
    .unwrap();
    assert_eq!(thing_look(&d, a, None).unwrap().color.hex(), "#ff0000");
    let both = thing_look(&d, a, Some(&frame)).unwrap();
    assert_eq!(both.color.hex(), "#ff0000");
    assert_eq!(
        both.opacity, 0.5,
        "parts the thing leaves By Kind follow the frame"
    );
    assert_eq!(both.weight_mm, 0.9, "and the layer under it");
}

#[test]
fn a_default_layers_look_equals_the_kind_look_of_before() {
    let mut d = Document::new(ActorId(1));
    let w = feature(&mut d, "w", "wall");
    let s = feature(&mut d, "s", "sym-stalagmite");
    feature(&mut d, "u", "made-up-kind");
    d.edit(cave_draw::map_style::apply_preset(&d, "Field sketch").unwrap())
        .unwrap();
    run(&mut d, |d| {
        set_look(d, default_layer_id("wall"), "weight", "0.8")
    });
    let o = cave_draw::map_style(&d);
    // every default layer's look is its kind's look as resolved before layers, with the parts set on that layer over
    // it (only Plan › Wall's weight here: Profile › Wall and Sections › Wall keep the kind's)
    let mut wall_look = kind_look(&o, "wall");
    wall_look.weight_mm = 0.8;
    for l in layer_looks(&d).iter().filter(|l| !l.own) {
        let k = l.kind.as_deref().unwrap();
        assert_eq!(
            Some(l.look.clone()),
            layer_look(&d, l.id),
            "{k}: the list and the looks agree"
        );
        if k == "wall" {
            assert_eq!(l.look, wall_look, "{k}");
        } else if let Some(base) = cave_style::PALETTE
            .iter()
            .find(|p| p.key == cave_layers::split_kind(k).1)
        {
            assert_eq!(l.look, kind_look(&o, base.key), "{k}");
        }
    }
    assert_eq!(look_of_layer(&d, default_layer_id("wall")).weight_mm, 0.8);
    // a thing on its default layer looks as its kind does with its layer's parts over it, a point symbol as its own
    // palette entry
    assert_eq!(thing_look(&d, w, None).unwrap(), wall_look);
    assert_eq!(
        thing_look(&d, s, None).unwrap(),
        kind_look(&o, "sym-stalagmite")
    );
    // a kind the catalogue does not know still has a default layer with a look
    assert!(
        layer_looks(&d)
            .iter()
            .any(|l| l.kind.as_deref() == Some("made-up-kind"))
    );
    // media layers have no look
    assert!(
        !layer_looks(&d)
            .iter()
            .any(|l| l.kind.as_deref() == Some("photo"))
    );
}

#[test]
fn a_moved_line_reports_its_layer_and_moving_back_clears_it() {
    let mut d = Document::new(ActorId(1));
    let a = feature(&mut d, "a", "wall");
    assert_eq!(own_layer(&d, a), None);
    let l = Id::from_name("upper");
    run(&mut d, |d| new_from(d, &[a], "Upper", l));
    assert_eq!(own_layer(&d, a), Some(l));
    run(&mut d, |d| move_to(d, &[a], default_layer_id("wall")));
    assert_eq!(own_layer(&d, a), None);
    // an own layer with nothing on it still has its look listed
    assert!(layer_looks(&d).iter().any(|x| x.id == l && x.own));
}

#[test]
fn auto_puts_a_default_layers_part_back_to_the_preset() {
    let mut d = Document::new(ActorId(1));
    let a = feature(&mut d, "a", "wall");
    let walls = default_layer_id("wall");
    let preset = thing_look(&d, a, None).unwrap().color.hex();
    run(&mut d, |d| set_look(d, walls, "color", "#123456"));
    assert_eq!(thing_look(&d, a, None).unwrap().color.hex(), "#123456");
    run(&mut d, |d| set_look(d, walls, "color", ""));
    assert_eq!(thing_look(&d, a, None).unwrap().color.hex(), preset);
    assert!(
        set_look(&d, walls, "color", "").unwrap().is_empty(),
        "already following: nothing"
    );
    assert_eq!(set_look(&d, walls, "nope", ""), Err(LayerError::BadLook));
}

#[test]
fn rows_list_the_kinds_on_each_layer() {
    let mut d = Document::new(ActorId(1));
    let (a, _) = (feature(&mut d, "a", "wall"), feature(&mut d, "b", "ledge"));
    let t = feature(&mut d, "t", "text");
    let l = Id::from_name("mixed");
    run(&mut d, |d| new_from(d, &[a], "Mixed", l));
    run(&mut d, |d| move_to(d, &[t], l));
    let rows = list(&d);
    let own = rows.iter().find(|r| r.id == l).unwrap();
    assert_eq!(own.kinds, vec!["text".to_string(), "wall".to_string()]);
    let ledge = rows
        .iter()
        .find(|r| r.id == default_layer_id("ledge"))
        .unwrap();
    assert_eq!(ledge.kinds, vec!["ledge".to_string()]);
}

#[test]
fn use_for_layer_refuses_in_words() {
    let d = Document::new(ActorId(1));
    let e = item_look_to_layer(&d, Id::from_name("nothing")).unwrap_err();
    assert_eq!(e, LayerError::NoLayer);
    assert_eq!(e.to_string(), "This is on no layer.");
    assert_eq!(
        LayerError::FollowsLayer.to_string(),
        "This one already follows its layer."
    );
}
