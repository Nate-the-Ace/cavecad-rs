//! The edits of a bring-in: one transaction of the person's own, after their ops came in.

use crate::preview::{
    label_only, live, name_clashes, pattern_clashes, scratch, setting_clashes, their_stations,
};
use crate::rename::rename_label;
use cave_doc::{Action, Document, Field, Kind, Value};
use cave_draw::patterns::{pattern_id, pattern_style};
use cave_id::Id;
use serde::{Deserialize, Serialize};

/// One tie the person made: their station is the same place as yours.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Tie {
    /// The station in the cave brought in.
    pub theirs: Id,
    /// The station in this cave.
    pub yours: Id,
}

/// What the person chose in the window.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Choices {
    /// Their cave's id.
    pub cave_id: String,
    /// Their cave's name.
    pub cave_name: String,
    /// The device their file came from ("Ana's iPhone").
    pub from_device: String,
    /// The ties, in the order made.
    pub ties: Vec<Tie>,
    /// The prefix for clashing names; empty keeps both names.
    pub prefix: String,
}

/// The id of the bring-in record of the cave `cave_id`: the same on every device.
pub fn fold_id(cave_id: &str) -> Id {
    Id::from_name(&format!("fold|{cave_id}"))
}

/// The id of a tie: from the bring-in and the two stations, so making the same tie twice is one tie.
fn tie_id(fold: Id, t: Tie) -> Id {
    Id::from_name(&format!("tie|{fold}|{}|{}", t.theirs, t.yours))
}

fn set(id: Id, field: Field, value: Value) -> Action {
    Action::Set { id, field, value }
}

fn text(s: &str) -> Value {
    Value::Text(s.to_string())
}

/// The actions that make one tie of the bring-in `fold`.
pub(crate) fn tie_actions(fold: Id, t: Tie, out: &mut Vec<Action>) {
    let id = tie_id(fold, t);
    out.push(Action::Create {
        id,
        kind: Kind::StationTie,
    });
    out.push(set(id, Field::TieStation, Value::Ref(Some(t.theirs))));
    out.push(set(id, Field::TieTo, Value::Ref(Some(t.yours))));
    out.push(set(id, Field::TieFold, Value::Ref(Some(fold))));
}

fn norm_prefix(p: &str) -> String {
    p.trim().to_uppercase()
}

/// Steps 3 and 4: renames of theirs' clashing names (and the prefix on their trips), and theirs' label-only items tied
/// by id. `merged` is the cave with their ops in and the ties made; `current` decides what still waits by name.
fn renames_and_label_ties(
    merged: &Document,
    theirs: &Document,
    prefix: &str,
    out: &mut Vec<Action>,
) {
    if !prefix.is_empty() {
        let (renamable, _) = name_clashes(merged, &their_stations(theirs));
        for (s, old) in renamable {
            if let Some(new) = rename_label(&old, prefix) {
                out.push(set(s, Field::StationLabel, text(&new)));
            }
        }
        for t in theirs.ids_of(Kind::Trip) {
            if live(merged, t, Kind::Trip).is_some_and(|e| e.text(Field::TripPrefix) != prefix) {
                out.push(set(t, Field::TripPrefix, text(prefix)));
            }
        }
    }
    for w in label_only(theirs, merged) {
        let Some(station) = w.station else { continue };
        let (station_field, label_field) = match w.kind {
            Kind::Photo => (Field::PhotoStation, Field::PhotoStationLabel),
            Kind::VoiceNote => (Field::NoteStation, Field::NoteStationLabel),
            _ => (Field::LidarStation, Field::LidarStationLabel),
        };
        out.push(set(w.entity, station_field, Value::Ref(Some(station))));
        out.push(set(w.entity, label_field, text("")));
    }
}

/// A pattern copy's name: `<name> (from <device>)`.
fn copy_name(name: &str, device: &str) -> String {
    format!("{name} (from {device})")
}

/// Their features (as `current` holds them) whose style names the pattern `name`, restyled to name `new` instead.
fn restyle(theirs: &Document, current: &Document, name: &str, new: &str, out: &mut Vec<Action>) {
    for f in theirs.ids_of(Kind::Feature) {
        let Some(e) = live(current, f, Kind::Feature) else {
            continue;
        };
        let style = e.text(Field::FeatureStyle);
        if pattern_style(&style).is_some_and(|(n, _, _)| n == name) {
            let tail = style.find(';').map_or("", |i| &style[i..]);
            out.push(set(
                f,
                Field::FeatureStyle,
                text(&format!("pat:{new}{tail}")),
            ));
        }
    }
}

/// The actions of the bring-in transaction of `theirs` into `yours`, applied after their ops came in. `yours` is this
/// cave as it was BEFORE their ops came in (the settings and patterns kept are its values). In order: the `CaveFold`
/// record; one `StationTie` per tie; with a prefix, the renames of theirs' untied clashing names and the prefix on
/// their trips; their label-only photos, clips, voice notes and LiDAR shots tied by id to the station the name means
/// in theirs; your value set again for every setting both changed; a renamed copy of every pattern of theirs that
/// differs, with their features restyled to use it.
pub fn bring_in_actions(yours: &Document, theirs: &Document, c: &Choices) -> Vec<Action> {
    let fold = fold_id(&c.cave_id);
    let prefix = norm_prefix(&c.prefix);
    let mut out = vec![Action::Create {
        id: fold,
        kind: Kind::CaveFold,
    }];
    out.push(set(fold, Field::FoldCaveId, text(&c.cave_id)));
    out.push(set(fold, Field::FoldCaveName, text(&c.cave_name)));
    out.push(set(fold, Field::FoldFromDevice, text(&c.from_device)));
    out.push(set(fold, Field::FoldPrefix, text(&prefix)));
    for t in &c.ties {
        tie_actions(fold, *t, &mut out);
    }
    // decided on theirs as it is (its own names), before any rename
    let merged = scratch(yours, theirs, fold, &c.ties);
    renames_and_label_ties(&merged, theirs, &prefix, &mut out);
    for (id, _, value, _) in setting_clashes(yours, theirs) {
        out.push(set(id, Field::SettingValue, text(&value)));
    }
    for (id, kind, name) in pattern_clashes(yours, theirs) {
        let new = copy_name(&name, &c.from_device);
        let copy = pattern_id(&kind, &new);
        let def = live(theirs, id, Kind::Pattern)
            .map(|e| e.text(Field::PatternDef))
            .unwrap_or_default();
        let mine = live(yours, id, Kind::Pattern)
            .map(|e| e.text(Field::PatternDef))
            .unwrap_or_default();
        out.push(Action::Create {
            id: copy,
            kind: Kind::Pattern,
        });
        out.push(set(copy, Field::PatternKind, text(&kind)));
        out.push(set(copy, Field::PatternName, text(&new)));
        out.push(set(copy, Field::PatternDef, text(&def)));
        out.push(set(id, Field::PatternDef, text(&mine)));
        restyle(theirs, theirs, &name, &new, &mut out);
    }
    out
}

/// The actions for a later file of theirs, once their new ops are in `yours` (which already holds the bring-in record
/// `fold`): new clashing names take the prefix, new trips of theirs take it too, new label-only items are tied by id,
/// and new features that name a pattern brought in renamed use the copy. Empty when nothing new needs it, or when
/// `yours` holds no record `fold`.
pub fn again_actions(yours: &Document, theirs: &Document, fold: Id) -> Vec<Action> {
    let Some(record) = live(yours, fold, Kind::CaveFold) else {
        return Vec::new();
    };
    let prefix = norm_prefix(&record.text(Field::FoldPrefix));
    let device = record.text(Field::FoldFromDevice);
    let mut out = Vec::new();
    renames_and_label_ties(yours, theirs, &prefix, &mut out);
    let names: Vec<String> = theirs
        .ids_of(Kind::Pattern)
        .into_iter()
        .filter_map(|p| live(theirs, p, Kind::Pattern))
        .filter(|e| {
            let copy = pattern_id(
                &e.text(Field::PatternKind),
                &copy_name(&e.text(Field::PatternName), &device),
            );
            live(yours, copy, Kind::Pattern).is_some()
        })
        .map(|e| e.text(Field::PatternName))
        .collect();
    for name in names {
        restyle(theirs, yours, &name, &copy_name(&name, &device), &mut out);
    }
    out
}
