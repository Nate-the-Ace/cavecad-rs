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

    /// `base` with the parts set here laid over it, each held to its range (an unknown linetype is ignored). The one
    /// rule every layer of the look resolution uses: a kind's Map Style over its preset look, a layer of your own's
    /// fields, a viewframe's override, a drawn thing's own look.
    pub fn over(&self, base: KindLook) -> KindLook {
        let p = self;
        let held = |v: Option<f64>, (lo, hi): (f64, f64), b: f64| {
            v.filter(|x| x.is_finite()).map_or(b, |x| x.clamp(lo, hi))
        };
        KindLook {
            color: p.color.unwrap_or(base.color),
            weight_mm: held(p.weight_mm, WEIGHT_RANGE_MM, base.weight_mm),
            opacity: held(p.opacity, (0.0, 1.0), base.opacity),
            linetype: p
                .linetype
                .clone()
                .filter(|l| known_linetype(l))
                .unwrap_or(base.linetype),
            mask: p.mask.unwrap_or(base.mask),
            mask_scale: held(p.mask_scale, MASK_SCALE_RANGE, base.mask_scale),
            font: p.font.unwrap_or(base.font),
            italic: p.italic.unwrap_or(base.italic),
            case: p.case.unwrap_or(base.case),
            spacing_em: held(p.spacing_em, SPACING_RANGE_EM, base.spacing_em),
            size_pt: held(p.size_pt, SIZE_RANGE_PT, base.size_pt),
            taper_mm: held(p.taper_mm, TAPER_RANGE_MM, base.taper_mm),
        }
    }

    /// A drawn thing's own look read from its text `#rrggbb;mm;opacity;mask;maskscale;font;italic` (as
    /// `cave_draw::item_look_text` writes it; mask and italic `1`/`0`): each empty or unreadable part is By Kind.
    pub fn from_item_text(text: &str) -> PartLook {
        let mut it = text.split(';').map(str::trim);
        let mut next = || it.next().unwrap_or("");
        let num = |t: &str| t.parse::<f64>().ok().filter(|n| n.is_finite());
        let on = |t: &str| match t {
            "1" => Some(true),
            "0" => Some(false),
            _ => None,
        };
        let (c, w, o, m, s, f, i) = (next(), next(), next(), next(), next(), next(), next());
        PartLook {
            color: Rgb::parse(c),
            weight_mm: num(w),
            opacity: num(o),
            mask: on(m),
            mask_scale: num(s),
            font: Font::from_name(f),
            italic: on(i),
            ..PartLook::default()
        }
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
        match self.kinds.get(key) {
            Some(p) => p.over(base),
            None => base,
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
