//! Placing a scan under the map: a few spots on the scan matched to the stations they are, and the
//! fit that follows from them. Only the matches are stored (a scan's spots and the station each one
//! is), so a placed scan moves with the survey when it is adjusted or revised.

use crate::{ScanError, key, key_checked};
use cave_doc::{Action, Document, Field, Kind, Value};
use cave_id::Id;
use serde::Serialize;
use std::collections::HashMap;

/// How a scan is fitted to its matches.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum FitMode {
    /// Move, turn and resize only: the scan keeps its shape.
    Rigid,
    /// Also stretch and skew across and down to take out a flatbed scanner's distortion (three or
    /// more matches; with two it is the same as rigid).
    Warp,
    /// Rubber-sheet: the scan bends so that every match lands exactly on its station and the
    /// places between follow smoothly (three or more matches not in a line; otherwise it is the same
    /// as warp).
    Rubber,
}

/// What a spot on a scan is matched to.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum Target {
    /// A station: the spot follows it when the survey changes.
    Station {
        /// The station.
        id: Id,
    },
    /// A fixed place in the view (metres in the view's own frame): for a drawing that shows
    /// something no station marks, such as a wall point on a cross section.
    Point {
        /// Across (profile: along the run; section: across the passage).
        x: f64,
        /// Up (elevation, or up the passage).
        y: f64,
    },
}

/// One spot on a scan and what it is. `px`, `py` are pixels from the scan's top left.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct Anchor {
    /// Pixels from the left edge.
    pub px: f64,
    /// Pixels from the top edge.
    pub py: f64,
    /// What the spot is.
    pub target: Target,
    /// For a station: where it was (in the view's frame, as measured, not adjusted) when the match was
    /// made or last kept, so a later change to the survey can be noticed (`drift`). `None` for matches
    /// made before this was kept, and for points.
    pub seen: Option<(f64, f64)>,
}

/// A scan's matches in one view, and how to fit them.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Alignment {
    /// Rigid or warped.
    pub mode: FitMode,
    /// The matches, in the order they were made.
    pub anchors: Vec<Anchor>,
}

/// Where each station is in a view: east and north on the map, along and up on a profile band,
/// across and up on a cross section.
pub type Positions = HashMap<Id, (f64, f64)>;

impl Alignment {
    fn encode(&self) -> String {
        let mode = match self.mode {
            FitMode::Rigid => "rigid",
            FitMode::Warp => "warp",
            FitMode::Rubber => "rubber",
        };
        let mut out = String::from(mode);
        for a in &self.anchors {
            let target = match a.target {
                Target::Station { id } => id.to_string(),
                Target::Point { x, y } => format!("{x}:{y}"),
            };
            out.push_str(&format!(";{},{},{}", a.px, a.py, target));
            if let (Target::Station { .. }, Some((x, y))) = (a.target, a.seen) {
                out.push_str(&format!(",{x}:{y}")); // a fourth field older readers skip
            }
        }
        out
    }

    /// Reads kept matches back; `None` when the text is not a set of matches.
    pub(crate) fn decode(text: &str) -> Option<Alignment> {
        let mut parts = text.split(';');
        let mode = match parts.next()? {
            "rigid" => FitMode::Rigid,
            "warp" => FitMode::Warp,
            "rubber" => FitMode::Rubber,
            _ => return None,
        };
        let finite = |s: &str| s.parse::<f64>().ok().filter(|v| v.is_finite());
        let anchors = parts
            .filter(|p| !p.is_empty())
            .map(|p| {
                let mut f = p.split(',');
                let (px, py, t) = (finite(f.next()?)?, finite(f.next()?)?, f.next()?);
                let seen = f
                    .next()
                    .and_then(|s| s.split_once(':'))
                    .and_then(|(x, y)| Some((finite(x)?, finite(y)?)));
                let target = match t.split_once(':') {
                    Some((x, y)) => Target::Point {
                        x: finite(x)?,
                        y: finite(y)?,
                    },
                    None => Target::Station {
                        id: t.parse().ok()?,
                    },
                };
                Some(Anchor {
                    px,
                    py,
                    target,
                    seen,
                })
            })
            .collect::<Option<Vec<_>>>()?;
        Some(Alignment { mode, anchors })
    }

    /// How a profile has been relaid since the matches were made: what was at `x` is at `sign * x + shift` now, with
    /// `sign` -1 when it was turned round. `None` in any other view, and where the matches do not say.
    fn relaid(&self, view: &str, positions: &Positions) -> Option<(f64, f64)> {
        view.strip_prefix("profile:")?;
        let pairs: Vec<(f64, f64)> = self
            .anchors
            .iter()
            .filter_map(|a| match a.target {
                Target::Station { id } => Some((a.seen?.0, positions.get(&id)?.0)),
                Target::Point { .. } => None,
            })
            .collect();
        if pairs.len() < 2 {
            return None;
        }
        let n = pairs.len() as f64;
        let (p, q) = pairs
            .iter()
            .fold((0.0, 0.0), |(p, q), (a, b)| (p + a / n, q + b / n));
        let same: f64 = pairs.iter().map(|(a, b)| (a - p) * (b - q)).sum();
        let sign = if same < -1e-9 { -1.0 } else { 1.0 };
        Some((sign, q - sign * p))
    }

    /// The positions to read these matches against in `view`: a profile turned round since they were made is read as it
    /// was laid then (a page cannot be fitted to its own mirror image; [`placements`] turns it over afterwards).
    pub fn read_on(&self, view: &str, positions: &Positions) -> Positions {
        match self.relaid(view, positions) {
            Some((sign, _)) if sign < 0.0 => {
                positions.iter().map(|(id, p)| (*id, (-p.0, p.1))).collect()
            }
            _ => positions.clone(),
        }
    }

    /// How far the survey has bent under this scan since its matches were made or last kept: the
    /// largest distance (in the view's units) by which a matched station is off from where its
    /// match-time spot lands once all of them are moved, turned and scaled together. Moving, turning or
    /// scaling the whole survey is no drift; a shot changed between the matches is. `None` with fewer
    /// than three station matches that know where they were (two always fit).
    pub fn drift(&self, positions: &Positions) -> Option<f64> {
        let pairs: Vec<((f64, f64), (f64, f64))> = self
            .anchors
            .iter()
            .filter_map(|a| match a.target {
                Target::Station { id } => Some((a.seen?, *positions.get(&id)?)),
                Target::Point { .. } => None,
            })
            .collect();
        if pairs.len() < 3 {
            return None;
        }
        let n = pairs.len() as f64;
        let (pc, qc) = pairs
            .iter()
            .fold(((0.0, 0.0), (0.0, 0.0)), |(p, q), (a, b)| {
                (
                    (p.0 + a.0 / n, p.1 + a.1 / n),
                    (q.0 + b.0 / n, q.1 + b.1 / n),
                )
            });
        // the similarity q = qc + k (p - pc), with k a complex number (scale and turn), by least squares
        let (mut re, mut im, mut norm) = (0.0, 0.0, 0.0);
        for ((px, py), (qx, qy)) in &pairs {
            let (ux, uy, vx, vy) = (px - pc.0, py - pc.1, qx - qc.0, qy - qc.1);
            re += vx * ux + vy * uy;
            im += vy * ux - vx * uy;
            norm += ux * ux + uy * uy;
        }
        if norm <= 1e-12 {
            return None;
        }
        let (kr, ki) = (re / norm, im / norm);
        pairs
            .iter()
            .map(|((px, py), (qx, qy))| {
                let (ux, uy) = (px - pc.0, py - pc.1);
                let (fx, fy) = (qc.0 + kr * ux - ki * uy, qc.1 + kr * uy + ki * ux);
                (qx - fx).hypot(qy - fy)
            })
            .reduce(f64::max)
    }
}

/// The matches kept for a scan on a trip in a view, or `None` when it has none.
pub fn alignment(doc: &Document, trip: Id, view: &str, path: &str) -> Option<Alignment> {
    let e = doc.entity(trip).filter(|e| e.kind() == Kind::Trip)?;
    Alignment::decode(e.map(Field::TripScanAlign).get(&key(view, path)?)?)
}

/// Writes (or, with `None`, clears) a scan's matches in a view.
pub fn set_alignment(
    doc: &Document,
    trip: Id,
    view: &str,
    path: &str,
    want: Option<Alignment>,
) -> Result<Vec<Action>, ScanError> {
    let k = key_checked(view, path)?;
    let e = doc
        .entity(trip)
        .filter(|e| e.kind() == Kind::Trip)
        .ok_or(ScanError::NoSuchTrip)?;
    let mut map = e.map(Field::TripScanAlign);
    let adding = want.as_ref().is_some_and(|a| !a.anchors.is_empty());
    match want.filter(|a| !a.anchors.is_empty()) {
        Some(a) => {
            let bad = |x: &Anchor| match x.target {
                Target::Station { id } => doc.entity(id).is_none_or(|e| e.kind() != Kind::Station),
                Target::Point { x, y } => !x.is_finite() || !y.is_finite(),
            };
            if a.anchors.iter().any(bad) {
                return Err(ScanError::NoSuchStation);
            }
            map.insert(k, a.encode());
        }
        None => {
            map.remove(&k);
        }
    }
    if map == e.map(Field::TripScanAlign) {
        return Ok(Vec::new());
    }
    let actions = vec![Action::Set {
        id: trip,
        field: Field::TripScanAlign,
        value: Value::Map(map),
    }];
    Ok(if adding {
        crate::with_link(doc, trip, path, actions)
    } else {
        actions
    })
}

/// Adds a match (the spot `px`, `py` on the scan is `target`; `seen`: where a station is now, as measured).
#[allow(clippy::too_many_arguments)]
pub fn add_anchor(
    doc: &Document,
    trip: Id,
    view: &str,
    path: &str,
    px: f64,
    py: f64,
    target: Target,
    seen: Option<(f64, f64)>,
) -> Result<Vec<Action>, ScanError> {
    if !px.is_finite() || !py.is_finite() || px < 0.0 || py < 0.0 {
        return Err(ScanError::BadPath);
    }
    let mut a = alignment(doc, trip, view, path).unwrap_or(Alignment {
        mode: FitMode::Warp,
        anchors: Vec::new(),
    });
    a.anchors.push(Anchor {
        px,
        py,
        target,
        seen,
    });
    set_alignment(doc, trip, view, path, Some(a))
}

/// Keeps a scan's matches as they are against the survey now: each station match remembers where its
/// station is (`positions`, as measured), so `drift` starts again from zero ("the match is still right").
pub fn keep_matches(
    doc: &Document,
    trip: Id,
    view: &str,
    path: &str,
    positions: &Positions,
) -> Result<Vec<Action>, ScanError> {
    let Some(mut a) = alignment(doc, trip, view, path) else {
        return Ok(Vec::new());
    };
    for anchor in &mut a.anchors {
        if let Target::Station { id } = anchor.target {
            anchor.seen = positions.get(&id).copied();
        }
    }
    set_alignment(doc, trip, view, path, Some(a))
}

/// Takes away the match at `index`.
pub fn remove_anchor(
    doc: &Document,
    trip: Id,
    view: &str,
    path: &str,
    index: usize,
) -> Result<Vec<Action>, ScanError> {
    let Some(mut a) = alignment(doc, trip, view, path) else {
        return Ok(Vec::new());
    };
    if index < a.anchors.len() {
        a.anchors.remove(index);
    }
    set_alignment(doc, trip, view, path, Some(a))
}

/// Chooses how the matches are fitted.
pub fn set_mode(
    doc: &Document,
    trip: Id,
    view: &str,
    path: &str,
    mode: FitMode,
) -> Result<Vec<Action>, ScanError> {
    let Some(mut a) = alignment(doc, trip, view, path) else {
        return Ok(Vec::new());
    };
    a.mode = mode;
    set_alignment(doc, trip, view, path, Some(a))
}

/// A fit: `[a, b, c, d, e, f]` taking a pixel (from the top left, y down) to the map:
/// `x = a*px + b*py + c`, `y = d*px + e*py + f`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Fit {
    /// The six numbers.
    pub matrix: [f64; 6],
    /// How far, on average (root mean square, metres), the matched spots land from their stations.
    pub rms: f64,
}

/// A spot on a scan `(px, py)` and the place on the map `(x, y)` it is.
pub type Pair = ((f64, f64), (f64, f64));

/// Fits spots `(px, py)` to the places `(x, y)` they are. Needs two or more spots that are not all
/// the same point. Warp needs three that are not in a line; without them it falls back to rigid.
pub fn fit(pairs: &[Pair], mode: FitMode) -> Option<Fit> {
    if pairs.len() < 2 {
        return None;
    }
    // Work with y up on the scan, as the map is, so a rotation is a rotation and never a reflection.
    let src: Vec<(f64, f64)> = pairs.iter().map(|p| (p.0.0, -p.0.1)).collect();
    let dst: Vec<(f64, f64)> = pairs.iter().map(|p| p.1).collect();
    let n = pairs.len() as f64;
    let mean = |v: &[(f64, f64)]| {
        (
            v.iter().map(|p| p.0).sum::<f64>() / n,
            v.iter().map(|p| p.1).sum::<f64>() / n,
        )
    };
    let (ps, qs) = (mean(&src), mean(&dst));
    let rigid = || -> Option<[f64; 6]> {
        let (mut a, mut b, mut s2) = (0.0, 0.0, 0.0);
        for (p, q) in src.iter().zip(&dst) {
            let (px, py, qx, qy) = (p.0 - ps.0, p.1 - ps.1, q.0 - qs.0, q.1 - qs.1);
            a += px * qx + py * qy;
            b += px * qy - py * qx;
            s2 += px * px + py * py;
        }
        if s2 < 1e-12 || a.hypot(b) < 1e-12 {
            return None;
        }
        let (c, s) = (a / s2, b / s2); // scale * (cos, sin)
        Some([
            c,
            -s,
            qs.0 - (c * ps.0 - s * ps.1),
            s,
            c,
            qs.1 - (s * ps.0 + c * ps.1),
        ])
    };
    let warp = || -> Option<[f64; 6]> {
        // Least squares for x = a px + b py + c and y = d px + e py + f over the centred spots.
        let (mut sxx, mut sxy, mut syy) = (0.0, 0.0, 0.0);
        let (mut bx, mut by, mut cx, mut cy) = (0.0, 0.0, 0.0, 0.0);
        for (p, q) in src.iter().zip(&dst) {
            let (px, py, qx, qy) = (p.0 - ps.0, p.1 - ps.1, q.0 - qs.0, q.1 - qs.1);
            sxx += px * px;
            sxy += px * py;
            syy += py * py;
            bx += px * qx;
            by += py * qx;
            cx += px * qy;
            cy += py * qy;
        }
        let det = sxx * syy - sxy * sxy;
        if det.abs() < 1e-9 * (sxx * syy).max(1e-12) {
            return None; // all in a line
        }
        let solve = |u: f64, v: f64| ((u * syy - v * sxy) / det, (v * sxx - u * sxy) / det);
        let (a, b) = solve(bx, by);
        let (d, e) = solve(cx, cy);
        Some([
            a,
            b,
            qs.0 - (a * ps.0 + b * ps.1),
            d,
            e,
            qs.1 - (d * ps.0 + e * ps.1),
        ])
    };
    let m = match mode {
        FitMode::Warp | FitMode::Rubber if pairs.len() >= 3 => warp().or_else(rigid)?,
        _ => rigid()?,
    };
    let at = |p: &(f64, f64)| {
        (
            m[0] * p.0 + m[1] * p.1 + m[2],
            m[3] * p.0 + m[4] * p.1 + m[5],
        )
    };
    let rms = (src
        .iter()
        .zip(&dst)
        .map(|(p, q)| {
            let r = at(p);
            (r.0 - q.0).powi(2) + (r.1 - q.1).powi(2)
        })
        .sum::<f64>()
        / n)
        .sqrt();
    // Back to pixels with y down: py_up = -py_down.
    Some(Fit {
        matrix: [m[0], -m[1], m[2], m[3], -m[4], m[5]],
        rms,
    })
}

/// A rubber-sheet warp: a thin-plate spline taking a scan pixel `(px, py)` (y down) to the view's
/// metres, exactly through every match. With `u = (px - origin.0) / scale` and `v = (py - origin.1) / scale`:
/// `x = ax[0] + ax[1] u + ax[2] v + sum(wx[i] * U(|(u, v) - centers[i]|))`, `U(r) = r^2 ln r`, and
/// the same for `y` with `ay` and `wy`.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Tps {
    /// The scan pixel taken as the centre of the working frame.
    pub origin: (f64, f64),
    /// Pixels per working unit.
    pub scale: f64,
    /// The matched spots in the working frame.
    pub centers: Vec<(f64, f64)>,
    /// The spline's weights for x and y.
    pub wx: Vec<f64>,
    /// See `wx`.
    pub wy: Vec<f64>,
    /// The affine part for x: constant, along u, along v.
    pub ax: [f64; 3],
    /// See `ax`.
    pub ay: [f64; 3],
}

fn kernel(r2: f64) -> f64 {
    if r2 < 1e-18 { 0.0 } else { 0.5 * r2 * r2.ln() } // r^2 ln r with r^2 given
}

impl Tps {
    /// Where a scan pixel lands in the view (metres).
    pub fn at(&self, px: f64, py: f64) -> (f64, f64) {
        let (u, v) = (
            (px - self.origin.0) / self.scale,
            (py - self.origin.1) / self.scale,
        );
        let (mut x, mut y) = (
            self.ax[0] + self.ax[1] * u + self.ax[2] * v,
            self.ay[0] + self.ay[1] * u + self.ay[2] * v,
        );
        for (i, c) in self.centers.iter().enumerate() {
            let k = kernel((u - c.0).powi(2) + (v - c.1).powi(2));
            x += self.wx[i] * k;
            y += self.wy[i] * k;
        }
        (x, y)
    }
}

/// Fits a rubber-sheet through the matches. Needs three or more spots that are not in a line and
/// are all different; otherwise `None`.
pub fn rubber(pairs: &[Pair]) -> Option<Tps> {
    let n = pairs.len();
    if n < 3 {
        return None;
    }
    let nf = n as f64;
    let origin = (
        pairs.iter().map(|p| p.0.0).sum::<f64>() / nf,
        pairs.iter().map(|p| p.0.1).sum::<f64>() / nf,
    );
    let scale = pairs
        .iter()
        .map(|p| (p.0.0 - origin.0).hypot(p.0.1 - origin.1))
        .fold(0.0, f64::max);
    if scale < 1e-9 {
        return None;
    }
    let centers: Vec<(f64, f64)> = pairs
        .iter()
        .map(|p| ((p.0.0 - origin.0) / scale, (p.0.1 - origin.1) / scale))
        .collect();
    let m = n + 3;
    // [K P; P^T 0] [w; a] = [target; 0], solved for x and y together by elimination.
    let mut a = vec![vec![0.0; m + 2]; m];
    for i in 0..n {
        for j in 0..n {
            a[i][j] = kernel(
                (centers[i].0 - centers[j].0).powi(2) + (centers[i].1 - centers[j].1).powi(2),
            );
        }
        a[i][i] += 1e-9;
        a[i][n] = 1.0;
        a[i][n + 1] = centers[i].0;
        a[i][n + 2] = centers[i].1;
        a[n][i] = 1.0;
        a[n + 1][i] = centers[i].0;
        a[n + 2][i] = centers[i].1;
        a[i][m] = pairs[i].1.0;
        a[i][m + 1] = pairs[i].1.1;
    }
    for col in 0..m {
        let pivot = (col..m).max_by(|&r, &s| a[r][col].abs().total_cmp(&a[s][col].abs()))?;
        if a[pivot][col].abs() < 1e-12 {
            return None; // in a line, or two spots the same
        }
        a.swap(col, pivot);
        for r in 0..m {
            if r != col {
                let f = a[r][col] / a[col][col];
                if f != 0.0 {
                    let pivot_row = a[col].clone();
                    for (x, p) in a[r][col..m + 2].iter_mut().zip(&pivot_row[col..m + 2]) {
                        *x -= f * p;
                    }
                }
            }
        }
    }
    let sol = |c: usize| -> Vec<f64> { (0..m).map(|r| a[r][c] / a[r][r]).collect() };
    let (sx, sy) = (sol(m), sol(m + 1));
    if sx.iter().chain(&sy).any(|v| !v.is_finite()) {
        return None;
    }
    Some(Tps {
        origin,
        scale,
        centers,
        wx: sx[..n].to_vec(),
        wy: sy[..n].to_vec(),
        ax: [sx[n], sx[n + 1], sx[n + 2]],
        ay: [sy[n], sy[n + 1], sy[n + 2]],
    })
}

/// A scan placed in a view.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Placed {
    /// The trip its matches are kept on (where they are kept, not the trips it goes with): the first
    /// in the notebook's order that keeps matches for it in this view.
    pub trip: Id,
    /// The scan (the page).
    pub path: String,
    /// Which sketch on the page this is (1 for the first): a page can hold several, each with its
    /// own matches and outline.
    pub piece: u32,
    /// Pixel to the view's metres, see [`Fit`].
    pub matrix: [f64; 6],
    /// Matches used (those whose station is in the view).
    pub used: usize,
    /// Mean miss of the matches, metres.
    pub rms: f64,
    /// How it was fitted.
    pub mode: FitMode,
    /// The outline it is trimmed to (scan pixels), or `None` for the whole scan.
    pub trim: Option<crate::Outline>,
    /// The rubber-sheet warp, when the scan is fitted that way: it replaces `matrix` for drawing.
    pub warp: Option<Tps>,
    /// The stations its matches are, so a view can lay the scan at their height.
    pub stations: Vec<Id>,
    /// How it is drawn in this view (clean paper, strength, opacity), see [`crate::Look`].
    pub look: crate::Look,
}

impl Placed {
    /// Moves the scan along: what was at `x` goes to `sign * x + shift` (`sign` -1 is its mirror image).
    pub fn along(&mut self, sign: f64, shift: f64) {
        for x in &mut self.matrix[..3] {
            *x *= sign;
        }
        self.matrix[2] += shift;
        if let Some(t) = &mut self.warp {
            for x in t.wx.iter_mut().chain(&mut t.ax) {
                *x *= sign;
            }
            t.ax[0] += shift;
        }
    }
}

/// True for the view of a profile a person made (its key is an id): its places are counted from its first station, so
/// they move when that does. A survey's own profile keeps its places.
fn named_profile_view(view: &str) -> bool {
    view.strip_prefix("profile:")
        .is_some_and(|k| k.parse::<Id>().is_ok())
}

/// The stations a scan's matches are (matches to a place, not a station, are left out).
fn station_ids(al: &Alignment) -> Vec<Id> {
    al.anchors
        .iter()
        .filter_map(|a| match a.target {
            Target::Station { id } => Some(id),
            Target::Point { .. } => None,
        })
        .collect()
}

/// The size of one pixel in metres in a fit (the square root of its area scale).
fn pixel_size(m: &[f64; 6]) -> f64 {
    (m[0] * m[4] - m[1] * m[3]).abs().sqrt()
}

/// The runs whose Profile has a scan matched in it, in name order: the views `profile:<run>` worth asking for placements.
pub fn profile_runs(doc: &Document) -> Vec<String> {
    let mut out = std::collections::BTreeSet::new();
    for trip in crate::trip_order(doc) {
        let Some(e) = doc.entity(trip) else { continue };
        for (k, text) in e.map(Field::TripScanAlign) {
            let run = crate::split_key(&k).and_then(|(view, _)| view.strip_prefix("profile:"));
            if let Some(run) = run.filter(|_| Alignment::decode(&text).is_some()) {
                out.insert(run.to_string());
            }
        }
    }
    out.into_iter().collect()
}

/// Every scan with enough matches in `view`, placed from where its stations are now in that view:
/// one entry per page and sketch, from the first trip in the notebook's order that keeps matches
/// for it in this view.
/// A scan with a single match has no scale of its own, so it is set down north-up at the average
/// scale of the other scans placed in the same view (and is not placed if there are none).
pub fn placements(doc: &Document, view: &str, positions: &Positions) -> Vec<Placed> {
    let mut out = Vec::new();
    // scans with one match, waiting for an average scale: (trip, path, mode, the match)
    let mut singles: Vec<(Id, String, u32, FitMode, Pair, Vec<Id>)> = Vec::new();
    // one placement per sketch: where two trips keep matches for it (two devices placed the page
    // first on different trips, then merged; or an old file), the earlier trip in the notebook's
    // order wins, the same on every device and whichever was written first
    let mut taken: std::collections::HashSet<(String, u32)> = std::collections::HashSet::new();
    for trip in crate::trip_order(doc) {
        let Some(e) = doc.entity(trip) else { continue };
        for (k, text) in e.map(Field::TripScanAlign) {
            let Some((v, key_path)) = crate::split_key(&k) else {
                continue;
            };
            let (path, piece) = crate::split_piece(key_path);
            if v != view {
                continue;
            }
            let Some(al) = Alignment::decode(&text) else {
                continue;
            };
            if !taken.insert((path.to_string(), piece)) {
                continue;
            }
            // On a profile that was relaid since, matched places move along with the stations; one that was turned round
            // is read mirrored back, and the page turned over once it is fitted.
            let (sign, shift) = al.relaid(view, positions).unwrap_or((1.0, 0.0));
            let turned = sign < 0.0;
            let moves = turned || (shift.abs() > 1e-6 && named_profile_view(view));
            let pairs: Vec<_> = al
                .anchors
                .iter()
                .filter_map(|a| {
                    let (x, y) = match a.target {
                        Target::Station { id } => *positions.get(&id)?,
                        Target::Point { x, y } if moves => (sign * x + shift, y),
                        Target::Point { x, y } => (x, y),
                    };
                    Some(((a.px, a.py), if turned { (-x, y) } else { (x, y) }))
                })
                .collect();
            if pairs.len() == 1 {
                singles.push((
                    trip,
                    path.to_string(),
                    piece,
                    al.mode,
                    pairs[0],
                    station_ids(&al),
                ));
            } else if let Some(f) = fit(&pairs, al.mode) {
                let mut placed = Placed {
                    trip,
                    trim: crate::trim(doc, trip, view, key_path),
                    look: crate::look(doc, trip, view, key_path),
                    path: path.to_string(),
                    piece,
                    matrix: f.matrix,
                    used: pairs.len(),
                    rms: f.rms,
                    mode: al.mode,
                    warp: if al.mode == FitMode::Rubber {
                        rubber(&pairs)
                    } else {
                        None
                    },
                    stations: station_ids(&al),
                };
                if turned {
                    placed.along(-1.0, 0.0);
                }
                out.push(placed);
            }
        }
    }
    let sizes: Vec<f64> = out
        .iter()
        .map(|p| pixel_size(&p.matrix))
        .filter(|s| s.is_finite() && *s > 0.0)
        .collect();
    if !sizes.is_empty() {
        let size = sizes.iter().sum::<f64>() / sizes.len() as f64;
        for (trip, path, piece, mode, ((px, py), (x, y)), stations) in singles {
            out.push(Placed {
                trim: crate::trim(doc, trip, view, &crate::piece_path(&path, piece)),
                look: crate::look(doc, trip, view, &crate::piece_path(&path, piece)),
                trip,
                path,
                piece,
                // x = size*px + c, y = -size*py + f (pixels go down, the view goes up), through the one match
                matrix: [size, 0.0, x - size * px, 0.0, -size, y + size * py],
                used: 1,
                rms: 0.0,
                mode,
                warp: None,
                stations,
            });
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pairs(m: [f64; 6], pts: &[(f64, f64)]) -> Vec<((f64, f64), (f64, f64))> {
        pts.iter()
            .map(|p| {
                (
                    *p,
                    (
                        m[0] * p.0 + m[1] * p.1 + m[2],
                        m[3] * p.0 + m[4] * p.1 + m[5],
                    ),
                )
            })
            .collect()
    }

    fn close(a: [f64; 6], b: [f64; 6]) {
        for i in 0..6 {
            assert!((a[i] - b[i]).abs() < 1e-6, "{a:?} vs {b:?}");
        }
    }

    #[test]
    fn two_spots_give_the_turn_scale_and_move() {
        // 90 degrees anticlockwise on the map from a scan with y down, 0.01 m per pixel, then moved.
        let want = [0.0, 0.01, 5.0, 0.01, 0.0, 7.0];
        let f = fit(&pairs(want, &[(0.0, 0.0), (100.0, 40.0)]), FitMode::Rigid).unwrap();
        close(f.matrix, want);
        assert!(f.rms < 1e-9);
    }

    #[test]
    fn a_rigid_fit_never_reflects() {
        let f = fit(
            &pairs(
                [0.02, 0.0, 1.0, 0.0, -0.02, 3.0],
                &[(0.0, 0.0), (50.0, 0.0), (0.0, 50.0)],
            ),
            FitMode::Rigid,
        )
        .unwrap();
        let det = f.matrix[0] * f.matrix[4] - f.matrix[1] * f.matrix[3];
        assert!(
            det < 0.0,
            "pixels go down and the map goes up, so the map's handedness flips once: {det}"
        );
        // A scan drawn correctly (north up the page) fits with its up as the map's north.
        let p = fit(
            &[((0.0, 100.0), (0.0, 0.0)), ((0.0, 0.0), (0.0, 1.0))],
            FitMode::Rigid,
        )
        .unwrap();
        assert!(p.matrix[4] < 0.0 && p.matrix[0] > 0.0, "{:?}", p.matrix);
    }

    #[test]
    fn warp_recovers_a_stretch_and_skew_exactly() {
        let want = [0.011, 0.002, -3.0, -0.001, -0.013, 8.0];
        let pts = [(0.0, 0.0), (900.0, 30.0), (40.0, 700.0), (800.0, 650.0)];
        let f = fit(&pairs(want, &pts), FitMode::Warp).unwrap();
        close(f.matrix, want);
        assert!(f.rms < 1e-9);
        let r = fit(&pairs(want, &pts), FitMode::Rigid).unwrap();
        assert!(r.rms > 0.01, "a rigid fit cannot take out a skew");
    }

    #[test]
    fn a_rubber_sheet_passes_exactly_through_every_match_and_is_affine_when_the_data_is() {
        // A bent set of matches: every one must land exactly.
        let bent = [
            ((0.0, 0.0), (0.0, 0.0)),
            ((100.0, 0.0), (10.0, 0.5)),
            ((100.0, 100.0), (10.2, -9.0)),
            ((0.0, 100.0), (-0.5, -10.0)),
            ((50.0, 50.0), (5.0, -5.5)),
        ];
        let t = rubber(&bent).unwrap();
        for ((px, py), (x, y)) in bent {
            let (rx, ry) = t.at(px, py);
            assert!(
                (rx - x).abs() < 1e-6 && (ry - y).abs() < 1e-6,
                "({px},{py}) -> ({rx},{ry}) not ({x},{y})"
            );
        }
        // Matches that are exactly affine make a spline that is the same affine map everywhere.
        let m = [0.01, 0.002, 3.0, -0.001, -0.012, 8.0];
        let p = pairs(
            m,
            &[(0.0, 0.0), (900.0, 30.0), (40.0, 700.0), (800.0, 650.0)],
        );
        let t = rubber(&p).unwrap();
        for (px, py) in [(10.0, 10.0), (450.0, 300.0), (1200.0, -200.0)] {
            let (x, y) = t.at(px, py);
            assert!(
                (x - (m[0] * px + m[1] * py + m[2])).abs() < 1e-6
                    && (y - (m[3] * px + m[4] * py + m[5])).abs() < 1e-6
            );
        }
        // In a line, or fewer than three: nothing to bend.
        assert!(rubber(&pairs(m, &[(0.0, 0.0), (10.0, 10.0), (20.0, 20.0)])).is_none());
        assert!(rubber(&p[..2]).is_none());
    }

    #[test]
    fn the_size_of_a_pixel_is_the_square_root_of_the_area_scale() {
        assert!((pixel_size(&[0.0, 0.01, 5.0, 0.01, 0.0, 7.0]) - 0.01).abs() < 1e-12);
        assert!((pixel_size(&[0.02, 0.0, 1.0, 0.0, -0.02, 3.0]) - 0.02).abs() < 1e-12);
    }

    #[test]
    fn spots_in_a_line_fall_back_to_rigid_and_one_spot_is_not_enough() {
        let line = [(0.0, 0.0), (10.0, 10.0), (20.0, 20.0)];
        let p = pairs([0.1, 0.0, 0.0, 0.0, 0.1, 0.0], &line);
        assert!(fit(&p, FitMode::Warp).is_some());
        assert!(fit(&p[..1], FitMode::Rigid).is_none());
        assert!(
            fit(
                &[((1.0, 1.0), (0.0, 0.0)), ((1.0, 1.0), (5.0, 5.0))],
                FitMode::Rigid
            )
            .is_none()
        );
    }

    fn ids(n: u64) -> Vec<Id> {
        (1..=n)
            .map(|i| format!("{i:026}").parse().unwrap())
            .collect()
    }

    fn at_stations(st: &[Id], seen: &[(f64, f64)]) -> Alignment {
        Alignment {
            mode: FitMode::Warp,
            anchors: st
                .iter()
                .zip(seen)
                .map(|(id, s)| Anchor {
                    px: 0.0,
                    py: 0.0,
                    target: Target::Station { id: *id },
                    seen: Some(*s),
                })
                .collect(),
        }
    }

    #[test]
    fn drift_ignores_the_survey_moving_or_turning_as_a_whole_and_sees_a_bend() {
        let st = ids(3);
        let then = [(0.0, 0.0), (10.0, 0.0), (10.0, 10.0)];
        let a = at_stations(&st, &then);
        // moved 5 m and turned 30 degrees: no drift
        let (c, s) = (30f64.to_radians().cos(), 30f64.to_radians().sin());
        let moved: Positions = st
            .iter()
            .zip(then)
            .map(|(id, (x, y))| (*id, (5.0 + c * x - s * y, 2.0 + s * x + c * y)))
            .collect();
        assert!(a.drift(&moved).unwrap() < 1e-9);
        // the last station pushed 3 m east (a shot changed between the matches): drift
        let mut bent: Positions = st.iter().zip(then).map(|(id, p)| (*id, p)).collect();
        bent.insert(st[2], (13.0, 10.0));
        assert!(a.drift(&bent).unwrap() > 1.0);
        // two matches always fit; old matches without a remembered place say nothing
        assert!(at_stations(&st[..2], &then[..2]).drift(&bent).is_none());
        let old = Alignment {
            mode: FitMode::Warp,
            anchors: a
                .anchors
                .iter()
                .map(|x| Anchor { seen: None, ..*x })
                .collect(),
        };
        assert!(old.drift(&bent).is_none());
    }

    #[test]
    fn a_remembered_place_survives_the_round_trip_and_old_text_still_reads() {
        let st = ids(2);
        let a = at_stations(&st, &[(1.5, -2.25), (3.0, 4.0)]);
        assert_eq!(Alignment::decode(&a.encode()), Some(a.clone()));
        let old = format!("warp;10,20,{};30,40,{}", st[0], st[1]);
        let read = Alignment::decode(&old).unwrap();
        assert!(read.anchors.iter().all(|x| x.seen.is_none()));
    }

    /// A page matched on a profile that is then turned round: the same picture, mirrored, whatever the fit.
    #[test]
    fn a_page_is_turned_over_with_its_profile() {
        use cave_doc::{ActorId, Document};
        for mode in ["rigid", "warp", "rubber"] {
            let mut doc = Document::new(ActorId(1));
            let mut ids = cave_id::SeqIds::new(1);
            let trip = cave_id::IdSource::next_id(&mut ids);
            let st: Vec<Id> = (0..4)
                .map(|_| cave_id::IdSource::next_id(&mut ids))
                .collect();
            let at = [(0.0, 10.0), (12.0, 8.0), (20.0, 11.0), (31.0, 9.0)];
            let text = std::iter::once(mode.to_string())
                .chain(st.iter().zip(at).map(|(s, (x, y))| {
                    // drawn at 10 pixels to the metre, a little off
                    format!("{},{},{s},{x}:{y}", 50.0 + x * 10.0, 400.0 - y * 10.0)
                }))
                .collect::<Vec<_>>()
                .join(";");
            assert!(Alignment::decode(&text).is_some(), "{text}");
            doc.edit(vec![
                cave_doc::Action::Create {
                    id: trip,
                    kind: cave_doc::Kind::Trip,
                },
                cave_doc::Action::Set {
                    id: trip,
                    field: Field::TripScanAlign,
                    value: cave_doc::Value::Map(
                        [("profile:A|p.png".to_string(), text)]
                            .into_iter()
                            .collect(),
                    ),
                },
            ])
            .unwrap();
            let pos = |f: &dyn Fn(f64) -> f64| -> Positions {
                st.iter()
                    .zip(at)
                    .map(|(s, (x, y))| (*s, (f(x), y)))
                    .collect()
            };
            let put = |p: &Placed, px: f64, py: f64| match &p.warp {
                Some(t) => t.at(px, py),
                None => (
                    p.matrix[0] * px + p.matrix[1] * py + p.matrix[2],
                    p.matrix[3] * px + p.matrix[4] * py + p.matrix[5],
                ),
            };
            let was = &placements(&doc, "profile:A", &pos(&|x| x))[0];
            let turned = &placements(&doc, "profile:A", &pos(&|x| 31.0 - x))[0];
            for (px, py) in [(60.0, 300.0), (200.0, 350.0), (333.0, 280.0)] {
                let (a, b) = (put(was, px, py), put(turned, px, py));
                assert!(
                    (b.0 - (31.0 - a.0)).abs() < 1e-6 && (b.1 - a.1).abs() < 1e-6,
                    "{mode}: {b:?} mirrors {a:?}"
                );
            }
            let al = Alignment::decode(&placed_text(&doc, trip)).unwrap();
            let now = pos(&|x| 31.0 - x);
            assert!(al.drift(&al.read_on("profile:A", &now)).unwrap() < 1e-9);
        }
    }

    fn placed_text(doc: &cave_doc::Document, trip: Id) -> String {
        doc.entity(trip).unwrap().map(Field::TripScanAlign)["profile:A|p.png"].clone()
    }
}
