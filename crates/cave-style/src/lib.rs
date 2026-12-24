//! The type palette: one table that says how every kind of thing looks.
//!
//! There are no layers. Each thing a person sees has a *type* (`wall`, `ledge`, `pit`, `splay`,
//! a symbol's name, ...) and the type decides its colour, weight and linetype, here and nowhere
//! else. The viewer reads this table; a cave's Map Style (see `look`, `overrides`, `presets`) is
//! laid over it. Showing and hiding is a view filter by type and trip and is not part of this
//! crate.

use serde::Serialize;

mod look;
mod overrides;
mod page;
mod presets;
mod sheet;

pub use look::{
    Case, Font, KindLook, MASK_SCALE_DEFAULT, MASK_SCALE_RANGE, PX_PER_MM, Rgb, SIZE_RANGE_PT,
    SPACING_RANGE_EM, TAPER_RANGE_MM, WEIGHT_RANGE_MM, WORDS_KINDS, default_color, default_look,
    default_size_pt, family_key, is_line_kind, is_words_kind, known_linetype, linetype_from_name,
    linetype_name, symbol_look,
};
pub use overrides::{Overrides, PartLook, resolve_page_look, resolve_sheet_look};
pub use page::{BarStyle, DEFAULT_PAGE_LOOK, NorthStyle, PageLook, PageParts, TitleStyle};
pub use presets::{PLAIN_WORDS, PRESETS, Preset, PresetWords, preset, preset_or_default};
pub use sheet::{
    DEFAULT_SHEET_LOOK, FillMode, INK_OFF, InkLook, Overlap, SOFT_RANGE, SheetLook, SheetParts,
    Texture, clamp_soft, clamp_unit, snap_light,
};

/// A colour role. The viewer picks the theme colour; the DXF export picks a colour index.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Ink {
    /// Main drawing ink: black on light, white on dark.
    Text,
    /// Quiet ink for supporting lines.
    Muted,
    /// The highlight colour.
    Accent,
    /// Caution colour (ties between sections).
    Warn,
    /// Error colour (loop misclosures).
    Danger,
    /// Survey stations.
    Station,
    /// Geology (joints, faults, bedding): a magenta, as on the UIS list.
    Geology,
    /// Survey legs: red, so the measured line stands out from everything drawn.
    Survey,
    /// Single splays: orange.
    Splay,
    /// Sweep shots (an instrument's scan mode): teal.
    Sweep,
    /// Passage walls built from the survey (LRUD, splays, sweeps): slate blue, measured rather than drawn.
    Passage,
    /// Floor and relief features (ledges, pits, slopes, boulders): brown.
    Relief,
    /// Water (flow, lakes, sumps, ice): blue.
    Water,
    /// Formations (flowstone, rimstone, moonmilk): gold.
    Formation,
    /// Living things and their deposits (bats, roots, guano): green.
    Biology,
    /// Archaeology and palaeontology (bones, human traces): olive.
    Archaeology,
    /// Rigging and equipment (ropes, bolts, ladders, camps): purple.
    Rigging,
}

/// How a line is broken up.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Linetype {
    /// Unbroken.
    Solid,
    /// Dashes.
    Dashed,
    /// Long dashes with narrow gaps (presumed dimensions of a space).
    LongDash,
    /// Short dashes with wide gaps (a passage running underneath another).
    Sparse,
    /// A dash and a dot, repeated (joints, bedding planes).
    DashDot,
}

/// Every line pattern, in the order the DXF line-type table lists them.
pub const LINETYPES: &[Linetype] = &[
    Linetype::Dashed,
    Linetype::LongDash,
    Linetype::Sparse,
    Linetype::DashDot,
];

impl Linetype {
    /// The name of the pattern in a DXF file's line-type table.
    pub fn dxf_name(self) -> &'static str {
        match self {
            Linetype::Solid => "Continuous",
            Linetype::Dashed => "DASHED",
            Linetype::LongDash => "LONGDASH",
            Linetype::Sparse => "SPARSE",
            Linetype::DashDot => "DASHDOT",
        }
    }

    /// The pattern on paper, in millimetres: a positive length is a dash, a negative one a gap, zero a dot (drawn this long:
    /// `DOT_MM`). Sized on paper so a printed map looks alike at 1:500 and 1:2000: the drawing's scale turns it into metres.
    pub const fn paper_mm(self) -> &'static [f64] {
        match self {
            Linetype::Solid => &[],
            Linetype::Dashed => &[2.0, -1.2],
            Linetype::LongDash => &[4.8, -1.0],
            Linetype::Sparse => &[1.2, -3.4],
            Linetype::DashDot => &[2.8, -1.2, 0.0, -1.2],
        }
    }

    /// The pattern in metres: a positive length is a dash, a negative one a gap, zero a dot.
    pub fn pattern(self) -> &'static [f64] {
        match self {
            Linetype::Solid => &[],
            Linetype::Dashed => &[0.5, -0.3],
            Linetype::LongDash => &[1.2, -0.2],
            Linetype::Sparse => &[0.3, -0.9],
            Linetype::DashDot => &[0.8, -0.25, 0.0, -0.25],
        }
    }
}

/// How long a dot in a pattern is drawn, in millimetres on paper.
pub const DOT_MM: f64 = 0.4;

/// How one type looks.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct Style {
    /// The type this style is for.
    pub key: &'static str,
    /// Name shown to people (filters, legends).
    pub label: &'static str,
    /// Colour role.
    pub ink: Ink,
    /// Line weight in screen pixels at normal size.
    pub weight: f64,
    /// Line pattern.
    pub linetype: Linetype,
    /// The same pattern on paper, in millimetres (`Linetype::paper_mm`), for the viewer.
    pub pattern: &'static [f64],
    /// How opaque it is, 0 to 1.
    pub opacity: f64,
    /// Opacity when another passage lies over it (it is also drawn dashed then).
    pub under_opacity: f64,
    /// Name of the DXF layer the type exports to.
    pub layer: &'static str,
}

#[allow(clippy::too_many_arguments)]
const fn s(
    key: &'static str,
    label: &'static str,
    ink: Ink,
    weight: f64,
    linetype: Linetype,
    opacity: f64,
    under_opacity: f64,
    layer: &'static str,
) -> Style {
    Style {
        key,
        label,
        ink,
        weight,
        linetype,
        pattern: linetype.paper_mm(),
        opacity,
        under_opacity,
        layer,
    }
}

use Ink::*;
use Linetype::*;

/// The palette. Order is the order filters list them in.
pub const PALETTE: &[Style] = &[
    s("wall", "Wall", Text, 2.4, Solid, 1.0, 0.4, "CAVE-WALLS"),
    s(
        "ledge",
        "Ledge",
        Relief,
        1.6,
        Dashed,
        1.0,
        0.4,
        "CAVE-LEDGES",
    ),
    s("pit", "Pit", Relief, 2.0, Solid, 1.0, 0.4, "CAVE-PITS"),
    s(
        "fill-blocks",
        "Blocks",
        Relief,
        1.0,
        Solid,
        0.9,
        0.4,
        "CAVE-FILL-BLOCKS",
    ),
    s(
        "fill-debris",
        "Debris",
        Relief,
        1.0,
        Solid,
        0.9,
        0.4,
        "CAVE-FILL-DEBRIS",
    ),
    s(
        "fill-pebbles",
        "Pebbles",
        Relief,
        1.0,
        Solid,
        0.9,
        0.4,
        "CAVE-FILL-PEBBLES",
    ),
    s(
        "fill-sand",
        "Sand",
        Relief,
        1.0,
        Solid,
        0.9,
        0.4,
        "CAVE-FILL-SAND",
    ),
    s(
        "fill-clay",
        "Clay / silt",
        Relief,
        1.0,
        Solid,
        0.9,
        0.4,
        "CAVE-FILL-CLAY",
    ),
    s(
        "fill-bedrock",
        "Bedrock",
        Relief,
        1.0,
        Solid,
        0.9,
        0.4,
        "CAVE-FILL-BEDROCK",
    ),
    s(
        "fill-water",
        "Water / lake",
        Water,
        1.0,
        Solid,
        0.9,
        0.4,
        "CAVE-FILL-WATER",
    ),
    s(
        "fill-sump",
        "Sump",
        Water,
        1.0,
        Solid,
        0.9,
        0.4,
        "CAVE-FILL-SUMP",
    ),
    s(
        "fill-flowstone",
        "Flowstone",
        Formation,
        1.0,
        Solid,
        0.9,
        0.4,
        "CAVE-FILL-FLOWSTONE",
    ),
    s(
        "fill-moonmilk",
        "Moonmilk",
        Formation,
        1.0,
        Solid,
        0.9,
        0.4,
        "CAVE-FILL-MOONMILK",
    ),
    s(
        "fill-guano",
        "Guano",
        Biology,
        1.0,
        Solid,
        0.9,
        0.4,
        "CAVE-FILL-GUANO",
    ),
    s(
        "fill-ice",
        "Ice / snow",
        Water,
        1.0,
        Solid,
        0.9,
        0.4,
        "CAVE-FILL-ICE",
    ),
    s(
        "fill-bones",
        "Bones",
        Archaeology,
        1.0,
        Solid,
        0.9,
        0.4,
        "CAVE-FILL-BONES",
    ),
    // A fill the caver authored in the pattern editor: which one is in the line's own style (`pat:Name`).
    s(
        "fill-custom",
        "My fill",
        Muted,
        1.0,
        Solid,
        0.9,
        0.4,
        "CAVE-FILL-CUSTOM",
    ),
    s(
        "underlying",
        "Underlying passage",
        Text,
        1.6,
        Sparse,
        1.0,
        0.4,
        "CAVE-UNDERLYING",
    ),
    s(
        "presumed",
        "Presumed dimensions",
        Text,
        1.6,
        LongDash,
        1.0,
        0.4,
        "CAVE-PRESUMED",
    ),
    s(
        "narrow",
        "Too narrow to pass",
        Text,
        1.6,
        Dashed,
        1.0,
        0.4,
        "CAVE-NARROW",
    ),
    s(
        "glyphs",
        "Wall glyphs",
        Muted,
        1.2,
        Solid,
        1.0,
        0.4,
        "CAVE-WALL-GLYPHS",
    ),
    s(
        "dripline",
        "Dripline",
        Text,
        1.4,
        Solid,
        1.0,
        0.4,
        "CAVE-DRIPLINE",
    ),
    s(
        "joint",
        "Joint / fracture",
        Geology,
        1.4,
        DashDot,
        1.0,
        0.4,
        "CAVE-JOINTS",
    ),
    s(
        "fault",
        "Fault",
        Geology,
        2.0,
        Solid,
        1.0,
        0.4,
        "CAVE-FAULTS",
    ),
    s(
        "bedding",
        "Bedding plane",
        Geology,
        1.4,
        Dashed,
        1.0,
        0.4,
        "CAVE-BEDDING",
    ),
    s(
        "contour",
        "Contour line",
        Muted,
        1.0,
        Solid,
        1.0,
        0.4,
        "CAVE-CONTOURS",
    ),
    s("text", "Text", Text, 1.4, Solid, 1.0, 0.4, "CAVE-TEXT"),
    s(
        "name",
        "Passage name",
        Text,
        1.4,
        Solid,
        1.0,
        0.4,
        "CAVE-NAMES",
    ),
    s(
        "callout",
        "Leader",
        Text,
        1.2,
        Solid,
        1.0,
        0.4,
        "CAVE-CALLOUTS",
    ),
    s(
        "flowstone",
        "Flowstone",
        Formation,
        1.4,
        Solid,
        1.0,
        0.4,
        "CAVE-FLOWSTONE",
    ),
    s(
        "rimstone",
        "Rimstone",
        Formation,
        1.4,
        Solid,
        1.0,
        0.4,
        "CAVE-RIMSTONE",
    ),
    s(
        "slope",
        "Slope",
        Relief,
        1.2,
        Solid,
        1.0,
        0.4,
        "CAVE-SLOPES",
    ),
    s(
        "flowline",
        "Flowline (water flow)",
        Water,
        1.4,
        Solid,
        1.0,
        0.4,
        "CAVE-FLOWLINES",
    ),
    s(
        "stone",
        "Stone (boulder outline)",
        Relief,
        1.4,
        Solid,
        1.0,
        0.4,
        "CAVE-STONES",
    ),
    s(
        "centerline",
        "Survey line",
        Survey,
        2.2,
        Solid,
        1.0,
        0.4,
        "CAVE-CENTERLINE",
    ),
    s(
        "centerline-behind",
        "Survey line (behind walls)",
        Survey,
        1.4,
        Solid,
        1.0,
        0.4,
        "CAVE-CENTERLINE-BEHIND",
    ),
    s(
        "splay",
        "Splay",
        Splay,
        1.0,
        Solid,
        0.6,
        0.25,
        "CAVE-SPLAYS",
    ),
    s(
        "sweep",
        "Sweep shot",
        Sweep,
        1.0,
        Solid,
        0.8,
        0.3,
        "CAVE-SWEEPS",
    ),
    s(
        "splay-feature",
        "Splay marked Feature",
        Warn,
        1.2,
        Solid,
        0.9,
        0.3,
        "CAVE-SPLAYS-FEATURE",
    ),
    s(
        "splay-ridge",
        "Splay marked Ridge",
        Relief,
        1.2,
        Solid,
        0.9,
        0.3,
        "CAVE-SPLAYS-RIDGE",
    ),
    s(
        "splay-generic",
        "Splay marked Generic",
        Rigging,
        1.2,
        Solid,
        0.9,
        0.3,
        "CAVE-SPLAYS-GENERIC",
    ),
    s(
        "passage-wall",
        "Passage walls (from survey)",
        Passage,
        1.4,
        Dashed,
        0.45,
        0.25,
        "CAVE-PASSAGE-WALLS",
    ),
    s(
        "lrud",
        "LRUD (from survey)",
        Passage,
        1.0,
        Dashed,
        0.4,
        0.2,
        "CAVE-LRUD",
    ),
    s(
        "station",
        "Station",
        Station,
        6.0,
        Solid,
        1.0,
        1.0,
        "CAVE-STATIONS",
    ),
    s(
        "label",
        "Station label",
        Muted,
        1.0,
        Solid,
        1.0,
        1.0,
        "CAVE-LABELS",
    ),
    s(
        "closure",
        "Loop closure",
        Accent,
        2.0,
        Dashed,
        1.0,
        0.4,
        "CAVE-CLOSURES",
    ),
    s(
        "tie",
        "Tie between sections",
        Warn,
        2.0,
        Dashed,
        1.0,
        0.4,
        "CAVE-TIES",
    ),
    s(
        "closure-note",
        "Closure error",
        Danger,
        1.5,
        Solid,
        1.0,
        1.0,
        "CAVE-CLOSURE-NOTES",
    ),
    s(
        "profile",
        "Profile band",
        Text,
        1.4,
        Solid,
        1.0,
        1.0,
        "CAVE-PROFILE",
    ),
    s(
        "profile-wall",
        "Profile wall",
        Passage,
        1.4,
        Solid,
        1.0,
        1.0,
        "CAVE-PROFILE-WALLS",
    ),
    s(
        "sketch",
        "Sketch",
        Accent,
        2.0,
        Solid,
        1.0,
        1.0,
        "CAVE-SKETCHES",
    ),
];

/// The types the Draw tab offers as drawing tools, in the order it lists them. Picking one and then
/// drawing in any view makes linework of that type in that view.
pub const DRAW_TOOLS: &[&str] = &[
    "wall",
    "ledge",
    "pit",
    "flowstone",
    "rimstone",
    "slope",
    "stone",
    "sketch",
    "text",
    "name",
    "callout",
    "presumed",
    "narrow",
    "dripline",
    "flowline",
    "glyphs",
    "joint",
    "fault",
    "bedding",
    "contour",
];

/// How the Draw tab groups the drawing tools: a group name and the tools in it, in order.
pub const TOOL_GROUPS: &[(&str, &[&str])] = &[
    (
        "Linework",
        &[
            "wall",
            "ledge",
            "pit",
            "flowstone",
            "rimstone",
            "slope",
            "stone",
            "sketch",
        ],
    ),
    ("Annotation", &["text", "name", "callout"]),
    (
        "Passage lines",
        &["presumed", "narrow", "dripline", "flowline", "glyphs"],
    ),
    (
        "Geology and relief",
        &["joint", "fault", "bedding", "contour"],
    ),
];

/// The styles of the drawing tools.
pub fn draw_tools() -> Vec<&'static Style> {
    DRAW_TOOLS.iter().map(|k| style(k)).collect()
}

/// What an unknown type (a symbol name nobody styled yet) looks like.
pub const DEFAULT: Style = s("default", "Other", Text, 1.6, Solid, 1.0, 0.4, "CAVE-OTHER");

/// The style for `key`; the default look for a type the palette does not know.
pub fn style(key: &str) -> &'static Style {
    PALETTE
        .iter()
        .find(|p| p.key == key)
        .unwrap_or(&DEFAULT_STYLE)
}

static DEFAULT_STYLE: Style = DEFAULT;

/// The AutoCAD colour index for an ink.
pub fn dxf_color(ink: Ink) -> i32 {
    match ink {
        Text => 7,
        Muted => 8,
        Accent => 5,
        Warn => 30,
        Danger => 1,
        Station => 3,
        Geology => 6,
        Survey => 1,
        Splay => 30,
        Sweep => 4,
        Passage => 150,
        Relief => 32,
        Water => 140,
        Formation => 42,
        Biology => 3,
        Archaeology => 52,
        Rigging => 200,
    }
}

/// The colour role of a point symbol, by its category (cave-symbols), so a symbol takes the colour of its family of
/// lines: a pit symbol the brown of pit lines, a waterfall the blue of water.
pub fn symbol_ink(category: &str) -> Ink {
    match category {
        "Survey" => Survey,
        "Floor" | "Structure" => Relief,
        "Water" => Water,
        "Formations" => Formation,
        "Geology" => Geology,
        "Biology" => Biology,
        "Archaeology" => Archaeology,
        "Rigging" => Rigging,
        "Hazards" => Warn,
        _ => Text, // Annotation, Passage ends, Sheet
    }
}

/// The colour role of the point symbol `key` (of family `category`): [`symbol_ink`], except the cavers' Danger mark
/// (`sym-danger`, phone cave mode), which is red wherever it is drawn.
pub fn symbol_ink_of(key: &str, category: &str) -> Ink {
    if key == "sym-danger" {
        Danger
    } else {
        symbol_ink(category)
    }
}

/// The DXF layer a type exports to, split by trip (`-<trip>`) when one is given.
pub fn dxf_layer(key: &str, trip: Option<&str>) -> String {
    match trip.filter(|t| !t.trim().is_empty()) {
        Some(t) => format!("{}-{}", style(key).layer, t.trim()),
        None => style(key).layer.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_are_unique_and_known_types_resolve() {
        for (i, a) in PALETTE.iter().enumerate() {
            assert!(PALETTE[i + 1..].iter().all(|b| b.key != a.key), "{}", a.key);
            assert_eq!(style(a.key).key, a.key);
        }
    }

    #[test]
    fn a_dxf_layer_never_mixes_looks() {
        for a in PALETTE {
            for b in PALETTE.iter().filter(|b| b.layer == a.layer) {
                assert_eq!((a.ink, a.linetype), (b.ink, b.linetype), "{}", a.layer);
            }
        }
    }

    #[test]
    fn every_drawing_tool_is_in_the_palette() {
        for k in DRAW_TOOLS {
            assert_eq!(style(k).key, *k, "{k} has its own style");
        }
        assert_eq!(draw_tools().len(), DRAW_TOOLS.len());
    }

    #[test]
    fn the_tool_groups_hold_every_drawing_tool_once() {
        let mut grouped: Vec<&str> = TOOL_GROUPS
            .iter()
            .flat_map(|(_, t)| t.iter().copied())
            .collect();
        grouped.sort_unstable();
        let mut all: Vec<&str> = DRAW_TOOLS.to_vec();
        all.sort_unstable();
        assert_eq!(grouped, all);
    }

    #[test]
    fn every_line_pattern_a_type_uses_can_be_written_to_a_dxf() {
        for p in PALETTE.iter().filter(|p| p.linetype != Linetype::Solid) {
            assert!(
                LINETYPES.contains(&p.linetype),
                "{} uses a pattern the DXF table lacks",
                p.key
            );
        }
        for l in LINETYPES {
            // a dash, a gap, optionally dots: lengths alternate in sign, and a pattern is never empty
            let pat = l.pattern();
            assert!(
                pat.len() >= 2 && pat.iter().any(|x| *x > 0.0) && pat.iter().any(|x| *x < 0.0),
                "{l:?}"
            );
        }
        let names: Vec<&str> = LINETYPES.iter().map(|l| l.dxf_name()).collect();
        let mut unique = names.clone();
        unique.sort_unstable();
        unique.dedup();
        assert_eq!(unique.len(), names.len());
    }

    #[test]
    fn unknown_types_get_the_default_look() {
        assert_eq!(style("no-such-symbol").key, "default");
    }

    #[test]
    fn opacities_and_weights_are_sane() {
        for p in PALETTE {
            assert!((0.0..=1.0).contains(&p.opacity) && (0.0..=1.0).contains(&p.under_opacity));
            assert!(p.weight > 0.0 && p.under_opacity <= p.opacity, "{}", p.key);
        }
    }

    #[test]
    fn layers_come_from_type_and_optionally_trip() {
        assert_eq!(dxf_layer("wall", None), "CAVE-WALLS");
        assert_eq!(dxf_layer("wall", Some(" T1 ")), "CAVE-WALLS-T1");
        assert_eq!(dxf_layer("wall", Some("  ")), "CAVE-WALLS");
    }
}
