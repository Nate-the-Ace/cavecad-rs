//! `Entity::stamp`: which edit last set a field.

use cave_doc::{Action, ActorId, Document, Field, Kind, Value};
use cave_id::{IdSource, SeqIds};

fn label(id: cave_id::Id, text: &str) -> Action {
    Action::Set {
        id,
        field: Field::StationLabel,
        value: Value::Text(text.into()),
    }
}

#[test]
fn a_field_remembers_the_stamp_of_its_last_edit() {
    let mut d = Document::new(ActorId(1));
    let s = SeqIds::new(1).next_id();
    d.edit(vec![
        Action::Create {
            id: s,
            kind: Kind::Station,
        },
        label(s, "A"),
    ])
    .unwrap();
    let first = d.entity(s).unwrap().stamp(Field::StationLabel).unwrap();
    d.edit(vec![label(s, "B")]).unwrap();
    let e = d.entity(s).unwrap();
    assert!(e.stamp(Field::StationLabel).unwrap() > first);
    assert_eq!(e.stamp(Field::FeaturePath), None, "never set");
}
