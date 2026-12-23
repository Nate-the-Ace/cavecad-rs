//! A cave's own changes to the look of its kinds, laid over a preset.

use crate::look::{
    Case, Font, KindLook, MASK_SCALE_RANGE, Rgb, SIZE_RANGE_PT, SPACING_RANGE_EM, TAPER_RANGE_MM,
    WEIGHT_RANGE_MM, known_linetype,
};
use crate::page::{PageLook, PageParts};
use crate::presets::preset_or_default;
use crate::sheet::{SheetLook, SheetParts};
use std::collections::BTreeMap;

/// The parts of a kind's look a cave has changed; `None` keeps the preset's.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PartLook {
    /// Ink colour.
    pub color: Option<Rgb>,
    /// Weight, paper millimetres.
    pub weight_mm: Option<f64>,
    /// Opacity, 0 to 1.
    pub opacity: Option<f64>,
    /// Linetype name (see `KindLook::linetype`).
    pub linetype: Option<String>,
    /// Background mask on or off.
    pub mask: Option<bool>,
    /// Mask scale.
    pub mask_scale: Option<f64>,
    /// Words: type family.
    pub font: Option<Font>,
    /// Words: italic.
    pub italic: Option<bool>,
    /// Words: case.
    pub case: Option<Case>,
    /// Words: letter spacing, em.
    pub spacing_em: Option<f64>,
    /// Words: type size, points.
    pub size_pt: Option<f64>,
    /// Lines: tapered ends, paper mm.
    pub taper_mm: Option<f64>,
}

impl PartLook {
    /// True when nothing is changed.
    pub fn is_empty(&self) -> bool {
        *self == PartLook::default()
    }
}

/// A cave's style: the preset it starts from, its paper if changed, its changes per kind and to the sheet look.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Overrides {
    /// The preset's name (`Classic ink` when empty or unknown).
    pub preset: String,
    /// The paper colour, when changed from the preset's.
    pub paper: Option<Rgb>,
    /// Changes by kind key (`wall`, `symfam-water`, ...).
    pub kinds: BTreeMap<String, PartLook>,
    /// Changes to how sheets draw the passage (fill, texture, overlaps).
    pub sheet: SheetParts,
    /// Changes to how sheets draw their furniture (title block, north arrow, scale bar styles).
    pub page: PageParts,
}

impl Overrides {
    /// `base` with this cave's changes for `key` laid over it, each held to its range.
    pub fn apply(&self, key: &str, base: KindLook) -> KindLook {
        let Some(p) = self.kinds.get(key) else {
            return base;
        };
        let held = |v: Option<f64>, (lo, hi): (f64, f64), b: f64| {
            v.filter(|x| x.is_finite()).map_or(b, |x| x.clamp(lo, hi))
        };
        KindLook {
            color: p.color.unwrap_or(base.color),
            weight_mm: p
                .weight_mm
                .filter(|w| w.is_finite())
                .map_or(base.weight_mm, |w| {
                    w.clamp(WEIGHT_RANGE_MM.0, WEIGHT_RANGE_MM.1)
                }),
            opacity: p
                .opacity
                .filter(|o| o.is_finite())
                .map_or(base.opacity, |o| o.clamp(0.0, 1.0)),
            linetype: p
                .linetype
                .clone()
                .filter(|l| known_linetype(l))
                .unwrap_or(base.linetype),
            mask: p.mask.unwrap_or(base.mask),
            mask_scale: p
                .mask_scale
                .filter(|m| m.is_finite())
                .map_or(base.mask_scale, |m| {
                    m.clamp(MASK_SCALE_RANGE.0, MASK_SCALE_RANGE.1)
                }),
            font: p.font.unwrap_or(base.font),
            italic: p.italic.unwrap_or(base.italic),
            case: p.case.unwrap_or(base.case),
            spacing_em: held(p.spacing_em, SPACING_RANGE_EM, base.spacing_em),
            size_pt: held(p.size_pt, SIZE_RANGE_PT, base.size_pt),
            taper_mm: held(p.taper_mm, TAPER_RANGE_MM, base.taper_mm),
        }
    }
}

/// The sheet look of a cave's style: its preset's (Classic ink for an empty or unknown name), then the cave's own
/// changes, each held to its range.
pub fn resolve_sheet_look(o: &Overrides) -> SheetLook {
    o.sheet.apply(preset_or_default(&o.preset).sheet)
}

/// The page look of a cave's style: its preset's (Classic ink for an empty or unknown name), then the cave's own
/// changes.
pub fn resolve_page_look(o: &Overrides) -> PageLook {
    o.page.apply(preset_or_default(&o.preset).page)
}
