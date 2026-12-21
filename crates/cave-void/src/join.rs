//! The join: survey and clips at one lattice point. Where the clips' weight is full their distance wins (measured
//! rock wins, and clips add void the survey missed); a partial weight blends straight between the two.

use crate::Source;
use crate::fuse::ClipSample;
use crate::survey::Sample;

/// The clip weight at which measured surface alone decides a point: three card-placed readings at 2 m, so one
/// compass-placed clip (a third each) never fully overrides the survey.
pub const W_FULL: f64 = 3.0;
/// Vote weight (rock minus void, or the reverse) that turns survey void to rock or survey rock to void: one card-placed
/// reading's vote.
pub const VOTE_MIN: f64 = 0.5;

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

/// Joins the survey sample with what the clips say at the same point. Measured surface (a smoothed distance) blends with
/// the survey's distance by its weight, full at [`W_FULL`]. Where only votes reach, they decide inside or outside and
/// nothing else: enough rock votes turn survey void into rock, enough void votes turn survey rock into void (at the band,
/// so the wall sits between such points), and otherwise the survey's own smooth distance stands.
pub fn join(s: Sample, clip: Option<ClipSample>) -> Joined {
    let survey = Joined {
        d: s.d,
        source: s.source,
        leg: s.leg,
        survey_d: s.d,
    };
    let Some(c) = clip else { return survey };
    let lidar = if c.compass > 0.5 {
        Source::LidarCompass
    } else {
        Source::Lidar
    };
    if let Some((dc, w)) = c.surface {
        let a = (w / W_FULL).min(1.0);
        let d = if a >= 1.0 {
            dc
        } else {
            (1.0 - a) * s.d + a * dc
        };
        return Joined {
            d,
            source: if a > 0.5 { lidar } else { s.source },
            ..survey
        };
    }
    let mag = s.d.abs().max(1e-9); // a vote turns the point fully, as far from the wall as the survey had it
    if c.rock_w - c.void_w >= VOTE_MIN && s.d < 0.0 {
        return Joined {
            d: mag,
            source: lidar,
            ..survey
        };
    }
    if c.void_w - c.rock_w >= VOTE_MIN && s.d >= 0.0 {
        return Joined {
            d: -mag,
            source: lidar,
            ..survey
        };
    }
    survey
}
