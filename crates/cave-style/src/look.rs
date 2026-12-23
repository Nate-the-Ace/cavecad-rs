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
    }
}

/// The style key of a symbol family: `symfam-` and the family in lowercase with dashes for spaces.
pub fn family_key(family: &str) -> String {
    format!("symfam-{}", family.trim().to_lowercase().replace(' ', "-"))
}
