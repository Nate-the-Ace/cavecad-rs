//! The view a drawing belongs to (Nathan, 2026-12-23: "for layers, Sections, Profiles and Plan linework need to be
//! separate"). Every drawn thing (a line, area, symbol or words) is drawn in one view, and each view has its own set of
//! drawn layers: Wall in plan, Wall in profile, Wall in sections. Survey and media layers are one shared set.
//!
//! - A drawn thing's view is what it is: a Map line, area, symbol or words (`FeatureView` `map`, or a `Symbol` /
//!   `Text` entity) is [`Plane::Plan`]; a feature with no view (or one this version does not know) is no drawing, on
//!   no layer, as no view draws it; a profile sketch (`FeatureView` `profile`) is [`Plane::Profile`]; a cross
//!   section sketch (`FeatureView` `section`) is [`Plane::Section`] ([`plane_of`]).
//! - A plan kind keeps its palette key (`wall`); a profile or section kind is that key behind its view's prefix
//!   (`profile|wall`, `section|symfam-formations`), so its default layer is `layer|profile|wall` through
//!   [`crate::default_layer_id`] ([`plane_kind`], [`split_kind`]).
//! - A layer of your own belongs to one view (`LayerPlane`; empty reads as plan) ([`layer_plane`]).
//! - Names: the group says the view, so a row reads just "Wall" under the Profile group; the full name ("Profile wall",
//!   "Plan wall", "Section wall") is for pickers, menus and everywhere else ([`full_name`]).

use crate::list::Target;
use crate::{catalogue, layer_entity, target};
use cave_doc::{Document, Field, Kind};
use cave_id::Id;

/// The view a drawn thing (and its layers) belongs to.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Plane {
    /// Drawn in plan on the Map.
    Plan,
    /// Drawn on a profile band.
    Profile,
    /// Drawn on a cross section.
    Section,
}

impl Plane {
    /// Every view, in the order their groups are listed.
    pub const ALL: [Plane; 3] = [Plane::Plan, Plane::Profile, Plane::Section];

    /// The view's key: `plan`, `profile`, `section` (stored in `LayerPlane`, and the prefix of its kinds).
    pub fn key(self) -> &'static str {
        match self {
            Plane::Plan => "plan",
            Plane::Profile => "profile",
            Plane::Section => "section",
        }
    }

    /// The name of the view's top layer group: `Plan`, `Profile`, `Sections`.
    pub fn group(self) -> &'static str {
        match self {
            Plane::Plan => "Plan",
            Plane::Profile => "Profile",
            Plane::Section => "Sections",
        }
    }

    /// The word a full layer name starts with: `Plan`, `Profile`, `Section`.
    pub fn word(self) -> &'static str {
        match self {
            Plane::Plan => "Plan",
            Plane::Profile => "Profile",
            Plane::Section => "Section",
        }
    }

    /// The view a key names (`plan` or empty, `profile`, `section`); `None` for anything else.
    pub fn from_key(key: &str) -> Option<Plane> {
        match key.trim() {
            "" | "plan" | "map" => Some(Plane::Plan),
            "profile" => Some(Plane::Profile),
            "section" => Some(Plane::Section),
            _ => None,
        }
    }

    /// The view a stroke's `FeatureView` puts it in: `map` plan, `profile`, `section`; `None` for anything else. A
    /// feature with no view is no drawing (every tool writes the view it draws in; a station's record of where its
    /// sections sit has none): no view draws it and it is on no layer, matching what the views draw.
    pub fn from_view(view: &str) -> Option<Plane> {
        match view.trim() {
            "map" => Some(Plane::Plan),
            "profile" => Some(Plane::Profile),
            "section" => Some(Plane::Section),
            _ => None,
        }
    }
}

/// What joins a view's key and a kind in a profile or section kind's key (`profile|wall`).
const SEP: char = '|';

/// The key of base kind `base` drawn in `plane`: `base` itself in plan, `profile|<base>` or `section|<base>` otherwise.
pub fn plane_kind(plane: Plane, base: &str) -> String {
    match plane {
        Plane::Plan => base.to_string(),
        p => format!("{}{SEP}{base}", p.key()),
    }
}

/// A kind key split into its view and its base kind: `profile|wall` → (Profile, `wall`), `wall` → (Plan, `wall`).
/// Survey and media kinds read as plan here; [`kind_plane`] tells them apart.
pub fn split_kind(kind: &str) -> (Plane, &str) {
    if let Some((p, base)) = kind.split_once(SEP)
        && let Some(plane) = Plane::from_key(p)
        && plane != Plane::Plan
    {
        return (plane, base);
    }
    (Plane::Plan, kind)
}

/// The view of the things of kind `kind`: `None` for a survey or media kind (one shared set of layers), else the view
/// its key says. A kind the catalogue does not know is a drawn kind.
pub fn kind_plane(kind: &str) -> Option<Plane> {
    let (plane, base) = split_kind(kind);
    match catalogue::kind_ref(base) {
        Some(c) if !c.movable => None,
        _ => Some(plane),
    }
}

/// The view drawn thing `id` was drawn in: a feature by its `FeatureView`, a `Symbol` or `Text` entity in plan. `None`
/// for survey and media things (they are on one shared set of layers), and for anything on no layer.
pub fn plane_of(doc: &Document, id: Id) -> Option<Plane> {
    crate::kind_of(doc, id).and_then(|k| kind_plane(&k))
}

/// The view a drawn thing's entity says it is in (before its kind is known): a feature's `FeatureView` (`None` for a
/// feature with no view, which is no drawing), else plan.
pub(crate) fn entity_plane(e: &cave_doc::Entity) -> Option<Plane> {
    match e.kind() {
        Kind::Feature => Plane::from_view(&e.text(Field::FeatureView)),
        _ => Some(Plane::Plan),
    }
}

/// The view layer `layer` belongs to: a layer of your own's `LayerPlane` (empty or unknown reads as plan), a default
/// layer's kind's view; `None` for a survey or media layer (shared by every view) and for an id that is no layer.
pub fn layer_plane(doc: &Document, layer: Id) -> Option<Plane> {
    match target(doc, layer)? {
        Target::Own => Some(own_plane(doc, layer)),
        Target::Default(k) => kind_plane(&k),
    }
}

/// A layer of your own's view as stored (`LayerPlane`; empty or unknown reads as plan).
pub(crate) fn own_plane(doc: &Document, layer: Id) -> Plane {
    layer_entity(doc, layer)
        .and_then(|e| Plane::from_key(&e.text(Field::LayerPlane)))
        .unwrap_or(Plane::Plan)
}

/// The full name of a layer called `name` in view `plane`: `Profile wall`, `Plan clay / silt`, `Section formations`
/// (the name's first letter made small unless it starts a run of capitals, as in `LRUD`). `None` (a survey or media
/// layer) keeps the name as it is.
pub fn full_name(plane: Option<Plane>, name: &str) -> String {
    let Some(plane) = plane else {
        return name.to_string();
    };
    let name = name.trim();
    if name.is_empty() {
        return plane.word().to_string();
    }
    let mut chars = name.chars();
    let first = chars.next().unwrap_or_default();
    let second = chars.clone().next();
    let rest: String = chars.collect();
    let first = if second.is_some_and(|c| c.is_uppercase()) {
        first.to_string()
    } else {
        first.to_lowercase().collect()
    };
    format!("{} {first}{rest}", plane.word())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn kinds_split_and_join_by_view() {
        assert_eq!(plane_kind(Plane::Plan, "wall"), "wall");
        assert_eq!(plane_kind(Plane::Profile, "wall"), "profile|wall");
        assert_eq!(
            split_kind("section|symfam-formations"),
            (Plane::Section, "symfam-formations")
        );
        assert_eq!(split_kind("wall"), (Plane::Plan, "wall"));
        // the survey's own `profile` and `profile-wall` keys are not a view prefix
        assert_eq!(split_kind("profile-wall"), (Plane::Plan, "profile-wall"));
        assert_eq!(split_kind("profile"), (Plane::Plan, "profile"));
        assert_eq!(kind_plane("profile-wall"), None);
        assert_eq!(kind_plane("centerline"), None);
        assert_eq!(kind_plane("photo"), None);
        assert_eq!(kind_plane("profile|wall"), Some(Plane::Profile));
        assert_eq!(kind_plane("wall"), Some(Plane::Plan));
        assert_eq!(kind_plane("odd-type"), Some(Plane::Plan));
    }

    #[test]
    fn full_names_say_the_view() {
        assert_eq!(full_name(Some(Plane::Profile), "Wall"), "Profile wall");
        assert_eq!(
            full_name(Some(Plane::Plan), "Clay / silt"),
            "Plan clay / silt"
        );
        assert_eq!(full_name(Some(Plane::Section), "Wall"), "Section wall");
        assert_eq!(
            full_name(Some(Plane::Plan), "LRUD notes"),
            "Plan LRUD notes"
        );
        assert_eq!(full_name(None, "Station"), "Station");
    }
}
