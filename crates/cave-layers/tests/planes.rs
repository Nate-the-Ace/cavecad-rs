//! Plan, Profile and Section drawings are on separate layers (Nathan, 2026-12-23: "for layers, Sections, Profiles and
//! Plan linework need to be separate"): each view has its own default layer per drawn kind, its own groups, and its
//! own layers of your own; survey and media layers are one shared set.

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

/// A drawn feature of type `ty` drawn in `view` (`map`, `profile`, `section`).
fn drawn(d: &mut Document, name: &str, ty: &str, view: &str) -> Id {
    let id = Id::from_name(name);
    d.edit(vec![
        create(id, Kind::Feature),
        set(id, Field::FeatureType, Value::Text(ty.into())),
        set(id, Field::FeatureView, Value::Text(view.into())),
    ])
    .unwrap();
    id
}

/// Walls drawn in the Map, a Profile and a Cross Section.
fn three_walls() -> (Document, Id, Id, Id) {
    let mut d = Document::new(ActorId(1));
    let m = drawn(&mut d, "m", "wall", "map");
    let p = drawn(&mut d, "p", "wall", "profile");
    let s = drawn(&mut d, "s", "wall", "section");
    (d, m, p, s)
}

#[test]
fn a_drawn_things_view_comes_from_what_it_is() {
    let (mut d, m, p, s) = three_walls();
    assert_eq!(plane_of(&d, m), Some(Plane::Plan));
    assert_eq!(plane_of(&d, p), Some(Plane::Profile));
    assert_eq!(plane_of(&d, s), Some(Plane::Section));
    assert_eq!(kind_of(&d, m).as_deref(), Some("wall"));
    assert_eq!(kind_of(&d, p).as_deref(), Some("profile|wall"));
    assert_eq!(kind_of(&d, s).as_deref(), Some("section|wall"));
    // a feature with no view is no drawing (no view draws it, as the Map draws only `map` strokes): on no layer
    let untold = drawn(&mut d, "u", "wall", "");
    assert_eq!(plane_of(&d, untold), None);
    assert_eq!(effective_layer(&d, untold), None);
    // a symbol drawn on a section is on that view's family layer
    let sym = drawn(&mut d, "y", "sym-stalactite", "section");
    assert_eq!(
        effective_layer(&d, sym),
        Some(default_layer_id("section|symfam-formations"))
    );
    // survey and media things are on no view
    let st = Id::from_name("st");
    d.edit(vec![create(st, Kind::Station)]).unwrap();
    assert_eq!(plane_of(&d, st), None);
    assert_eq!(effective_layer(&d, st), Some(default_layer_id("station")));
    // a station's record of where its sections sit (a feature with no view) is listed on no layer
    let mut ids = cave_id::SeqIds::new(900);
    let (rec, actions) =
        cave_draw::place_section(&d, &mut ids, st, "map", [1.0, 2.0, 0.0]).unwrap();
    d.edit(actions).unwrap();
    assert_eq!(effective_layer(&d, rec), None);
    assert!(
        list(&d)
            .iter()
            .all(|r| r.kind.as_deref() != Some("section-placement"))
    );
}

#[test]
fn default_layer_ids_keep_plan_and_prefix_profile_and_section() {
    let (d, m, p, s) = three_walls();
    assert_eq!(default_layer_id("wall"), Id::from_name("layer|wall"));
    assert_eq!(
        default_layer_id("profile|wall"),
        Id::from_name("layer|profile|wall")
    );
    assert_eq!(
        default_layer_id("section|wall"),
        Id::from_name("layer|section|wall")
    );
    assert_eq!(effective_layer(&d, m), Some(default_layer_id("wall")));
    assert_eq!(
        effective_layer(&d, p),
        Some(default_layer_id("profile|wall"))
    );
    assert_eq!(
        effective_layer(&d, s),
        Some(default_layer_id("section|wall"))
    );
    assert_eq!(
        layer_plane(&d, default_layer_id("section|wall")),
        Some(Plane::Section)
    );
    assert_eq!(layer_plane(&d, default_layer_id("centerline")), None);
}

#[test]
fn three_walls_are_three_layers_under_three_groups_with_short_and_full_names() {
    let (d, _, _, _) = three_walls();
    let rows = list(&d);
    assert_eq!(rows.len(), 3, "one layer per view");
    let gs = groups(&d);
    let name_of = |g: Id| gs.iter().find(|r| r.id == g).unwrap().name.clone();
    for (key, full, top) in [
        ("wall", "Plan wall", "Plan"),
        ("profile|wall", "Profile wall", "Profile"),
        ("section|wall", "Section wall", "Sections"),
    ] {
        let r = rows.iter().find(|r| r.id == default_layer_id(key)).unwrap();
        assert_eq!(r.name, "Wall", "the group says the view");
        assert_eq!(r.full, full);
        assert_eq!(r.count, 1);
        assert_eq!(r.groups, vec![default_group_id(&[top, "Passage"])]);
        assert_eq!(name_of(r.groups[0]), "Passage");
        let parent = gs.iter().find(|g| g.id == r.groups[0]).unwrap().parent;
        assert_eq!(parent, Some(group_id(top)));
        assert_eq!(
            group_id(&format!("{top} › Passage")),
            default_group_id(&[top, "Passage"])
        );
    }
}

#[test]
fn an_unused_view_adds_no_rows_even_when_the_scene_names_the_type() {
    let mut d = Document::new(ActorId(1));
    drawn(&mut d, "p", "wall", "profile");
    // the scene's present types name drawn types without their view: they list nothing
    let rows = list_with(&d, &["wall".to_string(), "lrud".to_string()]);
    let ids: Vec<Id> = rows.iter().map(|r| r.id).collect();
    assert!(ids.contains(&default_layer_id("profile|wall")));
    assert!(ids.contains(&default_layer_id("lrud")));
    assert!(
        !ids.contains(&default_layer_id("wall")),
        "no plan wall is drawn"
    );
    let lrud = rows
        .iter()
        .find(|r| r.id == default_layer_id("lrud"))
        .unwrap();
    assert_eq!(lrud.full, lrud.name, "a survey layer has one name");
    assert_eq!(lrud.plane, None);
}

#[test]
fn hiding_the_profile_wall_layer_leaves_the_plan_and_section_walls() {
    let (mut d, m, p, s) = three_walls();
    run(&mut d, |d| {
        set_show(d, default_layer_id("profile|wall"), false)
    });
    assert!(shows(&d, m));
    assert!(!shows(&d, p));
    assert!(shows(&d, s));
}

#[test]
fn move_targets_and_moves_stay_in_the_things_view() {
    let (mut d, m, p, s) = three_walls();
    let p2 = drawn(&mut d, "p2", "ledge", "profile");
    // a layer of your own made from a profile line belongs to the profile
    let mine = Id::from_name("mine");
    run(&mut d, |d| new_from(d, &[p], "Upper walls", mine));
    assert_eq!(layer_plane(&d, mine), Some(Plane::Profile));
    let row = list(&d).into_iter().find(|r| r.id == mine).unwrap();
    assert_eq!(
        row.full, "Upper walls",
        "your own layer keeps the name you gave"
    );
    assert_eq!(row.plane, Some(Plane::Profile));
    // a plan wall and a section wall are refused there; a profile ledge goes
    assert_eq!(move_to(&d, &[m], mine), Err(LayerError::OtherPlane(m)));
    assert_eq!(move_to(&d, &[s], mine), Err(LayerError::OtherPlane(s)));
    assert!(!move_to(&d, &[p2], mine).unwrap().is_empty());
    // another view's default layer of the same kind is another kind's layer
    assert_eq!(
        move_to(&d, &[m], default_layer_id("profile|wall")),
        Err(LayerError::NotItsKind(m))
    );
    // targets: own layers of the view, then the kind's default layer of that view
    let ids = |t: Vec<(Id, String)>| t.into_iter().map(|(l, _)| l).collect::<Vec<_>>();
    assert_eq!(ids(move_targets(&d, &[m])), vec![default_layer_id("wall")]);
    assert_eq!(
        ids(move_targets(&d, &[p])),
        vec![mine, default_layer_id("profile|wall")]
    );
    assert_eq!(
        ids(move_targets(&d, &[p2])),
        vec![mine, default_layer_id("profile|ledge")]
    );
    assert!(
        move_targets(&d, &[m, p]).is_empty(),
        "two views share no layer"
    );
    // every target is accepted
    for (t, _) in move_targets(&d, &[p]) {
        assert!(move_to(&d, &[p], t).is_ok());
    }
}

#[test]
fn new_layer_from_picked_refuses_a_mix_of_views_in_words() {
    let (d, m, p, _) = three_walls();
    let e = new_from(&d, &[m, p], "Mixed", Id::from_name("x")).unwrap_err();
    assert_eq!(e, LayerError::MixedPlanes);
    assert!(e.to_string().contains("different views"));
}

#[test]
fn a_profile_layer_follows_its_kinds_look_until_styled_apart() {
    let (mut d, _, p, _) = three_walls();
    let plan = layer_look(&d, default_layer_id("wall")).unwrap();
    let prof = layer_look(&d, default_layer_id("profile|wall")).unwrap();
    assert_eq!(plan, prof, "a profile wall looks like the plan wall");
    // the plan wall's style reaches the profile wall while it has no look of its own
    let red = cave_draw::map_style::set_kind_look(&d, "wall", "color", "#ff0000").unwrap();
    d.edit(red).unwrap();
    assert_eq!(
        layer_look(&d, default_layer_id("profile|wall"))
            .unwrap()
            .color
            .hex(),
        "#ff0000"
    );
    // styled apart: only the profile wall changes, and the plan's Map Style is untouched
    run(&mut d, |d| {
        set_look(d, default_layer_id("profile|wall"), "color", "#0000ff")
    });
    assert_eq!(
        layer_look(&d, default_layer_id("profile|wall"))
            .unwrap()
            .color
            .hex(),
        "#0000ff"
    );
    assert_eq!(
        layer_look(&d, default_layer_id("wall"))
            .unwrap()
            .color
            .hex(),
        "#ff0000"
    );
    assert_eq!(thing_look(&d, p, None).unwrap().color.hex(), "#0000ff");
    // cleared, it follows the kind again
    run(&mut d, |d| {
        set_look(d, default_layer_id("profile|wall"), "color", "")
    });
    assert_eq!(thing_look(&d, p, None).unwrap().color.hex(), "#ff0000");
    // the scene names the profile layer beside the thing, never the plan one
    assert_eq!(view_layer(&d, p), Some(default_layer_id("profile|wall")));
}

#[test]
fn a_frames_shows_families_reach_its_views_layers() {
    let d = Document::new(ActorId(1));
    let fam = |plane: Plane, key: &str| -> Vec<Id> {
        frame_families(&d, plane)
            .into_iter()
            .find(|(k, _)| k == key)
            .unwrap()
            .1
    };
    let symbols = fam(Plane::Profile, "symbols");
    assert!(symbols.contains(&default_layer_id("profile|symfam-formations")));
    assert!(!symbols.contains(&default_layer_id("symfam-formations")));
    assert!(fam(Plane::Plan, "symbols").contains(&default_layer_id("symfam-formations")));
    assert_eq!(
        fam(Plane::Profile, "walls"),
        vec![default_layer_id("profile-wall")]
    );
    assert_eq!(
        fam(Plane::Section, "centreline"),
        vec![default_layer_id("centerline")]
    );
    let other = fam(Plane::Section, "other");
    assert!(
        other
            .iter()
            .all(|l| layer_plane(&d, *l) == Some(Plane::Section))
    );
    // an older frame's hidden kinds are read on the frame's view
    assert_eq!(
        layers_from_hidden(&["wall".into(), "centerline".into()], Plane::Profile),
        vec![
            default_layer_id("profile|wall"),
            default_layer_id("centerline")
        ]
    );
}

#[test]
fn groups_hold_a_symbols_subgroup_per_view_and_one_level_only() {
    let d = Document::new(ActorId(1));
    let gs = groups(&d);
    let tops: Vec<&str> = gs
        .iter()
        .filter(|g| g.parent.is_none())
        .map(|g| g.name.as_str())
        .collect();
    assert_eq!(
        tops,
        vec!["Plan", "Profile", "Sections", "Control", "Scans & media"]
    );
    for top in ["Plan", "Profile", "Sections"] {
        let kids: Vec<&str> = gs
            .iter()
            .filter(|g| g.parent == Some(group_id(top)))
            .map(|g| g.name.as_str())
            .collect();
        assert_eq!(
            kids,
            vec![
                "Passage",
                "Floor",
                "Water",
                "Formations",
                "Geology",
                "Notes",
                "Symbols"
            ],
            "{top}"
        );
    }
    let ids: Vec<Id> = gs.iter().map(|g| g.id).collect();
    for g in &gs {
        if let Some(p) = g.parent {
            let parent = gs.iter().find(|q| q.id == p).unwrap();
            assert!(parent.parent.is_none(), "one level of nesting");
            assert!(ids.contains(&p));
        }
    }
}

#[test]
fn a_profile_default_layer_takes_the_same_look_checks_as_plan() {
    let (d, _, _, _) = three_walls();
    let pw = default_layer_id("profile|wall");
    assert_eq!(set_look(&d, pw, "sparkle", "1"), Err(LayerError::BadLook));
    assert_eq!(
        set_look(&d, pw, "color", "not a colour"),
        Err(LayerError::BadLook)
    );
    assert!(set_look(&d, pw, "color", "#123456").is_ok());
}

#[test]
fn a_state_file_names_its_layers_in_full() {
    let (mut d, _, _, _) = three_walls();
    let st = Id::from_name("state");
    run(&mut d, |d| save_state(d, "Mine", st));
    let text = export_state(&d, st).unwrap();
    let v: serde_json::Value = serde_json::from_str(&text).unwrap();
    assert_eq!(
        v["names"][default_layer_id("profile|wall").to_string()],
        "Profile wall"
    );
    assert_eq!(
        v["names"][default_layer_id("wall").to_string()],
        "Plan wall"
    );
}

#[test]
fn a_look_set_on_one_views_layer_never_reaches_the_others() {
    let mut d = Document::new(ActorId(1));
    let m = drawn(&mut d, "m", "dripline", "map");
    let p = drawn(&mut d, "p", "dripline", "profile");
    let s = drawn(&mut d, "s", "dripline", "section");
    let base = layer_look(&d, default_layer_id("dripline"))
        .unwrap()
        .color
        .hex();
    let colour =
        |d: &Document, key: &str| layer_look(d, default_layer_id(key)).unwrap().color.hex();
    // red on Plan › Dripline: Profile and Sections stay at the base
    run(&mut d, |d| {
        set_look(d, default_layer_id("dripline"), "color", "#ff0000")
    });
    assert_eq!(colour(&d, "dripline"), "#ff0000");
    assert_eq!(colour(&d, "profile|dripline"), base);
    assert_eq!(colour(&d, "section|dripline"), base);
    // and the other way: blue on Sections › Dripline leaves Plan red and Profile at the base
    run(&mut d, |d| {
        set_look(d, default_layer_id("section|dripline"), "color", "#0000ff")
    });
    assert_eq!(colour(&d, "dripline"), "#ff0000");
    assert_eq!(colour(&d, "profile|dripline"), base);
    assert_eq!(colour(&d, "section|dripline"), "#0000ff");
    // sheets resolve each view's own look
    assert_eq!(thing_look(&d, m, None).unwrap().color.hex(), "#ff0000");
    assert_eq!(thing_look(&d, p, None).unwrap().color.hex(), base);
    assert_eq!(thing_look(&d, s, None).unwrap().color.hex(), "#0000ff");
    // the shared kind style is never written by a layer's look
    assert!(!cave_draw::map_style(&d).kinds.contains_key("dripline"));
    // Auto (cleared) follows the base again
    run(&mut d, |d| {
        set_look(d, default_layer_id("dripline"), "color", "")
    });
    assert_eq!(colour(&d, "dripline"), base);
}
