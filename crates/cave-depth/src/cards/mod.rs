//! Station cards a depth clip saw, and the frame maths that places a clip by them or by the compass. Moved here from
//! `cave-capture` / `cave-lidar` (clip LiDAR spec, Decision 8) so clips no longer depend on CaveCAD Capture; the
//! behaviour and the `cards` JSON in a depth file's header are unchanged.

pub mod frame;
pub mod rigid;

pub use frame::{Placement, bearing_deg, capture_to_survey, from_compass, from_heading};
pub use rigid::{MISFIT_FLOOR_M, MISFIT_SHARE, Rigid, fit_turn_shift, misfit_limit};

use serde::{Deserialize, Serialize};

/// Glyph id of the CURRENT card (on the station the phone stands at).
pub const CARD_CURRENT: u32 = 2;
/// Glyph id of the FORWARD card (on the next station).
pub const CARD_FORWARD: u32 = 12;
/// Glyph id of the REAR card (on the previous station).
pub const CARD_REAR: u32 = 26;

/// A station card (CURRENT, FORWARD or REAR) the phone saw while recording, summarised over all its sightings.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct CardSeen {
    /// The card's glyph id (2 CURRENT, 12 FORWARD, 26 REAR).
    pub id: u32,
    /// The card's printed word, for people reading the file.
    pub word: String,
    /// Running median of the card centre's 3D position in the capture frame, metres.
    pub point: [f64; 3],
    /// The card's four corners in the capture frame (median per corner); empty when depth never covered them.
    #[serde(default)]
    pub corners: Vec<[f64; 3]>,
    /// How many detections went into the median.
    pub sightings: u32,
    /// How far the centre wandered between sightings (largest distance from the median), metres.
    pub spread_m: f64,
}
