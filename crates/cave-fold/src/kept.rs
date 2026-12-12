//! Drawing-wide settings and patterns both caves hold: yours is kept, theirs' patterns come in renamed.

use crate::preview::live;
use cave_doc::{Action, ActorId, Document, Entity, Field, Kind, Stamp, Value};
use cave_draw::patterns::{FILL, LINE, MOTIF, pattern_id, pattern_style};
use cave_id::Id;
use std::collections::{BTreeMap, BTreeSet, HashSet};

/// Every editor whose edits `theirs` holds: a value last written by one of them came from theirs, not from yours.
pub(crate) fn actors_of(theirs: &Document) -> HashSet<ActorId> {
    theirs
        .snapshot()
        .into_iter()
        .map(|op| op.stamp.actor)
        .collect()
}

/// Whether `field` of `e` was last written by yours (not by an editor of theirs).
fn is_yours(e: &Entity, field: Field, theirs_actors: &HashSet<ActorId>) -> bool {
    e.stamp(field)
        .is_none_or(|s| !theirs_actors.contains(&s.actor))
}

/// Settings both caves hold with different values: (id, key, yours, theirs). A value of `yours` last written by an
/// editor in `theirs_actors` came from theirs and is not a clash.
pub(crate) fn setting_clashes(
    yours: &Document,
    theirs: &Document,
    theirs_actors: &HashSet<ActorId>,
) -> Vec<(Id, String, String, String)> {
    theirs
        .ids_of(Kind::Setting)
        .into_iter()
        .filter_map(|id| {
            let (y, t) = (
                live(yours, id, Kind::Setting)?,
                live(theirs, id, Kind::Setting)?,
            );
            let (yv, tv) = (y.text(Field::SettingValue), t.text(Field::SettingValue));
            let key = Some(y.text(Field::SettingKey))
                .filter(|k| !k.is_empty())
                .unwrap_or_else(|| t.text(Field::SettingKey));
            (yv != tv && is_yours(y, Field::SettingValue, theirs_actors))
                .then_some((id, key, yv, tv))
        })
        .collect()
}

/// The longest name a pattern may have (`cave_pattern::valid_name`).
const NAME_MAX: usize = 40;

/// A name cut to `n` characters, with no space at either end.
fn cut(s: &str, n: usize) -> String {
    s.chars().take(n).collect::<String>().trim().to_string()
}

/// The name a copy of their pattern `name` takes: `<name> from <device>`, holding only what a pattern name may (letters,
/// digits, spaces, `-`, `_`, `.`; so "Ana's iPhone" is "Anas iPhone" and a `;` never ends the name inside a line's style),
/// at most 40 characters. When that is empty or `taken`, `" 2"`, `" 3"`, ... is added (the base cut so the whole fits).
pub(crate) fn copy_name(name: &str, device: &str, taken: &dyn Fn(&str) -> bool) -> String {
    let allowed = |c: char| c.is_alphanumeric() || matches!(c, ' ' | '-' | '_' | '.');
    let clean = |s: &str| {
        s.chars()
            .filter(|c| allowed(*c))
            .collect::<String>()
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
    };
    let device = clean(device);
    let base = clean(&if device.is_empty() {
        name.to_string()
    } else {
        format!("{name} from {device}")
    });
    let first = cut(&base, NAME_MAX);
    if !first.is_empty() && !taken(&first) {
        return first;
    }
    (2u32..)
        .map(|k| {
            let suffix = format!(" {k}");
            cut(
                &format!("{}{suffix}", cut(&base, NAME_MAX - suffix.len())),
                NAME_MAX,
            )
        })
        .find(|n| !n.is_empty() && !taken(n))
        .unwrap_or_default()
}

/// What happens to one pattern of theirs.
pub(crate) struct PatternPlan {
    /// The shared pattern id (their kind and name).
    pub id: Id,
    /// Its kind (`motif`, `line`, `fill`).
    pub kind: String,
    /// Its name.
    pub name: String,
    /// Your definition, set again: theirs comes in as a copy under `new_name`. `None`: yours has none of its own, so
    /// theirs stays under its name with `def` (its motifs renamed).
    pub yours: Option<String>,
    /// The name theirs goes by.
    pub new_name: String,
    /// Their definition as it comes in: its own name and the motifs it uses renamed.
    pub def: String,
}

/// Every motif name a definition (JSON) uses.
fn motifs_in(v: &serde_json::Value, out: &mut BTreeSet<String>) {
    match v {
        serde_json::Value::Object(m) => {
            for (k, x) in m {
                match (k.as_str(), x) {
                    ("motif", serde_json::Value::String(s)) => {
                        out.insert(s.clone());
                    }
                    _ => motifs_in(x, out),
                }
            }
        }
        serde_json::Value::Array(a) => a.iter().for_each(|x| motifs_in(x, out)),
        _ => {}
    }
}

/// Renames the motifs a definition uses (every `"motif"` field), keeping everything else, unknown fields too.
fn rename_motifs(v: &mut serde_json::Value, renamed: &BTreeMap<String, String>) {
    match v {
        serde_json::Value::Object(m) => {
            for (k, x) in m.iter_mut() {
                match x {
                    serde_json::Value::String(s) if k == "motif" => {
                        if let Some(n) = renamed.get(s.as_str()) {
                            *s = n.clone();
                        }
                    }
                    _ => rename_motifs(x, renamed),
                }
            }
        }
        serde_json::Value::Array(a) => a.iter_mut().for_each(|x| rename_motifs(x, renamed)),
        _ => {}
    }
}

/// Their definition under `name`, with the motifs in `renamed` renamed. A definition that is not JSON is kept as is.
fn rewrite(def: &str, name: &str, renamed: &BTreeMap<String, String>) -> String {
    let Ok(mut v) = serde_json::from_str::<serde_json::Value>(def) else {
        return def.to_string();
    };
    if let Some(m) = v.as_object_mut()
        && m.contains_key("name")
    {
        m.insert("name".into(), serde_json::Value::String(name.into()));
    }
    rename_motifs(&mut v, renamed);
    serde_json::to_string(&v).unwrap_or_else(|_| def.to_string())
}

/// The patterns of theirs that cannot come in as they are: those both caves hold (same kind and name) with another
/// definition of yours (a copy of theirs under a new name), and every line or fill of theirs that uses a motif of theirs
/// that is copied (so it keeps drawing with their motif: copied too when yours holds it, else rewritten in place).
pub(crate) fn pattern_plan(
    yours: &Document,
    theirs: &Document,
    theirs_actors: &HashSet<ActorId>,
    device: &str,
    since: Option<Stamp>,
) -> Vec<PatternPlan> {
    let mine = |id: Id| {
        live(yours, id, Kind::Pattern)
            .filter(|e| is_yours(e, Field::PatternDef, theirs_actors))
            .map(|e| e.text(Field::PatternDef))
    };
    let pats: Vec<(Id, String, String, String)> = theirs
        .ids_of(Kind::Pattern)
        .into_iter()
        .filter_map(|id| {
            let e = live(theirs, id, Kind::Pattern)?;
            Some((
                id,
                e.text(Field::PatternKind),
                e.text(Field::PatternName),
                e.text(Field::PatternDef),
            ))
        })
        .collect();
    let differs = |id: Id, def: &str| mine(id).is_some_and(|m| m != def);
    let copied_motifs: BTreeSet<String> = pats
        .iter()
        .filter(|(id, kind, _, def)| kind == MOTIF && differs(*id, def))
        .map(|(_, _, name, _)| name.clone())
        .collect();
    let uses_copied = |def: &str| {
        let mut used = BTreeSet::new();
        if let Ok(v) = serde_json::from_str::<serde_json::Value>(def) {
            motifs_in(&v, &mut used);
        }
        used.iter().any(|m| copied_motifs.contains(m))
    };
    let chosen: Vec<_> = pats
        .into_iter()
        .filter(|(id, kind, _, def)| {
            differs(*id, def) || ((kind == LINE || kind == FILL) && uses_copied(def))
        })
        .collect();
    // a name is taken by a pattern of the same kind in either cave, or by a copy chosen before it here; a copy an
    // earlier bring-in of this cave made (`since`: made after its record, and not theirs) is this copy, not a clash
    let mut names: BTreeMap<Id, String> = BTreeMap::new();
    let mut picked: BTreeSet<Id> = BTreeSet::new();
    for (id, kind, name, _) in &chosen {
        if mine(*id).is_none() {
            continue;
        }
        let taken = |n: &str| {
            let p = pattern_id(kind, n);
            let earlier_copy = |e: &Entity| {
                live(theirs, p, Kind::Pattern).is_none()
                    && since.is_some_and(|s| e.stamp(Field::PatternName).is_some_and(|t| t > s))
            };
            picked.contains(&p)
                || live(theirs, p, Kind::Pattern).is_some()
                || live(yours, p, Kind::Pattern).is_some_and(|e| !earlier_copy(e))
        };
        let n = copy_name(name, device, &taken);
        picked.insert(pattern_id(kind, &n));
        names.insert(*id, n);
    }
    let motifs: BTreeMap<String, String> = chosen
        .iter()
        .filter(|(_, kind, _, _)| kind == MOTIF)
        .filter_map(|(id, _, name, _)| Some((name.clone(), names.get(id)?.clone())))
        .collect();
    chosen
        .into_iter()
        .map(|(id, kind, name, def)| {
            let new_name = names.get(&id).cloned().unwrap_or_else(|| name.clone());
            PatternPlan {
                id,
                def: rewrite(&def, &new_name, &motifs),
                yours: mine(id),
                kind,
                name,
                new_name,
            }
        })
        .collect()
}

/// Whether a feature draws with a pattern of `kind`: a fill of the caver's own is a `fill-custom` area, a linetype any
/// other line (the export decides the same way). A motif is never a feature's style.
fn draws_with(e: &Entity, kind: &str) -> bool {
    let fill = e.text(Field::FeatureType) == "fill-custom";
    match kind {
        FILL => fill,
        LINE => !fill,
        _ => false,
    }
}

fn set(id: Id, field: Field, value: &str) -> Action {
    Action::Set {
        id,
        field,
        value: Value::Text(value.to_string()),
    }
}

/// The actions of a pattern plan: copies of theirs, your definitions set again, rewritten definitions in place, and
/// their features (as `current` holds them) of the copied kind restyled to name the copy.
pub(crate) fn pattern_actions(
    plan: &[PatternPlan],
    theirs: &Document,
    current: &Document,
    out: &mut Vec<Action>,
) {
    for p in plan {
        let Some(mine) = &p.yours else {
            out.push(set(p.id, Field::PatternDef, &p.def));
            continue;
        };
        let copy = pattern_id(&p.kind, &p.new_name);
        out.push(Action::Create {
            id: copy,
            kind: Kind::Pattern,
        });
        out.push(set(copy, Field::PatternKind, &p.kind));
        out.push(set(copy, Field::PatternName, &p.new_name));
        out.push(set(copy, Field::PatternDef, &p.def));
        out.push(set(p.id, Field::PatternDef, mine));
        for f in theirs.ids_of(Kind::Feature) {
            let Some(e) = live(current, f, Kind::Feature) else {
                continue;
            };
            let style = e.text(Field::FeatureStyle);
            if draws_with(e, &p.kind) && pattern_style(&style).is_some_and(|(n, _, _)| n == p.name)
            {
                let tail = style.find(';').map_or("", |i| &style[i..]);
                out.push(set(
                    f,
                    Field::FeatureStyle,
                    &format!("pat:{}{tail}", p.new_name),
                ));
            }
        }
    }
}
