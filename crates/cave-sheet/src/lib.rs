//! Sheets: a map on paper. The paper sizes, the plot scales, which scale fits a cave on a sheet, the
//! scale bar's divisions and where the title block, scale bar and north arrow go, ported from the old
//! `CsSheetSetup` and checked against its answers (`tests/golden.rs`). Like the old code it works in
//! feet of cave per inch of paper and inches on the sheet; callers convert at the edge. The sheet's
//! furniture comes out as plain shapes ([`furniture`]) so any output (screen, SVG, DXF, PDF) draws it.

use serde::{Deserialize, Serialize};

pub use cave_style::{BarStyle, NorthStyle, PageLook, TitleStyle};

pub mod sheetset;
pub mod tile;
pub mod title;

const M_PER_FT: f64 = 0.3048;
const MM: f64 = 1.0 / 25.4;
/// How much of the sheet is kept clear at every edge, in inches.
pub const MARGIN_INCHES: f64 = 0.5;
/// Width of the title block column, in inches.
pub const TITLE_INCHES: f64 = 6.0;
/// Printed text heights in inches: cave name, heading, body, small.
pub const TEXT: Text = Text {
    cave_name: 0.42,
    heading: 0.18,
    body: 0.14,
    small: 0.11,
};
/// Scale bar sizes in inches: its length, the depth of its blocks, how far its labels sit below.
pub const BAR: Bar = Bar {
    length: 3.0,
    height: 0.16,
    tick: 0.06,
};
/// How wide a character is, as a fraction of its height.
pub const CHAR_WIDTH: f64 = 0.74;
/// How far apart stacked lines sit, as a multiple of their height.
pub const LINE_SPACING: f64 = 1.9;

/// Printed text heights in inches.
pub struct Text {
    /// The cave's name.
    pub cave_name: f64,
    /// Headings.
    pub heading: f64,
    /// Body lines.
    pub body: f64,
    /// Small print.
    pub small: f64,
}

/// Scale bar sizes in inches.
pub struct Bar {
    /// How long the bar is drawn.
    pub length: f64,
    /// The depth of its blocks.
    pub height: f64,
    /// How far its labels hang below it.
    pub tick: f64,
}

/// A paper size, in inches (landscape: `w >= h`).
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Paper {
    /// Its name, with the size.
    pub name: &'static str,
    /// Width in inches.
    pub w: f64,
    /// Height in inches.
    pub h: f64,
}

/// A plot scale.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct ScaleRow {
    /// How it is written: `1" = 50 ft` or `1:500`.
    pub label: &'static str,
    /// Feet of cave per inch of paper.
    pub feet_per_inch: f64,
    /// True for a ratio scale (the bar counts metres).
    pub metric: bool,
}

const fn paper(name: &'static str, w: f64, h: f64) -> Paper {
    Paper { name, w, h }
}

/// The papers a map is plotted on, imperial first and ISO after.
pub fn papers() -> Vec<Paper> {
    vec![
        paper("ANSI A -- 11 x 8.5", 11.0, 8.5),
        paper("ANSI B -- 17 x 11", 17.0, 11.0),
        paper("ANSI C -- 22 x 17", 22.0, 17.0),
        paper("ARCH C -- 24 x 18", 24.0, 18.0),
        paper("ANSI D -- 34 x 22", 34.0, 22.0),
        paper("ARCH D -- 36 x 24", 36.0, 24.0),
        paper("ARCH E -- 48 x 36", 48.0, 36.0),
        paper("ISO A4 -- 297 x 210 mm", 297.0 * MM, 210.0 * MM),
        paper("ISO A3 -- 420 x 297 mm", 420.0 * MM, 297.0 * MM),
        paper("ISO A2 -- 594 x 420 mm", 594.0 * MM, 420.0 * MM),
        paper("ISO A1 -- 841 x 594 mm", 841.0 * MM, 594.0 * MM),
        paper("ISO A0 -- 1189 x 841 mm", 1189.0 * MM, 841.0 * MM),
    ]
}

/// Every plot scale offered, imperial first and metric after.
pub fn scales() -> Vec<ScaleRow> {
    let imperial = |label, f| ScaleRow {
        label,
        feet_per_inch: f,
        metric: false,
    };
    let metric = |label, n: f64| ScaleRow {
        label,
        feet_per_inch: n / 12.0,
        metric: true,
    };
    vec![
        imperial("1\" = 10 ft", 10.0),
        imperial("1\" = 20 ft", 20.0),
        imperial("1\" = 25 ft", 25.0),
        imperial("1\" = 30 ft", 30.0),
        imperial("1\" = 40 ft", 40.0),
        imperial("1\" = 50 ft", 50.0),
        imperial("1\" = 60 ft", 60.0),
        imperial("1\" = 80 ft", 80.0),
        imperial("1\" = 100 ft", 100.0),
        imperial("1\" = 150 ft", 150.0),
        imperial("1\" = 200 ft", 200.0),
        imperial("1\" = 300 ft", 300.0),
        imperial("1\" = 400 ft", 400.0),
        imperial("1\" = 500 ft", 500.0),
        metric("1:100", 100.0),
        metric("1:200", 200.0),
        metric("1:250", 250.0),
        metric("1:500", 500.0),
        metric("1:1000", 1000.0),
        metric("1:2000", 2000.0),
    ]
}

fn row_of(feet_per_inch: f64) -> Option<ScaleRow> {
    scales()
        .into_iter()
        .find(|r| (r.feet_per_inch - feet_per_inch).abs() < 1e-9)
}

/// What the bar is captioned with: `SCALE:  1" = 50 FT`, or `SCALE:  1:500`.
pub fn scale_text(feet_per_inch: f64) -> String {
    match row_of(feet_per_inch) {
        Some(r) => format!("SCALE:  {}", r.label.to_uppercase()),
        None => custom_scale_text(feet_per_inch),
    }
}

/// A scale not in the list (typed as 1:N, or a wheel zoom): whole feet per inch reads `1" = N FT`,
/// a whole ratio reads `1:N`, anything else `1" = N FT` rounded to two decimals.
fn custom_scale_text(feet_per_inch: f64) -> String {
    let whole = |v: f64| (v - v.round()).abs() < 1e-6;
    let ratio = feet_per_inch * 12.0;
    if whole(feet_per_inch) {
        format!("SCALE:  1\" = {} FT", feet_per_inch.round())
    } else if whole(ratio) {
        format!("SCALE:  1:{}", ratio.round())
    } else {
        let feet = format!("{feet_per_inch:.2}");
        let feet = feet.trim_end_matches('0').trim_end_matches('.');
        format!("SCALE:  1\" = {feet} FT")
    }
}

/// Which scale fits a cave on a sheet.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Fit {
    /// Feet of cave per inch of paper.
    pub scale: f64,
    /// True when the paper has to be turned (portrait).
    pub turned: bool,
    /// False when even the smallest scale does not fit.
    pub fits: bool,
}

/// The most detailed standard scale that fits a cave of `w` x `h` feet on `sheet` with a footer band
/// of `footer` inches; `force_turned` fixes the paper's way up (otherwise either is tried and a
/// turned answer says so).
pub fn fit(w: f64, h: f64, sheet: &Paper, footer: f64, force_turned: Option<bool>) -> Fit {
    let footer = if footer > 0.0 { footer } else { 0.0 };
    let usable_w = sheet.w - MARGIN_INCHES * 2.0;
    let usable_h = sheet.h - MARGIN_INCHES * 2.0 - footer;
    let usable_h_turned = sheet.w - MARGIN_INCHES * 2.0 - footer;
    let usable_w_turned = sheet.h - MARGIN_INCHES * 2.0;
    let (w, h) = (w.max(0.0001), h.max(0.0001));
    let landscape_ok = force_turned != Some(true);
    let portrait_ok = force_turned != Some(false);
    let all = scales();
    for s in all.iter().map(|r| r.feet_per_inch) {
        if landscape_ok && w / s <= usable_w && h / s <= usable_h {
            return Fit {
                scale: s,
                turned: false,
                fits: true,
            };
        }
        if portrait_ok && w / s <= usable_w_turned && h / s <= usable_h_turned {
            return Fit {
                scale: s,
                turned: true,
                fits: true,
            };
        }
    }
    Fit {
        scale: all.last().map_or(1.0, |r| r.feet_per_inch),
        turned: force_turned == Some(true),
        fits: false,
    }
}

/// A scale bar's divisions.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct BarSteps {
    /// What each block's label counts up by, in the display unit.
    pub per_block: f64,
    /// How many blocks.
    pub blocks: u32,
    /// `M` or `FT`.
    pub unit: &'static str,
    /// One block in feet of cave.
    pub per_block_feet: f64,
    /// The whole bar in feet of cave.
    pub total_feet: f64,
}

/// The scale bar's divisions: a round number per block and enough blocks to fill the bar (a metric
/// scale counts metres).
pub fn bar_for(feet_per_inch: f64) -> BarSteps {
    let metric = row_of(feet_per_inch).is_some_and(|r| r.metric);
    bar_steps(feet_per_inch, metric, BAR.length)
}

/// A scale bar's divisions in metres (`metric`) or feet, for a bar about `length` inches long: a round number per
/// block and enough blocks to fill it.
pub fn bar_steps(feet_per_inch: f64, metric: bool, length: f64) -> BarSteps {
    let per_display = if metric { M_PER_FT } else { 1.0 };
    let wanted = length * feet_per_inch * per_display;
    let steps: &[f64] = if metric {
        &[
            1.0, 2.0, 5.0, 10.0, 20.0, 25.0, 50.0, 100.0, 200.0, 250.0, 500.0, 1000.0,
        ]
    } else {
        &[
            1.0, 2.0, 5.0, 10.0, 15.0, 20.0, 25.0, 50.0, 100.0, 200.0, 250.0, 500.0, 1000.0,
        ]
    };
    let mut best: Option<(f64, u32, f64)> = None;
    for &step in steps {
        let blocks = (wanted / step).floor();
        if blocks < 2.0 || blocks > 10.0 {
            continue;
        }
        let score = (blocks - 6.0).abs();
        if best.is_none_or(|b| score < b.2) {
            best = Some((step, blocks as u32, score));
        }
    }
    let (per_block, blocks) = best.map_or(((wanted / 4.0).round().max(1.0), 4), |b| (b.0, b.1));
    BarSteps {
        per_block,
        blocks,
        unit: if metric { "M" } else { "FT" },
        per_block_feet: per_block / per_display,
        total_feet: per_block * f64::from(blocks) / per_display,
    }
}

/// One piece of furniture's box, in inches from the margin box's lower left corner.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Piece {
    /// `title`, `bar`, `key`, `legend` or `north`.
    pub kind: &'static str,
    /// Width.
    pub w: f64,
    /// Height.
    pub h: f64,
    /// Left edge.
    pub x: f64,
    /// Bottom edge.
    pub y: f64,
    /// Where the arrow's pin is inside its box (north only).
    pub pin: Option<[f64; 2]>,
}

/// Where the furniture goes.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Furniture {
    /// How tall the furniture's rows stand above the bottom margin, padding included (0 for none). The furniture
    /// sits over the map, so nothing is kept clear for it; this is only how high it reaches.
    pub footer: f64,
    /// Rows the pieces were packed into.
    pub rows: usize,
    /// The pieces placed.
    pub pieces: Vec<Piece>,
}

/// Which pieces to put on the sheet.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Wants {
    /// The title block.
    #[serde(default)]
    pub title: bool,
    /// The scale bar.
    #[serde(default)]
    pub bar: bool,
    /// The north arrow.
    #[serde(default)]
    pub north: bool,
    /// The key to the passage fill (its colour ramp over the cave's floor range).
    #[serde(default)]
    pub key: bool,
    /// The legend: what the line kinds and symbols on the sheet mean.
    #[serde(default)]
    pub legend: bool,
    /// How many entries the legend lists (held to 1 to [`LEGEND_MAX`]); sizes its box.
    #[serde(default)]
    pub legend_entries: u8,
}

/// The most entries a legend lists.
pub const LEGEND_MAX: u8 = 12;
/// The legend's width, inches: two columns of a sample and its words.
pub const LEGEND_WIDTH: f64 = 2.6;
/// The height of one legend row, inches.
pub const LEGEND_ROW: f64 = 0.26;
/// The room above the legend's rows for its caption, inches.
pub const LEGEND_HEAD: f64 = 0.3;
/// What the legend says above its entries until the web puts in its own words.
pub const LEGEND_CAPTION: &str = "LEGEND";

/// The legend's rows for `entries` entries in two columns (at least one row, at most six).
pub fn legend_rows(entries: u8) -> u8 {
    entries.clamp(1, LEGEND_MAX).div_ceil(2)
}

/// The legend's box `(w, h)` in inches for `entries` entries.
pub fn legend_size(entries: u8) -> (f64, f64) {
    (
        LEGEND_WIDTH,
        LEGEND_HEAD + f64::from(legend_rows(entries)) * LEGEND_ROW + 0.08,
    )
}

/// The banner title block's height, inches (it runs the whole width of the margin box).
pub const BANNER_INCHES: f64 = 0.5;

/// The key's box, inches: a ramp bar with a label at each end and a caption above.
pub const KEY_INCHES: (f64, f64) = (2.2, 0.6);

/// What the key says above its ramp until the web puts in its own words.
pub const KEY_CAPTION: &str = "FLOOR ELEVATION";

/// The north arrow's reach from its pin (true north only): left, right, down, up, in inches.
fn north_extent() -> (f64, f64, f64, f64) {
    let head_half: f64 = 0.18;
    let small = TEXT.small;
    let char_w = small * CHAR_WIDTH;
    let right = (head_half + 0.1).max(-0.9 + "TRUE NORTH".len() as f64 * char_w);
    (0.9, right, 0.2 + small / 2.0, 1.4 + 0.28 + TEXT.heading)
}

/// How far the scale bar's labels hang below its line (the bar is drawn this far above its box).
pub const BAR_LIFT: f64 = BAR.tick * 2.0 + TEXT.small / 2.0 + 0.02;

/// Packs the title block, scale bar, key and north arrow along the bottom of the margin box, over the map:
/// one row when they fit, more when they do not; the arrow goes to the right margin and a single piece
/// between is centred.
pub fn furniture(width_inches: f64, wants: Wants, title_height: f64) -> Furniture {
    furniture_sized(width_inches, wants, title_height, TITLE_INCHES)
}

/// The narrowest a title block is made, inches.
pub const TITLE_MIN_INCHES: f64 = 2.0;

/// How wide a title block needs to be for its words: the longest line plus padding, no narrower than
/// [`TITLE_MIN_INCHES`] and no wider than [`TITLE_INCHES`] (longer lines are already wrapped to that).
pub fn title_width(title: &Title) -> f64 {
    let len = |s: &str, h: f64| s.trim().chars().count() as f64 * h * CHAR_WIDTH;
    let widest = title
        .lines
        .iter()
        .map(|l| len(l, TEXT.body))
        .fold(len(title.name, TEXT.cave_name), f64::max);
    (widest + 0.3).clamp(TITLE_MIN_INCHES, TITLE_INCHES)
}

/// [`furniture`] with a title block as narrow as its words allow.
pub fn furniture_for(width_inches: f64, wants: Wants, title: &Title) -> Furniture {
    furniture_sized(width_inches, wants, title_height(title), title_width(title))
}

/// The title block's box `(w, h)` in inches for these words in a style, on paper `width_inches` wide: a banner runs
/// the whole margin box; boxed and minimal blocks are as wide and tall as their words need.
pub fn title_box(width_inches: f64, title: &Title, style: TitleStyle) -> (f64, f64) {
    match style {
        TitleStyle::Banner => (width_inches - MARGIN_INCHES * 2.0, BANNER_INCHES),
        TitleStyle::Boxed | TitleStyle::Minimal => (title_width(title), title_height(title)),
    }
}

/// [`furniture_for`] with the title block sized for the page look's title style.
pub fn furniture_styled(
    width_inches: f64,
    wants: Wants,
    title: &Title,
    page: &PageLook,
) -> Furniture {
    let (tw, th) = title_box(width_inches, title, page.title);
    furniture_sized(width_inches, wants, th, tw)
}

/// [`furniture`] with a title block of a given width.
pub fn furniture_sized(
    width_inches: f64,
    wants: Wants,
    title_height: f64,
    title_width: f64,
) -> Furniture {
    let (gap, vgap, pad) = (0.3, 0.2, 0.4);
    let usable = width_inches - MARGIN_INCHES * 2.0;
    let mut list: Vec<Piece> = Vec::new();
    let piece = |kind, w, h, pin| Piece {
        kind,
        w,
        h,
        x: 0.0,
        y: 0.0,
        pin,
    };
    if wants.title {
        list.push(piece("title", title_width, title_height.max(0.5), None));
    }
    if wants.bar {
        list.push(piece(
            "bar",
            BAR.length + 0.65,
            BAR_LIFT + BAR.height + TEXT.body * 1.6,
            None,
        ));
    }
    if wants.key {
        list.push(piece("key", KEY_INCHES.0, KEY_INCHES.1, None));
    }
    if wants.legend {
        let (lw, lh) = legend_size(wants.legend_entries);
        list.push(piece("legend", lw, lh, None));
    }
    if wants.north {
        let (left, right, down, up) = north_extent();
        list.push(piece("north", left + right, up + down, Some([left, down])));
    }
    let mut rows: Vec<(Vec<Piece>, f64, f64)> = Vec::new();
    for p in list {
        let fits = rows.last().is_some_and(|(items, w, _)| {
            let need = if items.is_empty() { 0.0 } else { gap } + p.w;
            w + need <= usable + 1e-9
        });
        if fits {
            let (items, w, h) = rows.last_mut().expect("a row");
            *w += gap + p.w;
            *h = h.max(p.h);
            items.push(p);
        } else {
            let (w, h) = (p.w, p.h);
            rows.push((vec![p], w, h));
        }
    }
    let mut pieces = Vec::new();
    let mut y = 0.0;
    let n_rows = rows.len();
    let mut total = 0.0;
    for (mut items, _, h) in rows {
        let mut x = 0.0;
        for it in &mut items {
            it.x = x;
            x += it.w + gap;
        }
        let n = items.len();
        if n > 1 && items[n - 1].kind == "north" {
            let right = (usable - items[n - 1].w).max(items[n - 1].x);
            items[n - 1].x = right;
            if n == 3 {
                let free = right - (items[0].x + items[0].w);
                items[1].x = items[0].x + items[0].w + gap.max((free - items[1].w) / 2.0);
            }
        }
        for mut it in items {
            it.y = y;
            pieces.push(it);
        }
        total = y + h;
        y += h + vgap;
    }
    Furniture {
        footer: if n_rows > 0 { total + pad } else { 0.0 },
        rows: n_rows,
        pieces,
    }
}

/// A drawn shape on the sheet, in inches from the paper's lower left corner.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(tag = "t", rename_all = "lowercase")]
pub enum Shape {
    /// A straight line.
    Line {
        /// Start.
        a: [f64; 2],
        /// End.
        b: [f64; 2],
    },
    /// An unfilled box.
    Rect {
        /// Lower left.
        a: [f64; 2],
        /// Upper right.
        b: [f64; 2],
    },
    /// A filled polygon.
    Fill {
        /// Corners.
        pts: Vec<[f64; 2]>,
    },
    /// A white box behind a piece of furniture laid over the map, so the map does not run through it.
    Back {
        /// Lower left.
        a: [f64; 2],
        /// Upper right.
        b: [f64; 2],
    },
    /// A dashed line (a match line).
    Dash {
        /// Start.
        a: [f64; 2],
        /// End.
        b: [f64; 2],
    },
    /// Text turned `deg` degrees counter-clockwise about its start.
    Turned {
        /// Where it starts.
        at: [f64; 2],
        /// Its height.
        h: f64,
        /// The words.
        s: String,
        /// The turn.
        deg: f64,
    },
    /// Text starting at a baseline point.
    Text {
        /// Where it starts.
        at: [f64; 2],
        /// Its height.
        h: f64,
        /// The words.
        s: String,
    },
    /// The key's ramp, filled in by the web (its colours follow the fill mode, which only the web knows):
    /// `rect` is the key's box `[x1, y1, x2, y2]` (the ramp bar, its two end labels and the caption go inside).
    /// JSON `{"t": "keyramp", "rect": [...], "caption": "..."}`.
    KeyRamp {
        /// The key's box, lower left then upper right.
        rect: [f64; 4],
        /// The words above the ramp.
        caption: String,
    },
    /// Text with a look of its own: in a serif face, and/or in the paper's colour (on a dark [`Shape::Fill`]).
    /// JSON `{"t": "styled", "at": [x, y], "h": 0.2, "s": "...", "serif": true, "paper": false}`.
    Styled {
        /// Where it starts (baseline).
        at: [f64; 2],
        /// Its height.
        h: f64,
        /// The words.
        s: String,
        /// A serif face.
        serif: bool,
        /// Drawn in the paper's colour.
        paper: bool,
    },
    /// The legend's entries, filled in by the web (their looks follow the Map Style and what the sheet shows, which
    /// only the web knows): `rect` is the legend's box `[x1, y1, x2, y2]`; the caption goes along its top and the
    /// entries in `cols` columns of `rows` rows below it. JSON
    /// `{"t": "legend", "rect": [...], "caption": "LEGEND", "cols": 2, "rows": 3}`.
    Legend {
        /// The legend's box, lower left then upper right.
        rect: [f64; 4],
        /// The words along its top.
        caption: String,
        /// Columns of entries.
        cols: u8,
        /// Rows of entries.
        rows: u8,
    },
}

/// The words of the title block, one per line (an empty one is left out); the first is the cave's name.
pub struct Title<'a> {
    /// The cave's name.
    pub name: &'a str,
    /// Further lines, such as location, who surveyed and when.
    pub lines: &'a [String],
}

/// How tall the title block has to be for these words.
pub fn title_height(title: &Title) -> f64 {
    let n = title.lines.iter().filter(|l| !l.trim().is_empty()).count();
    0.25 + TEXT.cave_name + n as f64 * TEXT.body * LINE_SPACING
}

/// Which way the north arrow points and what it says about the compass.
#[derive(Clone, Copy, Debug, Default)]
pub struct North {
    /// How far the map is turned on the paper, degrees counter-clockwise (the arrow turns with it).
    pub twist: f64,
    /// Magnetic declination in degrees, east positive; adds a magnetic arm when known.
    pub declination: Option<f64>,
}

/// One piece of furniture drawn as shapes. `origin` is the lower left of the box the piece's own
/// position is measured from (the margin box on a sheet).
pub fn piece_shapes(
    out: &mut Vec<Shape>,
    p: &Piece,
    origin: [f64; 2],
    title: &Title,
    feet_per_inch: f64,
    north: &North,
    page: &PageLook,
) {
    let (x, y) = (origin[0] + p.x, origin[1] + p.y);
    match p.kind {
        "title" if page.title == TitleStyle::Banner => banner_shapes(out, p, [x, y], title),
        "title" if page.title == TitleStyle::Minimal => minimal_title_shapes(out, p, [x, y], title),
        "bar" if page.bar == BarStyle::Line => line_bar_shapes(out, [x, y], feet_per_inch),
        "bar" if page.bar == BarStyle::Dual => dual_bar_shapes(out, [x, y], feet_per_inch),
        "north" if page.north == NorthStyle::Rose => rose_shapes(out, p, [x, y], north),
        "north" if page.north == NorthStyle::Minimal => minimal_north_shapes(out, p, [x, y], north),
        "legend" => {
            out.push(Shape::Rect {
                a: [x, y],
                b: [x + p.w, y + p.h],
            });
            let rows = ((p.h - LEGEND_HEAD - 0.08) / LEGEND_ROW).round().max(1.0) as u8;
            out.push(Shape::Legend {
                rect: [x, y, x + p.w, y + p.h],
                caption: LEGEND_CAPTION.to_string(),
                cols: 2,
                rows,
            });
        }
        "title" => {
            out.push(Shape::Rect {
                a: [x, y],
                b: [x + p.w, y + p.h],
            });
            let mut ty = y + p.h - 0.15 - TEXT.cave_name;
            out.push(Shape::Text {
                at: [x + 0.15, ty],
                h: TEXT.cave_name,
                s: title.name.to_uppercase(),
            });
            for l in title.lines.iter().filter(|l| !l.trim().is_empty()) {
                ty -= TEXT.body * LINE_SPACING;
                out.push(Shape::Text {
                    at: [x + 0.15, ty],
                    h: TEXT.body,
                    s: l.to_uppercase(),
                });
            }
        }
        "bar" => {
            let bar = bar_for(feet_per_inch);
            let block_w = bar.per_block_feet / feet_per_inch;
            let (bx, by) = (x + 0.1, y + BAR_LIFT);
            for k in 0..=bar.blocks {
                let tx = bx + block_w * f64::from(k);
                out.push(Shape::Line {
                    a: [tx, by],
                    b: [tx, by + BAR.height],
                });
                out.push(Shape::Text {
                    at: [tx, by - BAR.tick * 2.0],
                    h: TEXT.small,
                    s: format!("{}", bar.per_block * f64::from(k)),
                });
            }
            for k in (0..bar.blocks).step_by(2) {
                let x0 = bx + block_w * f64::from(k);
                out.push(Shape::Fill {
                    pts: vec![
                        [x0, by],
                        [x0 + block_w, by],
                        [x0 + block_w, by + BAR.height],
                        [x0, by + BAR.height],
                    ],
                });
            }
            let end = bx + block_w * f64::from(bar.blocks);
            out.push(Shape::Line {
                a: [bx, by],
                b: [end, by],
            });
            out.push(Shape::Line {
                a: [bx, by + BAR.height],
                b: [end, by + BAR.height],
            });
            out.push(Shape::Text {
                at: [bx, by + BAR.height + TEXT.body],
                h: TEXT.body,
                s: scale_text(feet_per_inch),
            });
            out.push(Shape::Text {
                at: [
                    end + 0.1 + TEXT.small * CHAR_WIDTH * 4.0,
                    by - BAR.tick * 2.0,
                ],
                h: TEXT.small,
                s: bar.unit.to_string(),
            });
        }
        "key" => {
            out.push(Shape::Rect {
                a: [x, y],
                b: [x + p.w, y + p.h],
            });
            out.push(Shape::KeyRamp {
                rect: [x, y, x + p.w, y + p.h],
                caption: KEY_CAPTION.to_string(),
            });
        }
        "north" => {
            let pin = p.pin.unwrap_or([0.0, 0.0]);
            let (px, py) = (x + pin[0], y + pin[1] + 0.2);
            let (height, head_len, head_half) = (1.4, 0.4, 0.18);
            // the arrow points where north is on the paper: straight up, turned with the map
            let t = north.twist.to_radians();
            let up = [-t.sin(), t.cos()];
            let right = [t.cos(), t.sin()];
            let at = |along: f64, across: f64| {
                [
                    px + up[0] * along + right[0] * across,
                    py + up[1] * along + right[1] * across,
                ]
            };
            out.push(Shape::Line {
                a: [px, py],
                b: at(height, 0.0),
            });
            out.push(Shape::Fill {
                pts: vec![
                    at(height, 0.0),
                    at(height - head_len, -head_half),
                    at(height - head_len, head_half),
                ],
            });
            let tip = at(height + 0.1, 0.0);
            out.push(Shape::Text {
                at: [tip[0] - TEXT.heading * 0.3, tip[1]],
                h: TEXT.heading,
                s: "N".to_string(),
            });
            out.push(Shape::Text {
                at: [px - 0.9, py - 0.2],
                h: TEXT.small,
                s: "TRUE NORTH".to_string(),
            });
            if let Some(d) = north.declination {
                // magnetic north is `d` degrees east (clockwise) of true: a shorter half-arrow
                let m = (north.twist - d).to_radians();
                let mu = [-m.sin(), m.cos()];
                let mr = [m.cos(), m.sin()];
                let mat = |along: f64, across: f64| {
                    [
                        px + mu[0] * along + mr[0] * across,
                        py + mu[1] * along + mr[1] * across,
                    ]
                };
                let mh = height * 0.8;
                out.push(Shape::Line {
                    a: [px, py],
                    b: mat(mh, 0.0),
                });
                out.push(Shape::Fill {
                    pts: vec![
                        mat(mh, 0.0),
                        mat(mh - head_len * 0.8, 0.0),
                        mat(mh - head_len * 0.8, head_half),
                    ],
                });
                let lab = mat(mh + 0.08, 0.04);
                out.push(Shape::Text {
                    at: lab,
                    h: TEXT.small,
                    s: format!(
                        "MN {:.1}\u{b0}{}",
                        d.abs(),
                        if d >= 0.0 { "E" } else { "W" }
                    ),
                });
            }
        }
        _ => {}
    }
}

/// How wide text of height `h` is printed, inches (an estimate: [`CHAR_WIDTH`] per character).
fn words_len(s: &str, h: f64) -> f64 {
    s.chars().count() as f64 * h * CHAR_WIDTH
}

/// A banner title block: a dark strip over the whole box, the name at its left and the title lines joined on one row
/// at its right, both in the paper's colour.
fn banner_shapes(out: &mut Vec<Shape>, p: &Piece, at: [f64; 2], title: &Title) {
    let [x, y] = at;
    out.push(Shape::Fill {
        pts: vec![[x, y], [x + p.w, y], [x + p.w, y + p.h], [x, y + p.h]],
    });
    let hn = TEXT.heading * 1.25;
    let name = title.name.to_uppercase();
    out.push(Shape::Styled {
        at: [x + 0.15, y + (p.h - hn) / 2.0],
        h: hn,
        s: name.clone(),
        serif: false,
        paper: true,
    });
    let rest: Vec<&str> = title
        .lines
        .iter()
        .map(|l| l.trim())
        .filter(|l| !l.is_empty())
        .collect();
    if rest.is_empty() {
        return;
    }
    let line = rest.join(" \u{b7} ");
    let h = TEXT.small;
    let start = (x + p.w - 0.15 - words_len(&line, h)).max(x + 0.15 + words_len(&name, hn) + 0.3);
    out.push(Shape::Styled {
        at: [start, y + (p.h - h) / 2.0],
        h,
        s: line,
        serif: false,
        paper: true,
    });
}

/// A minimal title block: words only, the name in a serif face as typed and the lines under it, no box.
fn minimal_title_shapes(out: &mut Vec<Shape>, p: &Piece, at: [f64; 2], title: &Title) {
    let [x, y] = at;
    let mut ty = y + p.h - 0.15 - TEXT.cave_name;
    out.push(Shape::Styled {
        at: [x + 0.15, ty],
        h: TEXT.cave_name,
        s: title.name.trim().to_string(),
        serif: true,
        paper: false,
    });
    for l in title.lines.iter().filter(|l| !l.trim().is_empty()) {
        ty -= TEXT.body * LINE_SPACING;
        out.push(Shape::Text {
            at: [x + 0.15, ty],
            h: TEXT.body,
            s: l.trim().to_string(),
        });
    }
}

/// A number as a scale bar prints it (no trailing `.0`).
fn bar_number(v: f64) -> String {
    format!("{v}")
}

/// A line scale bar: one line with a tick at each division, the numbers under it, the unit at its end and the scale
/// above.
fn line_bar_shapes(out: &mut Vec<Shape>, at: [f64; 2], feet_per_inch: f64) {
    let bar = bar_for(feet_per_inch);
    let block_w = bar.per_block_feet / feet_per_inch;
    let (bx, by) = (at[0] + 0.1, at[1] + BAR_LIFT);
    let mid = by + BAR.height / 2.0;
    let end = bx + block_w * f64::from(bar.blocks);
    out.push(Shape::Line {
        a: [bx, mid],
        b: [end, mid],
    });
    for k in 0..=bar.blocks {
        let tx = bx + block_w * f64::from(k);
        let reach = if k == 0 || k == bar.blocks {
            BAR.height / 2.0
        } else {
            BAR.height / 4.0
        };
        out.push(Shape::Line {
            a: [tx, mid - reach],
            b: [tx, mid + reach],
        });
        out.push(Shape::Text {
            at: [tx, by - BAR.tick * 2.0],
            h: TEXT.small,
            s: bar_number(bar.per_block * f64::from(k)),
        });
    }
    out.push(Shape::Text {
        at: [bx, by + BAR.height + TEXT.body],
        h: TEXT.body,
        s: scale_text(feet_per_inch),
    });
    out.push(Shape::Text {
        at: [
            end + 0.1 + TEXT.small * CHAR_WIDTH * 4.0,
            by - BAR.tick * 2.0,
        ],
        h: TEXT.small,
        s: bar.unit.to_string(),
    });
}

/// How long each bar of a dual scale bar may be, inches (room is left at its end for its words).
const DUAL_LENGTH: f64 = 2.4;

/// A dual scale bar: a metric bar over an imperial one, each with blocks alternately filled and open and its length
/// in words at its end, and the scale above.
fn dual_bar_shapes(out: &mut Vec<Shape>, at: [f64; 2], feet_per_inch: f64) {
    let (bx, y) = (at[0] + 0.1, at[1]);
    let hh = BAR.height * 0.45;
    let rows = [(false, y + 0.1), (true, y + 0.1 + hh + 0.1)];
    let mut top = y;
    for (metric, y0) in rows {
        let bar = bar_steps(feet_per_inch, metric, DUAL_LENGTH);
        let block_w = bar.per_block_feet / feet_per_inch;
        let end = bx + block_w * f64::from(bar.blocks);
        out.push(Shape::Rect {
            a: [bx, y0],
            b: [end, y0 + hh],
        });
        for k in (0..bar.blocks).step_by(2) {
            let x0 = bx + block_w * f64::from(k);
            out.push(Shape::Fill {
                pts: vec![
                    [x0, y0],
                    [x0 + block_w, y0],
                    [x0 + block_w, y0 + hh],
                    [x0, y0 + hh],
                ],
            });
        }
        out.push(Shape::Text {
            at: [end + 0.08, y0],
            h: TEXT.small,
            s: format!(
                "0\u{2013}{} {}",
                bar_number(bar.per_block * f64::from(bar.blocks)),
                bar.unit
            ),
        });
        top = y0 + hh;
    }
    out.push(Shape::Text {
        at: [bx, top + 0.05],
        h: TEXT.body,
        s: scale_text(feet_per_inch),
    });
}

/// Where north is on the paper for a twist: `(up, right)` unit vectors.
fn north_axes(twist: f64) -> ([f64; 2], [f64; 2]) {
    let t = twist.to_radians();
    ([-t.sin(), t.cos()], [t.cos(), t.sin()])
}

/// The rose's radius, inches.
const ROSE_R: f64 = 0.45;

/// A compass rose: four filled spikes to the cardinal points (north the longest), four lines to the others, a ring,
/// and N past the north spike; turned with the map.
fn rose_shapes(out: &mut Vec<Shape>, p: &Piece, at: [f64; 2], north: &North) {
    let c = [at[0] + p.w / 2.0, at[1] + p.h * 0.45];
    let (up, right) = north_axes(north.twist);
    let pt = |along: f64, across: f64| {
        [
            c[0] + up[0] * along + right[0] * across,
            c[1] + up[1] * along + right[1] * across,
        ]
    };
    let ring = ROSE_R * 0.72;
    let n = 36;
    for k in 0..n {
        let (a0, a1) = (
            std::f64::consts::TAU * f64::from(k) / f64::from(n),
            std::f64::consts::TAU * f64::from(k + 1) / f64::from(n),
        );
        out.push(Shape::Line {
            a: pt(ring * a0.cos(), ring * a0.sin()),
            b: pt(ring * a1.cos(), ring * a1.sin()),
        });
    }
    let half = 0.07;
    for (k, reach) in [
        (0, ROSE_R),
        (1, ROSE_R * 0.8),
        (2, ROSE_R * 0.8),
        (3, ROSE_R * 0.8),
    ] {
        // the cardinal points clockwise from north: along/across of the tip and the two sides
        let (ta, tc) = [(1.0, 0.0), (0.0, 1.0), (-1.0, 0.0), (0.0, -1.0)][k];
        out.push(Shape::Fill {
            pts: vec![
                pt(ta * reach, tc * reach),
                pt(-tc * half, ta * half),
                pt(tc * half, -ta * half),
            ],
        });
    }
    let d = ROSE_R * 0.55 * std::f64::consts::FRAC_1_SQRT_2;
    for (ta, tc) in [(1.0, 1.0), (-1.0, 1.0), (-1.0, -1.0), (1.0, -1.0)] {
        out.push(Shape::Line {
            a: c,
            b: pt(ta * d, tc * d),
        });
    }
    let tip = pt(ROSE_R + 0.06, 0.0);
    out.push(Shape::Text {
        at: [tip[0] - TEXT.heading * 0.3, tip[1]],
        h: TEXT.heading,
        s: "N".to_string(),
    });
}

/// A minimal north arrow: one line from the pin and N past its end; turned with the map.
fn minimal_north_shapes(out: &mut Vec<Shape>, p: &Piece, at: [f64; 2], north: &North) {
    let pin = p.pin.unwrap_or([p.w / 2.0, 0.0]);
    let (px, py) = (at[0] + pin[0], at[1] + pin[1] + 0.2);
    let (up, _) = north_axes(north.twist);
    let height = 1.4;
    let end = [px + up[0] * height, py + up[1] * height];
    out.push(Shape::Line {
        a: [px, py],
        b: end,
    });
    let tip = [px + up[0] * (height + 0.1), py + up[1] * (height + 0.1)];
    out.push(Shape::Text {
        at: [tip[0] - TEXT.heading * 0.3, tip[1]],
        h: TEXT.heading,
        s: "N".to_string(),
    });
}

/// The sheet's furniture drawn as shapes: the border at the margin, then for each piece a paper
/// backing ([`Shape::Back`]) and the piece itself (the title block, the scale bar, the key's ramp, the legend's
/// box, the north arrow), each in the page look's style. The furniture sits over the map, so it is drawn after it.
pub fn shapes(
    paper_w: f64,
    paper_h: f64,
    f: &Furniture,
    title: &Title,
    feet_per_inch: f64,
    page: &PageLook,
) -> Vec<Shape> {
    let m = MARGIN_INCHES;
    let mut out = vec![Shape::Rect {
        a: [m, m],
        b: [paper_w - m, paper_h - m],
    }];
    for p in &f.pieces {
        let (x, y, pad) = (m + p.x, m + p.y, 0.05);
        out.push(Shape::Back {
            a: [x - pad, y - pad],
            b: [x + p.w + pad, y + p.h + pad],
        });
        piece_shapes(
            &mut out,
            p,
            [m, m],
            title,
            feet_per_inch,
            &North::default(),
            page,
        );
    }
    out
}

/// A whole sheet laid out: the paper, the box the map may use, and the furniture as shapes.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Sheet {
    /// Paper width in inches, the way up chosen.
    pub w: f64,
    /// Paper height in inches.
    pub h: f64,
    /// The map's box `[x1, y1, x2, y2]` in inches from the paper's lower left: the whole margin box (the furniture
    /// sits over the map).
    pub map: [f64; 4],
    /// Feet of cave per inch of paper.
    pub feet_per_inch: f64,
    /// The border, title block, scale bar and north arrow.
    pub shapes: Vec<Shape>,
}

/// Lays out a sheet: paper (turned or not), plot scale, and the words of the title block, with the furniture in its
/// usual look (boxed title, arrow, blocks).
pub fn layout(
    paper: &Paper,
    turned: bool,
    feet_per_inch: f64,
    wants: Wants,
    title: &Title,
) -> Sheet {
    layout_styled(
        paper,
        turned,
        feet_per_inch,
        wants,
        title,
        &PageLook::default(),
    )
}

/// [`layout`] with the furniture in a page look's styles.
pub fn layout_styled(
    paper: &Paper,
    turned: bool,
    feet_per_inch: f64,
    wants: Wants,
    title: &Title,
    page: &PageLook,
) -> Sheet {
    let (w, h) = if turned {
        (paper.h, paper.w)
    } else {
        (paper.w, paper.h)
    };
    let f = furniture_styled(w, wants, title, page);
    let m = MARGIN_INCHES;
    Sheet {
        w,
        h,
        map: [m, m, w - m, h - m],
        feet_per_inch,
        shapes: shapes(w, h, &f, title, feet_per_inch, page),
    }
}

/// Feet in a metre, for callers that hold metres.
pub const FT_PER_M: f64 = 1.0 / M_PER_FT;
