//! Layer groups: the default groups of the catalogue (Plan › Passage, Control, Symbols › *family*, ...) and groups of
//! your own, one level of nesting, a layer in any number of groups.
//!
//! - **A default group** exists without an entity. Its id is [`default_group_id`] of its path: the path's names joined
//!   with [`GROUP_SEP`] (`group_id("Plan")`, `group_id("Plan › Passage")`), so the same on every device. Renaming it
//!   sets `GroupName` at that id, deleting it sets `GroupGone`; the entity is never created or removed, so an undo
//!   is a plain set back and the group follows the catalogue again. Its parent is always the catalogue's.
//! - **A group of your own** is a `LayerGroup` entity with a random id, `GroupName` and `GroupParent` (a top-level
//!   group, or none). Nesting deeper is refused, so no cycle can be made.
//! - **Membership** is a `LayerGroupMember` entity at [`crate::group_member_id`] of (group, layer). A default layer is
//!   in the group the catalogue files it in unless that pair's `MemberOut` is set (only set, never created or
//!   removed); any other pair is filed while its entity is live and `MemberOut` is not set. Two devices filing the same
//!   layer in the same group write one entity.
//! - Deleting a group leaves its sub-groups at the top level (a group whose parent is gone reads as top-level, so an
//!   undo of the delete puts them back inside it); layers are never deleted with it (their membership of the deleted
//!   group simply no longer shows).
//! - Names are kept unique on each device as they are given; two devices naming two groups alike at once keep both
//!   names (ids, never names, say which group is which).

use crate::catalogue;
use crate::list::Target;
use crate::{LayerError, group_id, group_member_id, target};
use cave_doc::{Action, Document, Field, Kind, Value};
use cave_id::Id;
use std::collections::BTreeSet;
use std::sync::OnceLock;

/// What joins a default group's path into the name its id is made from: `Plan › Passage`.
pub const GROUP_SEP: &str = " › ";

/// The id of the default group at `path` (`["Plan", "Passage"]`): [`group_id`] of the names joined with
/// [`GROUP_SEP`].
pub fn default_group_id<S: AsRef<str>>(path: &[S]) -> Id {
    let names: Vec<&str> = path.iter().map(|s| s.as_ref()).collect();
    group_id(&names.join(GROUP_SEP))
}

/// One group in the layer manager.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GroupRow {
    /// The group's id.
    pub id: Id,
    /// Its name.
    pub name: String,
    /// The top-level group it sits in, or `None` for a top-level group.
    pub parent: Option<Id>,
    /// True for a default group (one from the catalogue, renamed or not).
    pub default: bool,
}

/// The default groups as the catalogue has them: id, name, parent, in catalogue order (made once).
fn default_groups() -> &'static [(Id, String, Option<Id>)] {
    static GROUPS: OnceLock<Vec<(Id, String, Option<Id>)>> = OnceLock::new();
    GROUPS.get_or_init(|| {
        let mut out: Vec<(Id, String, Option<Id>)> = Vec::new();
        for k in catalogue::all() {
            for depth in 1..=k.group.len() {
                let id = default_group_id(&k.group[..depth]);
                if out.iter().any(|(g, _, _)| *g == id) {
                    continue;
                }
                let parent = (depth > 1).then(|| default_group_id(&k.group[..depth - 1]));
                out.push((id, k.group[depth - 1].clone(), parent));
            }
        }
        out
    })
}

fn is_default_group(id: Id) -> bool {
    default_groups().iter().any(|(g, _, _)| *g == id)
}

/// Every group the cave has, empty or not (the layer manager leaves out the ones with no listed layer): the default
/// groups not deleted (as renamed), then groups of your own by name. A parent that is gone reads as none.
pub fn groups(doc: &Document) -> Vec<GroupRow> {
    let defaults = default_groups();
    let mut out: Vec<GroupRow> = Vec::new();
    for (id, name, parent) in defaults {
        let e = doc.any_entity(*id).filter(|e| e.kind() == Kind::LayerGroup);
        if e.is_some_and(|e| e.flag(Field::GroupGone)) {
            continue;
        }
        let given = e.map(|e| e.text(Field::GroupName)).unwrap_or_default();
        out.push(GroupRow {
            id: *id,
            name: if given.trim().is_empty() {
                name.clone()
            } else {
                given
            },
            parent: *parent,
            default: true,
        });
    }
    let mut own: Vec<GroupRow> = doc
        .ids_of(Kind::LayerGroup)
        .into_iter()
        .filter(|id| !is_default_group(*id))
        .filter_map(|id| doc.entity(id).map(|e| (id, e)))
        .map(|(id, e)| GroupRow {
            id,
            name: e.text(Field::GroupName),
            parent: e.reference(Field::GroupParent),
            default: false,
        })
        .collect();
    own.sort_by(|a, b| {
        a.name
            .to_lowercase()
            .cmp(&b.name.to_lowercase())
            .then(a.id.cmp(&b.id))
    });
    out.extend(own);
    let ids: BTreeSet<Id> = out.iter().map(|g| g.id).collect();
    for g in &mut out {
        if g.parent.is_some_and(|p| !ids.contains(&p) || p == g.id) {
            g.parent = None;
        }
    }
    out
}

fn find(doc: &Document, group: Id) -> Result<GroupRow, LayerError> {
    groups(doc)
        .into_iter()
        .find(|g| g.id == group)
        .ok_or(LayerError::NoSuchGroup)
}

/// The catalogue group a layer is in by default (default layers of catalogue kinds only).
fn default_home(t: &Target) -> Option<Id> {
    match t {
        Target::Default(k) => catalogue::kind_ref(k).map(|c| default_group_id(&c.group)),
        Target::Own => None,
    }
}

fn is_member(doc: &Document, layer: Id, t: &Target, group: Id) -> bool {
    let e = doc
        .any_entity(group_member_id(group, layer))
        .filter(|e| e.kind() == Kind::LayerGroupMember);
    let out = e.is_some_and(|e| e.flag(Field::MemberOut));
    if default_home(t) == Some(group) {
        !out
    } else {
        e.is_some_and(|e| e.is_live()) && !out
    }
}

/// The groups of `all` (as [`groups`] reads them) that layer `layer` is filed in.
pub(crate) fn groups_of(doc: &Document, layer: Id, t: &Target, all: &[GroupRow]) -> Vec<Id> {
    all.iter()
        .map(|g| g.id)
        .filter(|g| is_member(doc, layer, t, *g))
        .collect()
}

/// The groups layer `layer` is filed in, in [`groups`] order (empty for an id that is no layer).
pub fn layer_groups(doc: &Document, layer: Id) -> Vec<Id> {
    target(doc, layer).map_or_else(Vec::new, |t| groups_of(doc, layer, &t, &groups(doc)))
}

fn name_in_use(doc: &Document, name: &str, except: Option<Id>) -> bool {
    let n = name.to_lowercase();
    groups(doc)
        .iter()
        .any(|g| Some(g.id) != except && g.name.trim().to_lowercase() == n)
}

/// Actions that make group `name` with id `new_id`, inside top-level group `parent` or at the top. Refused for an
/// empty name, a name another group has, a parent that is not a top-level group, or an id already in use.
pub fn new_group(
    doc: &Document,
    name: &str,
    parent: Option<Id>,
    new_id: Id,
) -> Result<Vec<Action>, LayerError> {
    let name = name.trim();
    if name.is_empty() {
        return Err(LayerError::EmptyName);
    }
    if name_in_use(doc, name, None) {
        return Err(LayerError::NameInUse);
    }
    if let Some(p) = parent
        && find(doc, p)?.parent.is_some()
    {
        return Err(LayerError::TooDeep);
    }
    if doc.any_entity(new_id).is_some() || is_default_group(new_id) {
        return Err(LayerError::IdTaken);
    }
    Ok(vec![
        Action::Create {
            id: new_id,
            kind: Kind::LayerGroup,
        },
        Action::Set {
            id: new_id,
            field: Field::GroupName,
            value: Value::Text(name.into()),
        },
        Action::Set {
            id: new_id,
            field: Field::GroupParent,
            value: Value::Ref(parent),
        },
    ])
}

/// Actions that rename group `group` (a default group's name is set at its id; given its catalogue name back, it
/// follows the catalogue again). Refused for an empty name or one another group has.
pub fn rename_group(doc: &Document, group: Id, name: &str) -> Result<Vec<Action>, LayerError> {
    let g = find(doc, group)?;
    let name = name.trim();
    if name.is_empty() {
        return Err(LayerError::EmptyName);
    }
    if g.name == name {
        return Ok(Vec::new());
    }
    if name_in_use(doc, name, Some(group)) {
        return Err(LayerError::NameInUse);
    }
    let stored = match default_groups().iter().find(|(id, _, _)| *id == group) {
        Some((_, catalogue_name, _)) if catalogue_name == name => "",
        _ => name,
    };
    Ok(vec![Action::Set {
        id: group,
        field: Field::GroupName,
        value: Value::Text(stored.into()),
    }])
}

/// Actions that delete group `group`: its sub-groups read as top-level groups and its layers stay (filed in their
/// other groups, or ungrouped). A default group is marked gone (`GroupGone`), a group of your own removed.
pub fn delete_group(doc: &Document, group: Id) -> Result<Vec<Action>, LayerError> {
    let g = find(doc, group)?;
    Ok(vec![if g.default {
        Action::Set {
            id: group,
            field: Field::GroupGone,
            value: Value::Flag(true),
        }
    } else {
        Action::Remove {
            id: group,
            kind: Kind::LayerGroup,
        }
    }])
}

/// Actions that set the pair's group and layer (so its entity says what it is) where they are not set yet.
fn pair_refs(doc: &Document, id: Id, group: Id, layer: Id) -> Vec<Action> {
    let e = doc.any_entity(id);
    let mut out = Vec::new();
    for (field, value) in [(Field::MemberGroup, group), (Field::MemberLayer, layer)] {
        if e.and_then(|e| e.reference(field)) != Some(value) {
            out.push(Action::Set {
                id,
                field,
                value: Value::Ref(Some(value)),
            });
        }
    }
    out
}

/// Actions that file layer `layer` in group `group`; nothing when it is already there. A default layer back in its
/// catalogue group clears `MemberOut`; any other pair's entity is made live.
pub fn file(doc: &Document, layer: Id, group: Id) -> Result<Vec<Action>, LayerError> {
    let t = target(doc, layer).ok_or(LayerError::NoSuchLayer)?;
    find(doc, group)?;
    if is_member(doc, layer, &t, group) {
        return Ok(Vec::new());
    }
    let id = group_member_id(group, layer);
    let mut out = Vec::new();
    let home = default_home(&t) == Some(group);
    if !home && doc.entity(id).is_none() {
        out.push(Action::Create {
            id,
            kind: Kind::LayerGroupMember,
        });
    }
    out.extend(pair_refs(doc, id, group, layer));
    if doc.any_entity(id).is_some_and(|e| e.flag(Field::MemberOut)) {
        out.push(Action::Set {
            id,
            field: Field::MemberOut,
            value: Value::Flag(false),
        });
    }
    Ok(out)
}

/// Actions that take layer `layer` out of group `group`; nothing when it is not there. A default layer out of its
/// catalogue group sets the pair's `MemberOut`; any other pair's entity is removed.
pub fn unfile(doc: &Document, layer: Id, group: Id) -> Result<Vec<Action>, LayerError> {
    let t = target(doc, layer).ok_or(LayerError::NoSuchLayer)?;
    find(doc, group)?;
    if !is_member(doc, layer, &t, group) {
        return Ok(Vec::new());
    }
    let id = group_member_id(group, layer);
    if default_home(&t) != Some(group) {
        return Ok(vec![Action::Remove {
            id,
            kind: Kind::LayerGroupMember,
        }]);
    }
    let mut out = pair_refs(doc, id, group, layer);
    out.push(Action::Set {
        id,
        field: Field::MemberOut,
        value: Value::Flag(true),
    });
    Ok(out)
}
