//! Layer groups: the default groups of the catalogue (Plan › Passage, Control, Symbols › *family*, ...) and groups of
//! your own, one level of nesting, a layer in any number of groups.
//!
//! - **A default group** exists without an entity. Its id is [`default_group_id`] of its path: the path's names joined
//!   with [`GROUP_SEP`] (`group_id("Plan")`, `group_id("Plan › Passage")`), so the same on every device. Renaming or
//!   deleting it records a `LayerGroup` entity at that id (deleting removes it, which stays: the group is gone).
//! - **A group of your own** is a `LayerGroup` entity with a random id, `GroupName` and `GroupParent` (a top-level
//!   group, or none). Nesting deeper is refused, so no cycle can be made.
//! - **Membership** is a `LayerGroupMember` entity at [`crate::group_member_id`] of (group, layer): live means filed
//!   there. A default layer is also in its catalogue group unless that pair's entity was removed ("not in that
//!   group"). Two devices filing the same layer in the same group write one entity.
//! - Deleting a group moves its sub-groups up to the top level; layers are never deleted with it (their membership of
//!   the deleted group simply no longer shows).

use crate::list::Target;
use crate::{LayerError, group_id, group_member_id, kind, kinds, target};
use cave_doc::{Action, Document, Field, Kind, Value};
use cave_id::Id;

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

/// The default groups as the catalogue has them: id, name, parent, in catalogue order.
fn default_groups() -> Vec<(Id, String, Option<Id>)> {
    let mut out: Vec<(Id, String, Option<Id>)> = Vec::new();
    for k in kinds() {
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
}

/// Every group the cave has: the default groups not deleted (as renamed or moved), then groups of your own by name. A
/// parent that is gone reads as none.
pub fn groups(doc: &Document) -> Vec<GroupRow> {
    let defaults = default_groups();
    let mut out: Vec<GroupRow> = Vec::new();
    for (id, name, parent) in &defaults {
        if let Some(e) = doc.entity(*id).filter(|e| e.kind() == Kind::LayerGroup) {
            let given = e.text(Field::GroupName);
            out.push(GroupRow {
                id: *id,
                name: if given.trim().is_empty() {
                    name.clone()
                } else {
                    given
                },
                parent: e.reference(Field::GroupParent),
                default: true,
            });
        } else if !doc.was_removed(*id) {
            out.push(GroupRow {
                id: *id,
                name: name.clone(),
                parent: *parent,
                default: true,
            });
        }
    }
    let mut own: Vec<GroupRow> = doc
        .ids_of(Kind::LayerGroup)
        .into_iter()
        .filter(|id| !defaults.iter().any(|(g, _, _)| g == id))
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
    let ids: Vec<Id> = out.iter().map(|g| g.id).collect();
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
        Target::Default(k) => kind(k).map(|c| default_group_id(&c.group)),
        Target::Own => None,
    }
}

fn is_member(doc: &Document, layer: Id, t: &Target, group: Id) -> bool {
    let mid = group_member_id(group, layer);
    doc.entity(mid).is_some() || (default_home(t) == Some(group) && !doc.was_removed(mid))
}

pub(crate) fn groups_of(doc: &Document, layer: Id, t: &Target) -> Vec<Id> {
    groups(doc)
        .into_iter()
        .map(|g| g.id)
        .filter(|g| is_member(doc, layer, t, *g))
        .collect()
}

/// The groups layer `layer` is filed in, in [`groups`] order (empty for an id that is no layer).
pub fn layer_groups(doc: &Document, layer: Id) -> Vec<Id> {
    target(doc, layer).map_or_else(Vec::new, |t| groups_of(doc, layer, &t))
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
    if doc.entity(new_id).is_some()
        || doc.was_removed(new_id)
        || default_groups().iter().any(|(g, _, _)| *g == new_id)
    {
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

/// Actions that record a default group as an entity (with its name and parent as they read now), so it can be renamed
/// or moved; nothing when it already is one.
fn materialise(doc: &Document, g: &GroupRow, parent: Option<Id>) -> Vec<Action> {
    if doc.entity(g.id).is_some() {
        return vec![Action::Set {
            id: g.id,
            field: Field::GroupParent,
            value: Value::Ref(parent),
        }];
    }
    vec![
        Action::Create {
            id: g.id,
            kind: Kind::LayerGroup,
        },
        Action::Set {
            id: g.id,
            field: Field::GroupName,
            value: Value::Text(g.name.clone()),
        },
        Action::Set {
            id: g.id,
            field: Field::GroupParent,
            value: Value::Ref(parent),
        },
    ]
}

/// Actions that rename group `group` (a default group too: it is then recorded as an entity). Refused for an empty
/// name or one another group has.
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
    let mut out = Vec::new();
    if doc.entity(group).is_none() {
        out.extend(materialise(doc, &g, g.parent));
    }
    out.push(Action::Set {
        id: group,
        field: Field::GroupName,
        value: Value::Text(name.into()),
    });
    Ok(out)
}

/// Actions that delete group `group`: its sub-groups move up to the top level and its layers stay (filed in their other
/// groups, or ungrouped).
pub fn delete_group(doc: &Document, group: Id) -> Result<Vec<Action>, LayerError> {
    find(doc, group)?;
    let mut out = Vec::new();
    for child in groups(doc).iter().filter(|c| c.parent == Some(group)) {
        out.extend(materialise(doc, child, None));
    }
    out.push(Action::Remove {
        id: group,
        kind: Kind::LayerGroup,
    });
    Ok(out)
}

/// Actions that file layer `layer` in group `group`; nothing when it is already there.
pub fn file(doc: &Document, layer: Id, group: Id) -> Result<Vec<Action>, LayerError> {
    let t = target(doc, layer).ok_or(LayerError::NoSuchLayer)?;
    find(doc, group)?;
    if is_member(doc, layer, &t, group) {
        return Ok(Vec::new());
    }
    let id = group_member_id(group, layer);
    Ok(vec![
        Action::Create {
            id,
            kind: Kind::LayerGroupMember,
        },
        Action::Set {
            id,
            field: Field::MemberGroup,
            value: Value::Ref(Some(group)),
        },
        Action::Set {
            id,
            field: Field::MemberLayer,
            value: Value::Ref(Some(layer)),
        },
    ])
}

/// Actions that take layer `layer` out of group `group` (a default layer out of its catalogue group too: the pair's
/// entity is then recorded as removed); nothing when it is not there.
pub fn unfile(doc: &Document, layer: Id, group: Id) -> Result<Vec<Action>, LayerError> {
    let t = target(doc, layer).ok_or(LayerError::NoSuchLayer)?;
    find(doc, group)?;
    if !is_member(doc, layer, &t, group) {
        return Ok(Vec::new());
    }
    let id = group_member_id(group, layer);
    let mut out = Vec::new();
    if doc.entity(id).is_none() {
        out.push(Action::Set {
            id,
            field: Field::MemberGroup,
            value: Value::Ref(Some(group)),
        });
        out.push(Action::Set {
            id,
            field: Field::MemberLayer,
            value: Value::Ref(Some(layer)),
        });
    }
    out.push(Action::Remove {
        id,
        kind: Kind::LayerGroupMember,
    });
    Ok(out)
}
