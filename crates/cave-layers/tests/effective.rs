//! Each thing's layer: drawn things on their kind's default layer unless moved to a live layer of their own, survey
//! and media things always on their fixed layer, and a default layer's id the same in every cave.

use cave_doc::{Action, ActorId, Document, Field, Kind, Value};
use cave_id::Id;
use cave_layers::{default_layer_id, effective_layer, kind, kind_of, kinds};

fn create(id: Id, kind: Kind) -> Action {
    Action::Create { id, kind }
}

fn set(id: Id, field: Field, value: Value) -> Action {
    Action::Set { id, field, value }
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

fn own_layer(d: &mut Document, name: &str) -> Id {
    let id = Id::from_name(name);
    d.edit(vec![
        create(id, Kind::Layer),
        set(id, Field::LayerName, Value::Text(name.into())),
        set(id, Field::LayerOwn, Value::Flag(true)),
    ])
    .unwrap();
    id
}

#[test]
fn a_default_layer_has_the_same_id_in_every_cave() {
    let (mut a, mut b) = (Document::new(ActorId(1)), Document::new(ActorId(2)));
    let fa = feature(&mut a, "wall-a", "wall");
    let fb = feature(&mut b, "wall-b", "wall");
    assert_eq!(effective_layer(&a, fa), effective_layer(&b, fb));
    assert_eq!(effective_layer(&a, fa), Some(default_layer_id("wall")));
    assert_ne!(default_layer_id("wall"), default_layer_id("ledge"));
}

#[test]
fn a_feature_with_no_layer_is_on_its_kinds_default_layer() {
    let mut d = Document::new(ActorId(1));
    let f = feature(&mut d, "ledge-1", "ledge");
    assert_eq!(kind_of(&d, f).as_deref(), Some("ledge"));
    assert_eq!(effective_layer(&d, f), Some(default_layer_id("ledge")));
}

#[test]
fn a_feature_moved_to_its_own_layer_is_on_it() {
    let mut d = Document::new(ActorId(1));
    let f = feature(&mut d, "wall-1", "wall");
    let l = own_layer(&mut d, "Upper walls");
    d.edit(vec![set(f, Field::FeatureLayer, Value::Ref(Some(l)))])
        .unwrap();
    assert_eq!(effective_layer(&d, f), Some(l));
    // the kind stays the kind
    assert_eq!(kind_of(&d, f).as_deref(), Some("wall"));
}

#[test]
fn a_removed_own_layer_falls_back_to_the_kinds_default() {
    let mut d = Document::new(ActorId(1));
    let f = feature(&mut d, "wall-1", "wall");
    let l = own_layer(&mut d, "Upper walls");
    d.edit(vec![set(f, Field::FeatureLayer, Value::Ref(Some(l)))])
        .unwrap();
    d.edit(vec![Action::Remove {
        id: l,
        kind: Kind::Layer,
    }])
    .unwrap();
    assert_eq!(effective_layer(&d, f), Some(default_layer_id("wall")));
}

#[test]
fn a_layer_field_that_names_something_else_is_ignored() {
    let mut d = Document::new(ActorId(1));
    let f = feature(&mut d, "wall-1", "wall");
    let other = feature(&mut d, "wall-2", "wall");
    d.edit(vec![set(f, Field::FeatureLayer, Value::Ref(Some(other)))])
        .unwrap();
    assert_eq!(effective_layer(&d, f), Some(default_layer_id("wall")));
}

#[test]
fn a_placed_symbol_is_on_its_familys_layer() {
    let mut d = Document::new(ActorId(1));
    let sym = cave_symbols::catalogue().first().unwrap();
    let fam = cave_style::family_key(&sym.category);
    let f = feature(&mut d, "sym-1", &sym.key);
    assert_eq!(kind_of(&d, f), Some(fam.clone()));
    assert_eq!(effective_layer(&d, f), Some(default_layer_id(&fam)));
    // a pinned version is the same symbol
    let pinned = feature(&mut d, "sym-2", &format!("{}@1", sym.key));
    assert_eq!(kind_of(&d, pinned), Some(fam.clone()));
    // a Symbol entity, by its name
    let s = Id::from_name("symbol-entity");
    d.edit(vec![
        create(s, Kind::Symbol),
        set(s, Field::SymbolName, Value::Text(sym.key.clone())),
    ])
    .unwrap();
    assert_eq!(effective_layer(&d, s), Some(default_layer_id(&fam)));
}

#[test]
fn words_are_on_the_text_layer_unless_moved() {
    let mut d = Document::new(ActorId(1));
    let t = Id::from_name("text-1");
    d.edit(vec![create(t, Kind::Text)]).unwrap();
    assert_eq!(effective_layer(&d, t), Some(default_layer_id("text")));
    let l = own_layer(&mut d, "Notes");
    d.edit(vec![set(t, Field::TextLayer, Value::Ref(Some(l)))])
        .unwrap();
    assert_eq!(effective_layer(&d, t), Some(l));
}

#[test]
fn survey_and_media_things_are_on_their_fixed_layers() {
    let mut d = Document::new(ActorId(1));
    let st = Id::from_name("st");
    let leg = Id::from_name("leg");
    let splay = Id::from_name("splay");
    let photo = Id::from_name("photo");
    let clip = Id::from_name("clip");
    let note = Id::from_name("note");
    let scan = Id::from_name("scan");
    d.edit(vec![
        create(st, Kind::Station),
        create(leg, Kind::Shot),
        create(splay, Kind::Shot),
        set(splay, Field::ShotSplay, Value::Flag(true)),
        create(photo, Kind::Photo),
        set(photo, Field::PhotoPath, Value::Text("images/a.jpg".into())),
        create(clip, Kind::Photo),
        set(clip, Field::PhotoPath, Value::Text("images/b.MOV".into())),
        create(note, Kind::VoiceNote),
        create(scan, Kind::Scan),
    ])
    .unwrap();
    for (id, k) in [
        (st, "station"),
        (leg, "centerline"),
        (splay, "splay"),
        (photo, "photo"),
        (clip, "clip"),
        (note, "voice"),
        (scan, "scan"),
    ] {
        assert_eq!(kind_of(&d, id).as_deref(), Some(k));
        assert_eq!(effective_layer(&d, id), Some(default_layer_id(k)), "{k}");
    }
    let trip = Id::from_name("trip");
    d.edit(vec![create(trip, Kind::Trip)]).unwrap();
    assert_eq!(effective_layer(&d, trip), None);
    assert_eq!(effective_layer(&d, Id::from_name("nothing")), None);
}

#[test]
fn every_palette_key_has_a_catalogue_entry() {
    let all = kinds();
    for p in cave_style::PALETTE {
        let k = all
            .iter()
            .find(|k| k.key == p.key)
            .unwrap_or_else(|| panic!("{} is missing", p.key));
        if p.key == "profile-wall" {
            // the drawn profile wall is "Profile wall"; the survey's is told apart
            assert_eq!(k.name, "Profile walls (from survey)");
        } else {
            assert_eq!(k.name, p.label);
        }
        assert!(!k.group.is_empty());
        assert!(
            cave_layers::catalogue::has_explicit_group(p.key),
            "{} has no group of its own in the table",
            p.key
        );
    }
    for fam in cave_symbols::categories() {
        let k = kind(&cave_style::family_key(fam)).expect(fam);
        assert_eq!(k.group, vec!["Plan".to_string(), "Symbols".to_string()]);
        assert!(k.movable && k.has_look);
        for (view, group) in [("profile", "Profile"), ("section", "Sections")] {
            let k = kind(&format!("{view}|{}", cave_style::family_key(fam))).expect(fam);
            assert_eq!(k.group, vec![group.to_string(), "Symbols".to_string()]);
            assert_eq!(k.name, fam.to_string());
        }
    }
    for m in ["scan", "photo", "clip", "voice", "clip-points"] {
        let k = kind(m).expect(m);
        assert!(!k.has_look && !k.movable, "{m}");
        assert_eq!(k.group, vec!["Scans & media".to_string()]);
    }
    // a drawn thing with no type is on the palette's fallback kind, which the catalogue has
    let mut d = Document::new(ActorId(1));
    let f = feature(&mut d, "untyped", "");
    let k = kind(&kind_of(&d, f).unwrap()).expect("default kind");
    assert!(k.movable);
    let mut keys: Vec<&str> = all.iter().map(|k| k.key.as_str()).collect();
    keys.sort_unstable();
    let n = keys.len();
    keys.dedup();
    assert_eq!(keys.len(), n, "keys are unique");
}

#[test]
fn survey_things_are_not_movable_and_drawn_things_are() {
    for k in [
        "centerline",
        "splay",
        "station",
        "lrud",
        "label",
        "closure",
        "tie",
        "passage-wall",
    ] {
        let k = kind(k).unwrap();
        assert!(!k.movable, "{}", k.key);
        assert_eq!(k.group, vec!["Control".to_string()]);
    }
    for k in ["wall", "ledge", "text", "flowline", "joint", "fill-sand"] {
        let k = kind(k).unwrap();
        assert!(k.movable, "{}", k.key);
        assert_eq!(k.group[0], "Plan");
    }
}

#[test]
fn derived_ids_come_from_the_pair() {
    use cave_layers::{group_id, group_member_id, trip_layer_id};
    let (g, l, t) = (
        group_id("Plan"),
        default_layer_id("wall"),
        Id::from_name("t"),
    );
    assert_eq!(group_id("Plan"), Id::from_name("layer-group|Plan"));
    assert_eq!(default_layer_id("wall"), Id::from_name("layer|wall"));
    assert_eq!(group_member_id(g, l), group_member_id(g, l));
    assert_ne!(
        group_member_id(g, l),
        group_member_id(g, default_layer_id("pit"))
    );
    assert_ne!(trip_layer_id(t, l), group_member_id(t, l));
}

#[test]
fn a_sweep_or_classed_splay_is_on_its_own_kinds_layer_only() {
    use cave_layers::splay_kind;
    assert_eq!(splay_kind("", ""), "splay");
    assert_eq!(splay_kind("backsight", ""), "splay");
    assert_eq!(splay_kind("someday", ""), "splay");
    assert_eq!(splay_kind("feature", ""), "splay-feature");
    assert_eq!(splay_kind("ridge", ""), "splay-ridge");
    assert_eq!(splay_kind("generic", ""), "splay-generic");
    assert_eq!(
        splay_kind("feature", "ring-1"),
        "sweep",
        "a sweep wins over a class"
    );
    let mut d = Document::new(ActorId(1));
    let mk = |d: &mut Document, name: &str, class: &str, sweep: &str| {
        let id = Id::from_name(name);
        d.edit(vec![
            create(id, Kind::Shot),
            set(id, Field::ShotSplay, Value::Flag(true)),
            set(id, Field::ShotClass, Value::Text(class.into())),
            set(id, Field::ShotSweep, Value::Text(sweep.into())),
        ])
        .unwrap();
        id
    };
    for (name, class, sweep, want) in [
        ("plain", "", "", "splay"),
        ("sw", "", "r1", "sweep"),
        ("feat", "feature", "", "splay-feature"),
        ("ridge", "ridge", "", "splay-ridge"),
        ("gen", "generic", "", "splay-generic"),
    ] {
        let id = mk(&mut d, name, class, sweep);
        assert_eq!(kind_of(&d, id).as_deref(), Some(want), "{name}");
        assert_eq!(
            effective_layer(&d, id),
            Some(default_layer_id(want)),
            "{name}"
        );
        if want != "splay" {
            assert_ne!(effective_layer(&d, id), Some(default_layer_id("splay")));
        }
    }
}
