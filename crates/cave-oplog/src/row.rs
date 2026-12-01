use crate::canon::op_hash;
use crate::error::OplogError;
use cave_doc::{Action, ActorId, Field, Kind, Op, Stamp, Value};
use cave_id::Id;
use serde::{Deserialize, Serialize};

/// The payload shape version every payload is written with today (`cave_ops.pv`). A payload shape change
/// raises it for that `(kind, field)` and registers an upcaster ([`Upcasters`]); stored rows are never rewritten.
pub const PAYLOAD_VERSION: u32 = 1;

/// What an op does, as stored in the `kind` column.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum OpKind {
    /// Make an entity exist.
    Create,
    /// Remove an entity.
    Remove,
    /// Set one field.
    Set,
}

impl OpKind {
    /// The text kept in the `kind` column.
    pub fn as_str(self) -> &'static str {
        match self {
            OpKind::Create => "create",
            OpKind::Remove => "remove",
            OpKind::Set => "set",
        }
    }

    /// Reads the `kind` column back; `None` for a kind this version does not know.
    pub fn parse(s: &str) -> Option<OpKind> {
        match s {
            "create" => Some(OpKind::Create),
            "remove" => Some(OpKind::Remove),
            "set" => Some(OpKind::Set),
            _ => None,
        }
    }
}

/// One operation as a row of `cave_ops` (without its position `n`, which the store assigns).
/// `kind` is text, not [`OpKind`]: a newer app may write kinds this one does not know, and they must survive.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct OpRow {
    /// The editor that made the op.
    pub actor: u64,
    /// Its logical clock (Lamport counter).
    pub clock: u64,
    /// The transaction it belongs to: the clock of that transaction's first op.
    pub txn: u64,
    /// `create`, `remove`, `set`, or a kind from a newer version.
    pub kind: String,
    /// The field name for a `set`, empty otherwise.
    pub field: String,
    /// The object's stable id, as text.
    pub target_id: String,
    /// The payload shape version.
    pub pv: u32,
    /// JSON: `{"k": kind}` for create and remove, `{"v": value}` for set.
    pub payload: String,
    /// SHA-256 of the canonical encoding (see `canon`): the op's identity. Not part of it: `txn`, `recorded_at`, `n`.
    pub op_hash: [u8; 32],
    /// Milliseconds since 1970 when this copy stored the row. Display only: never orders, dedupes or hashes.
    pub recorded_at: Option<i64>,
}

impl OpRow {
    /// The hash this row's content gives (to compare with `op_hash` when checking a file).
    pub fn compute_hash(&self) -> Result<[u8; 32], OplogError> {
        op_hash(
            self.actor,
            self.clock,
            &self.kind,
            &self.target_id,
            &self.field,
            self.pv,
            &self.payload,
        )
    }

    /// What must be unique in one cave: a stamp names exactly one op (the engine ticks its clock once per action), so
    /// a second op under a held stamp is either a repeat (same hash) or a clash.
    pub fn semantic_key(&self) -> (u64, u64) {
        (self.actor, self.clock)
    }
}

#[derive(Serialize, Deserialize)]
struct KindPayload {
    k: Kind,
}

#[derive(Serialize, Deserialize)]
struct ValuePayload {
    v: Value,
}

/// An op as a row: its own transaction (`txn = clock`) unless the caller groups it (`txn::TxnBatch`).
pub fn encode(op: &Op) -> OpRow {
    let (kind, field, id, payload) = match &op.action {
        Action::Create { id, kind } => (
            OpKind::Create,
            String::new(),
            *id,
            serde_json::to_string(&KindPayload { k: *kind }),
        ),
        Action::Remove { id, kind } => (
            OpKind::Remove,
            String::new(),
            *id,
            serde_json::to_string(&KindPayload { k: *kind }),
        ),
        Action::Set { id, field, value } => (
            OpKind::Set,
            field_name(*field),
            *id,
            serde_json::to_string(&ValuePayload { v: value.clone() }),
        ),
    };
    let mut row = OpRow {
        actor: op.stamp.actor.0,
        clock: op.stamp.counter,
        txn: op.stamp.counter,
        kind: kind.as_str().to_string(),
        field,
        target_id: id.to_string(),
        pv: PAYLOAD_VERSION,
        payload: payload.expect("an op is always serializable"),
        op_hash: [0; 32],
        recorded_at: None,
    };
    row.op_hash = row.compute_hash().expect("an op's payload is always JSON");
    row
}

fn field_name(f: Field) -> String {
    match serde_json::to_value(f) {
        Ok(serde_json::Value::String(s)) => s,
        _ => unreachable!("a field serializes as its name"),
    }
}

fn bad(row: &OpRow, why: impl std::fmt::Display) -> OplogError {
    OplogError::Decode(format!("op {} of {}: {why}", row.clock, row.target_id))
}

/// `(kind, field, from_pv, upgrade)`: one step of an upcaster chain.
type Step = (String, String, u32, fn(&str) -> Result<String, OplogError>);

/// Payload upgraders: `(kind, field, from_pv, upgrade)` turns a payload written at `from_pv` into the next shape.
/// The result is used in memory; the stored row and its hash stay as written.
#[derive(Default)]
pub struct Upcasters {
    steps: Vec<Step>,
}

impl Upcasters {
    /// The upcasters this version ships (none yet: every payload is at version 1).
    pub fn builtin() -> Upcasters {
        Upcasters::default()
    }

    /// Adds one step (used by the loader's tests and by future versions).
    pub fn with(
        mut self,
        kind: &str,
        field: &str,
        from: u32,
        f: fn(&str) -> Result<String, OplogError>,
    ) -> Upcasters {
        self.steps.push((kind.into(), field.into(), from, f));
        self
    }

    /// The newest payload version this build understands for a `(kind, field)`.
    pub fn current(&self, kind: &str, field: &str) -> u32 {
        self.steps
            .iter()
            .filter(|(k, f, _, _)| k == kind && f == field)
            .map(|(_, _, from, _)| from + 1)
            .max()
            .unwrap_or(PAYLOAD_VERSION)
    }

    fn run(&self, row: &OpRow) -> Result<String, OplogError> {
        let mut payload = row.payload.clone();
        let mut pv = row.pv;
        while let Some((_, _, _, f)) = self
            .steps
            .iter()
            .find(|(k, fl, from, _)| *k == row.kind && *fl == row.field && *from == pv)
        {
            payload = f(&payload)?;
            pv += 1;
        }
        Ok(payload)
    }
}

/// What a row turned out to be.
#[derive(Clone, PartialEq, Debug)]
pub enum Decoded {
    /// An op this version understands.
    Known(Op),
    /// A row this version cannot read (a newer kind, field or payload version, or text it cannot parse): kept in the
    /// log, skipped by replay, counted in the load report. The reason says why.
    Opaque(OpRow, String),
}

/// Reads a row, running upcasters. Never fails: what cannot be read becomes [`Decoded::Opaque`].
pub fn decode_row(row: &OpRow, up: &Upcasters) -> Decoded {
    let opaque = |why: String| Decoded::Opaque(row.clone(), why);
    let Some(kind) = OpKind::parse(&row.kind) else {
        return opaque(format!(
            "a kind of change ({}) from a newer version",
            row.kind
        ));
    };
    if row.pv > up.current(&row.kind, &row.field) {
        return opaque(format!(
            "a payload version ({}) from a newer version",
            row.pv
        ));
    }
    let Ok(id) = row.target_id.parse::<Id>() else {
        return opaque("an object id that is not one".into());
    };
    let payload = match up.run(row) {
        Ok(p) => p,
        Err(e) => return opaque(e.to_string()),
    };
    let stamp = Stamp {
        counter: row.clock,
        actor: ActorId(row.actor),
    };
    let action = match kind {
        OpKind::Create | OpKind::Remove => {
            let Ok(p) = serde_json::from_str::<KindPayload>(&payload) else {
                return opaque("an object kind from a newer version".into());
            };
            if kind == OpKind::Create {
                Action::Create { id, kind: p.k }
            } else {
                Action::Remove { id, kind: p.k }
            }
        }
        OpKind::Set => {
            let Ok(field) =
                serde_json::from_value::<Field>(serde_json::Value::String(row.field.clone()))
            else {
                return opaque(format!("a setting ({}) from a newer version", row.field));
            };
            let Ok(p) = serde_json::from_str::<ValuePayload>(&payload) else {
                return opaque(format!("a value for {} from a newer version", row.field));
            };
            Action::Set {
                id,
                field,
                value: p.v,
            }
        }
    };
    Decoded::Known(Op { stamp, action })
}

/// A row back as an op, or an error saying why it is not one (an unknown row is an error here; replay uses
/// [`decode_row`] and carries such rows instead).
pub fn decode(row: &OpRow) -> Result<Op, OplogError> {
    match decode_row(row, &Upcasters::builtin()) {
        Decoded::Known(op) => Ok(op),
        Decoded::Opaque(r, why) => Err(bad(&r, why)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use cave_id::{IdSource, SeqIds};

    fn op(action: Action) -> Op {
        Op {
            stamp: Stamp {
                counter: u64::MAX,
                actor: ActorId(u64::MAX),
            },
            action,
        }
    }

    #[test]
    fn every_action_round_trips_with_a_matching_hash() {
        let id = SeqIds::new(7).next_id();
        for action in [
            Action::Create {
                id,
                kind: Kind::Station,
            },
            Action::Remove {
                id,
                kind: Kind::Station,
            },
            Action::Set {
                id,
                field: Field::StationLabel,
                value: Value::Text("A1 \"quoted\" é".into()),
            },
            Action::Set {
                id,
                field: Field::ShotDistance,
                value: Value::Number(Some(0.1 + 0.2)),
            },
            Action::Set {
                id,
                field: Field::ShotDistance,
                value: Value::Number(None),
            },
        ] {
            let o = op(action);
            let row = encode(&o);
            assert_eq!(decode(&row).unwrap(), o);
            assert_eq!(row.compute_hash().unwrap(), row.op_hash);
            assert_eq!((row.pv, row.txn), (PAYLOAD_VERSION, u64::MAX));
        }
    }

    #[test]
    fn unknown_rows_are_carried_not_refused() {
        let id = SeqIds::new(1).next_id();
        let good = encode(&op(Action::Set {
            id,
            field: Field::StationLabel,
            value: Value::Text("x".into()),
        }));
        let up = Upcasters::builtin();
        let cases = [
            OpRow {
                kind: "move".into(),
                ..good.clone()
            },
            OpRow {
                field: "NoSuchField".into(),
                ..good.clone()
            },
            OpRow {
                pv: 9,
                ..good.clone()
            },
            OpRow {
                payload: "{\"v\":{\"Hologram\":1}}".into(),
                ..good.clone()
            },
            OpRow {
                target_id: "nope".into(),
                ..good.clone()
            },
            OpRow {
                payload: "{".into(),
                ..good.clone()
            },
        ];
        for row in cases {
            assert!(
                matches!(decode_row(&row, &up), Decoded::Opaque(..)),
                "{row:?}"
            );
            assert!(decode(&row).is_err());
        }
        assert!(matches!(decode_row(&good, &up), Decoded::Known(_)));
    }

    #[test]
    fn an_upcaster_reads_an_older_payload_without_touching_the_row() {
        let id = SeqIds::new(1).next_id();
        let mut row = encode(&op(Action::Set {
            id,
            field: Field::StationLabel,
            value: Value::Text("x".into()),
        }));
        // pretend StationLabel moved to payload version 2, and this row was written at version 1 with the old shape
        row.payload = "{\"text\":\"old\"}".into();
        fn up1(p: &str) -> Result<String, OplogError> {
            let v: serde_json::Value =
                serde_json::from_str(p).map_err(|e| OplogError::Decode(e.to_string()))?;
            Ok(format!("{{\"v\":{{\"Text\":{}}}}}", v["text"]))
        }
        let up = Upcasters::builtin().with("set", "StationLabel", 1, up1);
        assert_eq!(up.current("set", "StationLabel"), 2);
        let before = row.clone();
        match decode_row(&row, &up) {
            Decoded::Known(Op {
                action: Action::Set { value, .. },
                ..
            }) => assert_eq!(value, Value::Text("old".into())),
            other => panic!("{other:?}"),
        }
        assert_eq!(row, before);
        // without the upcaster the same row is carried
        assert!(matches!(
            decode_row(&row, &Upcasters::builtin()),
            Decoded::Opaque(..)
        ));
    }
}
