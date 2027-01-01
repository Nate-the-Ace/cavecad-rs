//! Profiles as authored: which stations an extended elevation goes through.
//!
//! Every survey (run) has a profile of its own, known by the run's key, whose ends are found automatically until a
//! person sets them. A person can make more, each with a name and any stations. Only the stations a profile goes
//! *through* are kept (first, last, and any in between that settle the way): the way itself is worked out from the
//! survey each time. Drawings are never kept on a profile: they hang on legs, so every profile passing a leg shows them.

use crate::DrawError;
use cave_doc::{Action, Document, Field, Kind, Value};
use cave_id::{Id, IdSource};

/// Longest profile name kept.
pub const MAX_PROFILE_NAME: usize = 80;
/// Most stations a profile's own list may name.
pub const MAX_PROFILE_STOPS: usize = 200;

/// A profile a person made.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NamedProfile {
    /// Its id; as text it is the profile's key, where a survey's own profile has the survey's.
    pub id: Id,
    /// Its name.
    pub name: String,
    /// The stations it goes through, in order.
    pub stops: Vec<Id>,
}

/// The id of a survey's own profile record: made from the survey's key, so two people setting its ends write to the same one.
pub fn run_profile_id(run: &str) -> Id {
    Id::from_name(&format!("profile|{run}"))
}

/// The stations in a stored list that are still in the cave (one that was deleted is passed over, never an error).
fn stops_of(doc: &Document, id: Id) -> Vec<Id> {
    let Some(e) = doc.any_entity(id) else {
        return Vec::new();
    };
    let mut out: Vec<Id> = Vec::new();
    for s in e
        .text(Field::ProfileStations)
        .split_whitespace()
        .filter_map(|t| t.parse::<Id>().ok())
    {
        if !out.contains(&s) && doc.entity(s).is_some_and(|e| e.kind() == Kind::Station) {
            out.push(s);
        }
    }
    out
}

/// The stations a person set for a survey's own profile, or none while its ends are automatic.
pub fn run_stops(doc: &Document, run: &str) -> Vec<Id> {
    let stops = stops_of(doc, run_profile_id(run));
    if stops.len() >= 2 { stops } else { Vec::new() }
}

/// The profile a person made that has this key, if there is one.
pub fn named_profile(doc: &Document, key: &str) -> Option<NamedProfile> {
    let id = key.parse::<Id>().ok()?;
    let e = doc.entity(id).filter(|e| e.kind() == Kind::Profile)?;
    Some(NamedProfile {
        id,
        name: e.text(Field::ProfileName),
        stops: stops_of(doc, id),
    })
}

/// Every profile a person made, by name.
pub fn named_profiles(doc: &Document) -> Vec<NamedProfile> {
    let mut out: Vec<NamedProfile> = doc
        .ids_of(Kind::Profile)
        .into_iter()
        .filter_map(|id| named_profile(doc, &id.to_string()))
        .collect();
    out.sort_by(|a, b| {
        (a.name.to_lowercase(), &a.name, a.id).cmp(&(b.name.to_lowercase(), &b.name, b.id))
    });
    out
}

fn stops_text(doc: &Document, stops: &[Id]) -> Result<String, DrawError> {
    let distinct: std::collections::HashSet<&Id> = stops.iter().collect();
    if stops.len() < 2
        || stops.len() > MAX_PROFILE_STOPS
        || distinct.len() != stops.len()
        || stops
            .iter()
            .any(|s| doc.entity(*s).is_none_or(|e| e.kind() != Kind::Station))
    {
        return Err(DrawError::NoStations);
    }
    Ok(stops
        .iter()
        .map(Id::to_string)
        .collect::<Vec<_>>()
        .join(" "))
}

fn clean_name(name: &str) -> Result<String, DrawError> {
    let n = name.split_whitespace().collect::<Vec<_>>().join(" ");
    if n.is_empty() || n.chars().count() > MAX_PROFILE_NAME {
        return Err(DrawError::BadName);
    }
    Ok(n)
}

/// Actions that make a profile through `stops`. Returns its id with them.
pub fn add_profile(
    doc: &Document,
    ids: &mut impl IdSource,
    name: &str,
    stops: &[Id],
) -> Result<(Id, Vec<Action>), DrawError> {
    let (name, stops) = (clean_name(name)?, stops_text(doc, stops)?);
    let id = ids.next_id();
    Ok((
        id,
        vec![
            Action::Create {
                id,
                kind: Kind::Profile,
            },
            Action::Set {
                id,
                field: Field::ProfileName,
                value: Value::Text(name),
            },
            Action::Set {
                id,
                field: Field::ProfileStations,
                value: Value::Text(stops),
            },
        ],
    ))
}

/// Actions that set the stations a profile goes through: a survey's own by its run key, or a person's by its id as text.
/// No stations puts a survey's own profile back to automatic; a person's needs at least two.
pub fn set_profile_stops(
    doc: &Document,
    key: &str,
    stops: &[Id],
) -> Result<Vec<Action>, DrawError> {
    let named = named_profile(doc, key);
    let text = if stops.is_empty() && named.is_none() {
        String::new()
    } else {
        stops_text(doc, stops)?
    };
    let id = named.map_or_else(|| run_profile_id(key), |n| n.id);
    let now = doc
        .any_entity(id)
        .map(|e| e.text(Field::ProfileStations))
        .unwrap_or_default();
    Ok(if now == text {
        Vec::new()
    } else {
        vec![Action::Set {
            id,
            field: Field::ProfileStations,
            value: Value::Text(text),
        }]
    })
}

/// Actions that rename a profile a person made.
pub fn rename_profile(doc: &Document, key: &str, name: &str) -> Result<Vec<Action>, DrawError> {
    let p = named_profile(doc, key).ok_or(DrawError::NoSuchProfile)?;
    let name = clean_name(name)?;
    Ok(if p.name == name {
        Vec::new()
    } else {
        vec![Action::Set {
            id: p.id,
            field: Field::ProfileName,
            value: Value::Text(name),
        }]
    })
}

/// Actions that delete a profile a person made. Its drawings stay: they belong to the survey's legs.
pub fn remove_profile(doc: &Document, key: &str) -> Result<Vec<Action>, DrawError> {
    let p = named_profile(doc, key).ok_or(DrawError::NoSuchProfile)?;
    Ok(vec![Action::Remove {
        id: p.id,
        kind: Kind::Profile,
    }])
}
