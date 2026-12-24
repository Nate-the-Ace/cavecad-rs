//! The document: every entity, and the one rule for changing them.

use crate::clock::{ActorId, Clock, Stamp};
use crate::entity::{Entity, Lww};
use crate::field::{Field, Kind, Value};
use crate::op::{Action, Op};
use cave_id::Id;
use std::collections::BTreeMap;

/// Why an action was refused. A refused action changes nothing.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum ApplyError {
    /// The value's type does not match the field's.
    TypeMismatch,
    /// A number, point or path coordinate was NaN or infinite, or a path was too short.
    NotFinite,
    /// A local edit names an id that already belongs to an entity of a different kind. (An op from elsewhere that
    /// disagrees about an id's kind is kept, not refused: see [`Document::apply`].)
    KindMismatch(Id),
    /// The op's stamp is beyond [`crate::MAX_COUNTER`], or is exactly [`Stamp::ZERO`] (kept for "never set"): no editor
    /// makes one, so the op is damaged or forged. For a local edit: the clock has no room left for all its actions.
    ClockOutOfRange,
}

/// The result of a local edit: the stamped ops to log or send, and the actions that undo it.
#[derive(Clone, PartialEq, Debug)]
pub struct Edit {
    /// What happened, with stamps. Send these to other editors.
    pub ops: Vec<Op>,
    /// Actions that put everything back, already in the order to apply them.
    pub inverse: Vec<Action>,
}

/// All trips, stations and shots, plus this editor's clock.
#[derive(Clone, Debug)]
pub struct Document {
    pub(crate) entities: BTreeMap<Id, Entity>,
    /// Ops from elsewhere that named an id as another kind than the one it shows, kept per kind (sorted by kind) so
    /// every copy holds the same ops whatever order they arrived in; which kind shows is decided by `pick`.
    pub(crate) others: BTreeMap<Id, Vec<Entity>>,
    pub(crate) clock: Clock,
    /// Local ops not yet taken for sending (see `take_outbox`).
    outbox: Vec<Op>,
    /// How many ops have changed something so far (see `revision`).
    revision: u64,
    /// Every op applied since `start_journal`, in the order applied (local, remote, undo, redo), for the app
    /// to append to the cave file's log. `None` until started, so loading a cave does not keep a second copy of it.
    journal: Option<Vec<Op>>,
}

impl PartialEq for Document {
    /// Two documents are equal when their contents are; clocks are bookkeeping.
    fn eq(&self, other: &Self) -> bool {
        self.entities == other.entities && self.others == other.others
    }
}

impl Document {
    /// An empty document edited by `actor`.
    pub fn new(actor: ActorId) -> Self {
        Document {
            entities: BTreeMap::new(),
            others: BTreeMap::new(),
            clock: Clock::new(actor),
            outbox: Vec::new(),
            revision: 0,
            journal: None,
        }
    }

    /// The editor making local changes.
    pub fn actor(&self) -> ActorId {
        self.clock.actor()
    }

    /// Becomes a different editor from now on. Every device editing the same cave needs its own
    /// actor, or two of them could stamp different edits identically.
    pub fn set_actor(&mut self, actor: ActorId) {
        self.clock.set_actor(actor);
    }

    /// A number that goes up every time an op actually changes something (an op already applied, or
    /// older than what is there, does not count). Equal numbers mean no change in between, which is how
    /// the app knows whether there is anything unsaved.
    pub fn revision(&self) -> u64 {
        self.revision
    }

    /// Starts keeping a journal of every op applied to the document from now on (see `journal`).
    pub fn start_journal(&mut self) {
        self.journal = Some(Vec::new());
    }

    /// The ops applied since `start_journal` (empty when not started).
    pub fn journal(&self) -> &[Op] {
        self.journal.as_deref().unwrap_or(&[])
    }

    /// Hands over the ops applied since `start_journal` or the last call, and keeps journaling. Whoever writes the log
    /// takes them this way, so the journal holds only what is not yet written.
    pub fn take_journal(&mut self) -> Vec<Op> {
        self.journal
            .as_mut()
            .map(std::mem::take)
            .unwrap_or_default()
    }

    /// The ops made locally (including by undo and redo) since the last call, oldest first.
    /// A sync layer sends these to the other editors.
    pub fn take_outbox(&mut self) -> Vec<Op> {
        std::mem::take(&mut self.outbox)
    }

    /// The whole document as ops: applying them to an empty document (any actor) rebuilds it, with
    /// every stamp intact, so it merges cleanly with whatever the others do next.
    pub fn snapshot(&self) -> Vec<Op> {
        let mut ops = Vec::new();
        let all = self.entities.iter().chain(
            self.others
                .iter()
                .flat_map(|(id, v)| v.iter().map(move |e| (id, e))),
        );
        for (id, e) in all {
            if e.exists.stamp > Stamp::ZERO {
                let action = if e.exists.value {
                    Action::Create {
                        id: *id,
                        kind: e.kind,
                    }
                } else {
                    Action::Remove {
                        id: *id,
                        kind: e.kind,
                    }
                };
                ops.push(Op {
                    stamp: e.exists.stamp,
                    action,
                });
            }
            for (field, l) in &e.fields {
                ops.push(Op {
                    stamp: l.stamp,
                    action: Action::Set {
                        id: *id,
                        field: *field,
                        value: l.value.clone(),
                    },
                });
            }
        }
        ops
    }

    /// The actions that turn this document into what `target` holds: what `target` has live and this does not is created,
    /// what differs is set back, and what this has live and `target` does not is removed. Drawing-wide settings are left
    /// alone (the room id, the scale, the location belong to the cave as it is now, not to a version of its survey). Applied
    /// as one edit, this is a restore: the document reads as `target` did, yet nothing is forgotten, because the restore is
    /// itself an edit that every editor receives and can undo.
    pub fn actions_to_reach(&self, target: &Document) -> Vec<Action> {
        let ids: std::collections::BTreeSet<Id> = self
            .entities
            .keys()
            .chain(target.entities.keys())
            .copied()
            .collect();
        let (mut create, mut set, mut remove) = (Vec::new(), Vec::new(), Vec::new());
        for id in ids {
            let mine = self.entities.get(&id);
            let theirs = target.entities.get(&id);
            let Some(kind) = theirs.map(|e| e.kind).or(mine.map(|e| e.kind)) else {
                continue;
            };
            if kind == Kind::Setting || mine.zip(theirs).is_some_and(|(a, b)| a.kind != b.kind) {
                continue;
            }
            let mine_live = mine.is_some_and(|e| e.exists.value);
            let theirs_live = theirs.is_some_and(|e| e.exists.value);
            if theirs_live {
                if !mine_live {
                    create.push(Action::Create { id, kind });
                }
                set_back(&mut set, id, mine, theirs);
            } else if mine_live {
                remove.push(Action::Remove { id, kind });
            } else if [mine, theirs]
                .iter()
                .all(|e| e.is_none_or(|e| e.exists.stamp == Stamp::ZERO))
            {
                // never created nor removed on either side: settings kept at an id made from a name, which are only
                // ever set, are set back too (a removed entity's fields are left as they were)
                set_back(&mut set, id, mine, theirs);
            }
        }
        create.extend(set);
        create.extend(remove);
        create
    }

    /// A live entity, or `None` if absent or removed.
    pub fn entity(&self, id: Id) -> Option<&Entity> {
        self.entities.get(&id).filter(|e| e.is_live())
    }

    /// The entity stored at `id`, live or not: fields set on an id that was never created (or was removed) are kept and
    /// read here. For settings kept at an id made from a name, which are only ever set, never created or removed.
    pub fn any_entity(&self, id: Id) -> Option<&Entity> {
        self.entities.get(&id)
    }

    /// Ids of every entity of one kind held, live or not (see [`Document::any_entity`]), in id order.
    pub fn stored_ids_of(&self, kind: Kind) -> Vec<Id> {
        self.entities
            .iter()
            .filter(|(_, e)| e.kind == kind)
            .map(|(id, _)| *id)
            .collect()
    }

    /// Whether `id` was an entity once and is removed now (re-creating it brings back the fields it had then).
    pub fn was_removed(&self, id: Id) -> bool {
        self.entities.get(&id).is_some_and(|e| !e.is_live())
    }

    /// Ids of all live entities of one kind, in id order.
    pub fn ids_of(&self, kind: Kind) -> Vec<Id> {
        self.entities
            .iter()
            .filter(|(_, e)| e.kind == kind && e.is_live())
            .map(|(id, _)| *id)
            .collect()
    }

    /// The id and kind an action is about, once its value is checked.
    fn target(a: &Action) -> Result<(Id, Kind), ApplyError> {
        match a {
            Action::Create { id, kind } | Action::Remove { id, kind } => Ok((*id, *kind)),
            Action::Set { id, field, value } => {
                if value.value_type() != field.value_type() {
                    return Err(ApplyError::TypeMismatch);
                }
                if !value.is_valid() {
                    return Err(ApplyError::NotFinite);
                }
                Ok((*id, field.kind()))
            }
        }
    }

    /// Moves the clock past a stamp, unless it is another editor's beyond [`crate::FOLLOW_LIMIT`].
    pub(crate) fn observe(&mut self, s: Stamp) {
        if s.counter <= crate::clock::FOLLOW_LIMIT || s.actor == self.clock.actor() {
            self.clock.observe(s);
        }
    }

    /// Decides which kind an id shows when ops disagreed about it: a live one first, then the lower kind. It depends only
    /// on what is held, so every copy agrees whatever order the ops came in, and editing a field never changes it.
    fn pick(&mut self, id: Id) {
        let Some(rest) = self.others.remove(&id) else {
            return;
        };
        let mut all = rest;
        if let Some(shown) = self.entities.remove(&id) {
            all.push(shown);
        }
        let key = |e: &Entity| (!e.exists.value, e.kind);
        let best = (0..all.len())
            .min_by_key(|&i| key(&all[i]))
            .expect("at least one entity");
        let shown = all.swap_remove(best);
        all.sort_by_key(|e| e.kind);
        self.entities.insert(id, shown);
        if !all.is_empty() {
            self.others.insert(id, all);
        }
    }

    /// The entity of `kind` for `id`, shown or kept aside, made blank if there is none yet.
    fn entity_for(&mut self, id: Id, kind: Kind) -> &mut Entity {
        match self.entities.get(&id) {
            None => {
                return self
                    .entities
                    .entry(id)
                    .or_insert_with(|| Entity::blank(kind));
            }
            Some(e) if e.kind == kind => return self.entities.get_mut(&id).expect("present"),
            Some(_) => {}
        }
        let v = self.others.entry(id).or_default();
        let i = match v.iter().position(|e| e.kind == kind) {
            Some(i) => i,
            None => {
                v.push(Entity::blank(kind));
                v.sort_by_key(|e| e.kind);
                v.iter().position(|e| e.kind == kind).expect("just added")
            }
        };
        &mut v[i]
    }

    /// Applies an op from anywhere (this editor or another). Safe to repeat and to reorder: the later stamp wins per
    /// field, and every copy that has the same ops holds the same document, whatever order they came in. Two different
    /// ops with one stamp (damaged, forged, or two devices sharing an actor) are settled by their content; ops that
    /// disagree about an id's kind are all kept, and the id shows a live one (then the lower kind).
    pub fn apply(&mut self, op: &Op) -> Result<(), ApplyError> {
        let (id, kind) = Self::target(&op.action)?;
        if op.stamp.counter > crate::clock::MAX_COUNTER || op.stamp == Stamp::ZERO {
            return Err(ApplyError::ClockOutOfRange);
        }
        self.observe(op.stamp);
        let stamp = op.stamp;
        let e = self.entity_for(id, kind);
        let changed = match &op.action {
            Action::Create { .. } | Action::Remove { .. } => {
                let live = matches!(op.action, Action::Create { .. });
                // one stamp, both ways: Create wins, the same on every copy
                let wins =
                    stamp > e.exists.stamp || (stamp == e.exists.stamp && live && !e.exists.value);
                if wins {
                    e.exists = Lww { value: live, stamp };
                }
                wins
            }
            Action::Set { field, value, .. } => {
                let wins = e.fields.get(field).is_none_or(|old| {
                    stamp > old.stamp
                        || (stamp == old.stamp && tie_rank(value) > tie_rank(&old.value))
                });
                if wins {
                    e.fields.insert(
                        *field,
                        Lww {
                            value: value.clone(),
                            stamp,
                        },
                    );
                }
                wins
            }
        };
        if changed {
            self.revision += 1;
            if self.others.contains_key(&id) {
                self.pick(id);
            }
        }
        // kept even when an older value won: the log holds every op, so copies agree on what was done
        if let Some(j) = self.journal.as_mut() {
            j.push(op.clone());
        }
        Ok(())
    }

    /// Makes a local edit out of one or more actions, all or nothing. Returns the ops (to log
    /// and send) and the inverse (to undo).
    pub fn edit(&mut self, actions: Vec<Action>) -> Result<Edit, ApplyError> {
        // every action is checked before any is applied, with the kinds earlier actions of this edit give new ids
        let mut made: BTreeMap<Id, Kind> = BTreeMap::new();
        for a in &actions {
            let (id, kind) = Self::target(a)?;
            let shown = self
                .entities
                .get(&id)
                .map(|e| e.kind)
                .or(made.get(&id).copied());
            let kept = self
                .others
                .get(&id)
                .is_some_and(|v| v.iter().any(|e| e.kind == kind));
            match shown {
                Some(k) if k != kind && !kept => return Err(ApplyError::KindMismatch(id)),
                Some(_) => {}
                None => {
                    made.insert(id, kind);
                }
            }
        }
        let room = crate::clock::MAX_COUNTER.saturating_sub(self.clock.counter());
        if (actions.len() as u64) > room {
            return Err(ApplyError::ClockOutOfRange);
        }
        let mut ops = Vec::with_capacity(actions.len());
        let mut inverse = Vec::with_capacity(actions.len());
        for action in actions {
            inverse.push(self.inverse_of(&action));
            let op = Op {
                stamp: self.clock.tick(),
                action,
            };
            self.apply(&op)
                .expect("an edit's actions were all checked before any was applied");
            self.outbox.push(op.clone());
            ops.push(op);
        }
        inverse.reverse();
        Ok(Edit { ops, inverse })
    }

    fn inverse_of(&self, a: &Action) -> Action {
        match a {
            Action::Create { id, kind } | Action::Remove { id, kind } => {
                if self.entity(*id).is_some() {
                    Action::Create {
                        id: *id,
                        kind: *kind,
                    }
                } else {
                    Action::Remove {
                        id: *id,
                        kind: *kind,
                    }
                }
            }
            Action::Set { id, field, .. } => {
                let prior: Value = self
                    .entities
                    .get(id)
                    .map(|e| e.get(*field))
                    .unwrap_or_else(|| field.default_value());
                Action::Set {
                    id: *id,
                    field: *field,
                    value: prior,
                }
            }
        }
    }
}

/// Pushes the actions that set each field `mine` and `theirs` differ in back to what `theirs` holds.
fn set_back(set: &mut Vec<Action>, id: Id, mine: Option<&Entity>, theirs: Option<&Entity>) {
    let fields: std::collections::BTreeSet<Field> = mine
        .iter()
        .flat_map(|e| e.fields.keys())
        .chain(theirs.iter().flat_map(|e| e.fields.keys()))
        .copied()
        .collect();
    for field in fields {
        let want = theirs.map_or_else(|| field.default_value(), |e| e.get(field));
        let have = mine.map_or_else(|| field.default_value(), |e| e.get(field));
        if want != have {
            set.push(Action::Set {
                id,
                field,
                value: want,
            });
        }
    }
}

/// Orders two values that arrived with one stamp, so every copy keeps the same one.
fn tie_rank(v: &Value) -> String {
    serde_json::to_string(v).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::clock::Stamp;
    use cave_id::{IdSource, SeqIds};

    fn doc(a: u64) -> Document {
        Document::new(ActorId(a))
    }

    fn set(id: Id, field: Field, value: Value) -> Action {
        Action::Set { id, field, value }
    }

    #[test]
    fn create_and_set_then_read_back() {
        let mut d = doc(1);
        let id = SeqIds::new(1).next_id();
        d.edit(vec![
            Action::Create {
                id,
                kind: Kind::Station,
            },
            set(id, Field::StationLabel, Value::Text("A1".into())),
        ])
        .unwrap();
        assert_eq!(d.entity(id).unwrap().text(Field::StationLabel), "A1");
        assert_eq!(d.ids_of(Kind::Station), vec![id]);
    }

    #[test]
    fn later_stamp_wins_in_any_order() {
        let id = SeqIds::new(1).next_id();
        let lo = Op {
            stamp: Stamp {
                counter: 1,
                actor: ActorId(1),
            },
            action: set(id, Field::StationLabel, Value::Text("old".into())),
        };
        let hi = Op {
            stamp: Stamp {
                counter: 2,
                actor: ActorId(2),
            },
            action: set(id, Field::StationLabel, Value::Text("new".into())),
        };
        let (mut a, mut b) = (doc(9), doc(8));
        a.apply(&lo).unwrap();
        a.apply(&hi).unwrap();
        b.apply(&hi).unwrap();
        b.apply(&lo).unwrap();
        assert_eq!(a, b);
        assert_eq!(a.entities[&id].text(Field::StationLabel), "new");
    }

    #[test]
    fn applying_twice_changes_nothing() {
        let id = SeqIds::new(1).next_id();
        let op = Op {
            stamp: Stamp {
                counter: 1,
                actor: ActorId(1),
            },
            action: Action::Create {
                id,
                kind: Kind::Trip,
            },
        };
        let mut d = doc(2);
        d.apply(&op).unwrap();
        let once = d.clone();
        d.apply(&op).unwrap();
        assert_eq!(d, once);
    }

    #[test]
    fn field_may_arrive_before_create() {
        let id = SeqIds::new(1).next_id();
        let s = Op {
            stamp: Stamp {
                counter: 2,
                actor: ActorId(1),
            },
            action: set(id, Field::TripName, Value::Text("Main".into())),
        };
        let c = Op {
            stamp: Stamp {
                counter: 1,
                actor: ActorId(1),
            },
            action: Action::Create {
                id,
                kind: Kind::Trip,
            },
        };
        let mut d = doc(2);
        d.apply(&s).unwrap();
        assert!(d.entity(id).is_none());
        d.apply(&c).unwrap();
        assert_eq!(d.entity(id).unwrap().text(Field::TripName), "Main");
    }

    #[test]
    fn bad_edits_are_refused_whole() {
        let mut d = doc(1);
        let mut ids = SeqIds::new(1);
        let (a, b) = (ids.next_id(), ids.next_id());
        let before = d.clone();
        let err = d
            .edit(vec![
                Action::Create {
                    id: a,
                    kind: Kind::Station,
                },
                set(b, Field::StationLabel, Value::Number(Some(1.0))),
            ])
            .unwrap_err();
        assert_eq!(err, ApplyError::TypeMismatch);
        assert_eq!(d, before);
        assert_eq!(
            d.edit(vec![set(
                a,
                Field::ShotDistance,
                Value::Number(Some(f64::NAN))
            )])
            .unwrap_err(),
            ApplyError::NotFinite
        );
    }

    #[test]
    fn id_cannot_change_kind() {
        let mut d = doc(1);
        let id = SeqIds::new(1).next_id();
        d.edit(vec![Action::Create {
            id,
            kind: Kind::Station,
        }])
        .unwrap();
        assert_eq!(
            d.edit(vec![Action::Create {
                id,
                kind: Kind::Shot
            }])
            .unwrap_err(),
            ApplyError::KindMismatch(id)
        );
    }

    #[test]
    fn an_op_naming_another_kind_never_blocks_undo() {
        let mut d = doc(1);
        let id = SeqIds::new(1).next_id();
        d.edit(vec![Action::Create {
            id,
            kind: Kind::Station,
        }])
        .unwrap();
        // from elsewhere: the same id as a removed shot, kept aside, the live station still shows
        d.apply(&Op {
            stamp: Stamp {
                counter: 1,
                actor: ActorId(2),
            },
            action: Action::Remove {
                id,
                kind: Kind::Shot,
            },
        })
        .unwrap();
        assert_eq!(d.entity(id).map(|e| e.kind()), Some(Kind::Station));
        let removed = d
            .edit(vec![Action::Remove {
                id,
                kind: Kind::Station,
            }])
            .unwrap();
        assert!(d.entity(id).is_none());
        d.edit(removed.inverse)
            .expect("undo brings the station back");
        assert_eq!(d.entity(id).map(|e| e.kind()), Some(Kind::Station));
    }

    #[test]
    fn remove_then_recreate() {
        let mut d = doc(1);
        let id = SeqIds::new(1).next_id();
        d.edit(vec![Action::Create {
            id,
            kind: Kind::Station,
        }])
        .unwrap();
        d.edit(vec![Action::Remove {
            id,
            kind: Kind::Station,
        }])
        .unwrap();
        assert!(d.entity(id).is_none());
        d.edit(vec![Action::Create {
            id,
            kind: Kind::Station,
        }])
        .unwrap();
        assert!(d.entity(id).is_some());
    }

    #[test]
    fn unmeasured_survives_a_set() {
        let mut d = doc(1);
        let id = SeqIds::new(1).next_id();
        d.edit(vec![
            Action::Create {
                id,
                kind: Kind::Shot,
            },
            set(id, Field::ShotLeft, Value::Number(Some(0.0))),
        ])
        .unwrap();
        assert_eq!(d.entity(id).unwrap().number(Field::ShotLeft), Some(0.0));
        d.edit(vec![set(id, Field::ShotLeft, Value::Number(None))])
            .unwrap();
        assert_eq!(d.entity(id).unwrap().number(Field::ShotLeft), None);
    }

    /// A document rebuilt from another's ops: what an earlier version of a cave is.
    fn rebuilt(from: &Document) -> Document {
        let mut d = doc(9);
        for op in from.snapshot() {
            d.apply(&op).unwrap();
        }
        d
    }

    fn label(d: &Document, id: Id) -> Option<String> {
        d.entity(id).map(|e| e.text(Field::StationLabel))
    }

    #[test]
    fn restoring_makes_the_document_read_as_the_earlier_version_and_can_be_undone() {
        let mut ids = SeqIds::new(1);
        let (a, b, c) = (ids.next_id(), ids.next_id(), ids.next_id());
        let mut live = doc(1);
        live.edit(vec![
            Action::Create {
                id: a,
                kind: Kind::Station,
            },
            set(a, Field::StationLabel, Value::Text("A1".into())),
            Action::Create {
                id: b,
                kind: Kind::Station,
            },
            set(b, Field::StationLabel, Value::Text("B".into())),
        ])
        .unwrap();
        let before = rebuilt(&live); // the version to go back to
        // later edits: one station renamed, one removed, one added
        live.edit(vec![
            set(a, Field::StationLabel, Value::Text("changed".into())),
            Action::Remove {
                id: b,
                kind: Kind::Station,
            },
            Action::Create {
                id: c,
                kind: Kind::Station,
            },
            set(c, Field::StationLabel, Value::Text("new".into())),
        ])
        .unwrap();
        assert_eq!(label(&live, a).as_deref(), Some("changed"));
        let actions = live.actions_to_reach(&before);
        let restore = live.edit(actions).unwrap();
        assert_eq!(
            label(&live, a).as_deref(),
            Some("A1"),
            "a renamed station reads as it did"
        );
        assert_eq!(
            label(&live, b).as_deref(),
            Some("B"),
            "a removed one is back"
        );
        assert!(live.entity(c).is_none(), "one added since is gone");
        assert!(
            live.actions_to_reach(&before).is_empty(),
            "restoring twice finds nothing left to do"
        );
        // the restore is an edit like any other: it can be undone, and nothing before it was lost
        live.edit(restore.inverse).unwrap();
        assert_eq!(label(&live, a).as_deref(), Some("changed"));
        assert!(live.entity(c).is_some());
    }

    #[test]
    fn any_entity_reads_fields_set_on_an_id_never_created() {
        let id = SeqIds::new(1).next_id();
        let mut d = doc(1);
        let e = d
            .edit(vec![set(id, Field::LayerHidden, Value::Flag(true))])
            .unwrap();
        assert!(d.entity(id).is_none(), "set alone does not make it live");
        assert!(d.any_entity(id).unwrap().flag(Field::LayerHidden));
        assert!(d.ids_of(Kind::Layer).is_empty());
        assert_eq!(d.stored_ids_of(Kind::Layer), vec![id]);
        d.edit(e.inverse).unwrap();
        assert!(!d.any_entity(id).unwrap().flag(Field::LayerHidden));
    }

    #[test]
    fn restoring_sets_back_fields_kept_on_an_entity_that_is_not_live() {
        let id = SeqIds::new(1).next_id();
        let mut live = doc(1);
        let before = rebuilt(&live);
        live.edit(vec![set(id, Field::LayerLocked, Value::Flag(true))])
            .unwrap();
        live.edit(live.actions_to_reach(&before)).unwrap();
        assert!(!live.any_entity(id).unwrap().flag(Field::LayerLocked));
        assert!(live.actions_to_reach(&before).is_empty());
    }

    #[test]
    fn restoring_leaves_the_drawing_wide_settings_alone() {
        let mut ids = SeqIds::new(1);
        let (a, key) = (ids.next_id(), ids.next_id());
        let mut live = doc(1);
        live.edit(vec![Action::Create {
            id: a,
            kind: Kind::Station,
        }])
        .unwrap();
        let before = rebuilt(&live);
        live.edit(vec![
            Action::Create {
                id: key,
                kind: Kind::Setting,
            },
            set(key, Field::SettingValue, Value::Text("room".into())),
        ])
        .unwrap();
        assert!(
            live.actions_to_reach(&before).is_empty(),
            "a setting made since is not a part of the survey's version"
        );
    }
}
