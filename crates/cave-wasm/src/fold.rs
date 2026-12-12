//! Bringing another cave into the open one (`cave-fold`): the preview, the bring-in itself and a later file of a cave
//! already brought in. Their ops come in as a sync would add them; then the bring-in's own edits are ONE transaction
//! under the scope `cave`, which no panel undoes.

use crate::{filelog, record_edit};
use cave_doc::{ActorId, Document, Field, Kind, Op};
use cave_fold::{Choices, Preview, Tie};
use cave_oplog::MemoryOpStore;

/// The scope of a bring-in's own edits: no panel undoes it.
pub(crate) const SCOPE: &str = "cave";

/// What `bring_in` answers when theirs has a survey and no tie was made.
pub(crate) const NEEDS_TIE: &str =
    "that cave needs a tie: pick one of its stations that is one of yours";

/// What `bring_in` answers for a file that does not say which cave it is.
pub(crate) const NO_CAVE_ID: &str = "that file does not say which cave it is";

/// What `bring_in_again` answers when the open cave holds no bring-in of that cave.
pub(crate) const NOT_BROUGHT_IN: &str = "that cave has not been brought into this one";

/// The cave a store holds, replayed apart from the open one (the log is not touched).
fn doc_of(store: &MemoryOpStore) -> Result<Document, String> {
    filelog::block_on(cave_oplog::load_report(store, ActorId(1)))
        .map(|(doc, _)| doc)
        .map_err(|e| e.to_string())
}

/// Their cave as it would come into this one: replayed from the rows a bring-in adds, with the stamps it adds them
/// under (`their_id`: their cave id, empty when the file has none).
fn their_doc(store: &MemoryOpStore, their_id: &str) -> Result<Document, String> {
    filelog::their_doc(store, Some(their_id).filter(|id| !id.is_empty()))
}

/// The cave in an image, replayed apart from the open one.
fn doc_of_image(image: &str) -> Result<Document, String> {
    let store = MemoryOpStore::from_image(image).map_err(|e| e.to_string())?;
    doc_of(&store)
}

/// What bringing the cave in `image` into `doc` would do with `ties` and `prefix` (`None`: the offered prefix).
pub(crate) fn preview(
    doc: &Document,
    image: &str,
    ties: &[Tie],
    prefix: Option<&str>,
) -> Result<Preview, String> {
    let (store, their_id) = filelog::their_store(image)?;
    let theirs = their_doc(&store, &their_id)?;
    Ok(cave_fold::preview(doc, &theirs, ties, prefix))
}

/// Runs a bring-in's own actions as one transaction in [`SCOPE`] labelled `label`; gives back its ops.
fn record(
    doc: &mut Document,
    actions: Vec<cave_doc::Action>,
    label: &str,
) -> Result<Vec<Op>, String> {
    if actions.is_empty() {
        return Ok(Vec::new());
    }
    let edit = doc.edit(actions).map_err(|e| format!("{e:?}"))?;
    record_edit(SCOPE, &edit);
    filelog::label_last(SCOPE, label);
    Ok(edit.ops)
}

/// What a bring-in did: how many ops were new, every op applied (theirs, then ours), and why its own step could not
/// be recorded, if it could not (their ops are in the cave all the same).
pub(crate) type Brought = (u64, Vec<Op>, Option<String>);

/// Records a bring-in's own step after their ops came in. A failure cannot take theirs back out, so it is reported as
/// the `problem` beside what did come in (and logged), never as an error.
fn record_after(
    doc: &mut Document,
    added: u64,
    mut ops: Vec<Op>,
    actions: Vec<cave_doc::Action>,
    label: &str,
) -> Brought {
    match record(doc, actions, label) {
        Ok(mine) => {
            ops.extend(mine);
            (added, ops, None)
        }
        Err(e) => {
            let problem =
                format!("their changes came in, but \"{label}\" could not be recorded: {e}");
            tracing::warn!(source = "edit", "{problem}");
            (added, ops, Some(problem))
        }
    }
}

/// Brings the cave in `image` into `doc` with the person's choices: all their transactions, people and actors, then one
/// transaction "Bring in <their name>".
pub(crate) fn bring_in(
    doc: &mut Document,
    image: &str,
    choices: &Choices,
) -> Result<Brought, String> {
    let (store, their_id) = filelog::their_store(image)?;
    if their_id.is_empty() {
        return Err(NO_CAVE_ID.into());
    }
    let theirs = their_doc(&store, &their_id)?;
    let mut choices = choices.clone();
    choices.cave_id = their_id; // the file's own id, so a later file finds the same record
    let p = cave_fold::preview(doc, &theirs, &choices.ties, Some(&choices.prefix));
    if p.needs_new_ids {
        return Err(cave_fold::SHARED_IDS.into());
    }
    if p.needs_tie {
        return Err(NEEDS_TIE.into());
    }
    let before = doc.clone();
    let (added, ops) = filelog::bring_in_log(doc, &store)?;
    // decided on this cave as it was before their ops came in; stamped after them (applying theirs moved the clock on)
    let actions = cave_fold::bring_in_actions(&before, &theirs, &choices);
    let label = format!("Bring in {}", choices.cave_name);
    Ok(record_after(doc, added, ops, actions, &label))
}

/// Brings a later file of a cave already brought into `doc`: their new ops, then (only when something needs it) one
/// transaction "Bring in <their name> again" with the renames and ties the new ops call for.
pub(crate) fn bring_in_again(doc: &mut Document, image: &str) -> Result<Brought, String> {
    let (store, their_id) = filelog::their_store(image)?;
    if their_id.is_empty() {
        return Err(NO_CAVE_ID.into());
    }
    let fold = cave_fold::fold_id(&their_id);
    let Some(name) = doc
        .entity(fold)
        .filter(|e| e.kind() == Kind::CaveFold)
        .map(|e| e.text(Field::FoldCaveName))
    else {
        return Err(NOT_BROUGHT_IN.into());
    };
    let theirs = their_doc(&store, &their_id)?;
    let before = doc.clone();
    let (added, ops) = filelog::bring_in_log(doc, &store)?;
    let actions = cave_fold::again_actions(&before, doc, &theirs, fold);
    Ok(record_after(
        doc,
        added,
        ops,
        actions,
        &format!("Bring in {name} again"),
    ))
}

/// The cave ids of every bring-in record the cave in `image` holds.
pub(crate) fn fold_ids_of_image(image: &str) -> Result<Vec<String>, String> {
    let doc = doc_of_image(image)?;
    let mut ids: Vec<String> = doc
        .ids_of(Kind::CaveFold)
        .into_iter()
        .filter_map(|id| doc.entity(id))
        .map(|e| e.text(Field::FoldCaveId))
        .filter(|id| !id.is_empty())
        .collect();
    ids.sort();
    ids.dedup();
    Ok(ids)
}

/// Whether the open cave's log holds every op of the cave in `image`.
pub(crate) fn holds_all_of_image(image: &str) -> Result<bool, String> {
    let store = MemoryOpStore::from_image(image).map_err(|e| e.to_string())?;
    filelog::holds_all(&store)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        DOC, bring_in, bring_in_again, bring_in_preview, file_image, fold_ids_of_image,
        holds_all_of_image, sync_snapshot, undo,
    };
    use cave_doc::{Action, Value};
    use cave_id::Id;
    use cave_oplog::{AppendCtx, OpStore};

    /// A cave built by hand, edited by its own actor.
    struct Cave {
        doc: Document,
        n: u64,
        trip: Option<Id>,
    }

    impl Cave {
        fn new(actor: u64) -> Self {
            Cave {
                doc: Document::new(ActorId(actor)),
                n: 0,
                trip: None,
            }
        }
        fn id(&mut self, what: &str) -> Id {
            self.n += 1;
            Id::from_name(&format!("{:?}|{what}|{}", self.doc.actor(), self.n))
        }
        fn set(id: Id, field: Field, value: Value) -> Action {
            Action::Set { id, field, value }
        }
        fn station(&mut self, label: &str) -> Id {
            if let Some(s) = station(&self.doc, label) {
                return s;
            }
            let id = self.id("station");
            self.doc
                .edit(vec![
                    Action::Create {
                        id,
                        kind: Kind::Station,
                    },
                    Self::set(id, Field::StationLabel, Value::Text(label.into())),
                ])
                .unwrap();
            id
        }
        fn leg(&mut self, from: &str, to: &str) {
            let trip = match self.trip {
                Some(t) => t,
                None => {
                    let t = self.id("trip");
                    self.doc
                        .edit(vec![
                            Action::Create {
                                id: t,
                                kind: Kind::Trip,
                            },
                            Self::set(t, Field::TripName, Value::Text("Trip".into())),
                        ])
                        .unwrap();
                    self.trip = Some(t);
                    t
                }
            };
            let (f, t) = (self.station(from), self.station(to));
            let id = self.id("shot");
            let n = self.n as f64;
            self.doc
                .edit(vec![
                    Action::Create {
                        id,
                        kind: Kind::Shot,
                    },
                    Self::set(id, Field::ShotTrip, Value::Ref(Some(trip))),
                    Self::set(id, Field::ShotFrom, Value::Ref(Some(f))),
                    Self::set(id, Field::ShotTo, Value::Ref(Some(t))),
                    Self::set(id, Field::ShotDistance, Value::Number(Some(5.0))),
                    Self::set(id, Field::ShotAzimuth, Value::Number(Some(90.0))),
                    Self::set(id, Field::ShotInclination, Value::Number(Some(0.0))),
                    Self::set(id, Field::ShotOrder, Value::Number(Some(n))),
                ])
                .unwrap();
        }
        fn setting(&mut self, key: &str, value: &str) {
            let id = cave_draw::setting_id(key);
            self.doc
                .edit(vec![
                    Action::Create {
                        id,
                        kind: Kind::Setting,
                    },
                    Self::set(id, Field::SettingKey, Value::Text(key.into())),
                    Self::set(id, Field::SettingValue, Value::Text(value.into())),
                ])
                .unwrap();
        }
        /// The cave's file tables, under the cave id `cave_id`.
        fn image(&self, cave_id: &str) -> String {
            let s = MemoryOpStore::new();
            filelog::block_on(cave_oplog::init_store(&s, cave_id, "Theirs", "test")).unwrap();
            filelog::block_on(cave_oplog::save_document(
                &s,
                &self.doc,
                &AppendCtx::default(),
            ))
            .unwrap();
            s.to_image()
        }
    }

    fn station(doc: &Document, label: &str) -> Option<Id> {
        doc.ids_of(Kind::Station).into_iter().find(|s| {
            doc.entity(*s)
                .is_some_and(|e| e.text(Field::StationLabel) == label)
        })
    }

    fn open(f: impl FnOnce(&Document) -> String) -> String {
        DOC.with(|d| f(d.borrow().as_ref().unwrap()))
    }

    /// Opens "yours" (Entrance, A1, A2, C9; scale 1:500) as cave `yours-cave`, and gives "theirs" (Entrance, A1..A3;
    /// scale 1:200, set later than yours).
    fn two_caves() -> Cave {
        let mut yours = Cave::new(3);
        yours.setting("scale", "1:500");
        yours.leg("Entrance", "A1");
        yours.leg("A1", "A2");
        yours.leg("A2", "C9");
        crate::install(yours.doc);
        assert!(file_image("yours-cave", "Yours", "test", 1.0).starts_with('{'));
        let mut theirs = Cave::new(9);
        theirs.leg("Entrance", "A1");
        theirs.leg("A1", "A2");
        theirs.leg("A2", "A3");
        for _ in 0..20 {
            theirs.setting("scale", "1:250");
        }
        theirs.setting("scale", "1:200");
        theirs
    }

    fn choices(theirs: &Cave) -> String {
        let tie = serde_json::json!({
            "theirs": station(&theirs.doc, "Entrance").unwrap().to_string(),
            "yours": open(|d| station(d, "Entrance").unwrap().to_string()),
        });
        serde_json::json!({"cave_id": "their-cave", "cave_name": "Theirs", "from_device": "Ana's iPhone",
            "ties": [tie], "prefix": "N"})
        .to_string()
    }

    fn label_of(their: Id) -> String {
        open(|d| d.entity(their).unwrap().text(Field::StationLabel))
    }

    fn scale() -> String {
        open(|d| {
            d.entity(cave_draw::setting_id("scale"))
                .unwrap()
                .text(Field::SettingValue)
        })
    }

    #[test]
    fn a_preview_changes_nothing() {
        let theirs = two_caves();
        let before = sync_snapshot();
        let p: serde_json::Value =
            serde_json::from_str(&bring_in_preview(&theirs.image("their-cave"), "[]", "")).unwrap();
        assert_eq!(p["needs_tie"], true, "{p}");
        assert_eq!(p["next_prefix"].as_str().map(str::is_empty), Some(false));
        assert!(!p["suggested"].as_array().unwrap().is_empty());
        assert_eq!(p["counts"]["stations"], 4);
        assert_eq!(sync_snapshot(), before);
        // and with a chosen prefix of none: both names kept
        let p = bring_in_preview(&theirs.image("their-cave"), "[]", "\"\"");
        assert!(p.starts_with('{'), "{p}");
    }

    #[test]
    fn a_copy_of_this_cave_and_an_untied_cave_are_refused() {
        let theirs = two_caves();
        let mine = file_image("yours-cave", "Yours", "test", 2.0);
        assert_eq!(
            bring_in(&mine, &choices(&theirs)),
            format!("error: {}", filelog::SAME_CAVE)
        );
        let untied = serde_json::json!({"cave_id": "their-cave", "cave_name": "Theirs",
            "from_device": "", "ties": [], "prefix": "N"})
        .to_string();
        let before = sync_snapshot();
        assert_eq!(
            bring_in(&theirs.image("their-cave"), &untied),
            format!("error: {NEEDS_TIE}")
        );
        assert_eq!(sync_snapshot(), before, "nothing came in");
        assert_eq!(
            bring_in_again(&theirs.image("their-cave")),
            format!("error: {NOT_BROUGHT_IN}")
        );
    }

    #[test]
    fn a_bring_in_adds_theirs_then_one_cave_step_no_panel_undoes() {
        let theirs = two_caves();
        let image = theirs.image("their-cave");
        assert!(!holds_all_of_image(&image));
        let r: serde_json::Value =
            serde_json::from_str(&bring_in(&image, &choices(&theirs))).unwrap();
        assert!(r["added"].as_u64().unwrap() > 0, "{r}");
        assert!(!r["touched"].as_array().unwrap().is_empty());
        assert!(holds_all_of_image(&image));
        // their clashing names take the prefix; the entrance is tied, not renamed
        assert_eq!(label_of(station(&theirs.doc, "A2").unwrap()), "N2");
        assert_eq!(label_of(station(&theirs.doc, "A3").unwrap()), "A3");
        // your setting was re-set after theirs, so it wins although theirs was stamped later than yours
        assert_eq!(scale(), "1:500");
        assert!(!undo("map"), "no panel undoes a bring-in");
        assert_eq!(label_of(station(&theirs.doc, "A2").unwrap()), "N2");
        // one transaction, in the cave scope, named for their cave
        let saved = file_image("yours-cave", "Yours", "test", 3.0);
        let store = MemoryOpStore::from_image(&saved).unwrap();
        let txns = filelog::block_on(store.txns()).unwrap();
        let cave: Vec<_> = txns.iter().filter(|t| t.scope == SCOPE).collect();
        assert_eq!(cave.len(), 1, "{cave:?}");
        assert_eq!(cave[0].label, "Bring in Theirs");
        assert_eq!(fold_ids_of_image(&saved), r#"["their-cave"]"#);
        assert_eq!(fold_ids_of_image(&image), "[]");
        // and the saved cave opens to the same
        assert!(crate::sync_load_image(&saved).contains("true"));
        assert_eq!(scale(), "1:500");
        assert_eq!(label_of(station(&theirs.doc, "A2").unwrap()), "N2");
    }

    #[test]
    fn a_later_file_brings_in_only_whats_new() {
        let mut theirs = two_caves();
        let image = theirs.image("their-cave");
        assert!(bring_in(&image, &choices(&theirs)).starts_with('{'));
        // the same file again: nothing new, no step
        let r: serde_json::Value = serde_json::from_str(&bring_in_again(&image)).unwrap();
        assert_eq!(r["added"], 0, "{r}");
        // their later file surveys on to a C9 of their own: it clashes with yours and takes the prefix
        theirs.leg("A3", "C9");
        let later = theirs.image("their-cave");
        let r: serde_json::Value = serde_json::from_str(&bring_in_again(&later)).unwrap();
        assert!(r["added"].as_u64().unwrap() > 0, "{r}");
        assert!(holds_all_of_image(&later));
        assert_eq!(label_of(station(&theirs.doc, "C9").unwrap()), "N9");
        let saved = file_image("yours-cave", "Yours", "test", 4.0);
        let store = MemoryOpStore::from_image(&saved).unwrap();
        let labels: Vec<String> = filelog::block_on(store.txns())
            .unwrap()
            .into_iter()
            .filter(|t| t.scope == SCOPE)
            .map(|t| t.label)
            .collect();
        assert_eq!(labels, ["Bring in Theirs", "Bring in Theirs again"]);
    }

    #[test]
    fn no_panel_not_even_cave_undoes_a_bring_in() {
        let theirs = two_caves();
        assert!(bring_in(&theirs.image("their-cave"), &choices(&theirs)).starts_with('{'));
        let before = sync_snapshot();
        assert!(!undo(SCOPE));
        assert!(!crate::redo(SCOPE));
        assert!(!undo("map"));
        assert_eq!(sync_snapshot(), before, "nothing changed");
        assert_eq!(label_of(station(&theirs.doc, "A2").unwrap()), "N2");
    }

    #[test]
    fn a_step_that_cannot_be_recorded_is_a_problem_beside_what_came_in() {
        // their cave holds a station at the very id the bring-in record would take: the record cannot be made
        let mut theirs = two_caves();
        let clash = cave_fold::fold_id("their-cave");
        theirs
            .doc
            .edit(vec![
                Action::Create {
                    id: clash,
                    kind: Kind::Station,
                },
                Cave::set(clash, Field::StationLabel, Value::Text("Z1".into())),
            ])
            .unwrap();
        let image = theirs.image("their-cave");
        let r: serde_json::Value =
            serde_json::from_str(&bring_in(&image, &choices(&theirs))).unwrap();
        assert!(r["added"].as_u64().unwrap() > 0, "{r}");
        assert!(
            r["problem"].as_str().unwrap().contains("Bring in Theirs"),
            "{r}"
        );
        assert!(
            holds_all_of_image(&image),
            "their changes are in all the same"
        );
        let saved = file_image("yours-cave", "Yours", "test", 5.0);
        let store = MemoryOpStore::from_image(&saved).unwrap();
        let txns = filelog::block_on(store.txns()).unwrap();
        assert!(
            txns.iter().all(|t| t.scope != SCOPE),
            "no step was recorded"
        );
    }

    #[test]
    fn a_problem_is_only_reported_when_there_is_one() {
        let theirs = two_caves();
        let r: serde_json::Value =
            serde_json::from_str(&bring_in(&theirs.image("their-cave"), &choices(&theirs)))
                .unwrap();
        assert!(r.get("problem").is_none(), "{r}");
    }

    /// The open cave is now edited on device `actor` (native builds give every cave actor 1, as `handoff_tests` notes).
    fn on_device(actor: u64) {
        DOC.with(|d| d.borrow_mut().as_mut().unwrap().set_actor(ActorId(actor)));
    }

    /// Surveys `from` -> `to` in the open cave's only trip through the notebook's own doors: `dist` in metres, as the
    /// notebook hands it over (it is stored in the trip's unit).
    fn notebook_leg(from: &str, to: &str, dist: f64, az: f64) {
        let trip = open(|d| d.ids_of(Kind::Trip)[0].to_string());
        assert_eq!(crate::notebook_add_shot(&trip, from, to, false), "ok");
        let shot = open(|d| {
            let (f, t) = (station(d, from).unwrap(), station(d, to).unwrap());
            d.ids_of(Kind::Shot)
                .into_iter()
                .find(|s| {
                    let e = d.entity(*s).unwrap();
                    e.reference(Field::ShotFrom) == Some(f) && e.reference(Field::ShotTo) == Some(t)
                })
                .unwrap()
                .to_string()
        });
        for (which, v) in [("distance", dist), ("az_fs", az), ("inc_fs", 0.0)] {
            assert_eq!(
                crate::notebook_set_reading(&shot, which, &v.to_string()),
                "ok"
            );
        }
    }

    #[test]
    fn a_cave_started_like_a_phone_brings_its_trip_in() {
        // theirs: started the way a phone starts a cave (name, first trip, feet), then two legs in the notebook
        assert_eq!(crate::new_cave("Theirs", "Their trip", "ft"), "ok");
        on_device(9);
        notebook_leg("1", "2", 3.048, 0.0);
        notebook_leg("2", "3", 3.048, 90.0);
        let image = file_image("their-cave", "Theirs", "test", 1.0);
        let their = doc_of_image(&image).unwrap();
        let their_trip = their.ids_of(Kind::Trip)[0];
        let their_leg = their
            .ids_of(Kind::Shot)
            .into_iter()
            .find(|s| their.entity(*s).unwrap().reference(Field::ShotTo) == station(&their, "3"))
            .unwrap();
        // yours: started the same way, in metres, on another device
        assert_eq!(crate::new_cave("Yours", "Your trip", "m"), "ok");
        on_device(3);
        notebook_leg("1", "2", 5.0, 180.0);
        assert!(file_image("yours-cave", "Yours", "test", 2.0).starts_with('{'));
        let tie = serde_json::json!({
            "theirs": station(&their, "1").unwrap().to_string(),
            "yours": open(|d| station(d, "1").unwrap().to_string()),
        });
        let choices = serde_json::json!({"cave_id": "their-cave", "cave_name": "Theirs",
            "from_device": "", "ties": [tie], "prefix": "N"})
        .to_string();
        let r = bring_in(&image, &choices);
        assert!(r.starts_with('{'), "{r}");
        assert!(holds_all_of_image(&image), "nothing of theirs is left out");
        let check = |d: &Document| {
            let unit = d
                .entity(their_trip)
                .map(|e| e.text(Field::TripDistanceUnit));
            assert_eq!(unit.as_deref(), Some("ft"), "their trip came in");
            let dangling: Vec<_> = cave_doc::validate(d)
                .into_iter()
                .filter(|i| matches!(i, cave_doc::Issue::DanglingReference { .. }))
                .collect();
            assert!(dangling.is_empty(), "{dangling:?}");
            let feet = d.entity(their_leg).unwrap().number(Field::ShotDistance);
            assert!((feet.unwrap() - 10.0).abs() < 1e-9, "{feet:?}");
            let legs = cave_survey::extract(d).legs;
            let leg = legs.iter().find(|l| l.shot == their_leg).unwrap();
            assert!((leg.distance - 3.048).abs() < 1e-9, "{}", leg.distance);
        };
        open(|d| {
            check(d);
            String::new()
        });
        // and the saved cave, opened again, is the same; a later copy of theirs brings nothing more
        let saved = file_image("yours-cave", "Yours", "test", 3.0);
        assert!(crate::sync_load_image(&saved).contains("true"));
        open(|d| {
            check(d);
            String::new()
        });
        let again: serde_json::Value = serde_json::from_str(&bring_in_again(&image)).unwrap();
        assert_eq!(again["added"], 0, "{again}");
    }

    #[test]
    fn a_damaged_row_of_theirs_is_kept_in_quarantine_and_not_held() {
        let theirs = two_caves();
        let mut image: serde_json::Value =
            serde_json::from_str(&theirs.image("their-cave")).unwrap();
        // the last op's hash no longer matches its content
        let ops = image["ops"].as_array_mut().unwrap();
        let row = ops.last_mut().unwrap().as_array_mut().unwrap();
        let hash = row[9].as_str().unwrap().to_string();
        let flipped = if hash.starts_with('0') { "1" } else { "0" };
        row[9] = format!("{flipped}{}", &hash[1..]).into();
        let image = image.to_string();
        let r = bring_in(&image, &choices(&theirs));
        assert!(r.starts_with('{'), "{r}");
        assert!(
            !holds_all_of_image(&image),
            "a damaged change of theirs is not held"
        );
        let saved = file_image("yours-cave", "Yours", "test", 6.0);
        let store = MemoryOpStore::from_image(&saved).unwrap();
        let quarantine = filelog::block_on(store.quarantine()).unwrap();
        assert!(
            quarantine
                .iter()
                .any(|q| q.reason == "the hash does not match the content"),
            "{quarantine:?}"
        );
    }

    /// Opens the Survex text `svx` the way Import does.
    fn import(name: &str, svx: &str) {
        let r: serde_json::Value =
            serde_json::from_str(&crate::formats::import_survey(name, svx, "{}")).unwrap();
        assert_eq!(r["ok"], true, "{r}");
    }

    #[test]
    fn two_imported_caves_never_share_ids() {
        import(
            "theirs.svx",
            "*begin cave\n1 2 10 0 0\n2 3 10 90 0\n3 4 10 90 0\n*end cave\n",
        );
        let image = file_image("their-cave", "Theirs", "test", 1.0);
        let their = doc_of_image(&image).unwrap();
        import(
            "yours.svx",
            "*begin cave\n1 2 5 180 0\n2 3 5 270 0\n*end cave\n",
        );
        assert!(file_image("yours-cave", "Yours", "test", 2.0).starts_with('{'));
        let shared = open(|d| {
            let ids: Vec<Id> = their
                .ids_of(Kind::Station)
                .into_iter()
                .chain(their.ids_of(Kind::Shot))
                .chain(their.ids_of(Kind::Trip))
                .filter(|id| d.entity(*id).is_some())
                .collect();
            format!("{ids:?}")
        });
        assert_eq!(shared, "[]", "shared ids");
        // the suggested tie is their 1 to your 1, and both are named
        let p: serde_json::Value =
            serde_json::from_str(&bring_in_preview(&image, "[]", "")).unwrap();
        assert_eq!(p["needs_new_ids"], false, "{p}");
        let tie = &p["suggested"][0];
        assert_ne!(tie["theirs"], tie["yours"], "{p}");
        let r = bring_in(
            &image,
            &serde_json::json!({"cave_id": "their-cave", "cave_name": "Theirs", "from_device": "",
                "ties": [tie], "prefix": "N"})
            .to_string(),
        );
        assert!(r.starts_with('{'), "{r}");
        assert_eq!(
            open(|d| d.ids_of(Kind::Station).len().to_string()),
            "7",
            "their four and your three, tied at 1"
        );
    }

    #[test]
    fn caves_that_share_ids_are_refused_and_nothing_changes() {
        // yours, opened; theirs: the same ids written by another device (two files imported with one fixed sequence)
        let mut yours = Cave::new(3);
        yours.leg("1", "2");
        yours.leg("2", "3");
        let mut theirs = Cave {
            doc: Document::new(ActorId(9)),
            n: 0,
            trip: None,
        };
        for mut op in yours.doc.snapshot() {
            op.stamp.actor = ActorId(9);
            theirs.doc.apply(&op).unwrap();
        }
        crate::install(yours.doc.clone());
        assert!(file_image("yours-cave", "Yours", "test", 1.0).starts_with('{'));
        let image = theirs.image("their-cave");
        let p: serde_json::Value =
            serde_json::from_str(&bring_in_preview(&image, "[]", "")).unwrap();
        assert_eq!(p["needs_new_ids"], true, "{p}");
        assert_eq!(p["new_ids_note"], cave_fold::SHARED_IDS);
        let tie = serde_json::json!({
            "theirs": station(&theirs.doc, "1").unwrap().to_string(),
            "yours": open(|d| station(d, "1").unwrap().to_string()),
        });
        let choices = serde_json::json!({"cave_id": "their-cave", "cave_name": "Theirs",
            "from_device": "", "ties": [tie], "prefix": "N"})
        .to_string();
        let before = sync_snapshot();
        assert_eq!(
            bring_in(&image, &choices),
            format!("error: {}", cave_fold::SHARED_IDS)
        );
        assert_eq!(sync_snapshot(), before, "nothing came in");
    }

    /// Opens "yours" and gives "theirs", both built the way every cave was before 2026-12-12: first ops stamped by the
    /// starter actor 1 (ids apart). Only yours has a scale (1:500). Yours is then edited on device 3, as in the browser.
    fn old_style_caves() -> Cave {
        let mut yours = Cave::new(1);
        yours.setting("scale", "1:500");
        yours.leg("Entrance", "A1");
        yours.leg("A1", "A2");
        crate::install(yours.doc);
        on_device(3);
        assert!(file_image("yours-cave", "Yours", "test", 1.0).starts_with('{'));
        let mut theirs = Cave::new(1);
        theirs.n = 1000;
        theirs.leg("Entrance", "A1");
        theirs.leg("A1", "A2");
        theirs.leg("A2", "A3");
        theirs
    }

    #[test]
    fn an_old_style_cave_is_judged_by_the_stamps_it_comes_in_with() {
        let mut theirs = old_style_caves();
        let image = theirs.image("their-cave");
        let r = bring_in(&image, &choices(&theirs));
        assert!(r.starts_with('{'), "{r}");
        assert!(holds_all_of_image(&image));
        // the same file again: previewed, it is not refused as sharing ids; brought in again, nothing new
        let tie = serde_json::json!([{
            "theirs": station(&theirs.doc, "Entrance").unwrap().to_string(),
            "yours": open(|d| station(d, "Entrance").unwrap().to_string()),
        }])
        .to_string();
        let p: serde_json::Value =
            serde_json::from_str(&bring_in_preview(&image, &tie, "")).unwrap();
        assert_eq!(p["needs_new_ids"], false, "{p}");
        let again: serde_json::Value = serde_json::from_str(&bring_in_again(&image)).unwrap();
        assert_eq!(again["added"], 0, "{again}");
        // their later file sets a scale of its own; yours was written by YOUR starter actor, not theirs, so it is kept
        for _ in 0..20 {
            theirs.setting("scale", "1:250");
        }
        theirs.setting("scale", "1:200");
        let later = theirs.image("their-cave");
        let again: serde_json::Value = serde_json::from_str(&bring_in_again(&later)).unwrap();
        assert!(again["added"].as_u64().unwrap() > 0, "{again}");
        assert_eq!(scale(), "1:500");
    }
}
