//! Bringing one cave into another: the rename rule, suggested ties, the preview and the bring-in's edits.

use cave_doc::{Action, ActorId, Document, Field, Issue, Kind, Op, Value, validate};
use cave_fold::{
    Choices, Clash, Tie, again_actions, bring_in_actions, fold_id, preview, rename_label,
    suggest_ties,
};
use cave_id::Id;
use std::collections::BTreeMap;

#[test]
fn renames_replace_the_leading_letters() {
    assert_eq!(rename_label("A2", "N").as_deref(), Some("N2"));
    assert_eq!(rename_label("14", "N").as_deref(), Some("N14"));
    assert_eq!(rename_label("LS3", "N").as_deref(), Some("N3"));
    assert_eq!(rename_label(" a7 ", "n").as_deref(), Some("N7"));
    // not letters then a number: left as is (Nathan, 2026-12-12)
    assert_eq!(rename_label("Entrance", "N"), None);
    assert_eq!(rename_label("A2b", "N"), None);
    assert_eq!(rename_label("", "N"), None);
}

/// A cave built by hand, edited by its own actor.
struct Cave {
    doc: Document,
    n: u64,
    order: f64,
}

impl Cave {
    fn new(actor: u64) -> Self {
        Cave {
            doc: Document::new(ActorId(actor)),
            n: 0,
            order: 0.0,
        }
    }
    fn id(&mut self, what: &str) -> Id {
        self.n += 1;
        Id::from_name(&format!("{:?}|{what}|{}", self.doc.actor(), self.n))
    }
    fn edit(&mut self, a: Vec<Action>) {
        self.doc.edit(a).expect("edit applies");
    }
    fn trip(&mut self, name: &str) -> Id {
        let id = self.id("trip");
        self.edit(vec![
            create(id, Kind::Trip),
            set(id, Field::TripName, text(name)),
        ]);
        id
    }
    fn station(&mut self, label: &str) -> Id {
        if let Some(s) = find(&self.doc, label) {
            return s;
        }
        let id = self.id("station");
        self.edit(vec![
            create(id, Kind::Station),
            set(id, Field::StationLabel, text(label)),
        ]);
        id
    }
    fn leg(&mut self, from: &str, to: &str, len: f64, bearing: f64, trip: Id) {
        let (f, t) = (self.station(from), self.station(to));
        let id = self.id("shot");
        self.order += 1.0;
        self.edit(vec![
            create(id, Kind::Shot),
            set(id, Field::ShotTrip, Value::Ref(Some(trip))),
            set(id, Field::ShotFrom, Value::Ref(Some(f))),
            set(id, Field::ShotTo, Value::Ref(Some(t))),
            set(id, Field::ShotDistance, Value::Number(Some(len))),
            set(id, Field::ShotAzimuth, Value::Number(Some(bearing))),
            set(id, Field::ShotInclination, Value::Number(Some(0.0))),
            set(id, Field::ShotOrder, Value::Number(Some(self.order))),
        ]);
    }
    fn splay(&mut self, from: &str, trip: Id) {
        let f = self.station(from);
        let id = self.id("splay");
        self.edit(vec![
            create(id, Kind::Shot),
            set(id, Field::ShotTrip, Value::Ref(Some(trip))),
            set(id, Field::ShotFrom, Value::Ref(Some(f))),
            set(id, Field::ShotDistance, Value::Number(Some(2.0))),
            set(id, Field::ShotAzimuth, Value::Number(Some(10.0))),
            set(id, Field::ShotInclination, Value::Number(Some(0.0))),
            set(id, Field::ShotSplay, Value::Flag(true)),
        ]);
    }
    fn photo_label_only(&mut self, label: &str) -> Id {
        let id = self.id("photo");
        self.edit(vec![
            create(id, Kind::Photo),
            set(id, Field::PhotoPath, text(&format!("images/{id}.jpg"))),
            set(id, Field::PhotoStationLabel, text(label)),
        ]);
        id
    }
    fn clip_label_only(&mut self, label: &str) -> Id {
        let id = self.photo_label_only(label);
        self.edit(vec![set(id, Field::PhotoSeconds, Value::Number(Some(4.0)))]);
        id
    }
    fn note_label_only(&mut self, label: &str) -> Id {
        let id = self.id("note");
        self.edit(vec![
            create(id, Kind::VoiceNote),
            set(id, Field::NotePath, text(&format!("audio/{id}.m4a"))),
            set(id, Field::NoteStationLabel, text(label)),
        ]);
        id
    }
    fn setting(&mut self, key: &str, value: &str) {
        let id = cave_draw::setting_id(key);
        self.edit(vec![
            create(id, Kind::Setting),
            set(id, Field::SettingKey, text(key)),
            set(id, Field::SettingValue, text(value)),
        ]);
    }
    fn pattern(&mut self, kind: &str, name: &str, def: &str) {
        let id = cave_draw::patterns::pattern_id(kind, name);
        self.edit(vec![
            create(id, Kind::Pattern),
            set(id, Field::PatternKind, text(kind)),
            set(id, Field::PatternName, text(name)),
            set(id, Field::PatternDef, text(def)),
        ]);
    }
    fn feature(&mut self, style: &str) -> Id {
        self.feature_of("wall", style)
    }
    fn feature_of(&mut self, kind: &str, style: &str) -> Id {
        let id = self.id("feature");
        self.edit(vec![
            create(id, Kind::Feature),
            set(id, Field::FeatureType, text(kind)),
            set(id, Field::FeatureStyle, text(style)),
        ]);
        id
    }
    fn caver(&mut self, name: &str) {
        let id = cave_team::caver_id(name).unwrap();
        self.edit(vec![
            create(id, Kind::Caver),
            set(id, Field::CaverName, text(name)),
        ]);
    }
}

fn create(id: Id, kind: Kind) -> Action {
    Action::Create { id, kind }
}
fn set(id: Id, field: Field, value: Value) -> Action {
    Action::Set { id, field, value }
}
fn text(s: &str) -> Value {
    Value::Text(s.into())
}
fn find(doc: &Document, label: &str) -> Option<Id> {
    doc.ids_of(Kind::Station)
        .into_iter()
        .find(|s| doc.entity(*s).unwrap().text(Field::StationLabel) == label)
}
fn label(doc: &Document, id: Id) -> String {
    doc.entity(id).unwrap().text(Field::StationLabel)
}
fn tie(yours: &Cave, theirs: &Cave, t: &str, y: &str) -> Tie {
    Tie {
        theirs: find(&theirs.doc, t).unwrap(),
        yours: find(&yours.doc, y).unwrap(),
    }
}

/// Yours: A1..A11 east (10 m legs), then A11-Entrance, and B1..B7 north from A1 ending at (0.4, 100).
/// Theirs: A1..A11 north from A1 (10 m legs, A11 at (0, 100)), with splays.
fn pitfall_pair() -> (Cave, Cave) {
    let mut y = Cave::new(1);
    let ta = y.trip("A survey");
    for i in 1..11 {
        y.leg(&format!("A{i}"), &format!("A{}", i + 1), 10.0, 90.0, ta);
    }
    let tb = y.trip("B survey");
    y.leg("A1", "B1", 14.0, 0.0, tb);
    for i in 1..6 {
        y.leg(&format!("B{i}"), &format!("B{}", i + 1), 14.0, 0.0, tb);
    }
    y.leg(
        "B6",
        "B7",
        (16.0f64 * 16.0 + 0.16).sqrt(),
        0.4f64.atan2(16.0).to_degrees(),
        tb,
    );
    let mut t = Cave::new(2);
    let tt = t.trip("Ana's trip");
    for i in 1..11 {
        t.leg(&format!("A{i}"), &format!("A{}", i + 1), 10.0, 0.0, tt);
        t.splay(&format!("A{i}"), tt);
    }
    (y, t)
}

/// Yours with all of theirs' ops applied (what a sync merge does).
fn merged(yours: &Document, theirs: &Document) -> Document {
    let mut d = yours.clone();
    for op in theirs.snapshot() {
        d.apply(&op).unwrap();
    }
    d
}

fn choices(ties: Vec<Tie>, prefix: &str) -> Choices {
    Choices {
        cave_id: "cave-of-ana".into(),
        cave_name: "Pitfall Cave".into(),
        from_device: "Ana's iPhone".into(),
        ties,
        prefix: prefix.into(),
    }
}

#[test]
fn the_entrance_pair_is_suggested_first() {
    let (yours, theirs) = pitfall_pair();
    let s = suggest_ties(&yours.doc, &theirs.doc);
    assert_eq!(label(&theirs.doc, s[0].theirs), "A1");
    assert_eq!(label(&yours.doc, s[0].yours), "A1");
    // then every other same-name pair, each station once
    assert_eq!(s.len(), 11);
    let mut used: Vec<Id> = s.iter().flat_map(|t| [t.theirs, t.yours]).collect();
    used.sort();
    used.dedup();
    assert_eq!(used.len(), 22);
}

#[test]
fn the_preview_counts_what_comes_in() {
    let (_, mut theirs) = pitfall_pair();
    theirs.photo_label_only("A5");
    theirs.clip_label_only("A6");
    theirs.note_label_only("A7");
    theirs.feature("solid");
    theirs.caver("Ana Ruiz");
    let yours = Cave::new(1);
    let c = preview(&yours.doc, &theirs.doc, &[], None).counts;
    assert_eq!((c.stations, c.legs, c.splays, c.trips), (11, 10, 10, 1));
    assert_eq!(
        (
            c.photos,
            c.clips,
            c.voice_notes,
            c.features,
            c.cavers,
            c.symbols
        ),
        (1, 1, 1, 1, 1, 0)
    );
}

#[test]
fn the_preview_lists_every_kind_of_clash() {
    let (mut yours, mut theirs) = pitfall_pair();
    yours.setting("drawing-scale", "500");
    theirs.setting("drawing-scale", "250");
    yours.pattern("fill", "Breakdown", "a");
    theirs.pattern("fill", "Breakdown", "b");
    yours.caver("Ana Ruiz");
    theirs.caver("Ana Ruiz");
    let photo = theirs.photo_label_only("A5");
    // an old CaveCAD Capture shot waiting on a typed label: carried, never shown
    let shot = Id::from_name("lidar-shot|shot-preview");
    theirs.edit(vec![
        create(shot, Kind::LidarShot),
        set(shot, Field::LidarShotId, text("shot-preview")),
        set(shot, Field::LidarStationLabel, text("A8")),
    ]);
    let tt = theirs.trip("more");
    theirs.leg("A11", "Entrance", 3.0, 0.0, tt);
    let ty = yours.trip("more");
    yours.leg("A11", "Entrance", 3.0, 90.0, ty);
    let ties = vec![tie(&yours, &theirs, "A1", "A1")];
    let p = preview(&yours.doc, &theirs.doc, &ties, None);
    assert!(
        !p.clashes
            .iter()
            .any(|c| matches!(c, Clash::LabelOnly { entity, .. } if *entity == shot)),
        "an old Capture shot is not listed"
    );
    assert_eq!(
        p.clashes
            .iter()
            .filter(|c| matches!(c, Clash::LabelOnly { .. }))
            .count(),
        1,
        "only the photo waits on a label"
    );
    let a5 = find(&theirs.doc, "A5").unwrap();
    assert!(
        p.clashes
            .iter()
            .any(|c| matches!(c, Clash::NameClash { labels, left }
        if labels.len() == 10 && labels[0] == "A2" && left == &vec!["Entrance".to_string()]))
    );
    assert!(
        p.clashes
            .iter()
            .any(|c| matches!(c, Clash::SettingDiffers { key, yours, theirs }
        if key == "drawing-scale" && yours == "500" && theirs == "250"))
    );
    assert!(
        p.clashes
            .iter()
            .any(|c| matches!(c, Clash::PatternDiffers { name, .. } if name == "Breakdown"))
    );
    assert!(
        p.clashes
            .iter()
            .any(|c| matches!(c, Clash::SameCaver { name } if name == "Ana Ruiz"))
    );
    assert!(
        p.clashes
            .iter()
            .any(|c| matches!(c, Clash::LabelOnly { entity, label, station }
        if *entity == photo && label == "A5" && *station == Some(a5)))
    );
    assert!(!p.needs_tie);
    assert!(p.loops.is_empty());
    // A and B are used in yours (and A in theirs): the next free letter
    assert_eq!(p.next_prefix, "C");
}

#[test]
fn a_survey_with_no_tie_cannot_come_in() {
    let (yours, theirs) = pitfall_pair();
    assert!(preview(&yours.doc, &theirs.doc, &[], None).needs_tie);
}

#[test]
fn notes_only_need_no_tie() {
    let (yours, _) = pitfall_pair();
    let mut theirs = Cave::new(9);
    theirs.photo_label_only("A5");
    assert!(!preview(&yours.doc, &theirs.doc, &[], None).needs_tie);
}

#[test]
fn a_second_tie_reports_the_loop() {
    let (yours, theirs) = pitfall_pair(); // theirs A11 ends 0.4 m from yours B7
    let ties = vec![
        tie(&yours, &theirs, "A1", "A1"),
        tie(&yours, &theirs, "A11", "B7"),
    ];
    let p = preview(&yours.doc, &theirs.doc, &ties, None);
    assert_eq!(p.loops.len(), 1);
    assert!((p.loops[0].misfit - 0.4).abs() < 0.05, "{:?}", p.loops);
    assert!((p.loops[0].length - 200.0).abs() < 0.5, "{:?}", p.loops);
}

#[test]
fn untied_theirs_floats_at_its_own_origin_and_one_tie_moves_it_into_place() {
    let (yours, theirs) = pitfall_pair();
    let at = |p: &cave_fold::Preview, id: Id| {
        let s = p.positions.iter().find(|s| s.id == id).unwrap();
        (s.x, s.y, s.theirs)
    };
    let t11 = find(&theirs.doc, "A11").unwrap();
    let p = preview(&yours.doc, &theirs.doc, &[], None);
    assert_eq!(p.positions.len(), 11 + 18);
    let (x, y, th) = at(&p, t11);
    assert!(th);
    // theirs starts at its own origin
    let t1 = at(&p, find(&theirs.doc, "A1").unwrap());
    assert!((y - t1.1 - 100.0).abs() < 1e-6 && (x - t1.0).abs() < 1e-6);
    let p = preview(
        &yours.doc,
        &theirs.doc,
        &[tie(&yours, &theirs, "A1", "B1")],
        None,
    );
    let b1 = at(&p, find(&yours.doc, "B1").unwrap());
    let (x, y, _) = at(&p, t11);
    assert!((x - b1.0).abs() < 1e-6 && (y - b1.1 - 100.0).abs() < 1e-6);
    assert!(!at(&p, find(&yours.doc, "B1").unwrap()).2);
}

/// Yours and theirs with every clash, theirs merged into yours and the bring-in applied.
struct Brought {
    yours: Cave,
    theirs: Cave,
    doc: Document,
    photo: Id,
    note: Id,
    shot: Id,
    feature: Id,
    choices: Choices,
}

fn brought_in() -> Brought {
    let (mut yours, mut theirs) = pitfall_pair();
    yours.setting("drawing-scale", "500");
    theirs.setting("drawing-scale", "250");
    yours.pattern("fill", "Breakdown", "a");
    theirs.pattern("fill", "Breakdown", "b");
    let feature = theirs.feature_of("fill-custom", "pat:Breakdown;2;0.5");
    let photo = theirs.photo_label_only("A5");
    let note = theirs.note_label_only("a 7");
    // an old CaveCAD Capture shot (retired, carried) waiting on a typed label
    let shot = Id::from_name("lidar-shot|shot-1");
    theirs.edit(vec![
        create(shot, Kind::LidarShot),
        set(shot, Field::LidarShotId, text("shot-1")),
        set(shot, Field::LidarStationLabel, text("A8")),
    ]);
    let tt = theirs.trip("more");
    theirs.leg("A11", "Entrance", 3.0, 0.0, tt);
    let ty = yours.trip("more");
    yours.leg("A11", "Entrance", 3.0, 90.0, ty);
    let c = choices(vec![tie(&yours, &theirs, "A1", "A1")], "N");
    let mut doc = merged(&yours.doc, &theirs.doc);
    doc.edit(bring_in_actions(&yours.doc, &theirs.doc, &c))
        .unwrap();
    Brought {
        yours,
        theirs,
        doc,
        photo,
        note,
        shot,
        feature,
        choices: c,
    }
}

#[test]
fn bringing_in_renames_ties_and_keeps_yours() {
    let b = brought_in();
    let d = &b.doc;
    for i in 2..12 {
        let s = find(&b.theirs.doc, &format!("A{i}")).unwrap();
        assert_eq!(label(d, s), format!("N{i}"));
    }
    // the tied station keeps its name: it is one place with yours
    assert_eq!(label(d, find(&b.theirs.doc, "A1").unwrap()), "A1");
    // "Entrance" is not letters then a number: left as is, the one shared name left
    let dups: Vec<String> = validate(d)
        .into_iter()
        .filter_map(|i| match i {
            Issue::DuplicateLabel { label, .. } => Some(label),
            _ => None,
        })
        .collect();
    assert_eq!(dups, vec!["Entrance".to_string()]);
    for t in b.theirs.doc.ids_of(Kind::Trip) {
        assert_eq!(d.entity(t).unwrap().text(Field::TripPrefix), "N");
    }
    let p = d.entity(b.photo).unwrap();
    assert_eq!(p.reference(Field::PhotoStation), find(&b.theirs.doc, "A5"));
    assert_eq!(p.text(Field::PhotoStationLabel), "");
    let n = d.entity(b.note).unwrap();
    assert_eq!(n.reference(Field::NoteStation), find(&b.theirs.doc, "A7"));
    assert_eq!(n.text(Field::NoteStationLabel), "");
    let l = d.entity(b.shot).unwrap();
    assert_eq!(l.reference(Field::LidarStation), find(&b.theirs.doc, "A8"));
    assert_eq!(l.text(Field::LidarStationLabel), "");
    assert_eq!(
        cave_draw::blobs::get(d, "drawing-scale").as_deref(),
        Some("500")
    );
    let shared = d
        .entity(cave_draw::patterns::pattern_id("fill", "Breakdown"))
        .unwrap();
    assert_eq!(shared.text(Field::PatternDef), "a");
    let copy = d
        .entity(cave_draw::patterns::pattern_id(
            "fill",
            "Breakdown from Anas iPhone",
        ))
        .unwrap();
    assert_eq!(copy.text(Field::PatternDef), "b");
    assert_eq!(copy.text(Field::PatternName), "Breakdown from Anas iPhone");
    assert_eq!(
        d.entity(b.feature).unwrap().text(Field::FeatureStyle),
        "pat:Breakdown from Anas iPhone;2;0.5"
    );
    let fold = d.entity(fold_id("cave-of-ana")).unwrap();
    assert_eq!(fold.kind(), Kind::CaveFold);
    assert_eq!(fold.text(Field::FoldPrefix), "N");
    assert_eq!(fold.text(Field::FoldFromDevice), "Ana's iPhone");
    let ties = d.ids_of(Kind::StationTie);
    assert_eq!(ties.len(), 1);
    let t = d.entity(ties[0]).unwrap();
    assert_eq!(t.reference(Field::TieFold), Some(fold_id("cave-of-ana")));
    assert_eq!(t.reference(Field::TieTo), find(&b.yours.doc, "A1"));
}

#[test]
fn keep_both_names_renames_nothing() {
    let (yours, theirs) = pitfall_pair();
    let c = choices(vec![tie(&yours, &theirs, "A1", "A1")], "");
    let acts = bring_in_actions(&yours.doc, &theirs.doc, &c);
    assert!(!acts.iter().any(|a| matches!(
        a,
        Action::Set {
            field: Field::StationLabel | Field::TripPrefix,
            ..
        }
    )));
}

#[test]
fn bringing_in_twice_changes_nothing() {
    let b = brought_in();
    let again = bring_in_actions(&b.yours.doc, &b.theirs.doc, &b.choices);
    for a in again {
        if let Action::Set { id, field, value } = a {
            assert_eq!(b.doc.entity(id).unwrap().get(field), value, "{field:?}");
        }
    }
}

#[test]
fn a_later_file_with_nothing_new_gives_nothing() {
    let b = brought_in();
    assert!(again_actions(&b.doc, &b.doc, &b.theirs.doc, fold_id("cave-of-ana")).is_empty());
    // with no bring-in record there is nothing to repeat
    assert!(
        again_actions(
            &b.yours.doc,
            &b.yours.doc,
            &b.theirs.doc,
            fold_id("cave-of-ana")
        )
        .is_empty()
    );
}

/// Their phone kept surveying: a new station A12 (a name yours uses too) and a photo waiting for it.
fn later_ops(theirs: &mut Cave) -> Vec<Op> {
    theirs.doc.take_outbox();
    let t = theirs.doc.ids_of(Kind::Trip)[0];
    theirs.leg("A11", "A12", 10.0, 0.0, t);
    theirs.photo_label_only("A12");
    let nt = theirs.trip("next day");
    theirs.leg("A12", "A13", 5.0, 0.0, nt);
    // their phone changes a shared setting and pattern again, adds a setting yours also has, and draws with the pattern
    theirs.setting("drawing-scale", "100");
    theirs.setting("grid", "1");
    theirs.pattern("fill", "Breakdown", "c");
    theirs.feature_of("fill-custom", "pat:Breakdown;1;1");
    theirs.doc.take_outbox()
}

/// Station names, ties, photo stations and trip prefixes.
type Summary = (
    BTreeMap<Id, String>,
    Vec<Id>,
    BTreeMap<Id, Option<Id>>,
    BTreeMap<Id, String>,
);

fn summary(d: &Document) -> Summary {
    let stations = d
        .ids_of(Kind::Station)
        .into_iter()
        .map(|s| (s, label(d, s)))
        .collect();
    let photos = d
        .ids_of(Kind::Photo)
        .into_iter()
        .map(|p| (p, d.entity(p).unwrap().reference(Field::PhotoStation)))
        .collect();
    let trips = d
        .ids_of(Kind::Trip)
        .into_iter()
        .map(|t| (t, d.entity(t).unwrap().text(Field::TripPrefix)))
        .collect();
    (stations, d.ids_of(Kind::StationTie), photos, trips)
}

/// Setting values, pattern definitions and line styles.
type Drawing = (
    BTreeMap<Id, String>,
    BTreeMap<Id, String>,
    BTreeMap<Id, String>,
);

fn drawing(d: &Document) -> Drawing {
    let of = |kind: Kind, field: Field| {
        d.ids_of(kind)
            .into_iter()
            .map(|i| (i, d.entity(i).unwrap().text(field)))
            .collect()
    };
    (
        of(Kind::Setting, Field::SettingValue),
        of(Kind::Pattern, Field::PatternDef),
        of(Kind::Feature, Field::FeatureStyle),
    )
}

#[test]
fn bringing_in_then_a_later_file_is_the_same_as_the_later_file_first() {
    let b = brought_in();
    let mut yours = b.yours;
    let ty = yours.trip("yours again");
    yours.leg("A11", "A12", 10.0, 90.0, ty);
    yours.setting("grid", "2");
    let mut theirs = b.theirs;
    let later = later_ops(&mut theirs);
    let c = b.choices;

    // bring in, then the later file comes in and the rules run again
    let before = merged(&yours.doc, &b.doc);
    let mut one = before.clone();
    for op in &later {
        one.apply(op).unwrap();
    }
    let acts = again_actions(&before, &one, &theirs.doc, fold_id("cave-of-ana"));
    assert!(acts.iter().any(|a| matches!(a, Action::Set { field: Field::StationLabel, value, .. } if *value == text("N12"))));
    one.edit(acts).unwrap();

    // the later file first, then bring in
    let mut two = merged(&yours.doc, &theirs.doc);
    two.edit(bring_in_actions(&yours.doc, &theirs.doc, &c))
        .unwrap();

    assert_eq!(summary(&one), summary(&two));
    assert_eq!(drawing(&one), drawing(&two));
    assert_names_valid(&one);
    assert_eq!(
        cave_draw::blobs::get(&one, "drawing-scale").as_deref(),
        Some("500")
    );
    assert_eq!(cave_draw::blobs::get(&one, "grid").as_deref(), Some("2"));
    let copy = cave_draw::patterns::pattern_id("fill", "Breakdown from Anas iPhone");
    assert_eq!(one.entity(copy).unwrap().text(Field::PatternDef), "c");
    let a12 = find(&yours.doc, "A12").unwrap();
    let their_a12 = theirs
        .doc
        .ids_of(Kind::Station)
        .into_iter()
        .find(|s| *s != a12 && label(&theirs.doc, *s) == "A12")
        .unwrap();
    assert_eq!(label(&one, their_a12), "N12");
}

/// Yours A1..A3 and theirs A1..A3 with B1..B2 off A1, tied at A1; both caves use the names given.
fn small_pair(yours_extra: &[&str], theirs_extra: &[&str]) -> (Cave, Cave) {
    let mut y = Cave::new(1);
    let ty = y.trip("yours");
    y.leg("A1", "A2", 5.0, 90.0, ty);
    y.leg("A2", "A3", 5.0, 90.0, ty);
    for (i, name) in yours_extra.iter().enumerate() {
        y.leg("A1", name, 3.0 + i as f64, 180.0, ty);
    }
    let mut t = Cave::new(2);
    let tt = t.trip("theirs");
    t.leg("A1", "A2", 5.0, 0.0, tt);
    t.leg("A2", "A3", 5.0, 0.0, tt);
    for (i, name) in theirs_extra.iter().enumerate() {
        t.leg("A1", name, 3.0 + i as f64, 270.0, tt);
    }
    (y, t)
}

fn bring(yours: &Cave, theirs: &Cave) -> Document {
    let c = choices(vec![tie(yours, theirs, "A1", "A1")], "N");
    let mut doc = merged(&yours.doc, &theirs.doc);
    doc.edit(bring_in_actions(&yours.doc, &theirs.doc, &c))
        .unwrap();
    doc
}

fn name_clash(p: &cave_fold::Preview) -> (Vec<String>, Vec<String>) {
    p.clashes
        .iter()
        .find_map(|c| match c {
            Clash::NameClash { labels, left } => Some((labels.clone(), left.clone())),
            _ => None,
        })
        .unwrap_or_default()
}

#[test]
fn two_renames_that_would_collide_are_both_left() {
    let (yours, theirs) = small_pair(&["B2"], &["B2"]);
    let ties = vec![tie(&yours, &theirs, "A1", "A1")];
    // A2 and B2 would both become N2: neither is renamed, whatever order they arrive in
    let p = preview(&yours.doc, &theirs.doc, &ties, Some("N"));
    assert_eq!(
        name_clash(&p),
        (
            vec!["A3".to_string()],
            vec!["A2".to_string(), "B2".to_string()]
        )
    );
    let d = bring(&yours, &theirs);
    assert_eq!(label(&d, find(&theirs.doc, "A2").unwrap()), "A2");
    assert_eq!(label(&d, find(&theirs.doc, "B2").unwrap()), "B2");
    assert_eq!(label(&d, find(&theirs.doc, "A3").unwrap()), "N3");
}

#[test]
fn a_new_name_yours_already_uses_is_refused() {
    let (yours, theirs) = small_pair(&["N2"], &[]);
    let p = preview(
        &yours.doc,
        &theirs.doc,
        &[tie(&yours, &theirs, "A1", "A1")],
        Some("N"),
    );
    assert_eq!(
        name_clash(&p),
        (vec!["A3".to_string()], vec!["A2".to_string()])
    );
    let d = bring(&yours, &theirs);
    assert_eq!(label(&d, find(&theirs.doc, "A2").unwrap()), "A2");
    assert_eq!(label(&d, find(&theirs.doc, "A3").unwrap()), "N3");
}

#[test]
fn a_new_name_another_of_theirs_uses_is_refused() {
    let (yours, theirs) = small_pair(&[], &["N3"]);
    let d = bring(&yours, &theirs);
    assert_eq!(label(&d, find(&theirs.doc, "A2").unwrap()), "N2");
    assert_eq!(label(&d, find(&theirs.doc, "A3").unwrap()), "A3");
    let p = preview(
        &yours.doc,
        &theirs.doc,
        &[tie(&yours, &theirs, "A1", "A1")],
        Some("N"),
    );
    assert_eq!(
        name_clash(&p),
        (vec!["A2".to_string()], vec!["A3".to_string()])
    );
    // keep both names: every clash is left
    let p = preview(
        &yours.doc,
        &theirs.doc,
        &[tie(&yours, &theirs, "A1", "A1")],
        Some(""),
    );
    assert_eq!(
        name_clash(&p),
        (vec![], vec!["A2".to_string(), "A3".to_string()])
    );
}

#[test]
fn a_later_station_is_renamed_only_when_its_new_name_is_free() {
    // N12 free: renamed
    let (yours, mut theirs) = small_pair(&["A12"], &[]);
    let mut d = bring(&yours, &theirs);
    let t = theirs.doc.ids_of(Kind::Trip)[0];
    theirs.doc.take_outbox();
    theirs.leg("A3", "A12", 4.0, 0.0, t);
    let before = d.clone();
    for op in theirs.doc.take_outbox() {
        d.apply(&op).unwrap();
    }
    d.edit(again_actions(
        &before,
        &d,
        &theirs.doc,
        fold_id("cave-of-ana"),
    ))
    .unwrap();
    let a12 = |th: &Cave| {
        th.doc
            .ids_of(Kind::Station)
            .into_iter()
            .find(|s| label(&th.doc, *s) == "A12")
            .unwrap()
    };
    assert_eq!(label(&d, a12(&theirs)), "N12");

    // N12 taken (yours made it after the bring-in): left as is
    let (y2, mut theirs) = small_pair(&["A12"], &[]);
    let mut d = bring(&y2, &theirs);
    let mut y3 = Cave {
        doc: d.clone(),
        n: 1000,
        order: 100.0,
    };
    let ty = y3.trip("later");
    y3.leg("A1", "N12", 2.0, 45.0, ty);
    d = y3.doc.clone();
    let t = theirs.doc.ids_of(Kind::Trip)[0];
    theirs.doc.take_outbox();
    theirs.leg("A3", "A12", 4.0, 0.0, t);
    let before = d.clone();
    for op in theirs.doc.take_outbox() {
        d.apply(&op).unwrap();
    }
    let acts = again_actions(&before, &d, &theirs.doc, fold_id("cave-of-ana"));
    assert!(
        !acts.iter().any(|a| matches!(
            a,
            Action::Set {
                field: Field::StationLabel,
                ..
            }
        )),
        "{acts:?}"
    );
    d.edit(acts).unwrap();
    assert_eq!(label(&d, a12(&theirs)), "A12");
}

#[test]
fn a_name_their_phone_later_gives_that_a_rename_already_took_stays_shared() {
    // A3 of theirs became N3 at the bring-in; their phone, not knowing, then names a new station N3
    let (yours, mut theirs) = small_pair(&[], &[]);
    let mut d = bring(&yours, &theirs);
    let a3 = find(&theirs.doc, "A3").unwrap();
    assert_eq!(label(&d, a3), "N3");
    let t = theirs.doc.ids_of(Kind::Trip)[0];
    theirs.doc.take_outbox();
    theirs.leg("A3", "N3", 4.0, 0.0, t);
    let before = d.clone();
    for op in theirs.doc.take_outbox() {
        d.apply(&op).unwrap();
    }
    let acts = again_actions(&before, &d, &theirs.doc, fold_id("cave-of-ana"));
    // accepted: neither is renamed back or again; the two are a shared name, marked
    assert!(
        !acts.iter().any(|a| matches!(
            a,
            Action::Set {
                field: Field::StationLabel,
                ..
            }
        )),
        "{acts:?}"
    );
    d.edit(acts).unwrap();
    let n3 = find(&theirs.doc, "N3").unwrap();
    assert_eq!(
        (label(&d, a3), label(&d, n3)),
        ("N3".to_string(), "N3".to_string())
    );
    assert!(
        validate(&d)
            .iter()
            .any(|i| matches!(i, Issue::DuplicateLabel { label, .. } if label == "N3"))
    );
    // and the window, asked again, lists it as left
    let p = preview(&before, &theirs.doc, &[], Some("N"));
    assert!(
        name_clash(&p).1.contains(&"N3".to_string()),
        "{:?}",
        name_clash(&p)
    );
}

fn motif(name: &str, look: f64) -> String {
    format!(r#"{{"name":"{name}","strokes":[[[0,0],[{look},1]]]}}"#)
}

fn line_using(name: &str, motif: &str) -> String {
    format!(
        r#"{{"name":"{name}","elements":[{{"Motif":{{"motif":"{motif}","size_mm":2}}}}],"rows":[]}}"#
    )
}

fn motifs_named(def: &str) -> Vec<String> {
    fn walk(v: &serde_json::Value, out: &mut Vec<String>) {
        match v {
            serde_json::Value::Object(m) => m.iter().for_each(|(k, x)| match x {
                serde_json::Value::String(s) if k == "motif" => out.push(s.clone()),
                _ => walk(x, out),
            }),
            serde_json::Value::Array(a) => a.iter().for_each(|x| walk(x, out)),
            _ => {}
        }
    }
    let mut out = Vec::new();
    walk(&serde_json::from_str(def).unwrap(), &mut out);
    out
}

#[test]
fn their_lines_keep_drawing_with_their_motif() {
    let (mut yours, mut theirs) = pitfall_pair();
    yours.pattern("motif", "Rock", &motif("Rock", 1.0));
    yours.pattern("line", "Wall", &line_using("Wall", "Rock"));
    theirs.pattern("motif", "Rock", &motif("Rock", 2.0));
    theirs.pattern("line", "Wall", &line_using("Wall", "Rock"));
    theirs.pattern("line", "Edge", &line_using("Edge", "Rock"));
    let wall = theirs.feature("pat:Wall;1;1");
    let edge = theirs.feature("pat:Edge;1;1");
    let c = choices(vec![tie(&yours, &theirs, "A1", "A1")], "N");
    let mut d = merged(&yours.doc, &theirs.doc);
    d.edit(bring_in_actions(&yours.doc, &theirs.doc, &c))
        .unwrap();
    let def = |kind: &str, name: &str| {
        d.entity(cave_draw::patterns::pattern_id(kind, name))
            .unwrap()
            .text(Field::PatternDef)
    };
    let rock = "Rock from Anas iPhone";
    assert_eq!(def("motif", "Rock"), motif("Rock", 1.0));
    let copied: serde_json::Value = serde_json::from_str(&def("motif", rock)).unwrap();
    assert_eq!(copied["name"], rock);
    // their Wall equalled yours, but it draws with their motif: it comes in as a copy that names their motif
    assert_eq!(def("line", "Wall"), line_using("Wall", "Rock"));
    let their_wall = def("line", "Wall from Anas iPhone");
    assert_eq!(motifs_named(&their_wall), vec![rock.to_string()]);
    assert_eq!(
        d.entity(wall).unwrap().text(Field::FeatureStyle),
        "pat:Wall from Anas iPhone;1;1"
    );
    // Edge is theirs alone: kept under its name, now naming their motif
    assert_eq!(motifs_named(&def("line", "Edge")), vec![rock.to_string()]);
    assert_eq!(
        d.entity(edge).unwrap().text(Field::FeatureStyle),
        "pat:Edge;1;1"
    );
    // the copy goes by its new name inside its definition too, so the library holds both
    let w: serde_json::Value = serde_json::from_str(&their_wall).unwrap();
    assert_eq!(w["name"], "Wall from Anas iPhone");
}

#[test]
fn only_features_of_the_clashing_kind_are_restyled() {
    let (mut yours, mut theirs) = pitfall_pair();
    yours.pattern("fill", "Breakdown", "a");
    theirs.pattern("fill", "Breakdown", "b");
    theirs.pattern("line", "Breakdown", "same");
    yours.pattern("line", "Breakdown", "same");
    let area = theirs.feature_of("fill-custom", "pat:Breakdown;1;1");
    let line = theirs.feature("pat:Breakdown;1;1");
    let c = choices(vec![tie(&yours, &theirs, "A1", "A1")], "N");
    let mut d = merged(&yours.doc, &theirs.doc);
    d.edit(bring_in_actions(&yours.doc, &theirs.doc, &c))
        .unwrap();
    assert_eq!(
        d.entity(area).unwrap().text(Field::FeatureStyle),
        "pat:Breakdown from Anas iPhone;1;1"
    );
    assert_eq!(
        d.entity(line).unwrap().text(Field::FeatureStyle),
        "pat:Breakdown;1;1"
    );
}

#[test]
fn a_device_name_never_breaks_a_style() {
    let (mut yours, mut theirs) = pitfall_pair();
    yours.pattern("fill", "Breakdown", "a");
    theirs.pattern("fill", "Breakdown", "b");
    let area = theirs.feature_of("fill-custom", "pat:Breakdown;1;1");
    let mut c = choices(vec![tie(&yours, &theirs, "A1", "A1")], "N");
    c.from_device = " Ana;s phone ".into();
    let mut d = merged(&yours.doc, &theirs.doc);
    d.edit(bring_in_actions(&yours.doc, &theirs.doc, &c))
        .unwrap();
    assert_eq!(
        d.entity(area).unwrap().text(Field::FeatureStyle),
        "pat:Breakdown from Anas phone;1;1"
    );
}

/// Every pattern name in the cave is one a pattern may have.
fn assert_names_valid(d: &Document) {
    for p in d.ids_of(Kind::Pattern) {
        let name = d.entity(p).unwrap().text(Field::PatternName);
        assert!(cave_pattern::valid_name(&name), "{name:?}");
    }
}

#[test]
fn every_copy_made_has_a_valid_pattern_name() {
    assert_names_valid(&brought_in().doc);
    for device in [
        " Ana;s phone ",
        "Ana's iPhone",
        "",
        "';()",
        "An extremely long device name that goes on and on",
    ] {
        let (mut yours, mut theirs) = pitfall_pair();
        yours.pattern("motif", "Rock", &motif("Rock", 1.0));
        yours.pattern("line", "Wall", &line_using("Wall", "Rock"));
        theirs.pattern("motif", "Rock", &motif("Rock", 2.0));
        theirs.pattern("line", "Wall", &line_using("Wall", "Rock"));
        yours.pattern("fill", "A rather long fill name of 33 chr", "a");
        theirs.pattern("fill", "A rather long fill name of 33 chr", "b");
        let mut c = choices(vec![tie(&yours, &theirs, "A1", "A1")], "N");
        c.from_device = device.into();
        let mut d = merged(&yours.doc, &theirs.doc);
        d.edit(bring_in_actions(&yours.doc, &theirs.doc, &c))
            .unwrap();
        // two copies per clash kind at least: none lost to a name collision
        assert_eq!(d.ids_of(Kind::Pattern).len(), 6, "{device:?}");
        assert_names_valid(&d);
    }
}

#[test]
fn a_copy_name_already_used_takes_a_number() {
    let (mut yours, mut theirs) = pitfall_pair();
    yours.pattern("fill", "Breakdown", "a");
    yours.pattern("fill", "Breakdown from Anas iPhone", "yours too");
    theirs.pattern("fill", "Breakdown", "b");
    let area = theirs.feature_of("fill-custom", "pat:Breakdown;1;1");
    let fold = fold_id("cave-of-ana");
    let c = choices(vec![tie(&yours, &theirs, "A1", "A1")], "N");
    let mut d = merged(&yours.doc, &theirs.doc);
    d.edit(bring_in_actions(&yours.doc, &theirs.doc, &c))
        .unwrap();
    let def = |d: &Document, n: &str| {
        d.entity(cave_draw::patterns::pattern_id("fill", n))
            .map(|e| e.text(Field::PatternDef))
    };
    assert_eq!(
        def(&d, "Breakdown from Anas iPhone").as_deref(),
        Some("yours too")
    );
    assert_eq!(
        def(&d, "Breakdown from Anas iPhone 2").as_deref(),
        Some("b")
    );
    assert_eq!(
        d.entity(area).unwrap().text(Field::FeatureStyle),
        "pat:Breakdown from Anas iPhone 2;1;1"
    );
    // a later file changing their pattern again updates that same copy, never a third name
    theirs.doc.take_outbox();
    theirs.pattern("fill", "Breakdown", "c");
    let before = d.clone();
    for op in theirs.doc.take_outbox() {
        d.apply(&op).unwrap();
    }
    d.edit(again_actions(&before, &d, &theirs.doc, fold))
        .unwrap();
    assert_eq!(
        def(&d, "Breakdown from Anas iPhone 2").as_deref(),
        Some("c")
    );
    assert_eq!(def(&d, "Breakdown from Anas iPhone 3"), None);
    assert_eq!(
        def(&d, "Breakdown from Anas iPhone").as_deref(),
        Some("yours too")
    );
}

/// Two caves built with the same sequence of ids, as two survey files imported before every import drew fresh ids.
fn imported_pair() -> (Cave, Cave) {
    let mut y = Cave::new(5);
    let ty = y.trip("Your trip");
    y.leg("1", "2", 10.0, 0.0, ty);
    y.leg("2", "3", 10.0, 90.0, ty);
    let mut t = Cave::new(5);
    let tt = t.trip("Their trip");
    t.leg("1", "2", 7.0, 180.0, tt);
    t.leg("2", "3", 7.0, 270.0, tt);
    (y, restamped(&t, 6))
}

/// `c` as another device made it: the same ids, every write stamped by `actor`.
fn restamped(c: &Cave, actor: u64) -> Cave {
    let mut doc = Document::new(ActorId(actor));
    for mut op in c.doc.snapshot() {
        op.stamp.actor = ActorId(actor);
        doc.apply(&op).unwrap();
    }
    Cave {
        doc,
        n: c.n,
        order: c.order,
    }
}

#[test]
fn caves_that_share_station_shot_or_trip_ids_need_new_ids() {
    let (y, t) = imported_pair();
    let p = preview(&y.doc, &t.doc, &[], None);
    assert!(p.needs_new_ids, "{p:?}");
    assert_eq!(p.new_ids_note, cave_fold::SHARED_IDS);
    assert!(!p.needs_tie, "the refusal is the only thing to say");
    // the same with only the trip shared
    let mut y = Cave::new(5);
    y.trip("Your trip");
    let mut t = Cave::new(5);
    t.trip("Their trip");
    assert!(preview(&y.doc, &restamped(&t, 6).doc, &[], None).needs_new_ids);
}

#[test]
fn an_id_of_one_kind_in_yours_and_another_in_theirs_needs_new_ids() {
    let (y, _) = pitfall_pair();
    let shot = y.doc.ids_of(Kind::Shot)[0];
    let mut t = Cave::new(2);
    t.edit(vec![
        create(shot, Kind::Station),
        set(shot, Field::StationLabel, text("Z1")),
    ]);
    let p = preview(&y.doc, &t.doc, &[], None);
    assert!(p.needs_new_ids, "{p:?}");
}

#[test]
fn shared_derived_ids_do_not_need_new_ids() {
    // the same caver, setting and pattern in both: their ids come from their names, so sharing them is meant
    let (mut y, mut t) = pitfall_pair();
    for c in [&mut y, &mut t] {
        c.caver("Ana Lopez");
        c.setting("scale", "1:500");
        c.pattern("motif", "Rock", &motif("Rock", 1.0));
    }
    let p = preview(&y.doc, &t.doc, &[], None);
    assert!(!p.needs_new_ids, "{p:?}");
    assert!(p.new_ids_note.is_empty());
}

/// A scan of theirs waiting for `A5` means their A5, even where this cave has an A5 of its own and theirs is renamed.
#[test]
fn names_waiting_on_their_sketches_are_tied_to_their_stations() {
    use cave_scans::{PinAt, SketchKind, add_sketch, set_pin, sketch};
    let (yours, mut theirs) = pitfall_pair();
    let s = Id::from_name("their sketch");
    let page = vec![[0.0, 0.0], [90.0, 0.0], [90.0, 90.0]];
    theirs.edit(add_sketch(&theirs.doc, s, "p.png", page, Some(SketchKind::Plan), "").unwrap());
    // named before their A5 was typed: written the way it was then
    let pin = |x: f64, n: &str| cave_scans::Pin {
        x,
        y: 5.0,
        at: PinAt::Name(n.into()),
        seen: None,
    };
    let mut early = Document::new(theirs.doc.actor());
    for op in theirs.doc.snapshot() {
        early.apply(&op).unwrap();
    }
    let a5 = find(&theirs.doc, "A5").unwrap();
    early
        .edit(vec![Action::Remove {
            id: a5,
            kind: Kind::Station,
        }])
        .unwrap();
    theirs.edit(set_pin(&early, s, pin(5.0, "A5")).unwrap());
    theirs.edit(set_pin(&theirs.doc, s, pin(9.0, "Z40")).unwrap());

    let mut doc = Document::new(yours.doc.actor());
    for op in yours.doc.snapshot().iter().chain(&theirs.doc.snapshot()) {
        doc.apply(op).unwrap();
    }
    let c = choices(vec![tie(&yours, &theirs, "A1", "A1")], "N");
    doc.edit(bring_in_actions(&yours.doc, &theirs.doc, &c))
        .unwrap();
    let pins = sketch(&doc, s).unwrap().pins;
    assert_eq!(pins.len(), 2);
    assert!(pins.iter().any(|p| p.at == PinAt::Station(a5)));
    assert_ne!(label(&doc, a5), "A5", "theirs took the prefix");
    assert!(
        pins.iter().any(|p| p.at == PinAt::Name("Z40".into())),
        "a station nobody has keeps waiting"
    );
    assert!(again_actions(&doc, &doc, &theirs.doc, fold_id("cave-of-ana")).is_empty());
}
