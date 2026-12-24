//! Undo keeps the catalogue's defaults: settings at derived ids (a default layer, a default group, a default layer's
//! membership of its catalogue group, a trip on a layer) are only ever set, so undoing the first change to one is a
//! plain set back, never a removal that hides the group or what others set since. A layer of your own keeps each look
//! part in its own field, so two devices changing two parts at once keep both.

use cave_doc::{Action, ActorId, Document, Edit, Field, Kind, Value};
use cave_id::Id;
use cave_layers::*;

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

fn cave() -> Document {
    let mut d = Document::new(ActorId(1));
    feature(&mut d, "w", "wall");
    feature(&mut d, "l", "ledge");
    d.take_outbox();
    d
}

fn device(base: &Document, actor: u64) -> Document {
    let mut d = base.clone();
    d.set_actor(ActorId(actor));
    d
}

fn run(d: &mut Document, f: impl FnOnce(&Document) -> Result<Vec<Action>, LayerError>) -> Edit {
    let actions = f(d).unwrap();
    assert!(!actions.is_empty(), "the edit changes something");
    d.edit(actions).unwrap()
}

fn undo(d: &mut Document, e: Edit) {
    d.edit(e.inverse).unwrap();
}

fn exchange(a: &mut Document, b: &mut Document) {
    let (to_b, to_a) = (a.take_outbox(), b.take_outbox());
    for op in &to_b {
        b.apply(op).unwrap();
    }
    for op in &to_a {
        a.apply(op).unwrap();
    }
}

fn wall() -> Id {
    default_layer_id("wall")
}

fn row(d: &Document, layer: Id) -> LayerRow {
    list(d).into_iter().find(|r| r.id == layer).unwrap()
}

#[test]
fn undoing_the_delete_of_a_default_top_group_brings_it_and_its_sub_groups_back() {
    let mut d = cave();
    let before = groups(&d);
    assert_eq!(
        before.len(),
        26,
        "the catalogue's groups: Plan, Profile and Sections with seven each, Control, Scans & media"
    );
    let plan = group_id("Plan");
    let passage = default_group_id(&["Plan", "Passage"]);
    let e = run(&mut d, |d| delete_group(d, plan));
    let gone = groups(&d);
    assert!(gone.iter().all(|g| g.id != plan));
    assert_eq!(
        gone.iter().find(|g| g.id == passage).unwrap().parent,
        None,
        "its sub-groups read as top-level"
    );
    undo(&mut d, e);
    assert_eq!(groups(&d), before);
    assert_eq!(
        groups(&d).iter().find(|g| g.id == passage).unwrap().parent,
        Some(plan)
    );
    assert_eq!(layer_groups(&d, wall()), vec![passage]);
}

#[test]
fn undoing_the_rename_of_a_default_group_keeps_the_group_with_its_name() {
    let mut d = cave();
    let before = groups(&d);
    let plan = group_id("Plan");
    let e = run(&mut d, |d| rename_group(d, plan, "Drawn"));
    assert_eq!(
        groups(&d).iter().find(|g| g.id == plan).unwrap().name,
        "Drawn"
    );
    undo(&mut d, e);
    assert_eq!(groups(&d), before);
}

#[test]
fn undoing_unfile_of_a_default_layer_from_its_catalogue_group_files_it_again() {
    let mut d = cave();
    let passage = default_group_id(&["Plan", "Passage"]);
    let e = run(&mut d, |d| unfile(d, wall(), passage));
    assert!(layer_groups(&d, wall()).is_empty());
    undo(&mut d, e);
    assert_eq!(layer_groups(&d, wall()), vec![passage]);
    // and filing it back after an unfile, then undoing that, takes it out again
    run(&mut d, |d| unfile(d, wall(), passage));
    let e = run(&mut d, |d| file(d, wall(), passage));
    assert_eq!(layer_groups(&d, wall()), vec![passage]);
    undo(&mut d, e);
    assert!(layer_groups(&d, wall()).is_empty());
}

#[test]
fn undoing_filing_in_an_own_group_takes_it_out() {
    let mut d = cave();
    let g = Id::from_name("mine");
    run(&mut d, |d| new_group(d, "Mine", None, g));
    let e = run(&mut d, |d| file(d, wall(), g));
    assert!(layer_groups(&d, wall()).contains(&g));
    undo(&mut d, e);
    assert!(!layer_groups(&d, wall()).contains(&g));
}

#[test]
fn undoing_the_first_change_to_a_default_layer_keeps_what_another_device_set_since() {
    let base = cave();
    let (mut a, mut b) = (device(&base, 2), device(&base, 3));
    let hide = run(&mut a, |d| set_show(d, wall(), false));
    run(&mut b, |d| set_lock(d, wall(), true));
    exchange(&mut a, &mut b);
    undo(&mut a, hide);
    exchange(&mut a, &mut b);
    assert_eq!(a, b);
    let r = row(&a, wall());
    assert!(r.show, "the hide is undone");
    assert!(r.lock, "the other device's lock remains");
}

#[test]
fn undoing_the_first_switch_of_a_trip_on_a_layer_keeps_what_another_device_switched() {
    let mut base = cave();
    let t = Id::from_name("trip");
    base.edit(vec![Action::Create {
        id: t,
        kind: Kind::Trip,
    }])
    .unwrap();
    let w = Id::from_name("w");
    base.edit(vec![Action::Set {
        id: w,
        field: Field::FeatureTrip,
        value: Value::Ref(Some(t)),
    }])
    .unwrap();
    base.take_outbox();
    let (mut a, mut b) = (device(&base, 2), device(&base, 3));
    let hide = run(&mut a, |d| set_trip_layer_show(d, t, wall(), false));
    run(&mut b, |d| set_trip_layer_lock(d, t, wall(), true));
    exchange(&mut a, &mut b);
    undo(&mut a, hide);
    exchange(&mut a, &mut b);
    assert_eq!(a, b);
    assert!(shows(&a, w));
    assert!(locked(&a, w));
}

#[test]
fn two_devices_changing_two_look_parts_of_an_own_layer_keep_both() {
    let mut base = cave();
    let l = Id::from_name("own");
    run(&mut base, |d| new_from(d, &[Id::from_name("w")], "Own", l));
    base.take_outbox();
    let (mut a, mut b) = (device(&base, 2), device(&base, 3));
    run(&mut a, |d| set_look(d, l, "font", "serif"));
    run(&mut b, |d| set_look(d, l, "size", "14"));
    exchange(&mut a, &mut b);
    assert_eq!(a, b);
    let look = row(&a, l).look.unwrap();
    assert_eq!(look.font.name(), "serif");
    assert_eq!(look.size_pt, 14.0);
}

#[test]
fn a_look_part_of_an_own_layer_can_be_cleared() {
    let mut d = cave();
    let l = Id::from_name("own");
    run(&mut d, |d| new_from(d, &[Id::from_name("w")], "Own", l));
    run(&mut d, |d| set_look(d, l, "size", "20"));
    run(&mut d, |d| set_look(d, l, "italic", "on"));
    assert_eq!(row(&d, l).look.unwrap().size_pt, 20.0);
    run(&mut d, |d| set_look(d, l, "size", ""));
    run(&mut d, |d| set_look(d, l, "italic", " "));
    let e = d.entity(l).unwrap();
    assert_eq!(e.number(Field::LayerSize), None);
    assert_eq!(e.text(Field::LayerItalic), "");
    assert_ne!(
        row(&d, l).look.unwrap().size_pt,
        20.0,
        "back to the plain look"
    );
    assert!(set_look(&d, l, "size", "").unwrap().is_empty());
    assert_eq!(set_look(&d, l, "bogus", ""), Err(LayerError::BadLook));
    assert_eq!(set_look(&d, l, "size", "huge"), Err(LayerError::BadLook));
}

#[test]
fn moving_back_to_the_default_clears_a_layer_of_your_own_since_deleted() {
    let mut d = cave();
    let w = Id::from_name("w");
    let l = Id::from_name("own");
    run(&mut d, |d| new_from(d, &[w], "Own", l));
    // the layer goes, on another device, without the thing's field being cleared here
    d.edit(vec![Action::Remove {
        id: l,
        kind: Kind::Layer,
    }])
    .unwrap();
    assert_eq!(effective_layer(&d, w), Some(wall()));
    run(&mut d, |d| move_to(d, &[w, w], wall()));
    assert_eq!(d.entity(w).unwrap().reference(Field::FeatureLayer), None);
    assert!(move_to(&d, &[w], wall()).unwrap().is_empty());
}

#[test]
fn trip_layers_all_matches_trip_layers() {
    let mut d = cave();
    let t = Id::from_name("trip");
    d.edit(vec![
        Action::Create {
            id: t,
            kind: Kind::Trip,
        },
        Action::Set {
            id: Id::from_name("w"),
            field: Field::FeatureTrip,
            value: Value::Ref(Some(t)),
        },
        Action::Set {
            id: Id::from_name("l"),
            field: Field::FeatureTrip,
            value: Value::Ref(Some(t)),
        },
    ])
    .unwrap();
    let all = trip_layers_all(&d);
    assert_eq!(all.get(&t).cloned().unwrap(), trip_layers(&d, t));
    assert_eq!(trip_layers(&d, t).len(), 2);
}
