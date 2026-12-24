//! Real looks: a colour, a paper weight, an opacity and a linetype for every kind, drawn on paper.

use crate::{Ink, Linetype, Style};
use serde::Serialize;

/// Screen pixels the old palette weights mean per paper millimetre: a palette weight of 2.4 px is 0.4 mm.
pub const PX_PER_MM: f64 = 6.0;

/// The range a weight may take, paper millimetres.
pub const WEIGHT_RANGE_MM: (f64, f64) = (0.05, 3.0);

/// The mask scale a kind has until one is set.
pub const MASK_SCALE_DEFAULT: f64 = 1.1;

/// The range a mask scale may take.
pub const MASK_SCALE_RANGE: (f64, f64) = (1.0, 3.0);

/// The range letter spacing may take, em (a fraction of the type size).
pub const SPACING_RANGE_EM: (f64, f64) = (0.0, 1.0);

/// The range a words kind's type size may take, points on paper.
pub const SIZE_RANGE_PT: (f64, f64) = (4.0, 40.0);

/// The range a line kind's tapered ends may take, paper millimetres (0: no taper).
pub const TAPER_RANGE_MM: (f64, f64) = (0.0, 10.0);

/// The kinds whose look includes words parts (font, italic, case, spacing, size): text, leaders and passage names.
/// Station labels are not among them: sheets do not draw station labels through the Map Style.
pub const WORDS_KINDS: &[&str] = &["text", "callout", "name"];

/// True for a words kind (see [`WORDS_KINDS`]).
pub fn is_words_kind(key: &str) -> bool {
    WORDS_KINDS.contains(&key)
}

/// True for a palette kind drawn as an open line, whose ends may taper: every palette kind except the words kinds,
/// kinds always drawn closed (the area fills `fill-*` and `stone`), the centerline, stations, station labels and the
/// closure error note.
pub fn is_line_kind(key: &str) -> bool {
    crate::PALETTE.iter().any(|s| s.key == key)
        && !is_words_kind(key)
        && !key.starts_with("fill-")
        && !matches!(
            key,
            "stone" | "centerline" | "centerline-behind" | "station" | "label" | "closure-note"
        )
}

/// The type size a kind has until one is set, points: passage names 12, station labels 7, other words 9.
pub fn default_size_pt(key: &str) -> f64 {
    match key {
        "name" => 12.0,
        "label" => 7.0,
        _ => 9.0,
    }
}

/// A type family every computer has (CSS generic stacks); no font files are shipped.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Font {
    /// Sans serif (the usual).
    Sans,
    /// Serif.
    Serif,
    /// Monospace.
    Mono,
    /// Condensed sans.
    Cond,
}

impl Font {
    /// Every font, in the order a list shows them.
    pub const ALL: [Font; 4] = [Font::Sans, Font::Serif, Font::Mono, Font::Cond];

    /// The font's name as stored and sent (`sans`, `serif`, `mono`, `cond`).
    pub fn name(self) -> &'static str {
        match self {
            Font::Sans => "sans",
            Font::Serif => "serif",
            Font::Mono => "mono",
            Font::Cond => "cond",
        }
    }

    /// The font a stored name stands for (exact lowercase, spaces round it allowed); `None` for anything else.
    pub fn from_name(text: &str) -> Option<Font> {
        let t = text.trim();
        Font::ALL.into_iter().find(|f| f.name() == t)
    }
}

/// How words are cased on a sheet.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Case {
    /// As typed.
    As,
    /// All capitals.
    Upper,
    /// Small capitals.
    Small,
}

impl Case {
    /// Every case, in the order a list shows them.
    pub const ALL: [Case; 3] = [Case::As, Case::Upper, Case::Small];

    /// The case's name as stored and sent (`as`, `upper`, `small`).
    pub fn name(self) -> &'static str {
        match self {
            Case::As => "as",
            Case::Upper => "upper",
            Case::Small => "small",
        }
    }

    /// The case a stored name stands for (exact lowercase, spaces round it allowed); `None` for anything else.
    pub fn from_name(text: &str) -> Option<Case> {
        let t = text.trim();
        Case::ALL.into_iter().find(|c| c.name() == t)
    }
}

/// A colour, red, green and blue.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rgb(pub u8, pub u8, pub u8);

impl Rgb {
    /// Reads `#rrggbb` (any case, spaces round it allowed); `None` for anything else.
    pub fn parse(text: &str) -> Option<Rgb> {
        let t = text.trim().strip_prefix('#')?;
        if t.len() != 6 || !t.bytes().all(|b| b.is_ascii_hexdigit()) {
            return None;
        }
        let byte = |i: usize| u8::from_str_radix(&t[i..i + 2], 16).ok();
        Some(Rgb(byte(0)?, byte(2)?, byte(4)?))
    }

    /// The colour as `#rrggbb`, lowercase.
    pub fn hex(self) -> String {
        format!("#{:02x}{:02x}{:02x}", self.0, self.1, self.2)
    }
}

impl Serialize for Rgb {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(&self.hex())
    }
}

/// How one kind looks on paper.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct KindLook {
    /// Ink colour.
    pub color: Rgb,
    /// Line weight, paper millimetres.
    pub weight_mm: f64,
    /// How opaque, 0 to 1.
    pub opacity: f64,
    /// `solid`, `dashed`, `longdash`, `sparse`, `dashdot`, or a caver's own pattern as `pat:Name`.
    pub linetype: String,
    /// A paper-coloured mask behind it (symbols and words), hiding the lines underneath.
    pub mask: bool,
    /// How big the mask is against the thing's own extent: 1.0 exactly its border, 1.1 ten percent larger.
    pub mask_scale: f64,
    /// Words kinds: the type family.
    pub font: Font,
    /// Words kinds: italic or upright.
    pub italic: bool,
    /// Words kinds: how the words are cased.
    pub case: Case,
    /// Words kinds: letter spacing, em (0 to 1).
    pub spacing_em: f64,
    /// Words kinds: type size, points on paper (4 to 40).
    pub size_pt: f64,
    /// Line kinds: open ends thin to a point over this length, paper mm (0 to 10; 0 none).
    pub taper_mm: f64,
}

impl KindLook {
    /// The weight rounded to a thousandth of a millimetre, for showing and sending.
    pub fn mm_rounded(&self) -> f64 {
        (self.weight_mm * 1000.0).round() / 1000.0
    }
}

/// The paper colour of an ink role: the light-theme colours a printed sheet has always used.
pub fn default_color(ink: Ink) -> Rgb {
    let hex = match ink {
        Ink::Text | Ink::Station => "#111111",
        Ink::Muted => "#6b6b6b",
        Ink::Accent => "#1565c0",
        Ink::Warn => "#c26a00",
        Ink::Danger => "#c62828",
        Ink::Geology => "#b0138a",
        Ink::Survey => "#d1352b",
        Ink::Splay => "#e08a2e",
        Ink::Sweep => "#12968a",
        Ink::Passage => "#5a6f8f",
        Ink::Relief => "#8a5a2b",
        Ink::Water => "#1f6fd1",
        Ink::Formation => "#b08a00",
        Ink::Biology => "#2e8b3a",
        Ink::Archaeology => "#6b7d1f",
        Ink::Rigging => "#8e44ad",
    };
    Rgb::parse(hex).expect("a valid built-in colour")
}

/// A linetype's name as stored and drawn.
pub fn linetype_name(lt: Linetype) -> &'static str {
    match lt {
        Linetype::Solid => "solid",
        Linetype::Dashed => "dashed",
        Linetype::LongDash => "longdash",
        Linetype::Sparse => "sparse",
        Linetype::DashDot => "dashdot",
    }
}

/// The built-in linetype a stored name stands for (`linetype_name` backwards); `None` for a caver's own (`pat:Name`)
/// or an unknown name.
pub fn linetype_from_name(name: &str) -> Option<Linetype> {
    match name {
        "solid" => Some(Linetype::Solid),
        "dashed" => Some(Linetype::Dashed),
        "longdash" => Some(Linetype::LongDash),
        "sparse" => Some(Linetype::Sparse),
        "dashdot" => Some(Linetype::DashDot),
        _ => None,
    }
}

/// True for a linetype a look may name: a built-in one or a caver's own (`pat:Name`).
pub fn known_linetype(name: &str) -> bool {
    matches!(name, "solid" | "dashed" | "longdash" | "sparse" | "dashdot")
        || name
            .strip_prefix("pat:")
            .is_some_and(|n| !n.trim().is_empty())
}

/// The built-in look of a palette kind.
pub fn default_look(s: &Style) -> KindLook {
    KindLook {
        color: default_color(s.ink),
        weight_mm: s.weight / PX_PER_MM,
        opacity: s.opacity,
        linetype: linetype_name(s.linetype).into(),
        mask: false,
        mask_scale: MASK_SCALE_DEFAULT,
        font: Font::Sans,
        italic: false,
        case: Case::As,
        spacing_em: 0.0,
        size_pt: default_size_pt(s.key),
        taper_mm: 0.0,
    }
}

/// The built-in look of a symbol family (`cave_symbols` category): the colour of its family of lines.
pub fn symbol_look(family: &str) -> KindLook {
    KindLook {
        color: default_color(crate::symbol_ink(family)),
        weight_mm: 1.4 / PX_PER_MM,
        opacity: 1.0,
        linetype: "solid".into(),
        mask: false,
        mask_scale: MASK_SCALE_DEFAULT,
        font: Font::Sans,
        italic: false,
        case: Case::As,
        spacing_em: 0.0,
        size_pt: default_size_pt(""),
        taper_mm: 0.0,
    }
}

/// The style key of a symbol family: `symfam-` and the family in lowercase with dashes for spaces.
pub fn family_key(family: &str) -> String {
    format!("symfam-{}", family.trim().to_lowercase().replace(' ', "-"))
}
