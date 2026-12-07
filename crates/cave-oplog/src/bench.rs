//! The repair bench: where the damaged stretch of a recovered cave is worked on apart from the cave, one step at a
//! time, and then put back.
//!
//! A recovered cave holds every change that still checks out; the damaged ones wait in its quarantine (`repair`). The
//! bench shows the stretch of the log they sit in as a **section**: the steps (one edit each) from the first damaged one
//! to the last, the sound steps between them included, in the order they were made. A repair is not applied when it is
//! found. It is **staged** on the bench, where it can be looked at, replaced or taken off again, and the cave can be
//! previewed as it was at any step with what is staged counted in ([`Bench::doc_at`]). Only [`Bench::put_back`] changes
//! the cave and its log, all at once.
//!
//! The four ways a change gets onto the bench, surest first, are the routes of `repair`: found whole in another copy,
//! found again from its hash, accepted as it reads (a person's call), typed again by hand (a new edit). A change can also
//! be left out for good.

use crate::error::OplogError;
use crate::repair::{accept_as_read, open_parts, repair_by_hash, settle, sound_rows_missing_from};
use crate::row::{Decoded, OpRow, Upcasters, decode_row};
use crate::store::OpStore;
use crate::txn::{AppendCtx, TxnBatch, TxnMeta};
use cave_doc::{Action, ActorId, Document, Field, Kind, Stamp, Value, ValueType};
use cave_id::Id;
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet};

/// The `meta` key listing the changes that were accepted as they read (not proven to be what was written), as a JSON
/// array of `"actor:clock"`, so history can say so.
pub const ACCEPTED_KEY: &str = "repairs_accepted";

/// How a change got onto the bench.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum How {
    /// Found whole in another copy of the cave. Exact.
    Copy,
    /// Found again from its hash. Exact.
    Hash,
    /// Accepted as it reads now. Not proven to be what was written.
    Accepted,
    /// Typed again by a person: goes back as a new edit.
    Retyped,
    /// Left out for good.
    LeftOut,
}

/// One staged repair.
#[derive(Clone, PartialEq, Debug)]
struct Staged {
    how: How,
    /// Where it came from, for the person ("the copy kept 10 minutes before", a file's name).
    source: String,
    /// The row to put back (`Copy`, `Hash`, `Accepted`).
    row: Option<OpRow>,
    /// The transaction's description as the other copy had it.
    meta: Option<TxnMeta>,
    /// The value to set (`Retyped`).
    retype: Option<(Id, Field, Value)>,
    /// The damaged row this answers (for a retype and a leave-out, which put no row back), to place it in its step.
    of: Option<OpRow>,
}

/// The repairs staged for one recovered cave. Lives beside the open cave; nothing in it is saved until it is put back.
#[derive(Default)]
pub struct Bench {
    staged: BTreeMap<(u64, u64), Staged>,
}

/// One change of a step, as the bench shows it.
#[derive(Clone, PartialEq, Debug, Serialize)]
pub struct Change {
    /// `actor:clock`, the handle every bench action takes.
    pub key: String,
    /// `sound` (in the cave), `damaged` (open: nothing staged for it) or `staged`.
    pub state: &'static str,
    /// What had happened to it in the damaged file: `damaged` (it was there, but its content no longer matched its
    /// hash), `missing` (it was not there at all and another copy gave it back), or empty for a sound change.
    pub lost: &'static str,
    /// How it was staged.
    pub how: Option<How>,
    /// Where the staged repair came from.
    pub source: String,
    /// `create`, `remove` or `set` (as read, for a damaged change).
    pub kind: String,
    /// The setting changed, in plain words ("team note"); empty for a create or remove.
    pub field: String,
    /// The object's id as text.
    pub target: String,
    /// The object in plain words ("Station A5").
    pub what: String,
    /// The value as it reads now (a damaged change: what is left of it).
    pub value: String,
    /// The value staged to go back, when that differs from what reads now.
    pub proposed: Option<String>,
    /// True when a damaged change still reads as a change (it can be accepted as read).
    pub reads: bool,
    /// `text` or `number` when the value can be typed again by hand; `None` when it cannot (a drawn line, a damaged
    /// field name).
    pub retype: Option<&'static str>,
}

/// One step of the section: an edit (a transaction) with its changes.
#[derive(Clone, PartialEq, Debug, Serialize)]
pub struct Step {
    /// The editor (as text: it may not fit a JavaScript number).
    pub actor: String,
    /// The transaction (the clock of its first change), as text.
    pub txn: String,
    /// The clock of its last change, as text: the cave "at this step" is every change up to it.
    pub until: String,
    /// What the edit was (`undo`, `redo`, or empty when the app did not name it).
    pub label: String,
    /// The panel it was made in.
    pub scope: String,
    /// Who made it, when the file says.
    pub who: String,
    /// When this copy recorded it (milliseconds since 1970), for display.
    pub when: Option<i64>,
    /// `sound`, `damaged` (something in it is still open) or `staged` (everything damaged in it has a repair staged).
    pub state: &'static str,
    /// Its changes, in the order they were made (at most [`SHOWN`] of the sound ones).
    pub changes: Vec<Change>,
    /// Sound changes not listed.
    pub more: u32,
}

/// How many sound changes of a step are listed (a step can be an import of thousands).
pub const SHOWN: usize = 40;

/// The damaged stretch of the log, step by step.
#[derive(Clone, PartialEq, Debug, Serialize, Default)]
pub struct Section {
    /// Sound steps before the section: the cave builds cleanly from them.
    pub before: u32,
    /// Sound steps after it.
    pub after: u32,
    /// Damaged changes with nothing staged for them.
    pub open: u32,
    /// Repairs staged and not yet put back.
    pub staged: u32,
    /// Changes the damaged file no longer had at all when the cave was recovered (another copy may still have them).
    pub missing: u64,
    /// The steps, oldest first. Empty when nothing is damaged and nothing is staged.
    pub steps: Vec<Step>,
}

/// What putting the bench back did.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Serialize)]
pub struct PutBack {
    /// Changes restored exactly (from another copy or from their hash).
    pub restored: u32,
    /// Changes accepted as they read.
    pub accepted: u32,
    /// Changes typed again.
    pub retyped: u32,
    /// Changes left out for good.
    pub left_out: u32,
}

fn key_text(k: (u64, u64)) -> String {
    format!("{}:{}", k.0, k.1)
}

/// Reads a bench handle (`actor:clock`) back.
pub fn parse_key(s: &str) -> Option<(u64, u64)> {
    let (a, c) = s.split_once(':')?;
    Some((a.parse().ok()?, c.parse().ok()?))
}

/// A field's name as people say it: `StationTeamNote` on a station is "team note".
fn plain_field(field: &str, kind: Option<Kind>) -> String {
    let rest = kind
        .map(|k| format!("{k:?}"))
        .and_then(|k| field.strip_prefix(k.as_str()))
        .filter(|r| !r.is_empty())
        .unwrap_or(field);
    let mut out = String::new();
    for c in rest.chars() {
        if c.is_uppercase() && !out.is_empty() {
            out.push(' ');
        }
        out.extend(c.to_lowercase());
    }
    clip(&out)
}

/// The object a change belongs to, in plain words, from the cave as it is now.
fn plain_target(doc: &Document, target: &str) -> String {
    let Some(e) = target.parse::<Id>().ok().and_then(|id| doc.entity(id)) else {
        return "something no longer in the cave".into();
    };
    let label = |id: Option<Id>| {
        id.and_then(|i| doc.entity(i))
            .map(|s| s.text(Field::StationLabel))
            .filter(|l| !l.is_empty())
            .unwrap_or_else(|| "?".into())
    };
    match e.kind() {
        Kind::Station => match label(target.parse().ok()).as_str() {
            "?" => "A station with no name".into(),
            l => format!("Station {l}"),
        },
        Kind::Shot => format!(
            "Shot {} to {}",
            label(e.reference(Field::ShotFrom)),
            label(e.reference(Field::ShotTo))
        ),
        Kind::Trip => {
            let name = e.text(Field::TripName);
            if name.is_empty() {
                "A trip".into()
            } else {
                format!("Trip {name}")
            }
        }
        Kind::Feature => {
            let kind = e.text(Field::FeatureType);
            if kind.is_empty() {
                "A drawn line".into()
            } else {
                format!("A drawn {kind}")
            }
        }
        other => format!("{other:?}"),
    }
}

/// Is the object a change belongs to in the cave now?
fn doc_has(doc: &Document, target: &str) -> bool {
    target
        .parse::<Id>()
        .ok()
        .and_then(|id| doc.entity(id))
        .is_some()
}

/// A payload's value in a few words.
fn plain_value(payload: &str) -> String {
    let Ok(v) = serde_json::from_str::<serde_json::Value>(payload) else {
        // damaged past reading as JSON: what is left of the value itself, without the wrapping it came in
        let inner = payload
            .strip_prefix("{\"v\":{\"")
            .and_then(|rest| rest.split_once("\":"))
            .map(|(_, value)| value.trim_end_matches('}').trim_matches('"'))
            .unwrap_or(payload);
        return clip(inner);
    };
    if let Some(k) = v.get("k").and_then(|k| k.as_str()) {
        return k.to_string();
    }
    let Some((name, inner)) = v
        .get("v")
        .and_then(|x| x.as_object())
        .and_then(|o| o.iter().next())
    else {
        return clip(payload);
    };
    match (name.as_str(), inner) {
        ("Text", serde_json::Value::String(s)) => clip(s),
        ("Number", serde_json::Value::Null) => "not measured".into(),
        ("Number", n) => n.to_string(),
        ("Flag", serde_json::Value::Bool(b)) => if *b { "yes" } else { "no" }.into(),
        (_, serde_json::Value::Null) => "nothing".into(),
        ("Ref", _) => "a link to another object".into(),
        ("Point", _) => "a position".into(),
        ("Path", _) | ("Anchored", _) => "a drawn line".into(),
        ("Map", _) => "a set of tags".into(),
        _ => clip(&inner.to_string()),
    }
}

/// Text for showing: at most 120 characters, and what cannot be shown (control characters, bytes that are not text,
/// which damage leaves behind) as one `·` per run, so a damaged value reads as damaged and not as noise.
fn clip(s: &str) -> String {
    let mut out = String::new();
    let mut shown = 0;
    let mut in_run = false;
    for c in s.chars() {
        if shown >= 120 {
            out.push('…');
            break;
        }
        if c.is_control() || c == '\u{fffd}' {
            if !in_run {
                out.push('·');
                shown += 1;
            }
            in_run = true;
        } else {
            out.push(c);
            shown += 1;
            in_run = false;
        }
    }
    out
}

fn field_of(row: &OpRow) -> Option<Field> {
    serde_json::from_value(serde_json::Value::String(row.field.clone())).ok()
}

impl Bench {
    /// An empty bench.
    pub fn new() -> Bench {
        Bench::default()
    }

    /// How many repairs are staged.
    pub fn staged(&self) -> usize {
        self.staged.len()
    }

    /// Takes everything off the bench (nothing was applied, so nothing is undone).
    pub fn clear(&mut self) {
        self.staged.clear();
    }

    /// Takes one staged repair off the bench. False when there was none under that handle.
    pub fn unstage(&mut self, key: (u64, u64)) -> bool {
        self.staged.remove(&key).is_some()
    }

    /// Route 1. Stages every sound change `other` (another copy of the cave) holds that this cave lacks: damaged ones
    /// and ones that went missing altogether. A change already staged from a surer or equal source is left as it is.
    /// Returns how many were staged. The caller makes sure `other` is a copy of the same cave.
    pub async fn from_copy<S: OpStore, T: OpStore>(
        &mut self,
        store: &S,
        other: &T,
        source: &str,
    ) -> Result<u32, OplogError> {
        let metas: BTreeMap<(u64, u64), TxnMeta> = other
            .txns()
            .await
            .unwrap_or_default()
            .into_iter()
            .map(|t| ((t.actor, t.txn), t))
            .collect();
        let rows = sound_rows_missing_from(store, other).await?;
        Ok(self.stage_rows(rows, &metas, How::Copy, source))
    }

    /// Route 1, from changes that carry no hash of their own (the server's history of a cave): each is taken as the
    /// change it says it is. Stages those this cave lacks; returns how many.
    pub async fn from_ops<S: OpStore>(
        &mut self,
        store: &S,
        ops: &[cave_doc::Op],
        source: &str,
    ) -> Result<u32, OplogError> {
        let held: BTreeSet<(u64, u64)> = store
            .read_ops(0)
            .await?
            .iter()
            .map(|(_, r)| r.semantic_key())
            .collect();
        let rows: Vec<OpRow> = ops
            .iter()
            .map(crate::encode)
            .filter(|r| !held.contains(&r.semantic_key()))
            .collect();
        Ok(self.stage_rows(rows, &BTreeMap::new(), How::Copy, source))
    }

    fn stage_rows(
        &mut self,
        rows: Vec<OpRow>,
        metas: &BTreeMap<(u64, u64), TxnMeta>,
        how: How,
        source: &str,
    ) -> u32 {
        let mut n = 0;
        for row in rows {
            let key = row.semantic_key();
            // an exact repair already staged stays; anything less sure is replaced by an exact one
            if self
                .staged
                .get(&key)
                .is_some_and(|s| matches!(s.how, How::Copy | How::Hash))
            {
                continue;
            }
            let meta = metas.get(&(row.actor, row.txn)).cloned();
            self.staged.insert(
                key,
                Staged {
                    how,
                    source: source.to_string(),
                    row: Some(row),
                    meta,
                    retype: None,
                    of: None,
                },
            );
            n += 1;
        }
        n
    }

    /// Route 2. Tries to find each open damaged change again from its hash, sharing `work` between them, and stages
    /// the ones found. Returns how many.
    pub async fn try_hash<S: OpStore>(&mut self, store: &S, work: u64) -> Result<u32, OplogError> {
        let parts: Vec<OpRow> = open_parts(store)
            .await?
            .into_iter()
            .filter(|p| {
                !self
                    .staged
                    .get(&p.semantic_key())
                    .is_some_and(|s| matches!(s.how, How::Copy | How::Hash))
            })
            .collect();
        let each = work / parts.len().max(1) as u64;
        let mut n = 0;
        for part in parts {
            if let Some(fixed) = repair_by_hash(&part, each) {
                // (the stamp itself may have been what was damaged: the repaired row is staged under the stamp it has now,
                // and the damaged entry is answered by it)
                let found = fixed.semantic_key();
                let staged = Staged {
                    how: How::Hash,
                    source: "its own hash".into(),
                    row: Some(fixed),
                    meta: None,
                    retype: None,
                    of: Some(part.clone()),
                };
                self.staged.remove(&part.semantic_key());
                self.staged.insert(found, staged);
                n += 1;
            }
        }
        Ok(n)
    }

    async fn part<S: OpStore>(store: &S, key: (u64, u64)) -> Result<OpRow, OplogError> {
        open_parts(store)
            .await?
            .into_iter()
            .find(|p| p.semantic_key() == key)
            .ok_or_else(|| OplogError::Apply("that damaged change is not open any more".into()))
    }

    /// Route 3. Stages a damaged change as it reads now. Refused when it does not read as a change at all.
    pub async fn accept<S: OpStore>(
        &mut self,
        store: &S,
        key: (u64, u64),
    ) -> Result<(), OplogError> {
        let part = Self::part(store, key).await?;
        let row = accept_as_read(&part).ok_or_else(|| {
            OplogError::Apply("what is left of it does not read as a change".into())
        })?;
        self.staged.insert(
            key,
            Staged {
                how: How::Accepted,
                source: "accepted as it reads".into(),
                row: Some(row),
                meta: None,
                retype: None,
                of: Some(part),
            },
        );
        Ok(())
    }

    /// Route 4. Stages a value typed by a person for a damaged change: it goes back as a new edit of that setting.
    /// Only for a text or a number, on a change whose object and setting can still be read.
    pub async fn retype<S: OpStore>(
        &mut self,
        store: &S,
        key: (u64, u64),
        text: &str,
    ) -> Result<(), OplogError> {
        let part = Self::part(store, key).await?;
        let no = |why: &str| OplogError::Apply(why.to_string());
        if part.kind != "set" {
            return Err(no("only a changed value can be typed again"));
        }
        let id: Id = part
            .target_id
            .parse()
            .map_err(|_| no("the object it belonged to can no longer be told"))?;
        let field =
            field_of(&part).ok_or_else(|| no("the setting it changed can no longer be told"))?;
        let value = match field.value_type() {
            ValueType::Text => Value::Text(text.to_string()),
            ValueType::Number => {
                let t = text.trim();
                if t.is_empty() {
                    Value::Number(None)
                } else {
                    let n: f64 = t.parse().map_err(|_| no("that is not a number"))?;
                    if !n.is_finite() {
                        return Err(no("that is not a number"));
                    }
                    Value::Number(Some(n))
                }
            }
            _ => return Err(no("this kind of value cannot be typed")),
        };
        self.staged.insert(
            key,
            Staged {
                how: How::Retyped,
                source: "typed again".into(),
                row: None,
                meta: None,
                retype: Some((id, field, value)),
                of: Some(part),
            },
        );
        Ok(())
    }

    /// Stages leaving a damaged change out for good.
    pub async fn leave_out<S: OpStore>(
        &mut self,
        store: &S,
        key: (u64, u64),
    ) -> Result<(), OplogError> {
        let part = Self::part(store, key).await?;
        self.staged.insert(
            key,
            Staged {
                how: How::LeftOut,
                source: "left out".into(),
                row: None,
                meta: None,
                retype: None,
                of: Some(part),
            },
        );
        Ok(())
    }

    /// The damaged entries answered by something staged (a repair found from its hash may sit under another stamp than
    /// the damaged entry, when the stamp was what was damaged).
    fn answered(&self) -> BTreeSet<(u64, u64)> {
        self.staged
            .iter()
            .flat_map(|(k, s)| [Some(*k), s.of.as_ref().map(OpRow::semantic_key)])
            .flatten()
            .collect()
    }

    /// The damaged stretch of the log, step by step, with what is staged shown in place. `doc` is the cave as it is
    /// now (for the names of things).
    pub async fn section<S: OpStore>(
        &self,
        store: &S,
        doc: &Document,
    ) -> Result<Section, OplogError> {
        let up = Upcasters::builtin();
        let answered = self.answered();
        let parts = open_parts(store).await?;
        let metas: BTreeMap<(u64, u64), TxnMeta> = store
            .txns()
            .await?
            .into_iter()
            .map(|t| ((t.actor, t.txn), t))
            .collect();
        let names: BTreeMap<u64, String> = store
            .actors()
            .await
            .unwrap_or_default()
            .into_iter()
            .map(|a| (a.actor, a.name))
            .collect();
        // every step: (txn clock, actor) -> its rows, each with where it stands
        struct Line {
            row: OpRow,
            lost: &'static str,
            state: &'static str,
            staged: Option<Staged>,
            key: (u64, u64),
        }
        let mut steps: BTreeMap<(u64, u64), Vec<Line>> = BTreeMap::new();
        for (_, row) in store.read_ops(0).await? {
            let key = row.semantic_key();
            steps.entry((row.txn, row.actor)).or_default().push(Line {
                row,
                lost: "",
                state: "sound",
                staged: None,
                key,
            });
        }
        let damaged: BTreeMap<(u64, u64), OpRow> = parts
            .iter()
            .map(|p| (p.semantic_key(), p.clone()))
            .collect();
        let mut open = 0;
        for part in parts {
            let key = part.semantic_key();
            if answered.contains(&key) {
                continue; // shown by what is staged for it
            }
            open += 1;
            steps.entry((part.txn, part.actor)).or_default().push(Line {
                row: part,
                lost: "damaged",
                state: "damaged",
                staged: None,
                key,
            });
        }
        for (key, s) in &self.staged {
            // a repair is shown in the step of the change it answers, against what was left of that change
            let Some(row) =
                s.of.clone()
                    .or_else(|| damaged.get(key).cloned())
                    .or_else(|| s.row.clone())
            else {
                continue;
            };
            let place = s
                .meta
                .as_ref()
                .map(|m| (m.txn, m.actor))
                .unwrap_or((row.txn, row.actor));
            // it answers a damaged change when one is named or one sits under its stamp; otherwise the file had lost it
            let lost = if s.of.is_some() || damaged.contains_key(key) {
                "damaged"
            } else {
                "missing"
            };
            steps.entry(place).or_default().push(Line {
                row,
                lost,
                state: "staged",
                staged: Some(s.clone()),
                key: *key,
            });
        }
        let ordered: Vec<((u64, u64), Vec<Line>)> = steps.into_iter().collect();
        let touched = |lines: &[Line]| lines.iter().any(|l| l.state != "sound");
        let first = ordered.iter().position(|(_, l)| touched(l));
        let last = ordered.iter().rposition(|(_, l)| touched(l));
        let mut out = Section {
            open,
            staged: self.staged.len() as u32,
            missing: store
                .meta("recovered_missing")
                .await?
                .and_then(|m| m.parse().ok())
                .unwrap_or(0),
            ..Section::default()
        };
        let (Some(first), Some(last)) = (first, last) else {
            out.before = ordered.len() as u32;
            return Ok(out);
        };
        out.before = first as u32;
        out.after = (ordered.len() - 1 - last) as u32;
        for ((txn, actor), mut lines) in ordered.into_iter().skip(first).take(last - first + 1) {
            lines.sort_by_key(|l| (l.row.clock, l.state != "sound"));
            let until = lines.iter().map(|l| l.row.clock).max().unwrap_or(txn);
            let meta = metas.get(&(actor, txn)).or_else(|| {
                lines
                    .iter()
                    .find_map(|l| l.staged.as_ref().and_then(|s| s.meta.as_ref()))
            });
            let state = if lines.iter().any(|l| l.state == "damaged") {
                "damaged"
            } else if lines.iter().any(|l| l.state == "staged") {
                "staged"
            } else {
                "sound"
            };
            let mut changes = Vec::new();
            let mut more = 0;
            let mut sound_shown = 0;
            for l in &lines {
                if l.state == "sound" {
                    if sound_shown >= SHOWN {
                        more += 1;
                        continue;
                    }
                    sound_shown += 1;
                }
                let kind_of_target = l
                    .row
                    .target_id
                    .parse::<Id>()
                    .ok()
                    .and_then(|id| doc.entity(id))
                    .map(|e| e.kind())
                    .or_else(|| field_of(&l.row).map(Field::kind));
                let reads = matches!(decode_row(&l.row, &up), Decoded::Known(_))
                    || accept_as_read(&l.row).is_some();
                let retype = (l.state != "sound"
                    && l.row.kind == "set"
                    && l.row.target_id.parse::<Id>().is_ok())
                .then(|| field_of(&l.row))
                .flatten()
                .and_then(|f| match f.value_type() {
                    ValueType::Text => Some("text"),
                    ValueType::Number => Some("number"),
                    _ => None,
                });
                let proposed = l.staged.as_ref().and_then(|s| match (&s.row, &s.retype) {
                    (Some(r), _) => Some(plain_value(&r.payload)),
                    (None, Some((_, _, v))) => {
                        Some(plain_value(&serde_json::json!({ "v": v }).to_string()))
                    }
                    _ => None,
                });
                let value = plain_value(&l.row.payload);
                changes.push(Change {
                    key: key_text(l.key),
                    state: l.state,
                    lost: l.lost,
                    how: l.staged.as_ref().map(|s| s.how),
                    source: l
                        .staged
                        .as_ref()
                        .map(|s| s.source.clone())
                        .unwrap_or_default(),
                    kind: l.row.kind.clone(),
                    field: plain_field(&l.row.field, kind_of_target),
                    target: l.row.target_id.clone(),
                    what: match (doc_has(doc, &l.row.target_id), l.row.kind.as_str()) {
                        (true, _) => plain_target(doc, &l.row.target_id),
                        // not in the cave (yet): a change that makes it says what it makes
                        (false, "create") => {
                            format!("A new {}", plain_value(&l.row.payload).to_lowercase())
                        }
                        (false, _) => "Something not in the cave now".into(),
                    },
                    proposed,
                    value,
                    reads,
                    retype,
                });
            }
            out.steps.push(Step {
                actor: actor.to_string(),
                txn: txn.to_string(),
                until: until.to_string(),
                label: meta.map(|m| m.label.clone()).unwrap_or_default(),
                scope: meta.map(|m| m.scope.clone()).unwrap_or_default(),
                who: names.get(&actor).cloned().unwrap_or_default(),
                when: meta.and_then(|m| m.recorded_at),
                state,
                changes,
                more,
            });
        }
        Ok(out)
    }

    /// The cave as it was at a step: every sound change up to `clock`, with what is staged for that stretch counted in
    /// (restored and accepted changes as they would go back, a retyped value in place of the damaged one). A cut by
    /// clock is a state the cave could really be in: no change in it depends on one left out.
    pub async fn doc_at<S: OpStore>(&self, store: &S, clock: u64) -> Result<Document, OplogError> {
        let up = Upcasters::builtin();
        let mut doc = Document::new(ActorId(0));
        let staged_rows = self.staged.values().filter_map(|s| s.row.clone());
        let rows = store.read_ops(0).await?.into_iter().map(|(_, r)| r);
        for row in rows.chain(staged_rows) {
            if row.clock <= clock
                && let Decoded::Known(op) = decode_row(&row, &up)
            {
                let _ = doc.apply(&op);
            }
        }
        for (key, s) in &self.staged {
            if key.1 <= clock
                && let Some((id, field, value)) = &s.retype
            {
                // as the change it stands in for: the same stamp, so a later change of the setting still wins
                let _ = doc.apply(&cave_doc::Op {
                    stamp: Stamp {
                        counter: key.1,
                        actor: ActorId(key.0),
                    },
                    action: Action::Set {
                        id: *id,
                        field: *field,
                        value: value.clone(),
                    },
                });
            }
        }
        Ok(doc)
    }

    /// Puts everything staged back: restored and accepted changes are appended to the log and applied to `doc`, a
    /// retyped value is made as a new edit of `doc`, and what was typed again or left out is marked as dealt with. The
    /// bench is empty afterwards. Changes go back in the order they were made; since changes commute, each lands where
    /// it belonged whatever was done to the cave since.
    pub async fn put_back<S: OpStore>(
        &mut self,
        store: &S,
        doc: &mut Document,
        ctx: &AppendCtx,
    ) -> Result<PutBack, OplogError> {
        let up = Upcasters::builtin();
        let mut done = PutBack::default();
        // rows that answer no damaged change are ones the file had lost altogether: each put back is one less missing
        let damaged: BTreeSet<(u64, u64)> = open_parts(store)
            .await?
            .iter()
            .map(OpRow::semantic_key)
            .collect();
        let found_missing = self
            .staged
            .iter()
            .filter(|(k, s)| s.row.is_some() && s.of.is_none() && !damaged.contains(k))
            .count() as u64;
        let staged = std::mem::take(&mut self.staged);
        // the rows, by transaction, oldest first
        let mut batches: BTreeMap<(u64, u64), (Option<TxnMeta>, Vec<OpRow>)> = BTreeMap::new();
        let mut accepted: Vec<String> = Vec::new();
        for (key, s) in &staged {
            if let Some(row) = &s.row {
                let slot = batches.entry((row.txn, row.actor)).or_default();
                if slot.0.is_none() {
                    slot.0.clone_from(&s.meta);
                }
                slot.1.push(row.clone());
                match s.how {
                    How::Accepted => {
                        done.accepted += 1;
                        accepted.push(key_text(*key));
                    }
                    _ => done.restored += 1,
                }
            }
        }
        for ((txn, actor), (meta, mut rows)) in batches {
            rows.sort_by_key(|r| r.clock);
            let mut meta = meta.unwrap_or(TxnMeta {
                actor,
                txn,
                label: String::new(),
                detail: String::new(),
                scope: String::new(),
                grp: None,
                undoes: None,
                n_ops: 0,
                recorded_at: None,
            });
            // offered as the whole of what is put back, so the transaction counts what it really holds afterwards
            meta.n_ops = rows.len() as u32;
            store
                .append_txn(
                    &TxnBatch {
                        meta,
                        rows: rows.clone(),
                    },
                    ctx,
                )
                .await?;
            for row in &rows {
                if let Decoded::Known(op) = decode_row(row, &up) {
                    let _ = doc.apply(&op);
                }
            }
        }
        if found_missing > 0
            && let Some(was) = store
                .meta("recovered_missing")
                .await?
                .and_then(|m| m.parse::<u64>().ok())
        {
            store
                .set_meta(
                    "recovered_missing",
                    &was.saturating_sub(found_missing).to_string(),
                )
                .await?;
        }
        if !accepted.is_empty() {
            let mut all: Vec<String> = store
                .meta(ACCEPTED_KEY)
                .await?
                .and_then(|t| serde_json::from_str(&t).ok())
                .unwrap_or_default();
            all.extend(accepted);
            all.sort();
            all.dedup();
            store
                .set_meta(
                    ACCEPTED_KEY,
                    &serde_json::to_string(&all).unwrap_or_default(),
                )
                .await?;
        }
        for (key, s) in &staged {
            // the damaged entry a repair answered under another stamp is dealt with too
            if let (Some(of), Some(row)) = (&s.of, &s.row)
                && of.semantic_key() != row.semantic_key()
            {
                settle(store, of.semantic_key()).await?;
            }
            match (&s.how, &s.retype) {
                (How::Retyped, Some((id, field, value))) => {
                    // a new edit, stamped now: the person's own correction, not the lost change
                    let made = doc.edit(vec![Action::Set {
                        id: *id,
                        field: *field,
                        value: value.clone(),
                    }]);
                    if made.is_ok() {
                        settle(store, *key).await?;
                        done.retyped += 1;
                    }
                }
                (How::LeftOut, _) => {
                    settle(store, *key).await?;
                    done.left_out += 1;
                }
                _ => {}
            }
        }
        Ok(done)
    }
}
