//! The layer list and every layer edit on one device: what is listed, how Show / Lock / Plot / names / looks are kept
//! for default layers and layers of your own, New layer from picked, moving things, groups, states, isolate and trips.

use cave_doc::{Action, ActorId, Document, Field, Kind, Value};
use cave_id::Id;
use cave_layers::*;

fn create(id: Id, kind: Kind) -> Action {
    Action::Create { id, kind }
}

fn set(id: Id, field: Field, value: Value) -> Action {
    Action::Set { id, field, value }
}

fn run(d: &mut Document, f: impl FnOnce(&Document) -> Result<Vec<Action>, LayerError>) {
    let actions = f(d).unwrap();
    if !actions.is_empty() {
        d.edit(actions).unwrap();
    }
}

fn feature(d: &mut Document, name: &str, ty: &str) -> Id {
    let id = Id::from_name(name);
    d.edit(vec![
        create(id, Kind::Feature),
        set(id, Field::FeatureType, Value::Text(ty.into())),
        set(id, Field::FeatureView, Value::Text("map".into())),
    ])
    .unwrap();
    id
}

fn trip(d: &mut Document, name: &str) -> Id {
    let id = Id::from_name(name);
    d.edit(vec![
        create(id, Kind::Trip),
        set(id, Field::TripName, Value::Text(name.into())),
    ])
    .unwrap();
    id
}

fn row(d: &Document, layer: Id) -> Option<LayerRow> {
    list(d).into_iter().find(|r| r.id == layer)
}

fn wall() -> Id {
    default_layer_id("wall")
}

// ---------------------------------------------------------------- listing

#[test]
fn a_layer_is_listed_only_while_something_is_on_it() {
    let mut d = Document::new(ActorId(1));
    assert!(list(&d).is_empty());
    let f = feature(&mut d, "w1", "wall");
    feature(&mut d, "w2", "wall");
    feature(&mut d, "l1", "ledge");
    let rows = list(&d);
    assert_eq!(rows.len(), 2);
    let w = row(&d, wall()).unwrap();
    assert_eq!(w.count, 2);
    assert_eq!(w.name, kind("wall").unwrap().name);
    assert_eq!(w.kind.as_deref(), Some("wall"));
    assert!(!w.own && w.show && !w.lock && w.plot);
    assert!(w.look.is_some());
    // catalogue order: wall before ledge
    assert_eq!(rows[0].id, wall());
    d.edit(vec![Action::Remove {
        id: f,
        kind: Kind::Feature,
    }])
    .unwrap();
    assert_eq!(row(&d, wall()).unwrap().count, 1);
}

#[test]
fn a_default_layer_takes_its_catalogue_name_and_an_unknown_kind_its_key() {
    let mut d = Document::new(ActorId(1));
    feature(&mut d, "x", "my-odd-type");
    feature(&mut d, "l", "ledge");
    let odd = row(&d, default_layer_id("my-odd-type")).unwrap();
    assert_eq!(odd.name, "my-odd-type");
    assert_eq!(
        row(&d, default_layer_id("ledge")).unwrap().name,
        kind("ledge").unwrap().name
    );
}

#[test]
fn survey_and_media_things_list_their_fixed_layers_and_media_has_no_look() {
    let mut d = Document::new(ActorId(1));
    let (st, p) = (Id::from_name("st"), Id::from_name("ph"));
    d.edit(vec![
        create(st, Kind::Station),
        create(p, Kind::Photo),
        set(p, Field::PhotoPath, Value::Text("images/a.jpg".into())),
    ])
    .unwrap();
    let s = row(&d, default_layer_id("station")).unwrap();
    assert!(s.look.is_some());
    let ph = row(&d, default_layer_id("photo")).unwrap();
    assert!(ph.look.is_none());
}

#[test]
fn a_default_layers_look_is_its_own_over_the_caves_map_style() {
    let mut d = Document::new(ActorId(1));
    feature(&mut d, "w", "wall");
    // the kind's Map Style is the shared base
    let blue = cave_draw::map_style::set_kind_look(&d, "wall", "color", "#0000ff").unwrap();
    d.edit(blue).unwrap();
    assert_eq!(
        row(&d, wall()).unwrap().look.unwrap().color.hex(),
        "#0000ff"
    );
    run(&mut d, |d| set_look(d, wall(), "color", "#ff0000"));
    assert_eq!(
        row(&d, wall()).unwrap().look.unwrap().color.hex(),
        "#ff0000"
    );
    // stored on the layer (set at its id, never created), the shared Map Style left as it was
    assert_eq!(
        cave_draw::map_style(&d).kinds["wall"].color.unwrap().hex(),
        "#0000ff"
    );
    assert!(d.entity(wall()).is_none());
    assert_eq!(
        d.any_entity(wall()).unwrap().text(Field::LayerColor),
        "#ff0000"
    );
    // unchanged: nothing to do
    assert!(set_look(&d, wall(), "color", "#FF0000").unwrap().is_empty());
    // cleared, it follows the shared base again
    run(&mut d, |d| set_look(d, wall(), "color", ""));
    assert_eq!(
        row(&d, wall()).unwrap().look.unwrap().color.hex(),
        "#0000ff"
    );
    // a survey layer (one shared set) keeps its look in its kind's Map Style
    let c = default_layer_id("centerline");
    let shot = Id::from_name("shot");
    d.edit(vec![create(shot, Kind::Shot)]).unwrap();
    run(&mut d, |d| set_look(d, c, "color", "#00ff00"));
    assert_eq!(
        cave_draw::map_style(&d).kinds["centerline"]
            .color
            .unwrap()
            .hex(),
        "#00ff00"
    );
}

// ---------------------------------------------------------------- show, lock, plot, name, note

#[test]
fn the_first_setting_of_a_default_layer_is_a_set_at_its_id_and_unchanged_is_empty() {
    let mut d = Document::new(ActorId(1));
    feature(&mut d, "w", "wall");
    assert!(set_show(&d, wall(), true).unwrap().is_empty());
    let a = set_show(&d, wall(), false).unwrap();
    // only set, never created: an undo of it is a plain set back
    assert!(a.iter().all(|x| matches!(x, Action::Set { .. })));
    d.edit(a).unwrap();
    assert!(!row(&d, wall()).unwrap().show);
    assert!(set_show(&d, wall(), false).unwrap().is_empty());
    run(&mut d, |d| set_lock(d, wall(), true));
    run(&mut d, |d| set_plot(d, wall(), false));
    let r = row(&d, wall()).unwrap();
    assert!(r.lock && !r.plot && !r.show && !r.own);
}

#[test]
fn a_default_layer_may_be_renamed_and_keeps_its_kind() {
    let mut d = Document::new(ActorId(1));
    feature(&mut d, "w", "wall");
    assert_eq!(set_name(&d, wall(), "  "), Err(LayerError::EmptyName));
    run(&mut d, |d| set_name(d, wall(), "Rock walls"));
    let r = row(&d, wall()).unwrap();
    assert_eq!(r.name, "Rock walls");
    assert_eq!(r.kind.as_deref(), Some("wall"));
    run(&mut d, |d| set_note(d, wall(), "drawn on trip 3"));
    assert_eq!(row(&d, wall()).unwrap().note, "drawn on trip 3");
    // back to the catalogue name follows the catalogue again
    let name = kind("wall").unwrap().name;
    run(&mut d, |d| set_name(d, wall(), &name));
    assert_eq!(d.any_entity(wall()).unwrap().text(Field::LayerName), "");
}

#[test]
fn a_layer_that_does_not_exist_is_refused() {
    let d = Document::new(ActorId(1));
    let junk = Id::from_name("junk");
    assert_eq!(set_show(&d, junk, false), Err(LayerError::NoSuchLayer));
    assert_eq!(
        set_look(&d, junk, "color", "#000000"),
        Err(LayerError::NoSuchLayer)
    );
}

#[test]
fn a_media_layer_has_no_look_and_a_bad_value_is_refused() {
    let mut d = Document::new(ActorId(1));
    feature(&mut d, "w", "wall");
    assert_eq!(
        set_look(&d, default_layer_id("photo"), "color", "#000000"),
        Err(LayerError::NoLook)
    );
    assert_eq!(
        set_look(&d, wall(), "color", "blue-ish"),
        Err(LayerError::BadLook)
    );
    assert_eq!(
        set_look(&d, wall(), "sparkle", "1"),
        Err(LayerError::BadLook)
    );
}

// ---------------------------------------------------------------- own layers

#[test]
fn new_layer_from_picked_copies_the_look_and_moves_the_things() {
    let mut d = Document::new(ActorId(1));
    let (a, b) = (feature(&mut d, "w1", "wall"), feature(&mut d, "w2", "wall"));
    let other = feature(&mut d, "w3", "wall");
    run(&mut d, |d| set_look(d, wall(), "color", "#123456"));
    run(&mut d, |d| set_look(d, wall(), "font", "serif"));
    let l = Id::from_name("upper");
    run(&mut d, |d| new_from(d, &[a, b], "Upper walls", l));
    assert_eq!(effective_layer(&d, a), Some(l));
    assert_eq!(effective_layer(&d, b), Some(l));
    assert_eq!(effective_layer(&d, other), Some(wall()));
    let r = row(&d, l).unwrap();
    assert!(r.own);
    assert_eq!(r.kind, None);
    assert_eq!(r.count, 2);
    assert_eq!(r.name, "Upper walls");
    let look = r.look.unwrap();
    assert_eq!(look.color.hex(), "#123456");
    assert_eq!(look.font.name(), "serif");
    assert!(d.entity(l).unwrap().flag(Field::LayerOwn));
}

#[test]
fn new_layer_from_picked_refuses_an_empty_pick_unmovable_things_a_blank_name_and_a_taken_id() {
    let mut d = Document::new(ActorId(1));
    let w = feature(&mut d, "w", "wall");
    let st = Id::from_name("st");
    d.edit(vec![create(st, Kind::Station)]).unwrap();
    let l = Id::from_name("new");
    assert_eq!(new_from(&d, &[], "A", l), Err(LayerError::NothingPicked));
    assert_eq!(
        new_from(&d, &[w, st], "A", l),
        Err(LayerError::NotMovable(st))
    );
    assert_eq!(new_from(&d, &[w], " ", l), Err(LayerError::EmptyName));
    assert_eq!(new_from(&d, &[w], "A", w), Err(LayerError::IdTaken));
}

#[test]
fn an_own_layers_look_is_kept_on_its_entity() {
    let mut d = Document::new(ActorId(1));
    let w = feature(&mut d, "w", "wall");
    let l = Id::from_name("own");
    run(&mut d, |d| new_from(d, &[w], "Own", l));
    run(&mut d, |d| set_look(d, l, "color", "#00ff00"));
    run(&mut d, |d| set_look(d, l, "weight", "0.7"));
    run(&mut d, |d| set_look(d, l, "linetype", "dashed"));
    run(&mut d, |d| set_look(d, l, "opacity", "0.5"));
    run(&mut d, |d| set_look(d, l, "mask", "on"));
    run(&mut d, |d| set_look(d, l, "taper", "2"));
    let e = d.entity(l).unwrap();
    assert_eq!(e.text(Field::LayerColor), "#00ff00");
    assert_eq!(e.number(Field::LayerWeight), Some(0.7));
    assert_eq!(e.text(Field::LayerLinetype), "dashed");
    assert_eq!(e.number(Field::LayerOpacity), Some(0.5));
    assert_eq!(e.text(Field::LayerMask), "1");
    assert_eq!(e.number(Field::LayerTaper), Some(2.0));
    assert!(
        e.map(Field::LayerLook).is_empty(),
        "the old map is never written"
    );
    let look = row(&d, l).unwrap().look.unwrap();
    assert_eq!(look.color.hex(), "#00ff00");
    assert!(look.mask);
    assert!(set_look(&d, l, "weight", "0.7").unwrap().is_empty());
    // the wall kind's Map Style is untouched
    assert!(!cave_draw::map_style(&d).kinds.contains_key("wall"));
}

#[test]
fn moving_things_goes_only_to_movable_things_and_back_clears_the_field() {
    let mut d = Document::new(ActorId(1));
    let w = feature(&mut d, "w", "wall");
    let w2 = feature(&mut d, "w2", "wall");
    let l = Id::from_name("own");
    run(&mut d, |d| new_from(d, &[w], "Own", l));
    run(&mut d, |d| move_to(d, &[w2], l));
    assert_eq!(effective_layer(&d, w2), Some(l));
    assert!(move_to(&d, &[w2], l).unwrap().is_empty());
    run(&mut d, |d| move_to(d, &[w2], wall()));
    assert_eq!(d.entity(w2).unwrap().reference(Field::FeatureLayer), None);
    assert_eq!(effective_layer(&d, w2), Some(wall()));
    let leg = Id::from_name("leg");
    d.edit(vec![create(leg, Kind::Shot)]).unwrap();
    assert_eq!(move_to(&d, &[leg], l), Err(LayerError::NotMovable(leg)));
    // another kind's default layer is not a place for a wall
    assert_eq!(
        move_to(&d, &[w2], default_layer_id("ledge")),
        Err(LayerError::NotItsKind(w2))
    );
    // words and symbols move by their own fields
    let t = Id::from_name("t");
    d.edit(vec![create(t, Kind::Text)]).unwrap();
    run(&mut d, |d| move_to(d, &[t], l));
    assert_eq!(d.entity(t).unwrap().reference(Field::TextLayer), Some(l));
}

#[test]
fn deleting_an_own_layer_puts_its_things_back_and_a_default_layer_cannot_be_deleted() {
    let mut d = Document::new(ActorId(1));
    let w = feature(&mut d, "w", "wall");
    let l = Id::from_name("own");
    run(&mut d, |d| new_from(d, &[w], "Own", l));
    assert_eq!(delete_own(&d, wall()), Err(LayerError::NotOwn));
    run(&mut d, |d| delete_own(d, l));
    assert_eq!(effective_layer(&d, w), Some(wall()));
    assert_eq!(d.entity(w).unwrap().reference(Field::FeatureLayer), None);
    assert!(row(&d, l).is_none());
    assert_eq!(delete_own(&d, l), Err(LayerError::NoSuchLayer));
}

// ---------------------------------------------------------------- groups

#[test]
fn default_layers_are_in_their_catalogue_group() {
    let mut d = Document::new(ActorId(1));
    feature(&mut d, "w", "wall");
    let passage = default_group_id(&["Plan", "Passage"]);
    assert_eq!(passage, group_id("Plan › Passage"));
    assert_eq!(row(&d, wall()).unwrap().groups, vec![passage]);
    let gs = groups(&d);
    let p = gs.iter().find(|g| g.id == passage).unwrap();
    assert_eq!(p.name, "Passage");
    assert_eq!(p.parent, Some(group_id("Plan")));
    assert!(p.default);
    let plan = gs.iter().find(|g| g.id == group_id("Plan")).unwrap();
    assert_eq!(plan.parent, None);
}

#[test]
fn a_new_group_refuses_a_name_in_use_and_more_than_one_level() {
    let mut d = Document::new(ActorId(1));
    let g = Id::from_name("g");
    assert_eq!(
        new_group(&d, "passage", None, g),
        Err(LayerError::NameInUse)
    );
    assert_eq!(new_group(&d, "", None, g), Err(LayerError::EmptyName));
    run(&mut d, |d| new_group(d, "Survey notes", None, g));
    let child = Id::from_name("child");
    run(&mut d, |d| new_group(d, "Upper", Some(g), child));
    assert_eq!(
        new_group(&d, "Deeper", Some(child), Id::from_name("x")),
        Err(LayerError::TooDeep)
    );
    // a sub-group of a default top group is fine; of a default sub-group is not
    run(&mut d, |d| {
        new_group(d, "Mine", Some(group_id("Plan")), Id::from_name("m"))
    });
    assert_eq!(
        new_group(
            &d,
            "Deep",
            Some(default_group_id(&["Plan", "Passage"])),
            Id::from_name("y")
        ),
        Err(LayerError::TooDeep)
    );
    assert_eq!(
        new_group(&d, "Lost", Some(Id::from_name("nope")), Id::from_name("z")),
        Err(LayerError::NoSuchGroup)
    );
    assert_eq!(new_group(&d, "Again", None, g), Err(LayerError::IdTaken));
}

#[test]
fn filing_and_unfiling_a_layer_and_a_removed_default_pair_means_not_in_that_group() {
    let mut d = Document::new(ActorId(1));
    let w = feature(&mut d, "w", "wall");
    let g = Id::from_name("g");
    run(&mut d, |d| new_group(d, "Mine", None, g));
    run(&mut d, |d| file(d, wall(), g));
    let passage = default_group_id(&["Plan", "Passage"]);
    let mut got = row(&d, wall()).unwrap().groups;
    got.sort();
    let mut want = vec![passage, g];
    want.sort();
    assert_eq!(got, want);
    assert!(file(&d, wall(), g).unwrap().is_empty());
    assert!(d.entity(group_member_id(g, wall())).is_some());
    run(&mut d, |d| unfile(d, wall(), passage));
    assert_eq!(row(&d, wall()).unwrap().groups, vec![g]);
    assert!(
        d.any_entity(group_member_id(passage, wall()))
            .unwrap()
            .flag(Field::MemberOut)
    );
    assert!(unfile(&d, wall(), passage).unwrap().is_empty());
    run(&mut d, |d| file(d, wall(), passage));
    assert!(row(&d, wall()).unwrap().groups.contains(&passage));
    // an own layer is filed only where it is put
    let l = Id::from_name("own");
    run(&mut d, |d| new_from(d, &[w], "Own", l));
    assert!(row(&d, l).unwrap().groups.is_empty());
    assert_eq!(
        file(&d, l, Id::from_name("nope")),
        Err(LayerError::NoSuchGroup)
    );
}

#[test]
fn renaming_and_deleting_groups_and_children_move_up() {
    let mut d = Document::new(ActorId(1));
    feature(&mut d, "w", "wall");
    let plan = group_id("Plan");
    run(&mut d, |d| rename_group(d, plan, "Drawn"));
    assert_eq!(
        groups(&d).iter().find(|g| g.id == plan).unwrap().name,
        "Drawn"
    );
    assert!(d.any_entity(plan).is_some());
    assert_eq!(
        rename_group(&d, plan, "Control"),
        Err(LayerError::NameInUse)
    );
    // deleting a default top group moves its sub-groups up a level; the layers stay
    run(&mut d, |d| delete_group(d, plan));
    let gs = groups(&d);
    assert!(gs.iter().all(|g| g.id != plan));
    let passage = default_group_id(&["Plan", "Passage"]);
    assert_eq!(gs.iter().find(|g| g.id == passage).unwrap().parent, None);
    assert_eq!(row(&d, wall()).unwrap().groups, vec![passage]);
    // an own group with a child
    let (g, c) = (Id::from_name("g"), Id::from_name("c"));
    run(&mut d, |d| new_group(d, "Mine", None, g));
    run(&mut d, |d| new_group(d, "Child", Some(g), c));
    run(&mut d, |d| file(d, wall(), c));
    run(&mut d, |d| delete_group(d, g));
    let gs = groups(&d);
    assert_eq!(gs.iter().find(|x| x.id == c).unwrap().parent, None);
    assert!(row(&d, wall()).unwrap().groups.contains(&c));
    assert_eq!(delete_group(&d, g), Err(LayerError::NoSuchGroup));
}

// ---------------------------------------------------------------- states

#[test]
fn a_state_records_every_listed_layer_and_applies_only_what_it_holds() {
    let mut d = Document::new(ActorId(1));
    feature(&mut d, "w", "wall");
    feature(&mut d, "l", "ledge");
    run(&mut d, |d| set_look(d, wall(), "color", "#ff0000"));
    let s = Id::from_name("state");
    run(&mut d, |d| save_state(d, "Print", s));
    let recs = d.entity(s).unwrap().map(Field::StateRecords);
    assert_eq!(recs.len(), 2);
    let w = &recs[&wall().to_string()];
    assert_eq!(w.split(';').count(), 7);
    assert!(w.starts_with("1;0;1;#ff0000;"));
    // change things, apply, back as saved
    run(&mut d, |d| set_show(d, wall(), false));
    run(&mut d, |d| set_lock(d, default_layer_id("ledge"), true));
    run(&mut d, |d| set_look(d, wall(), "color", "#0000ff"));
    run(&mut d, |d| apply_state(d, s));
    let r = row(&d, wall()).unwrap();
    assert!(r.show);
    assert_eq!(r.look.unwrap().color.hex(), "#ff0000");
    assert!(!row(&d, default_layer_id("ledge")).unwrap().lock);
    assert!(apply_state(&d, s).unwrap().is_empty());
    // a record with empty fields touches nothing there
    let mut recs = d.entity(s).unwrap().map(Field::StateRecords);
    recs.insert(wall().to_string(), "0;;;;;;".into());
    d.edit(vec![set(s, Field::StateRecords, Value::Map(recs))])
        .unwrap();
    run(&mut d, |d| set_lock(d, wall(), true));
    run(&mut d, |d| apply_state(d, s));
    let r = row(&d, wall()).unwrap();
    assert!(!r.show && r.lock);
}

#[test]
fn states_are_renamed_deleted_and_listed() {
    let mut d = Document::new(ActorId(1));
    feature(&mut d, "w", "wall");
    let s = Id::from_name("state");
    assert_eq!(save_state(&d, " ", s), Err(LayerError::EmptyName));
    run(&mut d, |d| save_state(d, "Print", s));
    assert_eq!(
        save_state(&d, "print", Id::from_name("s2")),
        Err(LayerError::NameInUse)
    );
    run(&mut d, |d| rename_state(d, s, "Survey only"));
    assert_eq!(states(&d)[0].name, "Survey only");
    run(&mut d, |d| delete_state(d, s));
    assert!(states(&d).is_empty());
    assert_eq!(apply_state(&d, s), Err(LayerError::NoSuchState));
}

// ---------------------------------------------------------------- isolate

#[test]
fn isolate_hides_the_rest_and_unisolate_puts_back_exactly() {
    let mut d = Document::new(ActorId(1));
    feature(&mut d, "w", "wall");
    feature(&mut d, "l", "ledge");
    feature(&mut d, "p", "pit");
    let (ledge, pit) = (default_layer_id("ledge"), default_layer_id("pit"));
    run(&mut d, |d| set_show(d, pit, false));
    run(&mut d, |d| set_lock(d, ledge, true));
    let before: Vec<_> = list(&d).iter().map(|r| (r.id, r.show, r.lock)).collect();
    run(&mut d, |d| isolate(d, &[wall()]));
    assert_eq!(isolated(&d), vec![wall()]);
    assert!(cave_draw::blobs::get(&d, "layers.isolate").is_some());
    assert!(row(&d, wall()).unwrap().show);
    assert!(!row(&d, ledge).unwrap().show);
    assert!(!row(&d, pit).unwrap().show);
    run(&mut d, unisolate);
    let after: Vec<_> = list(&d).iter().map(|r| (r.id, r.show, r.lock)).collect();
    assert_eq!(before, after);
    assert!(cave_draw::blobs::get(&d, "layers.isolate").is_none());
    assert!(unisolate(&d).unwrap().is_empty());
}

#[test]
fn isolating_again_first_unisolates() {
    let mut d = Document::new(ActorId(1));
    feature(&mut d, "w", "wall");
    feature(&mut d, "l", "ledge");
    let ledge = default_layer_id("ledge");
    let before: Vec<_> = list(&d).iter().map(|r| (r.id, r.show, r.lock)).collect();
    run(&mut d, |d| isolate(d, &[wall()]));
    run(&mut d, |d| isolate(d, &[ledge]));
    assert!(!row(&d, wall()).unwrap().show);
    assert!(row(&d, ledge).unwrap().show);
    run(&mut d, unisolate);
    let after: Vec<_> = list(&d).iter().map(|r| (r.id, r.show, r.lock)).collect();
    assert_eq!(before, after);
    assert_eq!(isolate(&d, &[]), Err(LayerError::NothingPicked));
}

// ---------------------------------------------------------------- derived layers (drawings the survey makes)

fn derived_keys() -> Vec<String> {
    vec!["lrud".to_string(), "label".to_string()]
}

fn row_with(d: &Document, layer: Id) -> Option<LayerRow> {
    list_with(d, &derived_keys())
        .into_iter()
        .find(|r| r.id == layer)
}

#[test]
fn isolate_over_the_survey_drawings_hides_them_and_unisolate_puts_them_back() {
    let mut d = Document::new(ActorId(1));
    feature(&mut d, "w", "wall");
    let (lrud, label) = (default_layer_id("lrud"), default_layer_id("label"));
    run(&mut d, |d| set_lock(d, label, true));
    let derived = derived_keys();
    let before: Vec<_> = list_with(&d, &derived)
        .iter()
        .map(|r| (r.id, r.show, r.lock))
        .collect();
    assert!(before.iter().any(|r| r.0 == lrud) && before.iter().any(|r| r.0 == label));
    run(&mut d, |d| isolate_with(d, &[wall()], &derived));
    assert!(row_with(&d, wall()).unwrap().show);
    assert!(!row_with(&d, lrud).unwrap().show);
    assert!(!row_with(&d, label).unwrap().show);
    run(&mut d, unisolate);
    let after: Vec<_> = list_with(&d, &derived)
        .iter()
        .map(|r| (r.id, r.show, r.lock))
        .collect();
    assert_eq!(before, after);
    // isolating a survey drawing's own layer keeps it and hides the rest
    run(&mut d, |d| isolate_with(d, &[lrud], &derived));
    assert!(row_with(&d, lrud).unwrap().show);
    assert!(!row_with(&d, wall()).unwrap().show);
    run(&mut d, unisolate);
    assert!(row_with(&d, wall()).unwrap().show);
}

#[test]
fn a_state_records_the_survey_drawings_only_when_they_are_listed() {
    let mut d = Document::new(ActorId(1));
    feature(&mut d, "w", "wall");
    let lrud = default_layer_id("lrud");
    let (with, without) = (Id::from_name("with"), Id::from_name("without"));
    run(&mut d, |d| set_show(d, lrud, false));
    run(&mut d, |d| {
        save_state_with(d, "With", with, &derived_keys())
    });
    run(&mut d, |d| save_state(d, "Without", without));
    let records = |s: Id| d.entity(s).unwrap().map(Field::StateRecords).clone();
    assert!(records(with).contains_key(&lrud.to_string()));
    assert!(records(with).contains_key(&default_layer_id("label").to_string()));
    assert!(!records(without).contains_key(&lrud.to_string()));
    assert!(records(without).contains_key(&wall().to_string()));
    // the state puts the drawing's Show back
    run(&mut d, |d| set_show(d, lrud, true));
    run(&mut d, |d| apply_state(d, with));
    assert!(!row_with(&d, lrud).unwrap().show);
    run(&mut d, |d| set_show(d, lrud, true));
    run(&mut d, |d| apply_state(d, without));
    assert!(
        row_with(&d, lrud).unwrap().show,
        "a state without it leaves it"
    );
}

#[test]
fn a_state_naming_a_drawing_or_layer_that_is_gone_applies_the_rest_without_complaint() {
    let mut d = Document::new(ActorId(1));
    feature(&mut d, "w", "wall");
    let s = Id::from_name("state");
    run(&mut d, |d| set_show(d, wall(), false));
    run(&mut d, |d| save_state_with(d, "Print", s, &derived_keys()));
    // the cave no longer has LRUD or labels (nothing derived is listed), and the state also names a layer that is
    // no layer at all (a kind this version does not know, its things gone)
    let mut rec = d.entity(s).unwrap().map(Field::StateRecords).clone();
    rec.insert(
        default_layer_id("no-such-kind").to_string(),
        "0;1;0;;;;".into(),
    );
    rec.insert("not an id".into(), "0;0;0;;;;".into());
    d.edit(vec![set(s, Field::StateRecords, Value::Map(rec))])
        .unwrap();
    run(&mut d, |d| set_show(d, wall(), true));
    let actions = apply_state(&d, s).unwrap();
    d.edit(actions).unwrap();
    assert!(!row(&d, wall()).unwrap().show);
    assert!(target(&d, default_layer_id("no-such-kind")).is_none());
    assert!(
        list(&d)
            .iter()
            .all(|r| r.id != default_layer_id("no-such-kind"))
    );
}

// ---------------------------------------------------------------- trips

#[test]
fn trip_switches_and_trip_layer_switches_decide_what_shows() {
    let mut d = Document::new(ActorId(1));
    let t = trip(&mut d, "Trip 1");
    let w = feature(&mut d, "w", "wall");
    d.edit(vec![set(w, Field::FeatureTrip, Value::Ref(Some(t)))])
        .unwrap();
    let loose = feature(&mut d, "w2", "wall");
    assert!(shows(&d, w) && !locked(&d, w));
    run(&mut d, |d| set_trip_show(d, t, false));
    assert!(!shows(&d, w));
    assert!(shows(&d, loose));
    run(&mut d, |d| set_trip_show(d, t, true));
    assert!(set_trip_layer_show(&d, t, wall(), true).unwrap().is_empty());
    run(&mut d, |d| set_trip_layer_show(d, t, wall(), false));
    let tl = trip_layer_id(t, wall());
    let e = d.any_entity(tl).unwrap();
    assert_eq!(e.reference(Field::TripLayerTrip), Some(t));
    assert_eq!(e.reference(Field::TripLayerLayer), Some(wall()));
    assert!(!shows(&d, w) && shows(&d, loose));
    run(&mut d, |d| set_trip_layer_lock(d, t, wall(), true));
    assert!(locked(&d, w) && !locked(&d, loose));
    run(&mut d, |d| set_trip_layer_plot(d, t, wall(), false));
    assert!(d.any_entity(tl).unwrap().flag(Field::TripLayerNoPlot));
    run(&mut d, |d| set_trip_lock(d, t, true));
    run(&mut d, |d| set_trip_plot(d, t, false));
    let te = d.entity(t).unwrap();
    assert!(te.flag(Field::TripLocked) && te.flag(Field::TripNoPlot));
    // the layer itself
    run(&mut d, |d| set_lock(d, wall(), true));
    assert!(locked(&d, loose));
    run(&mut d, |d| set_show(d, wall(), false));
    assert!(!shows(&d, loose));
    assert_eq!(
        set_trip_show(&d, Id::from_name("nope"), false),
        Err(LayerError::NoSuchTrip)
    );
}

#[test]
fn a_trips_layers_are_the_layers_its_things_are_on() {
    let mut d = Document::new(ActorId(1));
    let t = trip(&mut d, "Trip 1");
    let other = trip(&mut d, "Trip 2");
    let (a, b, c) = (
        feature(&mut d, "w1", "wall"),
        feature(&mut d, "w2", "wall"),
        feature(&mut d, "l1", "ledge"),
    );
    let leg = Id::from_name("leg");
    d.edit(vec![
        set(a, Field::FeatureTrip, Value::Ref(Some(t))),
        set(b, Field::FeatureTrip, Value::Ref(Some(t))),
        set(c, Field::FeatureTrip, Value::Ref(Some(other))),
        create(leg, Kind::Shot),
        set(leg, Field::ShotTrip, Value::Ref(Some(t))),
    ])
    .unwrap();
    assert_eq!(trip_of(&d, a), Some(t));
    let got = trip_layers(&d, t);
    assert_eq!(got, vec![(wall(), 2), (default_layer_id("centerline"), 1)]);
    assert_eq!(trip_layers(&d, other), vec![(default_layer_id("ledge"), 1)]);
}

#[test]
fn derived_drawings_layers_are_listed_when_the_scene_has_them() {
    let mut d = Document::new(ActorId(1));
    feature(&mut d, "w1", "wall");
    let derived: Vec<String> = ["lrud", "passage-wall", "label", "closure", "wall"]
        .iter()
        .map(|s| s.to_string())
        .collect();
    let rows = list_with(&d, &derived);
    let keys: Vec<&str> = rows.iter().filter_map(|r| r.kind.as_deref()).collect();
    for k in ["lrud", "passage-wall", "label", "closure", "wall"] {
        assert!(keys.contains(&k), "{k} in {keys:?}");
    }
    assert_eq!(
        keys.iter().filter(|k| **k == "wall").count(),
        1,
        "listed once"
    );
    let count = |k: &str| {
        rows.iter()
            .find(|r| r.kind.as_deref() == Some(k))
            .unwrap()
            .count
    };
    assert_eq!(count("wall"), 1, "a kind with things keeps its count");
    assert_eq!(
        count("lrud"),
        0,
        "a derived drawing has no things of its own"
    );
    // in list order: the catalogue's order, so Walls (Plan) comes before the Control kinds
    let pos = |k: &str| keys.iter().position(|x| *x == k).unwrap();
    assert!(pos("wall") < pos("passage-wall") && pos("passage-wall") < pos("lrud"));
    // switches and names come from the layer as for any default layer
    run(&mut d, |d| set_show(d, default_layer_id("lrud"), false));
    let rows = list_with(&d, &derived);
    let lrud = rows
        .iter()
        .find(|r| r.kind.as_deref() == Some("lrud"))
        .unwrap();
    assert!(!lrud.show && lrud.look.is_some() && !lrud.name.is_empty());
    assert_eq!(
        list(&d).len(),
        1,
        "plain list keeps only layers with things"
    );
}

// ---------------------------------------------------------------- symbols are on their family's layer

#[test]
fn a_placed_symbol_lists_its_family_under_symbols_and_never_its_own_key() {
    let mut d = Document::new(ActorId(1));
    let s = feature(&mut d, "s", "sym-stalactite");
    // the scene lists the drawn type as drawn; it still names only the family's layer
    let derived = vec!["sym-stalactite".to_string(), "lrud".to_string()];
    let rows = list_with(&d, &derived);
    let fam = default_layer_id("symfam-formations");
    assert!(
        rows.iter().all(|r| !r.name.starts_with("sym-")
            && r.kind.as_deref().is_none_or(|k| !k.starts_with("sym-"))),
        "{:?}",
        rows.iter().map(|r| &r.name).collect::<Vec<_>>()
    );
    let f = rows.iter().find(|r| r.id == fam).unwrap();
    assert_eq!(f.name, "Formations");
    assert_eq!(f.count, 1);
    assert_eq!(f.kind.as_deref(), Some("symfam-formations"));
    let gs = groups(&d);
    let filed: Vec<_> = gs.iter().filter(|g| f.groups.contains(&g.id)).collect();
    assert_eq!(filed.len(), 1);
    assert_eq!(filed[0].name, "Symbols");
    let top = gs.iter().find(|g| Some(g.id) == filed[0].parent).unwrap();
    assert_eq!(top.name, "Plan");
    assert_eq!(effective_layer(&d, s), Some(fam));
    // hiding the family hides the symbol
    run(&mut d, |d| set_show(d, fam, false));
    assert!(
        !list_with(&d, &derived)
            .iter()
            .find(|r| r.id == fam)
            .unwrap()
            .show
    );
}

#[test]
fn an_unknown_symbol_reads_as_words_not_its_key() {
    let mut d = Document::new(ActorId(1));
    feature(&mut d, "s", "sym-odd-blob@2");
    let rows = list_with(&d, &["sym-odd-blob@2".to_string()]);
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].name, "Odd blob");
    assert_eq!(rows[0].count, 1);
}

#[test]
fn move_targets_are_exactly_what_move_to_accepts() {
    let mut d = Document::new(ActorId(1));
    let w = feature(&mut d, "w", "wall");
    let w2 = feature(&mut d, "w2", "wall");
    let le = feature(&mut d, "le", "ledge");
    let l = Id::from_name("own");
    run(&mut d, |d| new_from(d, &[w], "Upper", l));
    let ids = |v: Vec<(Id, String)>| v.into_iter().map(|(i, _)| i).collect::<Vec<_>>();
    // walls: your own layers, then Wall
    let t = move_targets(&d, &[w, w2]);
    assert_eq!(t[0].1, "Upper");
    assert_eq!(ids(t.clone()), vec![l, wall()]);
    assert_eq!(t[1].1, kind("wall").unwrap().name);
    // a wall and a ledge share no default layer: only your own
    assert_eq!(ids(move_targets(&d, &[w2, le])), vec![l]);
    // every target is accepted for every picked thing, and another kind's default is not offered
    for (target, _) in move_targets(&d, &[w, w2]) {
        assert!(move_to(&d, &[w, w2], target).is_ok());
    }
    assert!(!ids(move_targets(&d, &[w])).contains(&default_layer_id("ledge")));
    // a survey thing in the pick: nowhere
    let leg = Id::from_name("leg");
    d.edit(vec![create(leg, Kind::Shot)]).unwrap();
    assert!(move_targets(&d, &[w, leg]).is_empty());
    assert!(move_targets(&d, &[]).is_empty());
}

#[test]
fn a_state_file_carries_what_it_cannot_use_and_refuses_unreadable_records() {
    let mut d = Document::new(ActorId(1));
    feature(&mut d, "w", "wall");
    let w = wall().to_string();
    let file = serde_json::json!({
        "format": STATE_FILE_FORMAT, "version": 1, "name": "Mine",
        "layers": {
            w.clone(): "0;1;1;#ff0000;dashed;0.5;0.8;newer-part",
            "not-an-id": "1;0;1;;;;",
            Id::from_name("later").to_string(): {"show": true},
        },
        "theme": [1, 2],
    })
    .to_string();
    let s = Id::from_name("s");
    run(&mut d, |d| import_state(d, &file, s));
    assert_eq!(states(&d)[0].layers, 1, "only the readable record counts");
    let back: serde_json::Value = serde_json::from_str(&export_state(&d, s).unwrap()).unwrap();
    assert_eq!(
        back["layers"][&w],
        "0;1;1;#ff0000;dashed;0.5;0.8;newer-part"
    );
    assert_eq!(back["layers"]["not-an-id"], "1;0;1;;;;");
    assert_eq!(
        back["layers"][Id::from_name("later").to_string()],
        serde_json::json!({"show": true})
    );
    assert_eq!(back["theme"], serde_json::json!([1, 2]));
    run(&mut d, |d| apply_state(d, s));
    assert!(!row(&d, wall()).unwrap().show);
    for bad in [
        "2;0;1;;;;",
        "1;0;1;#nothex;;;",
        "1;0;1;;;heavy;",
        "1;0;1;;;;NaN",
    ] {
        let f = serde_json::json!({"layers": {w.clone(): bad}}).to_string();
        assert_eq!(
            import_state(&d, &f, Id::from_name("x")),
            Err(LayerError::BadStateRecord),
            "{bad}"
        );
    }
    assert_eq!(
        LayerError::BadStateRecord.to_string(),
        "A layer in that state file has settings that cannot be read."
    );
}
