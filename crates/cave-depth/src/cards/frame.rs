//! The capture frame and the survey. ARKit's capture frame is metric, gravity-aligned, Y up; the survey frame is
//! x east, y north, z up. Gravity is shared and scale never changes, so placing a clip is one turn about the vertical
//! plus a shift.

use cave_survey::Vec3;

/// A capture-frame point in survey axes (before any turn): `(x, -z, y)`.
pub fn capture_to_survey(p: [f64; 3]) -> Vec3 {
    Vec3 {
        x: p[0],
        y: -p[2],
        z: p[1],
    }
}

/// Compass bearing of a horizontal direction, degrees clockwise from north, in `0..360`.
pub fn bearing_deg(east: f64, north: f64) -> f64 {
    east.atan2(north).to_degrees().rem_euclid(360.0)
}

/// A clip's place in the survey: survey = turn(capture_to_survey(p − start)) + origin.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Placement {
    /// Clockwise turn applied to bearings, degrees.
    pub turn_deg: f64,
    /// Survey position of the start camera.
    pub origin: Vec3,
    /// Capture-frame start camera position, taken off before turning.
    pub start: [f64; 3],
}

impl Placement {
    /// A capture-frame point in survey coordinates.
    pub fn apply(&self, p: [f64; 3]) -> Vec3 {
        let v = capture_to_survey([
            p[0] - self.start[0],
            p[1] - self.start[1],
            p[2] - self.start[2],
        ]);
        let (s, c) = self.turn_deg.to_radians().sin_cos();
        Vec3 {
            x: v.x * c + v.y * s + self.origin.x,
            y: -v.x * s + v.y * c + self.origin.y,
            z: v.z + self.origin.z,
        }
    }
}

/// Places a north-aligned recording: its capture frame is ARKit `.gravityAndHeading` (x east, y up, z south), so
/// [`capture_to_survey`] already gives east, north, up and no turn is needed. The phone stood over `station`,
/// `height_m` above the mark, and recording started with the camera at `start`. `None` when any input is not finite.
pub fn from_compass(station: Vec3, start: [f64; 3], height_m: f64) -> Option<Placement> {
    let finite = [station.x, station.y, station.z, height_m]
        .into_iter()
        .chain(start)
        .all(f64::is_finite);
    finite.then_some(Placement {
        turn_deg: 0.0,
        origin: Vec3 {
            x: station.x,
            y: station.y,
            z: station.z + height_m,
        },
        start,
    })
}

/// Places a recording whose capture frame is NOT north-aligned (ARCore, or ARKit `.gravity`): turned so the camera's
/// look at the start (`forward`, capture frame) points along `heading` (degrees true, as measured when it started),
/// the phone `height_m` above `station`, recording started with the camera at `start`. `None` when any input is not
/// finite or the camera looked within 10° of straight up or down at the start (its look then has no bearing to turn
/// by: none is invented).
pub fn from_heading(
    station: Vec3,
    start: [f64; 3],
    height_m: f64,
    forward: [f64; 3],
    heading: f64,
) -> Option<Placement> {
    let f = capture_to_survey(forward);
    let flat = f.x.hypot(f.y);
    if !heading.is_finite()
        || !flat.is_finite()
        || flat < f.z.abs() * 10f64.to_radians().tan()
        || flat < 1e-9
    {
        return None;
    }
    let mut p = from_compass(station, start, height_m)?;
    p.turn_deg = (heading - bearing_deg(f.x, f.y)).rem_euclid(360.0);
    Some(p)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: Vec3, b: Vec3) -> bool {
        (a.x - b.x).abs() < 1e-9 && (a.y - b.y).abs() < 1e-9 && (a.z - b.z).abs() < 1e-9
    }

    #[test]
    fn axes_map() {
        assert!(close(
            capture_to_survey([1.0, 2.0, 3.0]),
            Vec3::new(1.0, -3.0, 2.0)
        ));
    }

    #[test]
    fn a_frame_without_north_is_turned_by_the_start_heading() {
        // the camera looked along capture −z (survey "north" before turning) while the phone read 90° true: east
        let st = Vec3::new(10.0, 20.0, 5.0);
        let p = from_heading(st, [0.0, 0.0, 0.0], 1.5, [0.0, 0.0, -1.0], 90.0).unwrap();
        assert!((p.turn_deg - 90.0).abs() < 1e-9);
        // 2 m ahead of the camera lands 2 m east of the phone
        assert!(close(p.apply([0.0, 0.0, -2.0]), Vec3::new(12.0, 20.0, 6.5)));
        // a look straight down has no bearing: nothing is placed
        assert!(from_heading(st, [0.0; 3], 1.5, [0.0, -1.0, 0.0], 90.0).is_none());
        assert!(from_heading(st, [0.0; 3], 1.5, [0.0, 0.0, -1.0], f64::NAN).is_none());
    }

    #[test]
    fn bearings() {
        assert!((bearing_deg(0.0, 1.0) - 0.0).abs() < 1e-9);
        assert!((bearing_deg(1.0, 0.0) - 90.0).abs() < 1e-9);
        assert!((bearing_deg(0.0, -1.0) - 180.0).abs() < 1e-9);
        assert!((bearing_deg(-1.0, 0.0) - 270.0).abs() < 1e-9);
    }

    #[test]
    fn compass_lands_north_of_the_station_and_lifts() {
        let st = Vec3::new(10.0, 20.0, 5.0);
        // One metre less z than the start camera (ARKit z is south) is one metre north in the survey.
        let p = from_compass(st, [1.0, 0.5, 2.0], 0.3).unwrap();
        assert!(close(p.apply([1.0, 0.5, 1.0]), Vec3::new(10.0, 21.0, 5.3)));
        assert!(close(p.apply([1.0, 0.5, 2.0]), Vec3::new(10.0, 20.0, 5.3)));
    }

    #[test]
    fn compass_refuses_non_finite() {
        let st = Vec3::new(0.0, 0.0, 0.0);
        assert!(from_compass(st, [f64::NAN, 0.0, 0.0], 0.3).is_none());
        assert!(from_compass(st, [0.0; 3], f64::INFINITY).is_none());
        assert!(from_compass(Vec3::new(f64::NAN, 0.0, 0.0), [0.0; 3], 0.3).is_none());
    }
}
