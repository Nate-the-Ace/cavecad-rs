//! A turn about the vertical plus a shift, in survey axes, and the least-squares fit of cards onto stations. A
//! capture-frame point `p` is first taken through [`capture_to_survey`], so a turn is about z.

use super::frame::{Placement, capture_to_survey};
use cave_survey::Vec3;

/// Smallest misfit ever refused, metres.
pub const MISFIT_FLOOR_M: f64 = 0.10;
/// Misfit refused as a share of the distance it is measured over.
pub const MISFIT_SHARE: f64 = 0.03;

/// The misfit allowed over `dist` metres: max(10 cm, 3 % of it).
pub fn misfit_limit(dist: f64) -> f64 {
    MISFIT_FLOOR_M.max(MISFIT_SHARE * dist)
}

/// A turn about the vertical plus a shift, in survey axes: `x ↦ R(yaw)·x + shift`, `yaw`
/// counter-clockwise seen from above (east towards north), radians.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rigid {
    /// Counter-clockwise turn about z, radians.
    pub yaw: f64,
    /// Shift after turning, metres.
    pub shift: Vec3,
}

impl Rigid {
    /// No turn, no shift.
    pub const IDENTITY: Rigid = Rigid {
        yaw: 0.0,
        shift: Vec3::new(0.0, 0.0, 0.0),
    };

    /// `v` turned (no shift).
    pub fn turn(&self, v: Vec3) -> Vec3 {
        let (s, c) = self.yaw.sin_cos();
        Vec3::new(c * v.x - s * v.y, s * v.x + c * v.y, v.z)
    }

    /// `v` turned and shifted.
    pub fn apply(&self, v: Vec3) -> Vec3 {
        self.turn(v).plus(self.shift)
    }

    /// `self ∘ o`: first `o`, then `self`.
    pub fn then_after(&self, o: &Rigid) -> Rigid {
        Rigid {
            yaw: self.yaw + o.yaw,
            shift: self.apply(o.shift),
        }
    }

    /// The transform undoing this one.
    pub fn inverse(&self) -> Rigid {
        let back = Rigid {
            yaw: -self.yaw,
            shift: Vec3::new(0.0, 0.0, 0.0),
        };
        let s = back.turn(self.shift);
        Rigid {
            yaw: -self.yaw,
            shift: Vec3::new(-s.x, -s.y, -s.z),
        }
    }

    /// The yaw in degrees, `-180..180`.
    pub fn yaw_deg(&self) -> f64 {
        let d = self.yaw.to_degrees().rem_euclid(360.0);
        if d >= 180.0 { d - 360.0 } else { d }
    }

    /// The same placement as a [`Placement`] (survey = turn(capture_to_survey(p − start)) + origin),
    /// taken at `start` (any capture-frame point).
    pub fn placement(&self, start: [f64; 3]) -> Placement {
        Placement {
            turn_deg: (-self.yaw.to_degrees()).rem_euclid(360.0),
            origin: self.apply(capture_to_survey(start)),
            start,
        }
    }

    /// A [`Placement`] as a rigid transform of survey-axis capture points.
    pub fn of_placement(p: &Placement) -> Rigid {
        let r = Rigid {
            yaw: -p.turn_deg.to_radians(),
            shift: Vec3::new(0.0, 0.0, 0.0),
        };
        let s = r.turn(capture_to_survey(p.start));
        Rigid {
            yaw: r.yaw,
            shift: p.origin.minus(s),
        }
    }
}

/// Least-squares turn about z plus shift taking each `src` onto its `dst` (scale locked): the turn
/// and horizontal shift from the horizontal plane, the vertical shift as the mean height difference.
/// Returns the transform and the largest distance left between a moved `src` and its `dst`.
/// `None` for no pairs.
pub fn fit_turn_shift(pairs: &[(Vec3, Vec3)]) -> Option<(Rigid, f64)> {
    if pairs.is_empty() {
        return None;
    }
    let n = pairs.len() as f64;
    let mean = |f: &dyn Fn(&(Vec3, Vec3)) -> Vec3| {
        let s = pairs
            .iter()
            .map(f)
            .fold(Vec3::new(0.0, 0.0, 0.0), Vec3::plus);
        Vec3::new(s.x / n, s.y / n, s.z / n)
    };
    let cs = mean(&|p| p.0);
    let cd = mean(&|p| p.1);
    let (mut dot, mut cross) = (0.0, 0.0);
    for (s, d) in pairs {
        let (sx, sy, dx, dy) = (s.x - cs.x, s.y - cs.y, d.x - cd.x, d.y - cd.y);
        dot += dx * sx + dy * sy;
        cross += dy * sx - dx * sy;
    }
    let yaw = if dot == 0.0 && cross == 0.0 {
        0.0
    } else {
        cross.atan2(dot)
    };
    Some(fixed_turn(pairs, yaw))
}

/// The shift (centroids matched) and largest residual for a turn that is already known.
fn fixed_turn(pairs: &[(Vec3, Vec3)], yaw: f64) -> (Rigid, f64) {
    let n = pairs.len() as f64;
    let r = Rigid {
        yaw,
        shift: Vec3::new(0.0, 0.0, 0.0),
    };
    let mut sum = Vec3::new(0.0, 0.0, 0.0);
    for (s, d) in pairs {
        sum = sum.plus(d.minus(r.turn(*s)));
    }
    let t = Rigid {
        yaw,
        shift: Vec3::new(sum.x / n, sum.y / n, sum.z / n),
    };
    let worst = pairs
        .iter()
        .map(|(s, d)| t.apply(*s).minus(*d).norm())
        .fold(0.0, f64::max);
    (t, worst)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn v(x: f64, y: f64, z: f64) -> Vec3 {
        Vec3::new(x, y, z)
    }

    fn close(a: Vec3, b: Vec3, tol: f64) -> bool {
        a.minus(b).norm() <= tol
    }

    #[test]
    fn misfit_limit_has_a_floor_and_a_share() {
        assert_eq!(misfit_limit(1.0), 0.10);
        assert!((misfit_limit(10.0) - 0.30).abs() < 1e-12);
    }

    #[test]
    fn rigid_inverse_and_placement_round_trip() {
        let r = Rigid {
            yaw: 37f64.to_radians(),
            shift: v(1.0, -2.0, 0.5),
        };
        let p = v(3.0, 4.0, 5.0);
        assert!(close(r.inverse().apply(r.apply(p)), p, 1e-12));
        let pl = r.placement([0.2, 0.1, -0.4]);
        let q = [1.0, 2.0, 3.0];
        assert!(close(pl.apply(q), r.apply(capture_to_survey(q)), 1e-12));
        assert!(close(
            Rigid::of_placement(&pl).apply(capture_to_survey(q)),
            pl.apply(q),
            1e-12
        ));
    }

    #[test]
    fn fit_recovers_turn_and_shift() {
        let truth = Rigid {
            yaw: 41f64.to_radians(),
            shift: v(5.0, -3.0, 1.25),
        };
        let src = [v(0.0, 0.0, 0.0), v(2.0, 1.0, -0.5), v(-1.0, 3.0, 0.2)];
        let pairs: Vec<_> = src.iter().map(|s| (*s, truth.apply(*s))).collect();
        let (r, worst) = fit_turn_shift(&pairs).unwrap();
        assert!((r.yaw - truth.yaw).abs() < 1e-12);
        assert!(close(r.shift, truth.shift, 1e-12));
        assert!(worst < 1e-12);
        assert!(fit_turn_shift(&[]).is_none());
    }
}
