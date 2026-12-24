//! Layer edits merge like every other edit: two devices toggling different layers keep both, filing the same layer in
//! the same group is one entry, the same default layer's first setting on two devices is one entity, saved states
//! from both devices are both kept, and an isolate on one device with a toggle on the other gives the same cave on both
//! whichever way the ops travel. A layer is listed only while something is on it, and comes back with its settings
//! when an undo brings the thing back.

use cave_doc::{Action, ActorId, Document, Field, Kind, Value};
use cave_id::Id;
use cave_layers::*;

fn cave() -> Document {
    let mut d = Document::new(ActorId(1));
    for (name, ty) in [("w", "wall"), ("l", "ledge"), ("p", "pit")] {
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
        ])
        .unwrap();
    }
    d.take_outbox();
    d
}

fn device(base: &Document, actor: u64) -> Document {
    let mut d = base.clone();
    d.set_actor(ActorId(actor));
    d
}

fn run(d: &mut Document, f: impl FnOnce(&Document) -> Result<Vec<Action>, LayerError>) {
    let actions = f(d).unwrap();
    if !actions.is_empty() {
        d.edit(actions).unwrap();
    }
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

fn layer(k: &str) -> Id {
    default_layer_id(k)
}

fn shown(d: &Document, l: Id) -> bool {
    list(d).into_iter().find(|r| r.id == l).unwrap().show
}

#[test]
fn two_devices_toggling_different_layers_keep_both() {
    let base = cave();
    let (mut a, mut b) = (device(&base, 2), device(&base, 3));
    run(&mut a, |d| set_show(d, layer("wall"), false));
    run(&mut b, |d| set_lock(d, layer("ledge"), true));
    run(&mut b, |d| set_plot(d, layer("wall"), false));
    exchange(&mut a, &mut b);
    assert_eq!(a, b);
    assert_eq!(list(&a), list(&b));
    let w = list(&a)
        .into_iter()
        .find(|r| r.id == layer("wall"))
        .unwrap();
    assert!(!w.show && !w.plot);
    assert!(
        list(&a)
            .into_iter()
            .find(|r| r.id == layer("ledge"))
            .unwrap()
            .lock
    );
}

#[test]
fn the_same_default_layers_first_setting_on_two_devices_is_one_entity() {
    let base = cave();
    let (mut a, mut b) = (device(&base, 2), device(&base, 3));
    run(&mut a, |d| set_show(d, layer("wall"), false));
    run(&mut b, |d| set_name(d, layer("wall"), "Rock"));
    exchange(&mut a, &mut b);
    assert_eq!(a, b);
    // set at the derived id, never created: one stored entity, not live
    assert!(a.ids_of(Kind::Layer).is_empty());
    assert!(a.any_entity(layer("wall")).is_some());
    let w = list(&a)
        .into_iter()
        .find(|r| r.id == layer("wall"))
        .unwrap();
    assert!(!w.show);
    assert_eq!(w.name, "Rock");
}

#[test]
fn filing_the_same_layer_in_a_group_on_two_devices_is_one_entry() {
    let mut base = cave();
    let g = Id::from_name("group");
    run(&mut base, |d| new_group(d, "Mine", None, g));
    base.take_outbox();
    let (mut a, mut b) = (device(&base, 2), device(&base, 3));
    run(&mut a, |d| file(d, layer("wall"), g));
    run(&mut b, |d| file(d, layer("wall"), g));
    exchange(&mut a, &mut b);
    assert_eq!(a, b);
    assert_eq!(
        a.ids_of(Kind::LayerGroupMember),
        vec![group_member_id(g, layer("wall"))]
    );
    let w = list(&a)
        .into_iter()
        .find(|r| r.id == layer("wall"))
        .unwrap();
    assert!(w.groups.contains(&g));
}

#[test]
fn states_saved_on_two_devices_are_both_kept() {
    let base = cave();
    let (mut a, mut b) = (device(&base, 2), device(&base, 3));
    run(&mut a, |d| set_show(d, layer("pit"), false));
    run(&mut a, |d| save_state(d, "No pits", Id::from_name("sa")));
    run(&mut b, |d| save_state(d, "Everything", Id::from_name("sb")));
    exchange(&mut a, &mut b);
    assert_eq!(a, b);
    let mut names: Vec<String> = states(&a).into_iter().map(|s| s.name).collect();
    names.sort();
    assert_eq!(names, vec!["Everything", "No pits"]);
    // applying either on either device gives the same
    run(&mut a, |d| apply_state(d, Id::from_name("sb")));
    run(&mut b, |d| apply_state(d, Id::from_name("sb")));
    exchange(&mut a, &mut b);
    assert_eq!(a, b);
    assert!(shown(&a, layer("pit")));
}

/// Device A isolates Walls (Ledge and Pits hidden, their old switches kept in `layers.isolate`) while device B, not
/// yet knowing, hides Walls. After the exchange both hold the same cave: Walls hidden (B's switch, the only write to
/// it), Ledge and Pits hidden by the isolate. Unisolate then puts back what A saw before the isolate, so Walls is shown
/// again: B's hide, made while the isolate was on, is undone with it (as in the old app).
#[test]
fn an_isolate_on_one_device_and_a_toggle_on_the_other_converge() {
    let base = cave();
    let (mut a, mut b) = (device(&base, 2), device(&base, 3));
    run(&mut a, |d| isolate(d, &[layer("wall")]));
    run(&mut b, |d| set_show(d, layer("wall"), false));
    exchange(&mut a, &mut b);
    assert_eq!(a, b);
    assert!(!shown(&a, layer("wall")));
    assert!(!shown(&a, layer("ledge")));
    assert!(!shown(&a, layer("pit")));
    assert_eq!(isolated(&a), vec![layer("wall")]);
    run(&mut b, unisolate);
    exchange(&mut a, &mut b);
    assert_eq!(a, b);
    assert!(shown(&a, layer("wall")) && shown(&a, layer("ledge")) && shown(&a, layer("pit")));
    assert!(isolated(&a).is_empty());
}

#[test]
fn a_layer_is_listed_only_while_used_and_an_undo_brings_it_back_with_its_settings() {
    let mut d = Document::new(ActorId(1));
    let f = Id::from_name("f");
    d.edit(vec![
        Action::Create {
            id: f,
            kind: Kind::Feature,
        },
        Action::Set {
            id: f,
            field: Field::FeatureType,
            value: Value::Text("flowline".into()),
        },
    ])
    .unwrap();
    let l = layer("flowline");
    assert!(list(&d).iter().any(|r| r.id == l));
    run(&mut d, |d| set_show(d, l, false));
    run(&mut d, |d| set_name(d, l, "Streams"));
    let gone = d
        .edit(vec![Action::Remove {
            id: f,
            kind: Kind::Feature,
        }])
        .unwrap();
    assert!(list(&d).iter().all(|r| r.id != l));
    d.edit(gone.inverse).unwrap();
    let r = list(&d).into_iter().find(|r| r.id == l).unwrap();
    assert!(!r.show);
    assert_eq!(r.name, "Streams");
    assert_eq!(r.count, 1);
}

#[test]
fn moving_things_and_deleting_the_layer_on_two_devices_converge() {
    let mut base = cave();
    let own = Id::from_name("own");
    run(&mut base, |d| {
        new_from(d, &[Id::from_name("w")], "Own", own)
    });
    base.take_outbox();
    let (mut a, mut b) = (device(&base, 2), device(&base, 3));
    run(&mut a, |d| move_to(d, &[Id::from_name("l")], own));
    run(&mut b, |d| delete_own(d, own));
    exchange(&mut a, &mut b);
    assert_eq!(a, b);
    // the layer is gone, so the ledge A moved onto it falls back to its own default layer
    assert_eq!(
        effective_layer(&a, Id::from_name("l")),
        Some(layer("ledge"))
    );
    assert_eq!(effective_layer(&a, Id::from_name("w")), Some(layer("wall")));
}

#[test]
fn any_switch_set_counts_a_show_switch_set_once_even_when_put_back() {
    let mut d = cave();
    assert!(!any_switch_set(&d));
    run(&mut d, |d| set_lock(d, layer("wall"), true));
    assert!(!any_switch_set(&d), "Lock is not Show");
    run(&mut d, |d| set_show(d, layer("wall"), false));
    assert!(any_switch_set(&d));
    run(&mut d, |d| set_show(d, layer("wall"), true));
    assert!(any_switch_set(&d), "shown again still counts");
    // a trip's Show counts too
    let mut e = cave();
    let trip = Id::from_name("t");
    e.edit(vec![Action::Create {
        id: trip,
        kind: Kind::Trip,
    }])
    .unwrap();
    assert!(!any_switch_set(&e));
    run(&mut e, |d| set_trip_show(d, trip, false));
    assert!(any_switch_set(&e));
}
