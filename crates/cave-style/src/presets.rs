//! Built-in map styles a caver can start from.

use crate::Ink;
use crate::look::{Case, Font, KindLook, Rgb, WEIGHT_RANGE_MM, is_line_kind, is_words_kind};
use crate::page::{BarStyle, DEFAULT_PAGE_LOOK, NorthStyle, PageLook, TitleStyle};
use crate::sheet::{DEFAULT_SHEET_LOOK, FillMode, INK_OFF, InkLook, Overlap, SheetLook, Texture};

/// A built-in style: a paper, colours remapped by ink role, and a weight factor.
#[derive(Clone, Copy, Debug)]
pub struct Preset {
    /// Name shown to people (and stored in `style.preset`).
    pub name: &'static str,
    /// Paper colour.
    pub paper: Rgb,
    /// Ink roles drawn in another colour than their default.
    pub inks: &'static [(Ink, Rgb)],
    /// Colour for every ink role not in `inks`; `None` keeps each role's default.
    pub others: Option<Rgb>,
    /// Every weight multiplied by this.
    pub weight: f64,
    /// How sheets draw the passage under this preset.
    pub sheet: SheetLook,
    /// How sheets draw their title block, north arrow and scale bar under this preset.
    pub page: PageLook,
    /// How every words kind's words look under this preset.
    pub words: PresetWords,
    /// Line kinds whose open ends taper under this preset, and over how many paper mm.
    pub tapers: &'static [(&'static str, f64)],
}

/// The words look a preset gives every words kind (the size stays each kind's own).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PresetWords {
    /// Type family.
    pub font: Font,
    /// Italic.
    pub italic: bool,
    /// Case.
    pub case: Case,
    /// Letter spacing, em.
    pub spacing_em: f64,
}

/// Plain words: sans, upright, as typed, no extra spacing.
pub const PLAIN_WORDS: PresetWords = PresetWords {
    font: Font::Sans,
    italic: false,
    case: Case::As,
    spacing_em: 0.0,
};

impl Preset {
    /// The look of a kind with ink `ink` and built-in look `base` under this preset.
    pub fn look(&self, base: KindLook, ink: Ink) -> KindLook {
        let color = self
            .inks
            .iter()
            .find(|(i, _)| *i == ink)
            .map(|(_, c)| *c)
            .or(self.others)
            .unwrap_or(base.color);
        KindLook {
            color,
            weight_mm: (base.weight_mm * self.weight).clamp(WEIGHT_RANGE_MM.0, WEIGHT_RANGE_MM.1),
            ..base
        }
    }

    /// The look of kind `key` with ink `ink` and built-in look `base` under this preset: [`Preset::look`], then the
    /// preset's words look for a words kind and its taper for a line kind.
    pub fn kind_look(&self, key: &str, base: KindLook, ink: Ink) -> KindLook {
        let mut l = self.look(base, ink);
        if is_words_kind(key) {
            l.font = self.words.font;
            l.italic = self.words.italic;
            l.case = self.words.case;
            l.spacing_em = self.words.spacing_em;
        }
        if is_line_kind(key) {
            l.taper_mm = self
                .tapers
                .iter()
                .find(|(k, _)| *k == key)
                .map_or(0.0, |(_, mm)| *mm);
        }
        l
    }
}

const fn c(r: u8, g: u8, b: u8) -> Rgb {
    Rgb(r, g, b)
}

/// The built-in styles, in the order the list shows them. The first is the style of a cave that has none.
pub const PRESETS: &[Preset] = &[
    Preset {
        name: "Classic ink",
        paper: c(0xff, 0xff, 0xff),
        inks: &[],
        others: None,
        weight: 1.0,
        sheet: DEFAULT_SHEET_LOOK,
        page: DEFAULT_PAGE_LOOK,
        words: PLAIN_WORDS,
        tapers: &[],
    },
    Preset {
        name: "Field sketch",
        paper: c(0xf3, 0xec, 0xd9),
        inks: &[
            (Ink::Text, c(0x3b, 0x2f, 0x22)),
            (Ink::Station, c(0x3b, 0x2f, 0x22)),
            (Ink::Muted, c(0x7a, 0x6a, 0x55)),
            (Ink::Survey, c(0xb3, 0x26, 0x1e)),
        ],
        others: None,
        weight: 1.15,
        sheet: SheetLook {
            fill_mode: FillMode::Flat,
            fill_color: c(0xe7, 0xdc, 0xc3),
            fill_opacity: 0.6,
            edge: 0.3,
            texture: Texture::Grain,
            overlap: Overlap {
                gap: true,
                dashed: false,
                shadow: false,
                covers: false,
                light: 315,
                soft: 5,
            },
            ink: InkLook {
                on: true,
                ..INK_OFF
            },
        },
        page: PageLook {
            title: TitleStyle::Minimal,
            north: NorthStyle::Minimal,
            bar: BarStyle::Line,
        },
        words: PresetWords {
            font: Font::Serif,
            italic: true,
            case: Case::As,
            spacing_em: 0.0,
        },
        tapers: &[("wall", 2.0)],
    },
    Preset {
        name: "Blueprint",
        paper: c(0x12, 0x3a, 0x63),
        inks: &[
            (Ink::Text, c(0xe8, 0xf1, 0xff)),
            (Ink::Station, c(0xe8, 0xf1, 0xff)),
            (Ink::Muted, c(0x8f, 0xb3, 0xe0)),
            (Ink::Survey, c(0xff, 0xd1, 0x66)),
        ],
        others: Some(c(0xbc, 0xd4, 0xf5)),
        weight: 1.0,
        sheet: SheetLook {
            fill_mode: FillMode::Flat,
            fill_color: c(0x1d, 0x4f, 0x80),
            fill_opacity: 0.7,
            edge: 0.0,
            texture: Texture::None,
            overlap: Overlap {
                gap: false,
                dashed: false,
                shadow: true,
                covers: true,
                light: 315,
                soft: 5,
            },
            ink: INK_OFF,
        },
        page: PageLook {
            title: TitleStyle::Banner,
            north: NorthStyle::Rose,
            bar: BarStyle::Line,
        },
        words: PresetWords {
            font: Font::Cond,
            italic: false,
            case: Case::Upper,
            spacing_em: 0.15,
        },
        tapers: &[],
    },
    Preset {
        name: "Print B&W",
        paper: c(0xff, 0xff, 0xff),
        inks: &[(Ink::Muted, c(0x55, 0x55, 0x55))],
        others: Some(c(0x11, 0x11, 0x11)),
        weight: 1.0,
        sheet: DEFAULT_SHEET_LOOK,
        page: DEFAULT_PAGE_LOOK,
        words: PLAIN_WORDS,
        tapers: &[],
    },
];

/// The built-in style called `name`.
pub fn preset(name: &str) -> Option<&'static Preset> {
    PRESETS.iter().find(|p| p.name == name)
}

/// The built-in style called `name`, or Classic ink for an empty or unknown name.
pub fn preset_or_default(name: &str) -> &'static Preset {
    preset(name).unwrap_or(&PRESETS[0])
}
