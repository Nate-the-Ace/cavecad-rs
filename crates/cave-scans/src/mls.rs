//! The bend a scan takes when it has three or more matches: moving least squares with a turn and a size (Schaefer,
//! McPhail and Warren, "Image deformation using moving least squares", 2006, the similarity form).
//!
//! Every place on the scan gets its own best move, turn and size, with near matches counting far more than distant ones
//! (one over the distance cubed). It passes exactly through every match and, unlike a thin-plate spline
//! ([`crate::rubber`]), hardly ever folds when the matches lie nearly in a line, as they do along a passage.

use crate::Pair;
use serde::Serialize;

/// A bend through a scan's matches, see the module.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Mls {
    /// The matched spots, scan pixels (y down).
    pub src: Vec<(f64, f64)>,
    /// Where each one is in the view, metres.
    pub dst: Vec<(f64, f64)>,
}

/// Fits the bend. Needs two or more matches at different spots with finite numbers, at different places. Two spots a
/// pixel's thousandth apart are one spot and land midway between their places. The order given does not matter.
pub fn mls(pairs: &[Pair]) -> Option<Mls> {
    let mut all = pairs.to_vec();
    if all
        .iter()
        .any(|((a, b), (c, d))| ![a, b, c, d].iter().all(|v| v.is_finite()))
    {
        return None;
    }
    all.sort_by(|(p, q), (r, s)| {
        (p.0.total_cmp(&r.0))
            .then(p.1.total_cmp(&r.1))
            .then(q.0.total_cmp(&s.0))
            .then(q.1.total_cmp(&s.1))
    });
    let mut out = Mls {
        src: Vec::new(),
        dst: Vec::new(),
    };
    let mut held: Vec<f64> = Vec::new();
    for (p, q) in all {
        let same = |s: &(f64, f64)| (s.0 - p.0).hypot(s.1 - p.1) < 1e-3;
        if let Some(i) = out.src.iter().position(same) {
            let n = held[i];
            let d = &mut out.dst[i];
            *d = ((d.0 * n + q.0) / (n + 1.0), (d.1 * n + q.1) / (n + 1.0));
            held[i] += 1.0;
        } else {
            out.src.push(p);
            out.dst.push(q);
            held.push(1.0);
        }
    }
    let apart = |d: &(f64, f64)| (d.0 - out.dst[0].0).hypot(d.1 - out.dst[0].1) > 1e-9;
    (out.src.len() >= 2 && out.dst.iter().any(apart)).then_some(out)
}

impl Mls {
    /// Where a scan pixel lands in the view (metres).
    pub fn at(&self, px: f64, py: f64) -> (f64, f64) {
        let d2 = |s: &(f64, f64)| (s.0 - px).powi(2) + (s.1 - py).powi(2);
        let mut near = (f64::MAX, 0);
        for (i, s) in self.src.iter().enumerate() {
            let d = d2(s);
            if d < near.0 {
                near = (d, i);
            }
        }
        if near.0 < 1e-12 {
            return self.dst[near.1];
        }
        // weights as shares of the nearest match's, so they are never huge
        let weight = |s: &(f64, f64)| (near.0 / d2(s)).powf(1.5);
        let (mut w, mut p, mut q) = (0.0, (0.0, 0.0), (0.0, 0.0));
        for (s, d) in self.src.iter().zip(&self.dst) {
            let k = weight(s);
            w += k;
            p = (p.0 + k * s.0, p.1 + k * s.1);
            q = (q.0 + k * d.0, q.1 + k * d.1);
        }
        let (p, q) = ((p.0 / w, p.1 / w), (q.0 / w, q.1 / w));
        // y is turned up on the scan, as it is in the view, so a turn is a turn and never a mirror
        let (mut a, mut b, mut s2) = (0.0, 0.0, 0.0);
        for (s, d) in self.src.iter().zip(&self.dst) {
            let k = weight(s);
            let (sx, sy, dx, dy) = (s.0 - p.0, p.1 - s.1, d.0 - q.0, d.1 - q.1);
            a += k * (sx * dx + sy * dy);
            b += k * (sx * dy - sy * dx);
            s2 += k * (sx * sx + sy * sy);
        }
        let (c, s) = (a / s2, b / s2);
        let (x, y) = (px - p.0, p.1 - py);
        (q.0 + c * x - s * y, q.1 + s * x + c * y)
    }

    /// How much of a box of the scan (`[x0, y0, x1, y1]`) is folded over, 0 to 1, looked at on a grid of `n` by `n`.
    pub fn folded(&self, area: [f64; 4], n: usize) -> f64 {
        folded(|x, y| self.at(x, y), area, n)
    }
}

/// See [`Mls::folded`]; for any bend. A scan's y goes down and a view's goes up, so a sound place turns over once.
pub fn folded(at: impl Fn(f64, f64) -> (f64, f64), area: [f64; 4], n: usize) -> f64 {
    let [x0, y0, x1, y1] = area;
    let h = ((x1 - x0).abs().max((y1 - y0).abs()) * 1e-4).max(1e-3);
    let mut bad = 0;
    for i in 0..n {
        for j in 0..n {
            let x = x0 + (x1 - x0) * (i as f64 + 0.5) / n as f64;
            let y = y0 + (y1 - y0) * (j as f64 + 0.5) / n as f64;
            let (l, r, u, d) = (at(x - h, y), at(x + h, y), at(x, y - h), at(x, y + h));
            if (r.0 - l.0) * (d.1 - u.1) - (d.0 - u.0) * (r.1 - l.1) >= 0.0 {
                bad += 1;
            }
        }
    }
    bad as f64 / (n * n).max(1) as f64
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{FitMode, fit, rubber};

    /// A nearly straight passage across a page, drawn a little wrong at each station.
    fn passage() -> Vec<Pair> {
        let off = [0.4, -0.5, 0.3, -0.4, 0.5];
        (0..5)
            .map(|i| {
                let x = i as f64 * 300.0 + 100.0;
                let y = 500.0 + if i % 2 == 0 { 6.0 } else { -6.0 };
                ((x, y), (x * 0.02 + off[i] * 0.5, -y * 0.02 + off[i]))
            })
            .collect()
    }

    #[test]
    fn it_passes_through_every_match() {
        let p = passage();
        let m = mls(&p).unwrap();
        for ((px, py), (x, y)) in &p {
            for step in [0.0, 1e-7, 1e-4] {
                let r = m.at(px + step, *py);
                assert!((r.0 - x).hypot(r.1 - y) < 1e-4, "{r:?} is not ({x}, {y})");
            }
        }
    }

    #[test]
    fn two_matches_are_the_plain_fit_everywhere() {
        let p = [((10.0, 20.0), (3.0, 4.0)), ((400.0, 90.0), (9.0, -1.0))];
        let (m, f) = (mls(&p).unwrap(), fit(&p, FitMode::Rigid).unwrap().matrix);
        for (x, y) in [(0.0, 0.0), (900.0, 700.0), (200.0, 55.0), (-50.0, 10.0)] {
            let (r, w) = (
                m.at(x, y),
                (f[0] * x + f[1] * y + f[2], f[3] * x + f[4] * y + f[5]),
            );
            assert!((r.0 - w.0).hypot(r.1 - w.1) < 1e-9, "{r:?} is not {w:?}");
        }
    }

    #[test]
    fn a_nearly_straight_passage_does_not_fold() {
        let p = passage();
        let page = [0.0, 0.0, 1400.0, 1000.0];
        assert_eq!(mls(&p).unwrap().folded(page, 40), 0.0);
        let t = rubber(&p).unwrap();
        assert!(
            folded(|x, y| t.at(x, y), page, 40) > 0.05,
            "the thin-plate bend is the one that folds here"
        );
    }

    #[test]
    fn matches_exactly_in_a_line_still_bend() {
        let p: Vec<Pair> = (0..4)
            .map(|i| ((i as f64 * 100.0, 50.0), (i as f64, (i % 2) as f64 * 0.2)))
            .collect();
        assert!(rubber(&p).is_none());
        assert_eq!(mls(&p).unwrap().at(100.0, 50.0), (1.0, 0.2));
    }

    #[test]
    fn the_order_of_the_matches_changes_nothing() {
        let mut p = passage();
        let want = mls(&p).unwrap();
        for _ in 0..p.len() {
            p.rotate_left(1);
            assert_eq!(mls(&p).unwrap(), want);
        }
        p.reverse();
        assert_eq!(mls(&p).unwrap(), want);
    }

    #[test]
    fn what_cannot_be_fitted_is_refused_and_a_spot_named_twice_is_one() {
        assert!(mls(&[]).is_none());
        assert!(mls(&[((1.0, 1.0), (0.0, 0.0))]).is_none());
        assert!(mls(&[((1.0, 1.0), (0.0, 0.0)), ((1.0, 1.0), (5.0, 0.0))]).is_none());
        assert!(mls(&[((1.0, 1.0), (2.0, 2.0)), ((9.0, 1.0), (2.0, 2.0))]).is_none());
        assert!(mls(&[((f64::NAN, 1.0), (2.0, 2.0)), ((9.0, 1.0), (3.0, 2.0))]).is_none());
        let m = mls(&[
            ((0.0, 0.0), (0.0, 0.0)),
            ((0.0, 0.0), (0.0, 2.0)),
            ((100.0, 0.0), (10.0, 1.0)),
        ])
        .unwrap();
        assert_eq!(m.at(0.0, 0.0), (0.0, 1.0));
    }

    #[test]
    fn a_pitch_in_a_profile_stays_sound() {
        // stations straight down a page, as a vertical cave's profile is, each a little off
        let p: Vec<Pair> = (0..6)
            .map(|i| {
                let y = i as f64 * 400.0 + 80.0;
                let off = [0.0, 0.7, -0.5, 0.6, -0.8, 0.2][i];
                ((300.0, y), (off, -y * 0.03 + off))
            })
            .collect();
        assert_eq!(mls(&p).unwrap().folded([0.0, 0.0, 600.0, 2200.0], 40), 0.0);
    }
}
