use crate::error::OplogError;
use cave_doc::{Action, ActorId, Field, Kind, Op, Stamp, Value};
use cave_id::Id;
use serde::{Deserialize, Serialize};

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

    /// Reads the `kind` column back.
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
/// `actor` and `clock` are the stamp's two parts; `target_id` is the stable id of the object it acts on.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct OpRow {
    /// The editor that made the op.
    pub actor: u64,
    /// Its logical clock (Lamport counter).
    pub clock: u64,
    /// What it does.
    pub kind: OpKind,
    /// The field name for a `set`, empty otherwise.
    pub field: String,
    /// The object's stable id, as text.
    pub target_id: String,
    /// JSON: `{"k": kind}` for create and remove, `{"v": value}` for set.
    pub payload: String,
}

#[derive(Serialize, Deserialize)]
struct KindPayload {
    k: Kind,
}

#[derive(Serialize, Deserialize)]
struct ValuePayload {
    v: Value,
}

/// An op as a row.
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
    OpRow {
        actor: op.stamp.actor.0,
        clock: op.stamp.counter,
        kind,
        field,
        target_id: id.to_string(),
        payload: payload.expect("an op is always serializable"),
    }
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

/// A row back as an op.
pub fn decode(row: &OpRow) -> Result<Op, OplogError> {
    let id: Id = row
        .target_id
        .parse()
        .map_err(|e| bad(row, format!("{e:?}")))?;
    let stamp = Stamp {
        counter: row.clock,
        actor: ActorId(row.actor),
    };
    let action = match row.kind {
        OpKind::Create | OpKind::Remove => {
            let p: KindPayload = serde_json::from_str(&row.payload).map_err(|e| bad(row, e))?;
            if row.kind == OpKind::Create {
                Action::Create { id, kind: p.k }
            } else {
                Action::Remove { id, kind: p.k }
            }
        }
        OpKind::Set => {
            let field: Field = serde_json::from_value(serde_json::Value::String(row.field.clone()))
                .map_err(|e| bad(row, format!("unknown field {:?}: {e}", row.field)))?;
            let p: ValuePayload = serde_json::from_str(&row.payload).map_err(|e| bad(row, e))?;
            Action::Set {
                id,
                field,
                value: p.v,
            }
        }
    };
    Ok(Op { stamp, action })
}

#[cfg(test)]
mod tests {
    use super::*;
    use cave_id::{IdSource, SeqIds};

    #[test]
    fn every_action_round_trips() {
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
            let op = Op {
                stamp: Stamp {
                    counter: u64::MAX,
                    actor: ActorId(u64::MAX),
                },
                action,
            };
            let row = encode(&op);
            assert_eq!(decode(&row).unwrap(), op);
        }
    }

    #[test]
    fn set_row_names_its_field_and_target() {
        let id = SeqIds::new(1).next_id();
        let row = encode(&Op {
            stamp: Stamp {
                counter: 3,
                actor: ActorId(2),
            },
            action: Action::Set {
                id,
                field: Field::StationLabel,
                value: Value::Text("x".into()),
            },
        });
        assert_eq!(row.kind, OpKind::Set);
        assert_eq!(row.field, "StationLabel");
        assert_eq!(row.target_id, id.to_string());
    }

    #[test]
    fn garbage_rows_are_refused_not_panicked() {
        let id = SeqIds::new(1).next_id();
        let good = encode(&Op {
            stamp: Stamp {
                counter: 1,
                actor: ActorId(1),
            },
            action: Action::Create {
                id,
                kind: Kind::Trip,
            },
        });
        for row in [
            OpRow {
                target_id: "nope".into(),
                ..good.clone()
            },
            OpRow {
                payload: "{".into(),
                ..good.clone()
            },
            OpRow {
                kind: OpKind::Set,
                field: "NoSuchField".into(),
                payload: "{\"v\":{}}".into(),
                ..good
            },
        ] {
            assert!(matches!(decode(&row), Err(OplogError::Decode(_))));
        }
    }
}
