//! Sheets as authored data: a sheet is a named paper holding viewframes (windows onto the map, each
//! with its own centre, scale and twist), the title block, a scale bar and a north arrow per viewframe,
//! and, for a big cave, the match lines to its neighbours. Replaces the one-sheet-from-browser-settings
//! model. Pure: a sheet definition and what the notebook knows go in, shapes and viewframe placements
//! come out, so screen, PNG and PDF all draw the same sheet.
//!
//! The ideas are the old app's viewport layouts (`CsLayoutGen`, `CsSheetTile`, `CsTitleBlock`), without
//! its file-per-sheet or its CAD plumbing: a viewframe is plain data, and the map is drawn through it at
//! plot time.

use crate::tile::{self, Layout};
use crate::title::{self, Values};
use crate::{
    CHAR_WIDTH, FT_PER_M, Furniture, MARGIN_INCHES, North, PageLook, Piece, Shape, TEXT, Title,
    Wants, bar_for, furniture_styled, papers, piece_shapes,
};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

fn yes() -> bool {
    true
}

/// Paper kept clear round a section's drawing inside its cell, inches.
pub const CELL_PAD: f64 = 0.12;
/// Height of the label line under a section's drawing, inches.
pub const CELL_LABEL: f64 = 0.22;
/// Gap between neighbouring section cells, inches.
pub const CELL_GAP: f64 = 0.08;

/// True when a frame shows a cross section rather than the map.
pub fn is_section(f: &Viewframe) -> bool {
    f.shows.starts_with("section:")
}

/// What a profile frame's `shows` starts with; the run key follows (`profile:A`).
pub const PROFILE_SHOWS: &str = "profile:";
/// A small frame showing the whole cave with the main frame's extent outlined.
pub const INSET_SHOWS: &str = "inset";
/// A new profile frame's label.
pub const PROFILE_LABEL: &str = "PROFILE";
/// A new inset frame's label.
pub const INSET_LABEL: &str = "WHOLE CAVE";

/// The run a profile frame shows, or `None` for any other frame.
pub fn profile_run(f: &Viewframe) -> Option<&str> {
    f.shows.strip_prefix(PROFILE_SHOWS)
}

/// True when a frame shows a run's extended profile.
pub fn is_profile(f: &Viewframe) -> bool {
    profile_run(f).is_some()
}

/// True when a frame is an inset of the whole cave.
pub fn is_inset(f: &Viewframe) -> bool {
    f.shows == INSET_SHOWS
}

/// True when a frame shows the map in plan (not a section, profile or inset; a newer version's kinds count as not).
pub fn is_plan(f: &Viewframe) -> bool {
    f.shows.is_empty()
}

/// A window onto the map: what part of the cave shows in a box on the paper, at what scale and turn.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Viewframe {
    /// Stable id.
    pub id: String,
    /// The box on the paper, `[x1, y1, x2, y2]` inches from the paper's lower left.
    pub rect: [f64; 4],
    /// The map point at the box's middle, in metres. For a section frame (see `shows`) it is instead in
    /// the section plane, `[across, up]` metres from the station, not a map point.
    pub center: [f64; 2],
    /// Feet of cave per inch of paper.
    pub feet_per_inch: f64,
    /// How far the map is turned on the paper, degrees counter-clockwise.
    #[serde(default)]
    pub twist: f64,
    /// A locked frame cannot be panned or rescaled by accident.
    #[serde(default)]
    pub locked: bool,
    /// Kinds of thing (`wall`, `leg`, `line`, `symbol`...) not shown through this frame.
    #[serde(default)]
    pub hidden: Vec<String>,
    /// A polygon on the paper (inches) the frame is trimmed to; empty for the whole box.
    #[serde(default)]
    pub clip: Vec<[f64; 2]>,
    /// A name shown on the frame (a detail's letter, "PROFILE").
    #[serde(default)]
    pub label: String,
    /// Where the label sits against the frame's border: one of [`LABEL_POSITIONS`]; empty for inside top left.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub label_at: String,
    /// What the frame shows: empty for the map, `section:<station id>` for that station's cross section,
    /// `profile:<run key>` for that run's extended profile (`center` is then `[along, up]` metres on the run's band),
    /// `inset` for the whole cave in plan with the main frame's extent outlined.
    #[serde(default)]
    pub shows: String,
    /// The frame's overrides of layers (AutoCAD's viewport overrides), by layer id as text: VP Show and the VP look.
    /// A layer hidden for the whole cave stays hidden whatever its VP Show.
    /// An entry this version cannot read is carried as it was written ([`Lenient`]).
    #[serde(default, skip_serializing_if = "Lenient::is_empty")]
    pub layers: Lenient<FrameLayer>,
    /// The frame's trip overrides: a trip id, or `<trip id>|<layer id>` for that trip's things on that layer, to
    /// whether it shows through this frame (only `false` is kept). An entry this version cannot read is carried.
    #[serde(default, skip_serializing_if = "Lenient::is_empty")]
    pub trips: Lenient<bool>,
    /// Keys a newer version wrote that this one does not know: carried through load and save, never dropped.
    #[serde(flatten)]
    pub extra: serde_json::Map<String, serde_json::Value>,
}

/// One layer's override in one viewframe: each part `None` follows the layer.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct FrameLayer {
    /// VP Show: `Some(false)` hides the layer in this frame only.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub show: Option<bool>,
    /// VP colour, `#rrggbb`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub color: Option<String>,
    /// VP line weight, paper millimetres.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub weight: Option<f64>,
    /// VP linetype (a linetype's name, `solid` for none).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub linetype: Option<String>,
    /// VP opacity, 0 to 1 (1 opaque).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub opacity: Option<f64>,
    /// Keys a newer version wrote that this one does not know: carried through load and save, never dropped.
    #[serde(flatten)]
    pub extra: serde_json::Map<String, serde_json::Value>,
}

impl FrameLayer {
    /// True when it overrides nothing (and carries nothing a newer version wrote).
    pub fn is_empty(&self) -> bool {
        self.show.is_none()
            && self.color.is_none()
            && self.weight.is_none()
            && self.linetype.is_none()
            && self.opacity.is_none()
            && self.extra.is_empty()
    }
}

/// A map of overrides by key that never makes a sheet unreadable: entries this version reads are in the map (it
/// derefs to it), and any entry of another shape (a newer version's) is kept in `raw` and written back as it was,
/// unless the map now holds that key. A value that is not a map at all (a newer version's other shape, or `null`) is
/// carried whole in `whole`, never dropped (CLAUDE.md: unknown data from a newer version is carried): written back in
/// place while this version holds no entry, and beside the entries under [`CARRIED_KEY`] once an edit sets one (read
/// back into `whole`, never as an override), so removing those entries later writes the old value back in place.
#[derive(Clone, Debug, PartialEq)]
pub struct Lenient<T> {
    /// The entries this version reads.
    pub map: BTreeMap<String, T>,
    /// Entries of a shape this version does not read, carried verbatim.
    pub raw: serde_json::Map<String, serde_json::Value>,
    /// The whole value when it was not a map at all, carried verbatim (see [`CARRIED_KEY`]). No edit drops it, not
    /// even removing every override: it is not this version's to drop.
    pub whole: Option<serde_json::Value>,
}

/// The key a [`Lenient`] map writes a carried non-map value under once it also holds entries: not an id, so never
/// read as an override.
pub const CARRIED_KEY: &str = "~carried";

impl<T> Default for Lenient<T> {
    fn default() -> Self {
        Lenient {
            map: BTreeMap::new(),
            raw: serde_json::Map::new(),
            whole: None,
        }
    }
}

impl<T> Lenient<T> {
    /// True with nothing at all, read or carried.
    pub fn is_empty(&self) -> bool {
        self.map.is_empty() && self.raw.is_empty() && self.whole.is_none()
    }
    /// Drops key `k`, read or carried; true when there was one.
    pub fn drop_key(&mut self, k: &str) -> bool {
        let a = self.map.remove(k).is_some();
        let b = self.raw.remove(k).is_some();
        a || b
    }
    /// Drops every entry, read or carried (a carried whole value stays: see `whole`); true when there was one.
    pub fn drop_all(&mut self) -> bool {
        let had = !self.map.is_empty() || !self.raw.is_empty();
        self.map.clear();
        self.raw.clear();
        had
    }
    /// Drops every key `gone` says yes to, read or carried; true when one went.
    pub fn drop_where(&mut self, gone: impl Fn(&str) -> bool) -> bool {
        let n = self.map.len() + self.raw.len();
        self.map.retain(|k, _| !gone(k));
        self.raw.retain(|k, _| !gone(k));
        n != self.map.len() + self.raw.len()
    }
}

impl<T> From<BTreeMap<String, T>> for Lenient<T> {
    fn from(map: BTreeMap<String, T>) -> Self {
        Lenient {
            map,
            raw: serde_json::Map::new(),
            whole: None,
        }
    }
}

impl<T> std::ops::Deref for Lenient<T> {
    type Target = BTreeMap<String, T>;
    fn deref(&self) -> &Self::Target {
        &self.map
    }
}

impl<T> std::ops::DerefMut for Lenient<T> {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.map
    }
}

impl<T: Serialize> Serialize for Lenient<T> {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        use serde::ser::SerializeMap;
        if let Some(w) = &self.whole
            && self.map.is_empty()
            && self.raw.is_empty()
        {
            return w.serialize(s);
        }
        let carried: Vec<_> = self
            .raw
            .iter()
            .filter(|(k, _)| !self.map.contains_key(*k))
            .collect();
        let mut m = s.serialize_map(Some(
            self.map.len() + carried.len() + usize::from(self.whole.is_some()),
        ))?;
        if let Some(w) = &self.whole {
            m.serialize_entry(CARRIED_KEY, w)?;
        }
        for (k, v) in carried {
            m.serialize_entry(k, v)?;
        }
        for (k, v) in &self.map {
            m.serialize_entry(k, v)?;
        }
        m.end()
    }
}

impl<'de, T: serde::de::DeserializeOwned> Deserialize<'de> for Lenient<T> {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let mut out = Lenient::default();
        match serde_json::Value::deserialize(d)? {
            serde_json::Value::Object(o) => {
                for (k, v) in o {
                    if k == CARRIED_KEY {
                        out.whole = Some(v);
                        continue;
                    }
                    match serde_json::from_value::<T>(v.clone()) {
                        Ok(t) => {
                            out.map.insert(k, t);
                        }
                        Err(_) => {
                            out.raw.insert(k, v);
                        }
                    }
                }
            }
            other => out.whole = Some(other),
        }
        Ok(out)
    }
}

/// A piece of furniture on a sheet.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PieceDef {
    /// `title`, `bar`, `key`, `legend` or `north`.
    pub kind: String,
    /// The viewframe a bar or arrow belongs to (the first one when empty).
    #[serde(default)]
    pub frame: String,
    /// Lower left corner on the paper in inches, when a person has moved it; `None` for the packed default.
    #[serde(default)]
    pub at: Option<[f64; 2]>,
    /// Keys a newer version wrote that this one does not know: carried through load and save, never dropped.
    #[serde(flatten)]
    pub extra: serde_json::Map<String, serde_json::Value>,
}

/// A neighbouring sheet across one edge.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct MatchEdge {
    /// `N`, `E`, `S` or `W`.
    pub edge: String,
    /// The neighbour's sheet name.
    pub to: String,
    /// Keys a newer version wrote that this one does not know: carried through load and save, never dropped.
    #[serde(flatten)]
    pub extra: serde_json::Map<String, serde_json::Value>,
}

/// Where a generated sheet came from, so it can be regenerated.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Auto {
    /// The set of sheets it was made with.
    pub group: String,
    /// Its place in the grid ("B2").
    pub tile: String,
    /// A person has changed it by hand: regenerating leaves it alone.
    #[serde(default)]
    pub edited: bool,
    /// How far this sheet's neighbours overlap it, inches.
    #[serde(default)]
    pub overlap_in: f64,
    /// The neighbours.
    #[serde(default)]
    pub matches: Vec<MatchEdge>,
    /// Keys a newer version wrote that this one does not know: carried through load and save, never dropped.
    #[serde(flatten)]
    pub extra: serde_json::Map<String, serde_json::Value>,
}

/// One sheet.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SheetDef {
    /// Stable id.
    pub id: String,
    /// The name people see (a tab name, the title block's Sheet line).
    pub name: String,
    /// A paper's name from [`papers`].
    pub paper: String,
    /// The paper is turned (portrait).
    #[serde(default)]
    pub turned: bool,
    /// Its viewframes.
    #[serde(default)]
    pub frames: Vec<Viewframe>,
    /// Its furniture.
    #[serde(default)]
    pub pieces: Vec<PieceDef>,
    /// The title block's words (a linked field follows the notebook).
    #[serde(default)]
    pub values: Values,
    /// Kept in the data, no longer read for layout: an older version kept a band under the main frame clear for the
    /// furniture when this was set. Now the map always runs to the margin and the furniture sits over it on a paper
    /// backing; [`unband`] grows an old sheet's banded main frame once and clears this.
    #[serde(default = "yes")]
    pub band: bool,
    /// Set on a sheet made by [`generate`].
    #[serde(default)]
    pub auto: Option<Auto>,
    /// Keys a newer version wrote that this one does not know: carried through load and save, never dropped.
    #[serde(flatten)]
    pub extra: serde_json::Map<String, serde_json::Value>,
}

/// What the notebook knows and the survey's compass, at render time.
#[derive(Clone, Debug, Default)]
pub struct Context {
    /// What the notebook can fill in ([`title::auto_fill`]).
    pub filled: BTreeMap<String, String>,
    /// Magnetic declination in degrees, east positive.
    pub declination: Option<f64>,
    /// The cave's page look: how the title block, north arrow and scale bar are drawn.
    pub page: PageLook,
    /// How many entries the legend lists (sizes its box).
    pub legend_entries: u8,
}

/// A viewframe placed on the paper, ready to draw the map through.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Placed {
    /// The frame's id.
    pub id: String,
    /// Its box in inches.
    pub rect: [f64; 4],
    /// Its trim polygon in inches (empty: the box).
    pub clip: Vec<[f64; 2]>,
    /// The map point at the box's middle, metres.
    pub center: [f64; 2],
    /// Inches of paper per metre of cave.
    pub k: f64,
    /// Turn in degrees counter-clockwise.
    pub twist: f64,
    /// Kinds not shown through the frame: a section cell's own switches ([`CELL_KEYS`]), and an older sheet's kinds
    /// until the caller reads them as layers ([`effective_layers`]).
    pub hidden: Vec<String>,
    /// Its name.
    pub label: String,
    /// What the frame shows (see [`Viewframe::shows`]).
    pub shows: String,
    /// The frame's layer overrides by layer id (VP Show, VP look).
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub layers: BTreeMap<String, FrameLayer>,
    /// Things (ids as text) the frame's trip overrides hide, filled in by the caller that knows the cave.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub hide: Vec<String>,
    /// Trips (ids as text) whose survey walls and passage the frame leaves out (they have no id of their own, so the
    /// drawing is built again without these trips), filled in by the caller that knows the cave.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub drop: Vec<String>,
}

impl Placed {
    /// Where a map point lands on the paper, inches: the frame's middle plus the point's offset from the
    /// frame's centre, turned and scaled.
    pub fn to_paper(&self, x: f64, y: f64) -> [f64; 2] {
        let (dx, dy) = ((x - self.center[0]) * self.k, (y - self.center[1]) * self.k);
        let t = self.twist.to_radians();
        let (c, s) = (t.cos(), t.sin());
        let mid = [
            (self.rect[0] + self.rect[2]) / 2.0,
            (self.rect[1] + self.rect[3]) / 2.0,
        ];
        [mid[0] + dx * c - dy * s, mid[1] + dx * s + dy * c]
    }
}

/// A sheet drawn.
#[derive(Clone, Debug, Serialize)]
pub struct Rendered {
    /// Paper width, inches.
    pub w: f64,
    /// Paper height, inches.
    pub h: f64,
    /// The viewframes.
    pub frames: Vec<Placed>,
    /// The furniture, border, match lines and labels.
    pub shapes: Vec<Shape>,
    /// Things a person should look at (a title block that does not fit, an unknown paper).
    pub warnings: Vec<String>,
}

/// A sheet's paper size in inches with the way up applied, or `None` for an unknown paper.
pub fn paper_size(def: &SheetDef) -> Option<(f64, f64)> {
    let p = papers().into_iter().find(|p| p.name == def.paper)?;
    Some(if def.turned { (p.h, p.w) } else { (p.w, p.h) })
}

/// The title block's words as printed: a person's typing wins, a linked field follows the notebook, and
/// the Sheet line is the sheet's name.
pub fn effective_values(
    def: &SheetDef,
    filled: &BTreeMap<String, String>,
) -> BTreeMap<String, String> {
    let mut v = title::plain(&def.values);
    let mut merged = def.values.clone();
    title::sync(&mut merged, filled);
    for f in title::FIELDS.iter().filter(|f| f.linked) {
        if let Some(m) = merged.get(f.id) {
            v.insert(f.id.to_string(), m.text.clone());
        }
    }
    if !def.name.is_empty() {
        v.insert("sheetNumber".to_string(), def.name.clone());
    }
    v
}

fn title_words(values: &BTreeMap<String, String>) -> (String, Vec<String>) {
    let lines = title::title_lines(values);
    let mut name = String::new();
    let mut rest = Vec::new();
    for (n, l) in lines.iter().enumerate() {
        if n == 0 {
            name = l.text.clone();
        } else {
            rest.push(l.text.clone());
        }
    }
    (name, rest)
}

/// Where each piece goes on this sheet, packed along the bottom of the margin box.
fn pack(def: &SheetDef, w: f64, title: &Title, ctx: &Context) -> Furniture {
    let has = |k: &str| def.pieces.iter().any(|p| p.kind == k);
    furniture_styled(
        w,
        Wants {
            title: has("title"),
            bar: has("bar"),
            north: has("north"),
            key: has("key"),
            legend: has("legend"),
            legend_entries: ctx.legend_entries,
        },
        title,
        &ctx.page,
    )
}

/// The box a frame fills by default on a sheet: the whole margin box. The furniture sits over the map on its
/// backing, so no room is kept for it.
pub fn default_rect(def: &SheetDef) -> Option<[f64; 4]> {
    let (w, h) = paper_size(def)?;
    let m = MARGIN_INCHES;
    Some([m, m, w - m, h - m])
}

/// The box an older version gave a frame by default on a sheet with `band` set: inside the margin, above the band
/// the furniture took (`values` are the title block's words, [`effective_values`]). Nothing is laid out this way now;
/// [`unband`] reads it to know an old main frame that was never sized by hand.
pub fn banded_rect(def: &SheetDef, values: &BTreeMap<String, String>) -> Option<[f64; 4]> {
    let (w, h) = paper_size(def)?;
    let (name, lines) = title_words(values);
    let words = Title {
        name: &name,
        lines: &lines,
    };
    let band = pack(def, w, &words, &Context::default()).footer;
    let m = MARGIN_INCHES;
    Some([m, m + band, w - m, h - m])
}

/// Brings a sheet an older version kept a furniture band on (`band` set) to the overlay layout, once: `band` is
/// cleared and, when the first frame still has the box the old version gave it by default (each edge within
/// [`FILLS_TOLERANCE`] of the box above the band, worked out with the notebook's words in `filled`), that frame
/// grows to the whole margin box. Any other frame, and a first frame sized by hand, is left as it is; no frame's
/// map centre or scale changes. `None` when the sheet has no band (nothing to do).
pub fn unband(def: &SheetDef, filled: &BTreeMap<String, String>) -> Option<SheetDef> {
    if !def.band {
        return None;
    }
    let mut out = def.clone();
    out.band = false;
    let old = banded_rect(def, &effective_values(def, filled));
    if let (Some(old), Some(full), Some(f)) = (old, default_rect(def), out.frames.first_mut())
        && !is_section(f)
        && old
            .iter()
            .zip(f.rect)
            .all(|(a, b)| (a - b).abs() <= FILLS_TOLERANCE)
    {
        f.rect = full;
    }
    Some(out)
}

/// Why a change to a sheet was refused.
#[derive(Clone, Debug, PartialEq)]
pub enum SheetError {
    /// No viewframe with that id on the sheet.
    NoFrame,
    /// The frame is locked: its scale and twist stay.
    Locked,
    /// A section cell takes its scale, twist and label from its grid.
    FromGrid,
    /// A scale outside 1:10 to 1:100 000.
    BadScale,
    /// A twist that is not a number.
    BadNumber,
    /// A paper that is not in [`papers`].
    UnknownPaper,
    /// Another sheet already has this name (as typed).
    NameTaken(String),
    /// A sheet needs a name.
    EmptyName,
    /// A sheet keeps at least one viewframe.
    LastFrame,
    /// Not a title block field a person types (the Sheet line is the sheet's name).
    UnknownField,
    /// Only a profile frame shows a run (and it needs one).
    NotProfile,
    /// Not a piece of furniture a sheet has (`title`, `bar`, `key`, `legend`, `north`).
    UnknownPiece,
    /// Not one of [`LABEL_POSITIONS`].
    UnknownLabelPosition,
    /// A layer override's part is not what it should be (the part's name).
    BadOverride(String),
    /// An override's key is not a layer id (or, for a trip override, a trip id or `<trip id>|<layer id>`).
    BadKey(String),
}

/// Where a viewframe's label may sit: `top` or `bottom`, then `left`, `center` or `right`, inside the border, or with
/// `-out` just outside it (above the top edge, below the bottom edge). The first is the default.
pub const LABEL_POSITIONS: [&str; 12] = [
    "top-left",
    "top-center",
    "top-right",
    "bottom-left",
    "bottom-center",
    "bottom-right",
    "top-left-out",
    "top-center-out",
    "top-right-out",
    "bottom-left-out",
    "bottom-center-out",
    "bottom-right-out",
];

/// The lower left corner of a frame label `len` inches long and `h` tall at `at` (one of [`LABEL_POSITIONS`]; anything
/// else counts as the default, inside top left) on a frame box `[x1, y1, x2, y2]`.
pub fn label_origin(rect: [f64; 4], at: &str, len: f64, h: f64) -> [f64; 2] {
    const IN: f64 = 0.08; // from the border, inside
    const OUT: f64 = 0.06; // from the border, outside
    let at = if LABEL_POSITIONS.contains(&at) {
        at
    } else {
        LABEL_POSITIONS[0]
    };
    let out = at.ends_with("-out");
    let x = if at.contains("center") {
        (rect[0] + rect[2]) / 2.0 - len / 2.0
    } else if at.contains("right") {
        if out {
            rect[2] - len
        } else {
            rect[2] - IN - len
        }
    } else if out {
        rect[0]
    } else {
        rect[0] + IN
    };
    let y = match (at.starts_with("top"), out) {
        (true, false) => rect[3] - IN - h,
        (true, true) => rect[3] + OUT,
        (false, false) => rect[1] + IN,
        (false, true) => rect[1] - OUT - h,
    };
    [x, y]
}

/// The range a frame's scale may take, as the N of 1:N (the drawing scale's range, `cave_draw::SCALE_RANGE`).
pub const RATIO_RANGE: (f64, f64) = (10.0, 100_000.0);

/// One change to a viewframe's settings; `None` leaves that setting as it is.
#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct FrameEdit {
    /// Feet of cave per inch of paper.
    pub feet_per_inch: Option<f64>,
    /// Degrees counter-clockwise (wrapped to −180…180).
    pub twist: Option<f64>,
    /// Locked: scale and twist stay.
    pub locked: Option<bool>,
    /// The name shown on the frame (empty: none).
    pub label: Option<String>,
    /// Every kind not shown through the frame.
    pub hidden: Option<Vec<String>>,
    /// The run a profile frame shows (refused on any other frame).
    pub run: Option<String>,
    /// Where the label sits: one of [`LABEL_POSITIONS`] (empty: the default).
    pub label_at: Option<String>,
    /// Layer overrides to merge, by layer id: each part given replaces the frame's, a part given as `null` clears it,
    /// and a layer given as `null` or `{}` loses its whole override.
    pub layers: Option<BTreeMap<String, Option<serde_json::Map<String, serde_json::Value>>>>,
    /// Trip overrides to merge (a trip id or `<trip>|<layer>`): `false` hides it in this frame, `true` or `null`
    /// clears the override.
    pub trips: Option<BTreeMap<String, Option<bool>>>,
    /// The new run's profile band `[min along, min up, max along, max up]` metres, filled in by the caller (never
    /// read from JSON): when `run` changes the frame, its map is centred on this band.
    #[serde(skip)]
    pub run_band: Option<[f64; 4]>,
}

/// `deg` turned into −180…180.
pub fn wrap_twist(deg: f64) -> f64 {
    let t = deg.rem_euclid(360.0);
    if t > 180.0 { t - 360.0 } else { t }
}

/// Changes one viewframe of `def`. A locked frame refuses scale and twist (unless the same edit unlocks it); a
/// section cell refuses scale, twist and label (its grid's). A change marks a generated sheet as changed by hand,
/// so laying its grid out again keeps it. A refusal changes nothing.
pub fn edit_frame(def: &mut SheetDef, frame: &str, e: &FrameEdit) -> Result<(), SheetError> {
    let f = def
        .frames
        .iter_mut()
        .find(|f| f.id == frame)
        .ok_or(SheetError::NoFrame)?;
    let turns = e.feet_per_inch.is_some() || e.twist.is_some();
    if is_section(f) && (turns || e.label.is_some() || e.label_at.is_some()) {
        return Err(SheetError::FromGrid);
    }
    if turns && e.locked.unwrap_or(f.locked) {
        return Err(SheetError::Locked);
    }
    if let Some(fpi) = e.feet_per_inch {
        let n = fpi * 12.0;
        if !n.is_finite() || n < RATIO_RANGE.0 - 1e-9 || n > RATIO_RANGE.1 + 1e-9 {
            return Err(SheetError::BadScale);
        }
    }
    if e.twist.is_some_and(|t| !t.is_finite()) {
        return Err(SheetError::BadNumber);
    }
    if let Some(a) = &e.label_at
        && !a.is_empty()
        && !LABEL_POSITIONS.contains(&a.as_str())
    {
        return Err(SheetError::UnknownLabelPosition);
    }
    if let Some(r) = &e.run
        && (!is_profile(f) || r.trim().is_empty())
    {
        return Err(SheetError::NotProfile);
    }
    if let Some(l) = &e.layers {
        for (k, parts) in l {
            check_layer_key(k)?;
            if let Some(parts) = parts {
                check_parts(parts)?;
            }
        }
    }
    if let Some(t) = &e.trips {
        for k in t.keys() {
            check_trip_key(k)?;
        }
    }
    let before = f.clone();
    if let Some(l) = &e.layers {
        merge_layers(&mut f.layers, l);
    }
    if let Some(t) = &e.trips {
        for (k, v) in t {
            f.trips.drop_key(k);
            if *v == Some(false) {
                f.trips.insert(k.clone(), false);
            }
        }
    }
    if let Some(v) = e.locked {
        f.locked = v;
    }
    if let Some(v) = e.feet_per_inch {
        f.feet_per_inch = v;
    }
    if let Some(v) = e.twist {
        f.twist = wrap_twist(v);
    }
    if let Some(v) = &e.label {
        f.label = v.trim().to_string();
    }
    if let Some(v) = &e.label_at {
        // the default is stored as nothing, so an old sheet and one set back to it read the same
        f.label_at = if v == LABEL_POSITIONS[0] {
            String::new()
        } else {
            v.clone()
        };
    }
    if let Some(r) = &e.run {
        let shows = format!("{PROFILE_SHOWS}{}", r.trim());
        if shows != f.shows
            && let Some(b) = e.run_band.filter(|b| b.iter().all(|v| v.is_finite()))
        {
            // another run: show its band's middle, as a new profile frame does
            f.center = [(b[0] + b[2]) / 2.0, (b[1] + b[3]) / 2.0];
        }
        f.shows = shows;
    }
    if let Some(v) = &e.hidden {
        let mut kinds: Vec<String> = Vec::new();
        for k in v {
            if !kinds.contains(k) {
                kinds.push(k.clone());
            }
        }
        f.hidden = kinds;
    }
    if *f != before
        && let Some(a) = def.auto.as_mut()
    {
        a.edited = true;
    }
    Ok(())
}

/// A section cell's own switches in `hidden` (LRUD ticks, station mark, label, border): kept in `hidden`, never
/// read as layers.
pub const CELL_KEYS: [&str; 4] = ["lrud", "mark", "label", "border"];

/// True when `k` is an id ([`cave_id::Id`]).
fn is_id(k: &str) -> bool {
    k.parse::<cave_id::Id>().is_ok()
}

/// Refuses a layer override's key that is not a layer id.
pub fn check_layer_key(k: &str) -> Result<(), SheetError> {
    if is_id(k) {
        Ok(())
    } else {
        Err(SheetError::BadKey(k.to_string()))
    }
}

/// Refuses a trip override's key that is neither a trip id nor `<trip id>|<layer id>`.
pub fn check_trip_key(k: &str) -> Result<(), SheetError> {
    let ok = match k.split_once('|') {
        Some((t, l)) => is_id(t) && is_id(l),
        None => is_id(k),
    };
    if ok {
        Ok(())
    } else {
        Err(SheetError::BadKey(k.to_string()))
    }
}

/// Refuses a layer override's parts that are not what they should be: VP Show a yes or no, a colour `#rrggbb`, a
/// weight above 0 mm (at most 10), an opacity from 0 to 1, a linetype a name. `null` (clear) is always fine; a part
/// this version does not know is carried.
fn check_parts(parts: &serde_json::Map<String, serde_json::Value>) -> Result<(), SheetError> {
    use serde_json::Value;
    for (k, v) in parts {
        if v.is_null() {
            continue;
        }
        let ok = match k.as_str() {
            "show" => v.is_boolean(),
            "color" => v.as_str().is_some_and(|c| {
                c.len() == 7 && c.starts_with('#') && c[1..].chars().all(|h| h.is_ascii_hexdigit())
            }),
            "weight" => v
                .as_f64()
                .is_some_and(|w| w.is_finite() && w > 0.0 && w <= 10.0),
            "opacity" => v
                .as_f64()
                .is_some_and(|o| o.is_finite() && (0.0..=1.0).contains(&o)),
            "linetype" => matches!(v, Value::String(t) if !t.trim().is_empty()),
            _ => true,
        };
        if !ok {
            return Err(SheetError::BadOverride(k.clone()));
        }
    }
    Ok(())
}

/// Merges a layers patch (see [`FrameEdit::layers`]) into a frame's overrides; an override left with nothing is
/// dropped. The parts are checked first ([`check_parts`]).
fn merge_layers(
    into: &mut Lenient<FrameLayer>,
    patch: &BTreeMap<String, Option<serde_json::Map<String, serde_json::Value>>>,
) {
    for (id, parts) in patch {
        let Some(parts) = parts.as_ref().filter(|p| !p.is_empty()) else {
            into.drop_key(id);
            continue;
        };
        // an entry this version could not read is replaced by what the person sets now
        into.raw.remove(id);
        let mut v =
            serde_json::to_value(into.get(id).cloned().unwrap_or_default()).unwrap_or_default();
        if let Some(o) = v.as_object_mut() {
            for (k, x) in parts {
                if x.is_null() {
                    o.remove(k);
                } else {
                    let x = if k == "color" {
                        serde_json::Value::String(x.as_str().unwrap_or_default().to_lowercase())
                    } else {
                        x.clone()
                    };
                    o.insert(k.clone(), x);
                }
            }
        }
        match serde_json::from_value::<FrameLayer>(v) {
            Ok(l) if !l.is_empty() => {
                into.insert(id.clone(), l);
            }
            _ => {
                into.remove(id);
            }
        }
    }
}

/// A frame's layer overrides with an older sheet's hidden kinds read as VP Show off: `to_layers` says which layer ids
/// a kind stands for (`cave_layers::layers_from_hidden`). A layer's own VP Show, where it has one, wins.
pub fn effective_layers(
    f: &Viewframe,
    to_layers: &dyn Fn(&str) -> Vec<String>,
) -> BTreeMap<String, FrameLayer> {
    let mut out = f.layers.map.clone();
    for k in f.hidden.iter().filter(|k| !CELL_KEYS.contains(&k.as_str())) {
        for id in to_layers(k) {
            let l = out.entry(id).or_default();
            if l.show.is_none() {
                l.show = Some(false);
            }
        }
    }
    out
}

/// Rewrites an older frame's hidden kinds as VP Show off on their layers ([`effective_layers`]), keeping only the
/// section cell's own switches in `hidden`. True when it changed the frame.
pub fn convert_hidden(f: &mut Viewframe, to_layers: &dyn Fn(&str) -> Vec<String>) -> bool {
    if f.hidden.iter().all(|k| CELL_KEYS.contains(&k.as_str())) {
        return false;
    }
    f.layers.map = effective_layers(f, to_layers);
    f.hidden.retain(|k| CELL_KEYS.contains(&k.as_str()));
    true
}

/// Clears VP Show (back to the layer) on `layers` (ids as text) in frame `f`, dropping an override left with nothing.
/// True when it changed the frame.
pub fn clear_vp_show(f: &mut Viewframe, layers: &[String]) -> bool {
    let mut changed = false;
    for id in layers {
        if let Some(l) = f.layers.get_mut(id)
            && l.show.is_some()
        {
            l.show = None;
            changed = true;
            if l.is_empty() {
                f.layers.remove(id);
            }
        }
    }
    changed
}

/// Marks each sheet of `defs` at the indexes `changed` as changed by hand when it was generated.
fn mark_edited(defs: &mut [SheetDef], changed: &[usize]) {
    for i in changed {
        if let Some(a) = defs[*i].auto.as_mut() {
            a.edited = true;
        }
    }
}

/// "Hide in all viewframes except current": VP Show off for `layers` (ids as text) in every frame of every sheet in
/// `defs` (all the cave's sheets: Nathan, 2026-12-23) but frame `frame` of sheet `sheet`, which is left as it is.
/// Convert older frames first ([`convert_hidden`]). A real change marks a generated sheet as changed by hand. A layer
/// key that is not an id is refused, and a refusal changes nothing.
pub fn hide_except(
    defs: &mut [SheetDef],
    sheet: &str,
    frame: &str,
    layers: &[String],
) -> Result<(), SheetError> {
    for k in layers {
        check_layer_key(k)?;
    }
    if !defs
        .iter()
        .any(|d| d.id == sheet && d.frames.iter().any(|f| f.id == frame))
    {
        return Err(SheetError::NoFrame);
    }
    let mut changed = Vec::new();
    for (i, d) in defs.iter_mut().enumerate() {
        let mut any = false;
        for f in d
            .frames
            .iter_mut()
            .filter(|f| !(d.id == sheet && f.id == frame))
        {
            for id in layers {
                f.layers.raw.remove(id);
                let l = f.layers.entry(id.clone()).or_default();
                if l.show != Some(false) {
                    l.show = Some(false);
                    any = true;
                }
            }
        }
        if any {
            changed.push(i);
        }
    }
    mark_edited(defs, &changed);
    Ok(())
}

/// "Remove viewport overrides": drops every override (VP Show and VP look) of `layers` (ids as text; empty: every
/// layer) and the trip overrides on those layers (`<trip>|<layer>`; with every layer, the frame's whole trip map) in
/// frame `at` (`(sheet, frame)`: "here"), or in every frame of every sheet in `defs` when `at` is `None`
/// ("everywhere": all the cave's sheets, Nathan 2026-12-23). Convert older frames first ([`convert_hidden`]). A real
/// change marks a generated sheet as changed by hand. A layer key that is not an id is refused, and a refusal
/// changes nothing.
pub fn remove_overrides(
    defs: &mut [SheetDef],
    at: Option<(&str, &str)>,
    layers: &[String],
) -> Result<(), SheetError> {
    for k in layers {
        check_layer_key(k)?;
    }
    if let Some((sheet, frame)) = at
        && !defs
            .iter()
            .any(|d| d.id == sheet && d.frames.iter().any(|f| f.id == frame))
    {
        return Err(SheetError::NoFrame);
    }
    let mut changed = Vec::new();
    for (i, d) in defs.iter_mut().enumerate() {
        let mut any = false;
        for f in d
            .frames
            .iter_mut()
            .filter(|f| at.is_none_or(|(s, fr)| d.id == s && f.id == fr))
        {
            if layers.is_empty() {
                any |= f.layers.drop_all();
                any |= f.trips.drop_all();
            } else {
                any |= f.layers.drop_where(|k| layers.iter().any(|l| l == k));
                any |= f.trips.drop_where(|k| {
                    k.split_once('|')
                        .is_some_and(|(_, l)| layers.iter().any(|x| x == l))
                });
            }
        }
        if any {
            changed.push(i);
        }
    }
    mark_edited(defs, &changed);
    Ok(())
}

/// The furniture a sheet may have.
pub const PIECE_KINDS: [&str; 5] = ["title", "bar", "key", "legend", "north"];

/// Puts the piece `kind` on `def` (at its packed place) or takes it off. Nothing when it is already so; a change
/// marks a generated sheet as changed by hand. An unknown kind is refused.
pub fn set_piece(def: &mut SheetDef, kind: &str, on: bool) -> Result<(), SheetError> {
    if !PIECE_KINDS.contains(&kind) {
        return Err(SheetError::UnknownPiece);
    }
    let has = def.pieces.iter().any(|p| p.kind == kind);
    if has == on {
        return Ok(());
    }
    if on {
        def.pieces.push(PieceDef {
            kind: kind.to_string(),
            frame: String::new(),
            at: None,
            extra: Default::default(),
        });
    } else {
        def.pieces.retain(|p| p.kind != kind);
    }
    if let Some(a) = def.auto.as_mut() {
        a.edited = true;
    }
    Ok(())
}

/// One change to a sheet; `None` leaves that setting as it is.
#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct SheetEdit {
    /// The name people see (and the title block's Sheet line).
    pub name: Option<String>,
    /// A paper's name from [`papers`].
    pub paper: Option<String>,
    /// Portrait.
    pub turned: Option<bool>,
}

/// Changes a sheet's name, paper or way up. A name must be given and no other sheet of `others` may have it
/// (ignoring case and spaces at the ends); a new paper or way up refits the frames ([`repaper`]). A real
/// change marks a generated sheet as changed by hand.
pub fn edit_sheet(
    def: &mut SheetDef,
    others: &[SheetDef],
    e: &SheetEdit,
) -> Result<(), SheetError> {
    if let Some(n) = &e.name {
        let n = n.trim();
        if n.is_empty() {
            return Err(SheetError::EmptyName);
        }
        if others
            .iter()
            .any(|o| o.id != def.id && o.name.trim().eq_ignore_ascii_case(n))
        {
            return Err(SheetError::NameTaken(n.to_string()));
        }
    }
    if let Some(p) = &e.paper
        && !papers().iter().any(|x| x.name == p)
    {
        return Err(SheetError::UnknownPaper);
    }
    let before = def.clone();
    if let Some(n) = &e.name {
        def.name = n.trim().to_string();
    }
    if let Some(p) = &e.paper {
        def.paper = p.clone();
    }
    if let Some(t) = e.turned {
        def.turned = t;
    }
    if def.paper != before.paper || def.turned != before.turned {
        repaper(&before, def);
    }
    if *def != before
        && let Some(a) = def.auto.as_mut()
    {
        a.edited = true;
    }
    Ok(())
}

/// How near each edge of a frame must be to the old usable box for the frame to count as filling it, inches.
const FILLS_TOLERANCE: f64 = 0.05;

/// After a sheet's paper or way up changed (`before` is the sheet as it was): the main frame (the first, when
/// it is not a section cell) and any frame that filled the old usable box (each edge within [`FILLS_TOLERANCE`])
/// fill the new one; any other keeps its size in inches unless it is bigger than the new usable box, when it shrinks
/// to that box about its own middle, and is then moved back inside the margin. No frame's map centre or scale
/// changes. Furniture a person moved stays where it was put.
pub fn repaper(before: &SheetDef, def: &mut SheetDef) {
    let old = default_rect(before);
    let Some(new) = default_rect(def) else {
        return;
    };
    let Some((w, h)) = paper_size(def) else {
        return;
    };
    let m = MARGIN_INCHES;
    let (uw, uh) = (new[2] - new[0], new[3] - new[1]);
    for (n, f) in def.frames.iter_mut().enumerate() {
        let fills = old.is_some_and(|o| {
            o.iter()
                .zip(f.rect)
                .all(|(a, b)| (a - b).abs() <= FILLS_TOLERANCE)
        });
        if (n == 0 && !is_section(f)) || fills {
            f.rect = new;
            continue;
        }
        let (mut fw, mut fh) = (f.rect[2] - f.rect[0], f.rect[3] - f.rect[1]);
        let mid = [(f.rect[0] + f.rect[2]) / 2.0, (f.rect[1] + f.rect[3]) / 2.0];
        let mut x0 = f.rect[0];
        let mut y0 = f.rect[1];
        if fw > uw {
            fw = uw;
            x0 = mid[0] - fw / 2.0;
        }
        if fh > uh {
            fh = uh;
            y0 = mid[1] - fh / 2.0;
        }
        let x0 = x0.min(w - m - fw).max(m);
        let y0 = y0.min(h - m - fh).max(m);
        f.rect = [x0, y0, x0 + fw, y0 + fh];
    }
}

/// Takes frames off a sheet, never its last one. A generated sheet is then kept when its grid is laid out again.
pub fn remove_frames(def: &mut SheetDef, ids: &[String]) -> Result<(), SheetError> {
    if !def.frames.iter().any(|f| ids.contains(&f.id)) {
        return Err(SheetError::NoFrame);
    }
    if def.frames.iter().all(|f| ids.contains(&f.id)) {
        return Err(SheetError::LastFrame);
    }
    def.frames.retain(|f| !ids.contains(&f.id));
    if let Some(a) = def.auto.as_mut() {
        a.edited = true;
    }
    Ok(())
}

/// Types one title block field (`Some` words: the person's, never overwritten by the notebook) or clears it
/// (`None` or empty: a linked field follows the notebook again, any other is empty). The Sheet line is refused: it is
/// the sheet's name.
pub fn set_title(values: &mut Values, field: &str, text: Option<&str>) -> Result<(), SheetError> {
    let f = title::field(field)
        .filter(|f| f.id != "sheetNumber")
        .ok_or(SheetError::UnknownField)?;
    match text.map(str::trim).filter(|t| !t.is_empty()) {
        Some(t) => title::edit(values, f.id, t),
        None if f.linked => title::relink(values, f.id),
        None => {
            values.remove(f.id);
        }
    }
    Ok(())
}

/// Types or clears one title block field of one sheet ([`set_title`]); a real change marks a generated sheet as
/// changed by hand, so laying its grid out again keeps it.
pub fn set_sheet_title(
    def: &mut SheetDef,
    field: &str,
    text: Option<&str>,
) -> Result<(), SheetError> {
    let before = def.values.clone();
    set_title(&mut def.values, field, text)?;
    if def.values != before
        && let Some(a) = def.auto.as_mut()
    {
        a.edited = true;
    }
    Ok(())
}

/// Draws a sheet: where each viewframe sits and the shapes of everything that is not the map.
pub fn render(def: &SheetDef, ctx: &Context) -> Option<Rendered> {
    let (w, h) = paper_size(def)?;
    let m = MARGIN_INCHES;
    let values = effective_values(def, &ctx.filled);
    let (name, lines) = title_words(&values);
    let words = Title {
        name: &name,
        lines: &lines,
    };
    let packed = pack(def, w, &words, ctx);
    let mut warnings = Vec::new();
    let mut shapes = vec![Shape::Rect {
        a: [m, m],
        b: [w - m, h - m],
    }];
    let frames: Vec<Placed> = def
        .frames
        .iter()
        .map(|f| Placed {
            id: f.id.clone(),
            rect: f.rect,
            clip: f.clip.clone(),
            center: f.center,
            k: FT_PER_M / f.feet_per_inch,
            twist: f.twist,
            hidden: f.hidden.clone(),
            label: f.label.clone(),
            shows: f.shows.clone(),
            layers: f.layers.map.clone(),
            hide: Vec::new(),
            drop: Vec::new(),
        })
        .collect();
    for d in &def.pieces {
        let Some(mut piece) = packed
            .pieces
            .iter()
            .find(|p| p.kind == d.kind.as_str())
            .cloned()
        else {
            continue;
        };
        if let Some(at) = d.at {
            piece.x = at[0] - m;
            piece.y = at[1] - m;
        }
        let frame = def
            .frames
            .iter()
            .find(|f| f.id == d.frame)
            .or_else(|| def.frames.first());
        let fpi = frame.map_or(50.0, |f| f.feet_per_inch);
        let north = North {
            twist: frame.map_or(0.0, |f| f.twist),
            declination: ctx.declination,
        };
        let (x, y) = (m + piece.x, m + piece.y);
        let pad = 0.05;
        shapes.push(Shape::Back {
            a: [x - pad, y - pad],
            b: [x + piece.w + pad, y + piece.h + pad],
        });
        piece_shapes(&mut shapes, &piece, [m, m], &words, fpi, &north, &ctx.page);
        if x < m - 1e-9 || y < m - 1e-9 || x + piece.w > w - m + 1e-9 || y + piece.h > h - m + 1e-9
        {
            warnings.push(format!("The {} runs past the margin.", d.kind));
        }
    }
    // A map grid's sheets name their tile in the corner so neighbours can be matched up; a section
    // grid has no neighbours to match, so it carries no corner name.
    if let Some(a) = &def.auto
        && !def.frames.iter().all(is_section)
    {
        corner_and_matches(&mut shapes, def, a, w, h);
    }
    for f in &def.frames {
        let hides = |k: &str| f.hidden.iter().any(|h| h == k);
        if is_section(f) {
            if !hides("border") {
                shapes.push(Shape::Rect {
                    a: [f.rect[0] - CELL_PAD, f.rect[1] - CELL_PAD - CELL_LABEL],
                    b: [f.rect[2] + CELL_PAD, f.rect[3] + CELL_PAD],
                });
            }
            if !hides("label") && !f.label.is_empty() {
                // Shrink a long label to the cell's inner width, but never below the small text.
                let inner = f.rect[2] - f.rect[0] + 2.0 * CELL_PAD - 0.04;
                let mut h = TEXT.body;
                if text_len(&f.label, h) > inner {
                    h = (inner / (f.label.chars().count() as f64 * CHAR_WIDTH)).max(TEXT.small);
                }
                let len = text_len(&f.label, h);
                shapes.push(Shape::Text {
                    at: [
                        (f.rect[0] + f.rect[2]) / 2.0 - len / 2.0,
                        f.rect[1] - CELL_PAD - CELL_LABEL + 0.05,
                    ],
                    h,
                    s: f.label.clone(),
                });
            }
        } else if !f.label.is_empty() {
            let s = f.label.to_uppercase();
            shapes.push(Shape::Text {
                at: label_origin(
                    f.rect,
                    &f.label_at,
                    text_len(&s, TEXT.heading),
                    TEXT.heading,
                ),
                h: TEXT.heading,
                s,
            });
        }
    }
    Some(Rendered {
        w,
        h,
        frames,
        shapes,
        warnings,
    })
}

fn text_len(s: &str, h: f64) -> f64 {
    s.chars().count() as f64 * h * CHAR_WIDTH
}

/// "SHEET A1" in the corner and a dashed match line with its caption along every edge that has a neighbour.
fn corner_and_matches(out: &mut Vec<Shape>, def: &SheetDef, a: &Auto, w: f64, h: f64) {
    let m = MARGIN_INCHES;
    if def.frames.is_empty() {
        return;
    }
    let corner = format!("SHEET {}", def.name.to_uppercase());
    let back = text_len(&corner, TEXT.heading) + 0.2;
    out.push(Shape::Back {
        a: [w - m - back - 0.05, h - m - TEXT.heading - 0.2],
        b: [w - m - 0.05, h - m - 0.05],
    });
    out.push(Shape::Text {
        at: [w - m - back + 0.05, h - m - 0.15 - TEXT.heading * 0.7],
        h: TEXT.heading,
        s: corner,
    });
    let r = def.frames[0].rect;
    let half = a.overlap_in / 2.0;
    let t = TEXT.small;
    for e in &a.matches {
        let text = tile::match_text(&e.to);
        let len = text_len(&text, t);
        match e.edge.as_str() {
            "E" => {
                let x = r[2] - half;
                out.push(Shape::Dash {
                    a: [x, r[1]],
                    b: [x, r[3]],
                });
                out.push(Shape::Turned {
                    at: [x - 0.06, (r[1] + r[3]) / 2.0 - len / 2.0],
                    h: t,
                    s: text,
                    deg: 90.0,
                });
            }
            "W" => {
                let x = r[0] + half;
                out.push(Shape::Dash {
                    a: [x, r[1]],
                    b: [x, r[3]],
                });
                out.push(Shape::Turned {
                    at: [x + 0.06 + t, (r[1] + r[3]) / 2.0 - len / 2.0],
                    h: t,
                    s: text,
                    deg: 90.0,
                });
            }
            "N" => {
                let y = r[3] - half;
                out.push(Shape::Dash {
                    a: [r[0], y],
                    b: [r[2], y],
                });
                out.push(Shape::Text {
                    at: [(r[0] + r[2]) / 2.0 - len / 2.0, y - 0.06 - t],
                    h: t,
                    s: text,
                });
            }
            _ => {
                let y = r[1] + half;
                out.push(Shape::Dash {
                    a: [r[0], y],
                    b: [r[2], y],
                });
                out.push(Shape::Text {
                    at: [(r[0] + r[2]) / 2.0 - len / 2.0, y + 0.06],
                    h: t,
                    s: text,
                });
            }
        }
    }
}

/// What to generate.
#[derive(Clone, Debug)]
pub struct Gen<'a> {
    /// The grid ([`tile::layout`], in metres, with the scale in metres per inch).
    pub layout: &'a Layout,
    /// A paper's name from [`papers`].
    pub paper: &'a str,
    /// Feet of cave per inch of paper.
    pub feet_per_inch: f64,
    /// The set these sheets belong to.
    pub group: &'a str,
    /// The words of the title block (kept by every sheet; only the first prints it).
    pub values: &'a Values,
    /// A scale bar on every sheet.
    pub bar: bool,
    /// A north arrow on every sheet.
    pub north: bool,
    /// A key to the passage fill on every sheet.
    pub key: bool,
    /// A title block on the first sheet.
    pub title: bool,
}

/// The id of a generated sheet.
pub fn generated_id(group: &str, tile: &str) -> String {
    format!("{group}-{}", tile.to_lowercase())
}

/// One sheet per tile of the grid, each with a viewframe over its map, a scale bar and a north arrow, the
/// first with the title block, and match lines to the neighbours.
pub fn generate(g: &Gen) -> Vec<SheetDef> {
    let m = MARGIN_INCHES;
    let tiled = g.layout.tiled;
    let overlap_in = if g.layout.overlap > 0.0 && g.layout.tiles.len() > 1 {
        // the layout's overlap is in model units; the paper is at a known scale
        g.layout.overlap / (g.feet_per_inch * crate::M_PER_FT)
    } else {
        0.0
    };
    let Some(paper) = papers().into_iter().find(|p| p.name == g.paper) else {
        return Vec::new();
    };
    let (pw, ph) = if g.layout.turned {
        (paper.h, paper.w)
    } else {
        (paper.w, paper.h)
    };
    g.layout
        .tiles
        .iter()
        .map(|t| {
            let mut pieces = Vec::new();
            if g.title && t.title {
                pieces.push(PieceDef {
                    kind: "title".into(),
                    frame: String::new(),
                    at: None,
                    extra: Default::default(),
                });
            }
            for (on, k) in [(g.bar, "bar"), (g.key, "key"), (g.north, "north")] {
                if on {
                    pieces.push(PieceDef {
                        kind: k.into(),
                        frame: String::new(),
                        at: None,
                        extra: Default::default(),
                    });
                }
            }
            let name = if tiled {
                t.id.clone()
            } else {
                "Plan".to_string()
            };
            let c = t.map.centre();
            SheetDef {
                id: generated_id(g.group, &t.id),
                name,
                paper: g.paper.to_string(),
                turned: g.layout.turned,
                frames: vec![Viewframe {
                    id: "main".into(),
                    rect: [m, m, pw - m, ph - m],
                    center: c,
                    feet_per_inch: g.feet_per_inch,
                    twist: 0.0,
                    locked: false,
                    hidden: Vec::new(),
                    layers: Default::default(),
                    trips: Default::default(),
                    clip: Vec::new(),
                    label: String::new(),
                    label_at: String::new(),
                    shows: String::new(),
                    extra: Default::default(),
                }],
                pieces,
                values: g.values.clone(),
                band: false,
                auto: Some(Auto {
                    group: g.group.to_string(),
                    tile: t.id.clone(),
                    edited: false,
                    overlap_in,
                    matches: t
                        .matches
                        .iter()
                        .map(|e| MatchEdge {
                            edge: e.edge.to_string(),
                            to: e.to.clone(),
                            extra: Default::default(),
                        })
                        .collect(),
                    extra: Default::default(),
                }),
                extra: Default::default(),
            }
        })
        .collect()
}

/// A section to lay on a grid: the station, its label and how far its drawing reaches from the
/// station, `[left, right, up, down]` metres (all positive).
#[derive(Clone, Debug, PartialEq)]
pub struct SectionBox {
    /// The station's id as text.
    pub station: String,
    /// The station's label.
    pub label: String,
    /// `[left, right, up, down]` metres.
    pub extent: [f64; 4],
}

/// What to lay out as a grid of sections.
#[derive(Clone, Debug)]
pub struct SectionGen<'a> {
    /// The sections, in the order they go on the paper.
    pub sections: &'a [SectionBox],
    /// A paper's name from [`papers`].
    pub paper: &'a str,
    /// The paper is turned (portrait).
    pub turned: bool,
    /// Feet of cave per inch of paper, shared by every cell.
    pub feet_per_inch: f64,
    /// The set these sheets belong to.
    pub group: &'a str,
    /// The words of the title block.
    pub values: &'a Values,
    /// Cell extras switched off on every frame (`label`, `mark`, `lrud`, `border`).
    pub hidden: &'a [String],
    /// A title block on the first sheet.
    pub title: bool,
    /// What the notebook fills into the title block (cave name, length, depth...), so the
    /// furniture is laid out as it will be drawn.
    pub filled: &'a BTreeMap<String, String>,
    /// Sheet numbers already taken by sheets of this grid a person changed by hand (kept as they
    /// are), so new sheets do not reuse them.
    pub skip: &'a [usize],
}

/// The narrowest a cell is made, inches, so a tiny section still has room for its label.
pub const CELL_MIN_W: f64 = 0.6;

/// Room left round a section's reach inside its frame, inches, so the width of its lines is not cut.
pub const CELL_EDGE: f64 = 0.06;

/// A section's cell size in inches `(w, h)` at a scale: its own reach, padding and label line, and at
/// least as wide as its label at the smallest text size.
pub fn section_cell(section: &SectionBox, feet_per_inch: f64) -> (f64, f64) {
    let k = FT_PER_M / feet_per_inch;
    let [l, r, u, d] = section.extent.map(|v| v.max(0.05));
    let edge = 2.0 * (CELL_PAD + CELL_EDGE);
    // never narrower than the label at its smallest (render shrinks it to fit, down to small text)
    let label = text_len(&section.label, TEXT.small) + 0.04;
    (
        ((l + r) * k + edge).max(CELL_MIN_W).max(label),
        (u + d) * k + edge + CELL_LABEL,
    )
}

/// A section grid sheet's name: "Sections 3" for the first grid, "Sections 2.3" for sheet 3 of the
/// grid whose group ends in `-2`, so two grids in one cave never share sheet names.
pub fn section_sheet_name(group: &str, n: usize) -> String {
    match group
        .rsplit_once('-')
        .and_then(|(_, k)| k.parse::<u32>().ok())
    {
        Some(k) if k > 1 => format!("Sections {k}.{n}"),
        _ => format!("Sections {n}"),
    }
}

fn section_sheet(g: &SectionGen, n: usize) -> SheetDef {
    let mut pieces = Vec::new();
    if g.title && n == 1 {
        pieces.push(PieceDef {
            kind: "title".into(),
            frame: String::new(),
            at: None,
            extra: Default::default(),
        });
    }
    pieces.push(PieceDef {
        kind: "bar".into(),
        frame: String::new(),
        at: None,
        extra: Default::default(),
    });
    let tile = format!("S{n}");
    SheetDef {
        id: generated_id(g.group, &tile),
        name: section_sheet_name(g.group, n),
        paper: g.paper.to_string(),
        turned: g.turned,
        frames: Vec::new(),
        pieces,
        values: g.values.clone(),
        band: false,
        auto: Some(Auto {
            group: g.group.to_string(),
            tile,
            edited: false,
            overlap_in: 0.0,
            matches: Vec::new(),
            extra: Default::default(),
        }),
        extra: Default::default(),
    }
}

/// The usable box of a sheet (paper less margins), inches.
fn usable(def: &SheetDef) -> Option<[f64; 4]> {
    default_rect(def)
}

/// The frame of one section whose cell has its lower left corner at `(x0, y0)`.
fn section_frame(g: &SectionGen, s: &SectionBox, x0: f64, y0: f64) -> Viewframe {
    let (cw, ch) = section_cell(s, g.feet_per_inch);
    let [l, r, u, d] = s.extent.map(|v| v.max(0.05));
    Viewframe {
        id: format!("s-{}", s.station),
        rect: [
            x0 + CELL_PAD,
            y0 + CELL_LABEL + CELL_PAD,
            x0 + cw - CELL_PAD,
            y0 + ch - CELL_PAD,
        ],
        // the middle of this section's own reach, so it sits centred in its cell
        center: [(r - l) / 2.0, (u - d) / 2.0],
        feet_per_inch: g.feet_per_inch,
        twist: 0.0,
        locked: false,
        hidden: g.hidden.to_vec(),
        layers: Default::default(),
        trips: Default::default(),
        clip: Vec::new(),
        label: s.label.clone(),
        label_at: String::new(),
        shows: format!("section:{}", s.station),
        extra: Default::default(),
    }
}

/// The boxes the furniture of `def` takes on the paper (title block, scale bar, north arrow),
/// `[x0, y0, x1, y1]` inches, where [`render`] puts them.
fn furniture_boxes(def: &SheetDef, filled: &BTreeMap<String, String>) -> Vec<[f64; 4]> {
    furniture_boxes_in(
        def,
        &Context {
            filled: filled.clone(),
            ..Context::default()
        },
    )
}

/// The boxes the furniture of `def` takes on the paper, `[x0, y0, x1, y1]` inches, where [`render`] puts them with
/// `ctx` (its page look and legend size count).
pub fn furniture_boxes_in(def: &SheetDef, ctx: &Context) -> Vec<[f64; 4]> {
    let Some((w, _)) = paper_size(def) else {
        return Vec::new();
    };
    let values = effective_values(def, &ctx.filled);
    let (name, lines) = title_words(&values);
    let words = Title {
        name: &name,
        lines: &lines,
    };
    let m = MARGIN_INCHES;
    let packed = pack(def, w, &words, ctx);
    def.pieces
        .iter()
        .filter_map(|d| {
            let p = packed.pieces.iter().find(|p| p.kind == d.kind.as_str())?;
            let [x, y] = d.at.unwrap_or([m + p.x, m + p.y]);
            Some([x, y, x + p.w, y + p.h])
        })
        .collect()
}

/// Sheets holding every section at one scale, each in a cell sized to its own drawing. Cells go
/// left to right in rows from the top, a row as tall as its tallest cell with every label on one
/// line at the bottom. A row may reach down beside the title block and scale bar wherever they leave
/// room; a cell that would land on them moves right past them. A row that does not fit starts the
/// next sheet. The first sheet has the title block, every one a scale bar.
pub fn generate_sections(g: &SectionGen) -> Vec<SheetDef> {
    if g.sections.is_empty() || !g.feet_per_inch.is_finite() || g.feet_per_inch <= 0.0 {
        return Vec::new();
    }
    let mut out = Vec::new();
    let mut rest = g.sections;
    let mut n = 0;
    while !rest.is_empty() {
        n += 1;
        while g.skip.contains(&n) {
            n += 1;
        }
        let mut def = section_sheet(g, n);
        let Some((pw, ph)) = paper_size(&def) else {
            return out;
        };
        let m = MARGIN_INCHES;
        let area = [m, m, pw - m, ph - m];
        let blocks: Vec<[f64; 4]> = furniture_boxes(&def, g.filled)
            .into_iter()
            .map(|b| [b[0] - CELL_GAP, b[1], b[2] + CELL_GAP, b[3] + CELL_GAP])
            .collect();
        // the furniture under the span [x0, x1]: the highest top, or the margin
        let floor = |x0: f64, x1: f64| {
            blocks
                .iter()
                .filter(|b| b[0] < x1 - 1e-9 && b[2] > x0 + 1e-9)
                .map(|b| b[3])
                .fold(area[1], f64::max)
        };
        // where a cell `cw` wide with its bottom at `bottom` first fits from `x` rightwards
        let fit_at = |mut x: f64, cw: f64, bottom: f64| {
            while x + cw <= area[2] + 1e-9 {
                let under: Vec<&[f64; 4]> = blocks
                    .iter()
                    .filter(|b| b[0] < x + cw - 1e-9 && b[2] > x + 1e-9 && b[3] > bottom + 1e-9)
                    .collect();
                if under.is_empty() {
                    return Some(x);
                }
                x = under.iter().map(|b| b[2]).fold(x, f64::max);
            }
            None
        };
        let mut top = area[3];
        let mut used = 0;
        loop {
            let mut x = area[0];
            let mut row_h: f64 = 0.0;
            let mut row: Vec<(&SectionBox, f64, f64)> = Vec::new();
            for s in &rest[used..] {
                let (cw, ch) = section_cell(s, g.feet_per_inch);
                let h = row_h.max(ch);
                let bottom = top - h;
                if bottom < area[1] - 1e-9 {
                    break;
                }
                if row
                    .iter()
                    .any(|(_, x0, w)| floor(*x0, x0 + w) > bottom + 1e-9)
                {
                    break;
                }
                let Some(at) = fit_at(x, cw, bottom) else {
                    break;
                };
                row.push((s, at, cw));
                x = at + cw + CELL_GAP;
                row_h = h;
            }
            if row.is_empty() {
                if used > 0 {
                    break;
                }
                // a cell too big for an empty sheet still goes on it, at the top left
                row.push((&rest[0], area[0], 0.0));
                row_h = section_cell(&rest[0], g.feet_per_inch).1;
            }
            let bottom = top - row_h;
            for (s, x0, _) in &row {
                def.frames.push(section_frame(g, s, *x0, bottom));
            }
            used += row.len();
            top = bottom - CELL_GAP;
            if used == rest.len() {
                break;
            }
        }
        rest = &rest[used..];
        out.push(def);
    }
    out
}

/// The most detailed plot scale (of the metric or imperial kind) at which every section's cell fits
/// the first sheet's usable box and the three widest cells fit side by side; the coarsest of that
/// kind if none does.
pub fn best_section_scale(
    sections: &[SectionBox],
    paper: &str,
    turned: bool,
    metric: bool,
    title: bool,
    values: &Values,
    filled: &BTreeMap<String, String>,
) -> f64 {
    let mut rows: Vec<f64> = crate::scales()
        .into_iter()
        .filter(|s| s.metric == metric)
        .map(|s| s.feet_per_inch)
        .collect();
    rows.sort_by(f64::total_cmp);
    let probe = section_sheet(
        &SectionGen {
            sections,
            paper,
            turned,
            feet_per_inch: 1.0,
            group: "probe",
            values,
            hidden: &[],
            title,
            filled,
            skip: &[],
        },
        1,
    );
    let Some(area) = usable(&probe) else {
        return rows.last().copied().unwrap_or(50.0);
    };
    for fpi in &rows {
        let cells: Vec<(f64, f64)> = sections.iter().map(|s| section_cell(s, *fpi)).collect();
        let mut widths: Vec<f64> = cells.iter().map(|c| c.0).collect();
        widths.sort_by(|a, b| b.total_cmp(a));
        let three: f64 = widths.iter().take(3).sum::<f64>()
            + CELL_GAP * (widths.len().min(3).saturating_sub(1)) as f64;
        if cells.iter().all(|c| c.1 <= area[3] - area[1] + 1e-9)
            && three <= area[2] - area[0] + 1e-9
        {
            return *fpi;
        }
    }
    rows.last().copied().unwrap_or(50.0)
}

/// True when some section's cell is bigger than the usable box of `def` at the scale.
pub fn section_too_big(def: &SheetDef, sections: &[SectionBox], feet_per_inch: f64) -> bool {
    usable(def).is_some_and(|r| {
        sections.iter().any(|s| {
            let (cw, ch) = section_cell(s, feet_per_inch);
            cw > r[2] - r[0] + 1e-9 || ch > r[3] - r[1] + 1e-9
        })
    })
}

/// A change to the stored sheets.
#[derive(Clone, Debug, PartialEq)]
pub enum Change {
    /// Write this sheet.
    Put(Box<SheetDef>),
    /// Delete the sheet with this id.
    Remove(String),
}

/// Brings the stored sheets of one group up to date with a fresh generation: a sheet a person has edited
/// is left alone (and reported), the rest are rewritten, and generated sheets the grid no longer has go.
pub fn merge(
    existing: &[SheetDef],
    generated: Vec<SheetDef>,
    group: &str,
) -> (Vec<Change>, Vec<String>) {
    let mut changes = Vec::new();
    let mut kept = Vec::new();
    let ids: Vec<&str> = generated.iter().map(|s| s.id.as_str()).collect();
    for e in existing {
        let Some(a) = &e.auto else { continue };
        if a.group == group && !ids.contains(&e.id.as_str()) {
            if a.edited {
                kept.push(e.id.clone());
            } else {
                changes.push(Change::Remove(e.id.clone()));
            }
        }
    }
    for mut s in generated {
        match existing.iter().find(|e| e.id == s.id) {
            Some(e) if e.auto.as_ref().is_some_and(|a| a.edited) => kept.push(e.id.clone()),
            Some(e) => {
                carry_extra(e, &mut s);
                if *e != s {
                    changes.push(Change::Put(Box::new(s)));
                }
            }
            None => changes.push(Change::Put(Box::new(s))),
        }
    }
    (changes, kept)
}

/// A regenerated sheet keeps the keys a newer version wrote on the sheet it replaces: on the sheet, its frames (by
/// id), its furniture (by kind), its grid record and that record's match edges (by edge).
fn carry_extra(from: &SheetDef, to: &mut SheetDef) {
    to.extra = from.extra.clone();
    for f in &mut to.frames {
        if let Some(o) = from.frames.iter().find(|o| o.id == f.id) {
            f.extra = o.extra.clone();
        }
    }
    for p in &mut to.pieces {
        if let Some(o) = from.pieces.iter().find(|o| o.kind == p.kind) {
            p.extra = o.extra.clone();
        }
    }
    if let (Some(fa), Some(ta)) = (&from.auto, &mut to.auto) {
        ta.extra = fa.extra.clone();
        for m in &mut ta.matches {
            if let Some(o) = fa.matches.iter().find(|o| o.edge == m.edge) {
                m.extra = o.extra.clone();
            }
        }
    }
}

/// A new sheet with one viewframe over the whole box, the way a person adds one by hand.
pub fn blank(
    id: &str,
    name: &str,
    paper: &str,
    turned: bool,
    center: [f64; 2],
    feet_per_inch: f64,
) -> Option<SheetDef> {
    let mut def = SheetDef {
        id: id.to_string(),
        name: name.to_string(),
        paper: paper.to_string(),
        turned,
        frames: Vec::new(),
        pieces: ["title", "bar", "north"]
            .iter()
            .map(|k| PieceDef {
                kind: (*k).into(),
                frame: String::new(),
                at: None,
                extra: Default::default(),
            })
            .collect(),
        values: Values::new(),
        band: false,
        auto: None,
        extra: Default::default(),
    };
    let rect = default_rect(&def)?;
    def.frames.push(Viewframe {
        id: "main".into(),
        rect,
        center,
        feet_per_inch,
        twist: 0.0,
        locked: false,
        hidden: Vec::new(),
        layers: Default::default(),
        trips: Default::default(),
        clip: Vec::new(),
        label: String::new(),
        label_at: String::new(),
        shows: String::new(),
        extra: Default::default(),
    });
    Some(def)
}

/// The grid step [`largest_free_rect`] looks at the paper in, inches.
pub const FREE_STEP: f64 = 0.125;
/// Room kept between a new frame and what is already on the paper, inches.
pub const FREE_GAP: f64 = 0.1;
/// The smallest free box a new profile frame goes in, inches (`w`, `h`); smaller and it goes in the lower right
/// quarter instead.
pub const PROFILE_MIN: (f64, f64) = (1.5, 0.75);

/// True when a frame is the page's background: a plan frame covering at least 90% of the margin box, which other
/// frames and the furniture sit over.
fn is_background(f: &Viewframe, area: [f64; 4]) -> bool {
    let a = |r: [f64; 4]| (r[2] - r[0]).max(0.0) * (r[3] - r[1]).max(0.0);
    let r = f.rect;
    let inter = [
        r[0].max(area[0]),
        r[1].max(area[1]),
        r[2].min(area[2]),
        r[3].min(area[3]),
    ];
    is_plan(f) && a(inter) >= 0.9 * a(area)
}

/// The paper a frame takes, inches: its box, and for a section cell its padding and label line too.
fn frame_box(f: &Viewframe) -> [f64; 4] {
    if is_section(f) {
        [
            f.rect[0] - CELL_PAD,
            f.rect[1] - CELL_PAD - CELL_LABEL,
            f.rect[2] + CELL_PAD,
            f.rect[3] + CELL_PAD,
        ]
    } else {
        f.rect
    }
}

/// The boxes on `def` a new frame keeps clear of: every frame but the background ones, then `blocked`.
fn taken_boxes(def: &SheetDef, area: [f64; 4], blocked: &[[f64; 4]]) -> Vec<[f64; 4]> {
    def.frames
        .iter()
        .filter(|f| !is_background(f, area))
        .map(frame_box)
        .chain(blocked.iter().copied())
        .collect()
}

/// The largest axis-aligned rectangle of the margin box that no frame (but a background plan frame covering most of
/// the page) and no box of `blocked` (the packed furniture, where the map is drawn: what the caller knows) covers,
/// keeping [`FREE_GAP`] from each; `[x1, y1, x2, y2]` inches on a [`FREE_STEP`] grid. `None` for an unknown paper or
/// a page with no free cell. Ties go to the lowest, then leftmost.
pub fn largest_free_rect(def: &SheetDef, blocked: &[[f64; 4]]) -> Option<[f64; 4]> {
    let area = default_rect(def)?;
    let boxes: Vec<[f64; 4]> = taken_boxes(def, area, blocked)
        .into_iter()
        .filter(|b| b.iter().all(|v| v.is_finite()))
        .map(|b| {
            [
                b[0] - FREE_GAP,
                b[1] - FREE_GAP,
                b[2] + FREE_GAP,
                b[3] + FREE_GAP,
            ]
        })
        .collect();
    let nx = ((area[2] - area[0]) / FREE_STEP + 1e-9).floor() as usize;
    let ny = ((area[3] - area[1]) / FREE_STEP + 1e-9).floor() as usize;
    if nx == 0 || ny == 0 {
        return None;
    }
    let cell = |i: usize, j: usize| {
        let x0 = area[0] + i as f64 * FREE_STEP;
        let y0 = area[1] + j as f64 * FREE_STEP;
        [x0, y0, x0 + FREE_STEP, y0 + FREE_STEP]
    };
    let mut free = vec![vec![true; nx]; ny];
    for b in &boxes {
        // only the cells the box can reach
        let i0 = (((b[0] - area[0]) / FREE_STEP).floor().max(0.0) as usize).min(nx);
        let i1 = (((b[2] - area[0]) / FREE_STEP).ceil().max(0.0) as usize).min(nx);
        let j0 = (((b[1] - area[1]) / FREE_STEP).floor().max(0.0) as usize).min(ny);
        let j1 = (((b[3] - area[1]) / FREE_STEP).ceil().max(0.0) as usize).min(ny);
        for (j, row) in free.iter_mut().enumerate().take(j1).skip(j0) {
            for (i, f) in row.iter_mut().enumerate().take(i1).skip(i0) {
                let c = cell(i, j);
                if c[0] < b[2] && c[2] > b[0] && c[1] < b[3] && c[3] > b[1] {
                    *f = false;
                }
            }
        }
    }
    // largest rectangle under each row's histogram of free cells running down from it
    let mut heights = vec![0usize; nx];
    let mut best: Option<(usize, [usize; 4])> = None;
    for (j, row) in free.iter().enumerate() {
        for (h, f) in heights.iter_mut().zip(row) {
            *h = if *f { *h + 1 } else { 0 };
        }
        let mut stack: Vec<usize> = Vec::new();
        for i in 0..=nx {
            let cur = if i < nx { heights[i] } else { 0 };
            while let Some(&top) = stack.last() {
                if heights[top] <= cur {
                    break;
                }
                stack.pop();
                let h = heights[top];
                let left = stack.last().map_or(0, |l| l + 1);
                let area_cells = h * (i - left);
                if best.is_none_or(|(a, _)| area_cells > a) {
                    best = Some((area_cells, [left, j + 1 - h, i, j + 1]));
                }
            }
            stack.push(i);
        }
    }
    let (_, [i0, j0, i1, j1]) = best?;
    Some([
        area[0] + i0 as f64 * FREE_STEP,
        area[1] + j0 as f64 * FREE_STEP,
        area[0] + i1 as f64 * FREE_STEP,
        area[1] + j1 as f64 * FREE_STEP,
    ])
}

/// The first plan frame of `def` (the one a profile or inset takes its scale and turn from), else its first frame.
fn main_frame(def: &SheetDef) -> Option<&Viewframe> {
    def.frames
        .iter()
        .find(|f| is_plan(f))
        .or_else(|| def.frames.first())
}

/// The first `<prefix>-N` no frame of `def` has.
fn next_frame_id(def: &SheetDef, prefix: &str) -> String {
    (1..)
        .map(|n| format!("{prefix}-{n}"))
        .find(|id| !def.frames.iter().any(|f| &f.id == id))
        .unwrap_or_default()
}

/// A feet-per-inch held to the frame scale range ([`RATIO_RANGE`]).
fn clamp_fpi(fpi: f64) -> f64 {
    if !fpi.is_finite() || fpi <= 0.0 {
        return 50.0;
    }
    (fpi * 12.0).clamp(RATIO_RANGE.0, RATIO_RANGE.1) / 12.0
}

/// A new frame on `def`, marking a generated sheet as changed by hand.
fn push_frame(def: &mut SheetDef, f: Viewframe) -> String {
    let id = f.id.clone();
    def.frames.push(f);
    if let Some(a) = def.auto.as_mut() {
        a.edited = true;
    }
    id
}

/// Adds a frame showing run `run`'s extended profile (L6): at the main frame's scale, untwisted, its map centre the
/// middle of the run's band `band` (`[min_along, min_up, max_along, max_up]` metres), sized to the band plus padding
/// but no bigger than the largest free rectangle of the page ([`largest_free_rect`] with `blocked`), centred in it;
/// when that is smaller than [`PROFILE_MIN`] it goes in the lower right quarter of the margin box. Labelled
/// [`PROFILE_LABEL`]. A sheet may hold several. Returns the new frame's id.
pub fn add_profile_frame(
    def: &mut SheetDef,
    run: &str,
    band: [f64; 4],
    blocked: &[[f64; 4]],
) -> Result<String, SheetError> {
    let run = run.trim();
    if run.is_empty() {
        return Err(SheetError::NotProfile);
    }
    if band.iter().any(|v| !v.is_finite()) {
        return Err(SheetError::BadNumber);
    }
    let area = default_rect(def).ok_or(SheetError::UnknownPaper)?;
    let fpi = clamp_fpi(main_frame(def).map_or(50.0, |f| f.feet_per_inch));
    let k = FT_PER_M / fpi;
    let pad = 0.4;
    let want_w = ((band[2] - band[0]).abs() * k + pad).max(PROFILE_MIN.0);
    let want_h = ((band[3] - band[1]).abs() * k + pad).max(PROFILE_MIN.1);
    let room = largest_free_rect(def, blocked)
        .filter(|r| r[2] - r[0] >= PROFILE_MIN.0 - 1e-9 && r[3] - r[1] >= PROFILE_MIN.1 - 1e-9)
        .unwrap_or([
            (area[0] + area[2]) / 2.0,
            area[1],
            area[2],
            (area[1] + area[3]) / 2.0,
        ]);
    let (w, h) = (want_w.min(room[2] - room[0]), want_h.min(room[3] - room[1]));
    let mid = [(room[0] + room[2]) / 2.0, (room[1] + room[3]) / 2.0];
    let f = Viewframe {
        id: next_frame_id(def, "profile"),
        rect: [
            mid[0] - w / 2.0,
            mid[1] - h / 2.0,
            mid[0] + w / 2.0,
            mid[1] + h / 2.0,
        ],
        center: [(band[0] + band[2]) / 2.0, (band[1] + band[3]) / 2.0],
        feet_per_inch: fpi,
        twist: 0.0,
        locked: false,
        hidden: Vec::new(),
        layers: Default::default(),
        trips: Default::default(),
        clip: Vec::new(),
        label: PROFILE_LABEL.to_string(),
        label_at: String::new(),
        shows: format!("{PROFILE_SHOWS}{run}"),
        extra: Default::default(),
    };
    Ok(push_frame(def, f))
}

/// The share of the margin box's width an inset frame takes.
pub const INSET_SHARE: f64 = 0.2;

/// Adds a small frame showing the whole cave (L7): [`INSET_SHARE`] of the margin box wide, as tall as the cave's
/// shape asks (between 0.45 and 1 times its width, and no more than a third of the box's height), turned like the
/// main frame and scaled so the cave's plan box `cave` (`[min_e, min_n, max_e, max_n]` metres) fits inside with
/// padding. It goes in the top right corner, or the top left when that one is free and the right is not (frames
/// other than a background one, and `blocked`, count); when both are taken, the one less covered. Labelled
/// [`INSET_LABEL`]. Returns the new frame's id.
pub fn add_inset_frame(
    def: &mut SheetDef,
    cave: [f64; 4],
    blocked: &[[f64; 4]],
) -> Result<String, SheetError> {
    if cave.iter().any(|v| !v.is_finite()) {
        return Err(SheetError::BadNumber);
    }
    let area = default_rect(def).ok_or(SheetError::UnknownPaper)?;
    let twist = main_frame(def).map_or(0.0, |f| f.twist);
    // the cave's box as the turned frame sees it
    let (c, s) = (twist.to_radians().cos(), twist.to_radians().sin());
    let (cw0, ch0) = ((cave[2] - cave[0]).abs(), (cave[3] - cave[1]).abs());
    let cw = (cw0 * c.abs() + ch0 * s.abs()).max(1e-3);
    let ch = (cw0 * s.abs() + ch0 * c.abs()).max(1e-3);
    let (aw, ah) = (area[2] - area[0], area[3] - area[1]);
    let w = aw * INSET_SHARE;
    let h = (w * ch / cw).clamp(w * 0.45, w).min(ah / 3.0);
    let pad = 0.1;
    let k = ((w - 2.0 * pad) / cw).min((h - 2.0 * pad) / ch).max(1e-9);
    let fpi = clamp_fpi(FT_PER_M / k);
    let taken = taken_boxes(def, area, blocked);
    let covered = |r: [f64; 4]| -> f64 {
        taken
            .iter()
            .map(|b| {
                let x = (r[2].min(b[2]) - r[0].max(b[0])).max(0.0);
                let y = (r[3].min(b[3]) - r[1].max(b[1])).max(0.0);
                x * y
            })
            .sum()
    };
    let right = [area[2] - w, area[3] - h, area[2], area[3]];
    let left = [area[0], area[3] - h, area[0] + w, area[3]];
    let rect = if covered(left) + 1e-9 < covered(right) {
        left
    } else {
        right
    };
    let f = Viewframe {
        id: next_frame_id(def, "inset"),
        rect,
        center: [(cave[0] + cave[2]) / 2.0, (cave[1] + cave[3]) / 2.0],
        feet_per_inch: fpi,
        twist,
        locked: false,
        hidden: Vec::new(),
        layers: Default::default(),
        trips: Default::default(),
        clip: Vec::new(),
        label: INSET_LABEL.to_string(),
        label_at: String::new(),
        shows: INSET_SHOWS.to_string(),
        extra: Default::default(),
    };
    Ok(push_frame(def, f))
}

/// The scale bar's printed length in inches for a viewframe (what its drawn blocks add up to).
pub fn bar_inches(feet_per_inch: f64) -> f64 {
    let b = bar_for(feet_per_inch);
    b.per_block_feet / feet_per_inch * f64::from(b.blocks)
}

/// Is a piece's box (as packed or moved) within the margin? Used by tests and the editor.
pub fn piece_fits(p: &Piece, paper_w: f64, paper_h: f64) -> bool {
    let m = MARGIN_INCHES;
    m + p.x >= m - 1e-9
        && m + p.y >= m - 1e-9
        && m + p.x + p.w <= paper_w - m + 1e-9
        && m + p.y + p.h <= paper_h - m + 1e-9
}
