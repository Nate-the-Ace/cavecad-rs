//! How a sheet draws the passage itself (spec 2026-12-23-sheet-passage-design): its fill, the paper's texture, and how
//! a passage passing under another one shows. Presets carry a look; a cave's own settings are laid over it.

use crate::look::Rgb;
use serde::Serialize;

/// The range softness (the shadow's blur) may take, in steps.
pub const SOFT_RANGE: (u8, u8) = (1, 12);

/// How the passage floor is filled on a sheet.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum FillMode {
    /// No fill: lines only.
    None,
    /// One flat tint (`fill_color` at `fill_opacity`).
    Flat,
    /// A grey wash, pale high to dark deep, over the cave's floor range.
    Depth,
    /// Height colours, blue low to warm high.
    Height,
}

impl FillMode {
    /// Every fill mode, in the order a list shows them.
    pub const ALL: [FillMode; 4] = [
        FillMode::None,
        FillMode::Flat,
        FillMode::Depth,
        FillMode::Height,
    ];

    /// The mode's name as stored and sent (`none`, `flat`, `depth`, `height`).
    pub fn name(self) -> &'static str {
        match self {
            FillMode::None => "none",
            FillMode::Flat => "flat",
            FillMode::Depth => "depth",
            FillMode::Height => "height",
        }
    }

    /// The mode a stored name stands for (exact lowercase, spaces round it allowed); `None` for anything else.
    pub fn from_name(text: &str) -> Option<FillMode> {
        let t = text.trim();
        FillMode::ALL.into_iter().find(|m| m.name() == t)
    }
}

/// The paper texture under a sheet, drawn from a seed.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Texture {
    /// Plain paper.
    None,
    /// Paper grain.
    Grain,
    /// Watercolour wash.
    Wash,
    /// Parchment.
    Parchment,
    /// Linen weave.
    Linen,
    /// Grid paper.
    Grid,
    /// Rock speckle, only outside the passage.
    Rock,
}

impl Texture {
    /// Every texture, in the order a list shows them.
    pub const ALL: [Texture; 7] = [
        Texture::None,
        Texture::Grain,
        Texture::Wash,
        Texture::Parchment,
        Texture::Linen,
        Texture::Grid,
        Texture::Rock,
    ];

    /// The texture's name as stored and sent (`none`, `grain`, `wash`, `parchment`, `linen`, `grid`, `rock`).
    pub fn name(self) -> &'static str {
        match self {
            Texture::None => "none",
            Texture::Grain => "grain",
            Texture::Wash => "wash",
            Texture::Parchment => "parchment",
            Texture::Linen => "linen",
            Texture::Grid => "grid",
            Texture::Rock => "rock",
        }
    }

    /// The texture a stored name stands for (exact lowercase, spaces round it allowed); `None` for anything else.
    pub fn from_name(text: &str) -> Option<Texture> {
        let t = text.trim();
        Texture::ALL.into_iter().find(|x| x.name() == t)
    }
}

/// How a passage passing under another one shows; each switch is its own.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub struct Overlap {
    /// The lower walls break where the upper passage crosses.
    pub gap: bool,
    /// The lower walls are dashed and lighter under the upper passage.
    pub dashed: bool,
    /// A soft shadow under the upper passage over the lower one.
    pub shadow: bool,
    /// The upper fill hides the lower fill and lines.
    pub covers: bool,
    /// Where the light comes from, compass degrees: one of 0, 45, ... 315 (315 is top left).
    pub light: u16,
    /// How soft the shadow is, 1 to 12.
    pub soft: u8,
}

/// Hand ink on sheets (spec 2026-12-23-sheet-words-ink-design K3): on or off, and how strongly lines wobble, swell and
/// taper, each 0 to 1 (0.5 is the app's usual hand-ink look).
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct InkLook {
    /// Hand ink on sheets.
    pub on: bool,
    /// How much lines wander across, 0 to 1.
    pub wobble: f64,
    /// How much line width swells along, 0 to 1.
    pub swell: f64,
    /// How much strokes thin at their ends, 0 to 1.
    pub taper: f64,
}

/// Hand ink off, every strength at the usual look.
pub const INK_OFF: InkLook = InkLook {
    on: false,
    wobble: 0.5,
    swell: 0.5,
    taper: 0.5,
};

/// How a sheet draws the passage: fill, texture and overlaps.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SheetLook {
    /// How the floor is filled.
    pub fill_mode: FillMode,
    /// The flat tint's colour.
    pub fill_color: Rgb,
    /// How opaque the fill is, 0 to 1.
    pub fill_opacity: f64,
    /// How much darker the fill is near the walls, 0 to 1.
    pub edge: f64,
    /// The paper texture.
    pub texture: Texture,
    /// How overlaps show.
    pub overlap: Overlap,
    /// Hand ink on sheets.
    pub ink: InkLook,
}

/// The look of a cave with no style (and of Classic ink): no fill, overlaps by gap and dashes, as sheets looked before.
pub const DEFAULT_SHEET_LOOK: SheetLook = SheetLook {
    fill_mode: FillMode::None,
    fill_color: Rgb(0xdd, 0xdd, 0xdd),
    fill_opacity: 0.5,
    edge: 0.0,
    texture: Texture::None,
    overlap: Overlap {
        gap: true,
        dashed: true,
        shadow: false,
        covers: false,
        light: 315,
        soft: 5,
    },
    ink: INK_OFF,
};

impl Default for SheetLook {
    fn default() -> Self {
        DEFAULT_SHEET_LOOK
    }
}

/// A light direction snapped to the nearest of the eight compass points (0 to 315 by 45); `None` when not finite.
pub fn snap_light(degrees: f64) -> Option<u16> {
    if !degrees.is_finite() {
        return None;
    }
    // reduce first so huge values cannot overflow; rem_euclid keeps negatives in 0..360
    let steps = (degrees.rem_euclid(360.0) / 45.0).round() as u16 % 8;
    Some(steps * 45)
}

/// A softness rounded and held to 1 to 12; `None` when not finite.
pub fn clamp_soft(soft: f64) -> Option<u8> {
    soft.is_finite()
        .then(|| soft.round().clamp(SOFT_RANGE.0 as f64, SOFT_RANGE.1 as f64) as u8)
}

/// A 0 to 1 amount (opacity, edge) held to range and rounded to 0.001; `None` when not finite.
pub fn clamp_unit(x: f64) -> Option<f64> {
    x.is_finite()
        .then(|| (x.clamp(0.0, 1.0) * 1000.0).round() / 1000.0)
}

/// The parts of the sheet look a cave has changed; `None` keeps the preset's.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SheetParts {
    /// Fill mode.
    pub fill_mode: Option<FillMode>,
    /// Flat tint colour.
    pub fill_color: Option<Rgb>,
    /// Fill opacity, 0 to 1.
    pub fill_opacity: Option<f64>,
    /// Darker near walls, 0 to 1.
    pub edge: Option<f64>,
    /// Paper texture.
    pub texture: Option<Texture>,
    /// Overlap gap on or off.
    pub gap: Option<bool>,
    /// Overlap dashes on or off.
    pub dashed: Option<bool>,
    /// Overlap shadow on or off.
    pub shadow: Option<bool>,
    /// Upper fill covers on or off.
    pub covers: Option<bool>,
    /// Light direction, degrees (snapped to a compass point when resolved).
    pub light: Option<f64>,
    /// Shadow softness (rounded and held to 1 to 12 when resolved).
    pub soft: Option<f64>,
    /// Hand ink on or off.
    pub ink_on: Option<bool>,
    /// Hand-ink wobble, 0 to 1.
    pub ink_wobble: Option<f64>,
    /// Hand-ink swell, 0 to 1.
    pub ink_swell: Option<f64>,
    /// Hand-ink taper, 0 to 1.
    pub ink_taper: Option<f64>,
}

impl SheetParts {
    /// True when nothing is changed.
    pub fn is_empty(&self) -> bool {
        *self == SheetParts::default()
    }

    /// `base` with these changes laid over it, each held to its range (an unreadable number keeps the base's).
    pub fn apply(&self, base: SheetLook) -> SheetLook {
        SheetLook {
            fill_mode: self.fill_mode.unwrap_or(base.fill_mode),
            fill_color: self.fill_color.unwrap_or(base.fill_color),
            fill_opacity: self
                .fill_opacity
                .and_then(clamp_unit)
                .unwrap_or(base.fill_opacity),
            edge: self.edge.and_then(clamp_unit).unwrap_or(base.edge),
            texture: self.texture.unwrap_or(base.texture),
            overlap: Overlap {
                gap: self.gap.unwrap_or(base.overlap.gap),
                dashed: self.dashed.unwrap_or(base.overlap.dashed),
                shadow: self.shadow.unwrap_or(base.overlap.shadow),
                covers: self.covers.unwrap_or(base.overlap.covers),
                light: self
                    .light
                    .and_then(snap_light)
                    .unwrap_or(base.overlap.light),
                soft: self.soft.and_then(clamp_soft).unwrap_or(base.overlap.soft),
            },
            ink: InkLook {
                on: self.ink_on.unwrap_or(base.ink.on),
                wobble: self
                    .ink_wobble
                    .and_then(clamp_unit)
                    .unwrap_or(base.ink.wobble),
                swell: self
                    .ink_swell
                    .and_then(clamp_unit)
                    .unwrap_or(base.ink.swell),
                taper: self
                    .ink_taper
                    .and_then(clamp_unit)
                    .unwrap_or(base.ink.taper),
            },
        }
    }
}
