//! The join: survey and clips at one lattice point. Where the clips' weight is full their distance wins (measured
//! rock wins, and clips add void the survey missed); a partial weight blends straight between the two.

use crate::Source;
use crate::survey::Sample;

/// The clip weight at which the clips alone decide a point: three card-placed readings at 2 m, so one compass-placed
/// clip (a third each) never fully overrides the survey.
pub const W_FULL: f64 = 3.0;

/// The void at one lattice point.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Joined {
    /// Joined signed distance (below zero is void).
    pub d: f64,
    /// Where the wall here came from.
    pub source: Source,
    /// The nearest survey leg.
    pub leg: usize,
    /// The survey's own distance (for the volume the clips cut back).
    pub survey_d: f64,
}

/// Joins the survey sample with the clip data `(distance, weight, compass share)` at the same point.
pub fn join(s: Sample, clip: Option<(f64, f64, f64)>) -> Joined {
    let Some((dc, w, compass)) = clip.filter(|c| c.1 > 0.0) else {
        return Joined {
            d: s.d,
            source: s.source,
            leg: s.leg,
            survey_d: s.d,
        };
    };
    let a = (w / W_FULL).min(1.0);
    let d = if a >= 1.0 {
        dc
    } else {
        (1.0 - a) * s.d + a * dc
    };
    let source = if a > 0.5 {
        if compass > 0.5 {
            Source::LidarCompass
        } else {
            Source::Lidar
        }
    } else {
        s.source
    };
    Joined {
        d,
        source,
        leg: s.leg,
        survey_d: s.d,
    }
}
