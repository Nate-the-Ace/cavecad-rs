//! The kinds of layer: one default layer per palette key, per symbol family and per kind of media, each with the
//! group the layer manager files it in by default. Drawn kinds come once per view (Nathan, 2026-12-23: Plan, Profile
//! and Section drawings are on separate layers): `wall` in plan, `profile|wall` and `section|wall` (see
//! [`crate::plane`]); survey and media kinds are one shared set.
//!
//! Default groups (one level of nesting under a top group; *View* is Plan, Profile or Sections):
//!
//! | Group | Kinds |
//! |---|---|
//! | *View* › Passage | wall, pit, slope, presumed, narrow, dripline, sketch |
//! | *View* › Floor | ledge, stone, fill-blocks, fill-debris, fill-pebbles, fill-sand, fill-clay, fill-bedrock, fill-guano, fill-bones, fill-custom |
//! | *View* › Water | flowline, fill-water, fill-sump, fill-ice |
//! | *View* › Formations | flowstone, rimstone, fill-flowstone, fill-moonmilk |
//! | *View* › Geology | joint, fault, bedding, contour, glyphs |
//! | *View* › Notes | text, name, callout, default (Other: a drawn thing with no type) |
//! | *View* › Symbols | `symfam-<family>`, one per `cave_symbols` category |
//! | Control | centerline, centerline-behind, splay, sweep, splay-feature, splay-ridge, splay-generic, passage-wall, lrud, station, label, closure, tie, closure-note, profile, profile-wall, underlying |
//! | Scans & media | scan, photo, clip, voice, clip-points |
//!
//! A palette key added later without a row here is filed under its view's top group alone. Control and media kinds
//! are not movable (their things stay on their fixed layer); media kinds have no look.

use crate::plane::{Plane, full_name, plane_kind};
use cave_id::Id;
use std::collections::HashMap;
use std::sync::OnceLock;

/// One kind of layer: what its default layer is called and where it is filed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LayerKind {
    /// The kind's key (`wall`, `symfam-formations`, `photo`): the palette key, and what [`crate::default_layer_id`]
    /// is made from.
    pub key: String,
    /// The name people see in its view's group (the palette's label, a symbol family's name, or the media kind's
    /// name): `Wall`.
    pub name: String,
    /// The name people see everywhere else (pickers, menus, the Layer setting, legends): the view and the name for a
    /// drawn kind (`Profile wall`), the name itself for a survey or media kind ([`crate::plane::full_name`]).
    pub full: String,
    /// The view its things are drawn in; `None` for survey and media kinds (one shared set of layers).
    pub plane: Option<Plane>,
    /// The default group path: a top group and, for some, a group inside it (`["Plan", "Passage"]`, `["Control"]`).
    pub group: Vec<String>,
    /// True when layers of this kind have a look (colour, weight, ...); false for media.
    pub has_look: bool,
    /// True when things of this kind can be moved to another layer (drawn things); false for survey and media.
    pub movable: bool,
}

const PASSAGE: &[&str] = &["Plan", "Passage"];
const FLOOR: &[&str] = &["Plan", "Floor"];
const WATER: &[&str] = &["Plan", "Water"];
const FORMATIONS: &[&str] = &["Plan", "Formations"];
const GEOLOGY: &[&str] = &["Plan", "Geology"];
const NOTES: &[&str] = &["Plan", "Notes"];
const CONTROL: &[&str] = &["Control"];
const MEDIA: &[&str] = &["Scans & media"];

/// Where each palette key is filed by default (the table in the module docs).
const GROUPS: &[(&[&str], &[&str])] = &[
    (
        PASSAGE,
        &[
            "wall", "pit", "slope", "presumed", "narrow", "dripline", "sketch",
        ],
    ),
    (
        FLOOR,
        &[
            "ledge",
            "stone",
            "fill-blocks",
            "fill-debris",
            "fill-pebbles",
            "fill-sand",
            "fill-clay",
            "fill-bedrock",
            "fill-guano",
            "fill-bones",
            "fill-custom",
        ],
    ),
    (WATER, &["flowline", "fill-water", "fill-sump", "fill-ice"]),
    (
        FORMATIONS,
        &["flowstone", "rimstone", "fill-flowstone", "fill-moonmilk"],
    ),
    (GEOLOGY, &["joint", "fault", "bedding", "contour", "glyphs"]),
    (NOTES, &["text", "name", "callout"]),
    (
        CONTROL,
        &[
            "centerline",
            "centerline-behind",
            "splay",
            "sweep",
            "splay-feature",
            "splay-ridge",
            "splay-generic",
            "passage-wall",
            "lrud",
            "station",
            "label",
            "closure",
            "tie",
            "closure-note",
            "profile",
            "profile-wall",
            "underlying",
        ],
    ),
];

/// The media kinds: key and name. No look, not movable.
const MEDIA_KINDS: &[(&str, &str)] = &[
    ("scan", "Scans"),
    ("photo", "Photos"),
    ("clip", "Clips"),
    ("voice", "Voice notes"),
    ("clip-points", "Clip depth points"),
];

fn explicit_group(key: &str) -> Option<&'static [&'static str]> {
    GROUPS
        .iter()
        .find(|(_, keys)| keys.contains(&key))
        .map(|(g, _)| *g)
}

/// True when palette key `key` has a row of its own in the default-group table (a check that the table keeps up with
/// the palette).
pub fn has_explicit_group(key: &str) -> bool {
    explicit_group(key).is_some()
}

fn owned(path: &[&str]) -> Vec<String> {
    path.iter().map(|s| s.to_string()).collect()
}

/// Every kind of layer, in order: for each view (plan, profile, section) the palette's drawn kinds, the palette's
/// fallback kind (`default`, Other) and one per symbol family; then the survey kinds and the media kinds.
pub fn kinds() -> Vec<LayerKind> {
    all().to_vec()
}

/// The kinds, made once.
pub(crate) fn all() -> &'static [LayerKind] {
    static KINDS: OnceLock<Vec<LayerKind>> = OnceLock::new();
    KINDS.get_or_init(build)
}

/// Each kind's key and the id of its default layer, to its place in [`all`].
struct Index {
    by_key: HashMap<String, usize>,
    by_layer: HashMap<Id, usize>,
}

fn index() -> &'static Index {
    static INDEX: OnceLock<Index> = OnceLock::new();
    INDEX.get_or_init(|| {
        let mut by_key = HashMap::new();
        let mut by_layer = HashMap::new();
        for (i, k) in all().iter().enumerate() {
            by_key.entry(k.key.clone()).or_insert(i);
            by_layer.entry(crate::default_layer_id(&k.key)).or_insert(i);
        }
        Index { by_key, by_layer }
    })
}

/// The place in [`kinds`] of the kind with key `key`.
pub(crate) fn position(key: &str) -> Option<usize> {
    index().by_key.get(key).copied()
}

/// The catalogue kind whose default layer is `layer`.
pub(crate) fn by_layer(layer: Id) -> Option<&'static LayerKind> {
    index().by_layer.get(&layer).map(|&i| &all()[i])
}

/// The catalogue kind with key `key`, without copying it.
pub(crate) fn kind_ref(key: &str) -> Option<&'static LayerKind> {
    position(key).map(|i| &all()[i])
}

/// Survey kinds whose layer name differs from the palette's label (the drawn profile wall is "Profile wall").
const NAMES: &[(&str, &str)] = &[("profile-wall", "Profile walls (from survey)")];

fn build() -> Vec<LayerKind> {
    // the drawn kinds of one view, in plan order: the palette's drawn kinds, Other, then the symbol families
    let mut plan: Vec<(String, String, Vec<String>)> = Vec::new();
    let mut shared: Vec<LayerKind> = Vec::new();
    for p in cave_style::PALETTE {
        match explicit_group(p.key) {
            Some(g) if g[0] != "Plan" => {
                let name = NAMES
                    .iter()
                    .find(|(k, _)| *k == p.key)
                    .map_or(p.label, |(_, n)| n)
                    .to_string();
                shared.push(LayerKind {
                    key: p.key.to_string(),
                    full: name.clone(),
                    name,
                    plane: None,
                    group: owned(g),
                    has_look: true,
                    movable: false,
                });
            }
            g => plan.push((
                p.key.to_string(),
                p.label.to_string(),
                g.map_or_else(Vec::new, |g| owned(&g[1..])),
            )),
        }
    }
    plan.push((
        cave_style::DEFAULT.key.to_string(),
        cave_style::DEFAULT.label.to_string(),
        owned(&NOTES[1..]),
    ));
    plan.extend(cave_symbols::categories().into_iter().map(|fam| {
        (
            cave_style::family_key(fam),
            fam.to_string(),
            vec!["Symbols".to_string()],
        )
    }));
    let mut out: Vec<LayerKind> = Vec::new();
    for plane in Plane::ALL {
        out.extend(plan.iter().map(|(key, name, sub)| {
            let mut group = vec![plane.group().to_string()];
            group.extend(sub.iter().cloned());
            LayerKind {
                key: plane_kind(plane, key),
                name: name.clone(),
                full: full_name(Some(plane), name),
                plane: Some(plane),
                group,
                has_look: true,
                movable: true,
            }
        }));
    }
    out.extend(shared);
    out.extend(MEDIA_KINDS.iter().map(|(key, name)| LayerKind {
        key: key.to_string(),
        name: name.to_string(),
        full: name.to_string(),
        plane: None,
        group: owned(MEDIA),
        has_look: false,
        movable: false,
    }));
    out
}

/// The kind with key `key`, or `None` for a key the catalogue does not know (an unknown symbol or line type).
pub fn kind(key: &str) -> Option<LayerKind> {
    kind_ref(key).cloned()
}
