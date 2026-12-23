//! Layers: every thing in a cave is on one layer, and the layer decides whether it shows, is locked, plots, and how it
//! looks (spec `docs/superpowers/specs/2026-12-23-layers-design.md`). Pure rules on the document; no file, clock or
//! entropy access (wasm32-safe).
//!
//! - **One default layer per kind** ([`catalogue::kinds`]): every palette key, one per symbol family
//!   (`symfam-<family>`) and the media kinds. Its id comes from the kind ([`default_layer_id`]), so it is the same on
//!   every device and in every cave; its `Layer` entity is made only when one of its settings is first set.
//! - **A layer of your own** is a `Layer` entity with a random id and `LayerOwn`. Drawn things (`Feature`, `Symbol`,
//!   `Text`) are moved onto it with their `*Layer` field; survey and media things stay on their fixed layer.
//! - **Each thing's layer** is [`effective_layer`]: its own layer while that layer is live, else its kind's default.
//! - Ids made from a pair ([`group_member_id`], [`trip_layer_id`]) and a default group's id ([`group_id`]) are the same
//!   on every device, so two people filing the same layer or switching the same trip's layer write to one entity.

pub mod catalogue;
mod effective;

pub use catalogue::{LayerKind, kind, kinds};
pub use effective::{effective_layer, kind_of};

use cave_id::Id;

/// The id of kind `kind`'s default layer (`wall`, `symfam-formations`, `photo`, ...): the same on every device.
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
