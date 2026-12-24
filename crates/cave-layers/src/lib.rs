//! Layers: every thing in a cave is on one layer, and the layer decides whether it shows, is locked, plots, and how it
//! looks (spec `docs/superpowers/specs/2026-12-23-layers-design.md`). Pure rules on the document; no file, clock or
//! entropy access (wasm32-safe).
//!
//! - **One default layer per kind** ([`catalogue::kinds`]): every palette key, one per symbol family
//!   (`symfam-<family>`) and the media kinds. Its id comes from the kind ([`default_layer_id`]), so it is the same on
//!   every device and in every cave; its settings are set at that id (the entity is never made live).
//! - **A layer of your own** is a `Layer` entity with a random id and `LayerOwn`. Drawn things (`Feature`, `Symbol`,
//!   `Text`) are moved onto it with their `*Layer` field; survey and media things stay on their fixed layer.
//! - **Settings at derived ids** (a default layer, a default group, a default layer's membership of its catalogue group,
//!   a trip on a layer) are only ever `Set`, never created or removed, and read whether or not the entity is live
//!   (`Document::any_entity`), so undoing the first change to one never hides changes others made since.
//! - **Views** ([`plane`]): drawn things (lines, areas, symbols, words) are on the layers of the view they were drawn
//!   in, Plan, Profile or Sections, each with its own default layer per kind (`wall`, `profile|wall`,
//!   `section|wall`); survey and media layers are one shared set. A layer of your own belongs to one view.
//! - **Each thing's layer** is [`effective_layer`]: its own layer while that layer is live, else its kind's default.
//! - Ids made from a pair ([`group_member_id`], [`trip_layer_id`]) and a default group's id ([`group_id`]) are the same
//!   on every device, so two people filing the same layer or switching the same trip's layer write to one entity.

//! - **Looks** ([`layer_looks`], [`thing_look`]): a drawn thing's own look, then a viewframe's override (sheets), then
//!   its layer's look; a default layer's look is the kind look the Map Style has always resolved.
//! - **Edits** ([`set_show`], [`new_from`], [`new_group`], [`save_state`], [`isolate`], [`set_trip_show`], ...) each
//!   return the actions of one step, `Ok(vec![])` when nothing would change, or a [`LayerError`] in words.

pub mod catalogue;
mod edit;
mod effective;
mod error;
pub mod frames;
mod groups;
mod list;
mod looks;
pub mod plane;
mod states;
mod trips;

pub use catalogue::{LayerKind, kind, kinds};
pub use edit::{
    delete_own, item_look_to_layer, move_targets, move_to, new_from, set_lock, set_look, set_name,
    set_note, set_plot, set_show,
};
pub use effective::{effective_layer, kind_of, splay_kind};
pub use error::LayerError;
pub use frames::{
    CELL_KEYS, NoPlot, frame_families, frame_hides, kind_members, layers_from_hidden, no_plot,
    plots,
};
pub use groups::{
    GROUP_SEP, GroupRow, default_group_id, delete_group, file, groups, layer_groups, new_group,
    rename_group, unfile,
};
pub use list::{LayerRow, Target, full_of, layer_look, list, list_with, target, things_on};
pub use looks::{LayerLook, kind_look, layer_looks, own_layer, thing_look, view_layer};
pub use plane::{Plane, full_name, kind_plane, layer_plane, plane_kind, plane_of, split_kind};
pub use states::{
    ISOLATE_KEY, STATE_FILE_FORMAT, StateRow, apply_state, delete_state, export_state,
    import_state, isolate, isolate_with, isolated, rename_state, save_state, save_state_with,
    states, unisolate,
};
pub use trips::{
    locked, set_trip_layer_lock, set_trip_layer_plot, set_trip_layer_show, set_trip_lock,
    set_trip_plot, set_trip_show, shows, trip_layers, trip_layers_all, trip_of,
};

use cave_doc::{Action, Document};
use cave_id::Id;

/// The id of kind `kind`'s default layer (`wall`, `profile|wall`, `section|symfam-formations`, `photo`, ...): the
/// same on every device. A plan or shared kind's is `layer|<kind>`, a profile kind's `layer|profile|<kind>`, a
/// section kind's `layer|section|<kind>`.
pub fn default_layer_id(kind: &str) -> Id {
    Id::from_name(&format!("layer|{kind}"))
}

/// The id of the layer group called `name` (a default group such as `Plan` or `Passage`): the same on every device.
pub fn group_id(name: &str) -> Id {
    Id::from_name(&format!("layer-group|{name}"))
}

/// The id of `layer`'s membership of `group`: the same on every device, so filing it twice is one entry.
pub fn group_member_id(group: Id, layer: Id) -> Id {
    Id::from_name(&format!("layer-group-member|{group}|{layer}"))
}

/// The id of `trip`'s switches for its things on `layer`: the same on every device.
pub fn trip_layer_id(trip: Id, layer: Id) -> Id {
    Id::from_name(&format!("trip-layer|{trip}|{layer}"))
}

/// The `Layer` entity stored at `layer`, live or not. A default layer's settings are only ever set at its derived id,
/// never created or removed, so they are read whether or not the entity is live.
pub(crate) fn layer_entity(doc: &Document, layer: Id) -> Option<&cave_doc::Entity> {
    doc.any_entity(layer)
        .filter(|e| e.kind() == cave_doc::Kind::Layer)
}

/// Edits made one after another on a scratch copy of the cave, so each sees what the ones before it did; the actions
/// add up to one step.
pub(crate) struct Batch {
    doc: Document,
    out: Vec<Action>,
}

impl Batch {
    pub(crate) fn new(doc: &Document) -> Self {
        Batch {
            doc: doc.clone(),
            out: Vec::new(),
        }
    }

    /// The cave as it is after the actions so far.
    pub(crate) fn doc(&self) -> &Document {
        &self.doc
    }

    /// Adds the actions `f` makes on the cave as it now is.
    pub(crate) fn add(
        &mut self,
        f: impl FnOnce(&Document) -> Result<Vec<Action>, LayerError>,
    ) -> Result<(), LayerError> {
        let actions = f(&self.doc)?;
        if actions.is_empty() {
            return Ok(());
        }
        self.doc
            .edit(actions.clone())
            .map_err(|e| LayerError::Refused(format!("{e:?}")))?;
        self.out.extend(actions);
        Ok(())
    }

    /// Every action, in order.
    pub(crate) fn finish(self) -> Vec<Action> {
        self.out
    }
}
