//! Wall guides from synthetic clouds: an elliptic tube passage and a vertical shaft.

use cave_cloudwalls::{Cut, Polyline, plan_walls, profile_walls, section_outline};

/// Tiny seeded PRNG (splitmix64), tests only.
struct Rng(u64);
impl Rng {
    fn next(&mut self) -> f64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        ((z ^ (z >> 31)) >> 11) as f64 / (1u64 << 53) as f64
    }
    fn range(&mut self, lo: f64, hi: f64) -> f64 {
        lo + (hi - lo) * self.next()
    }
}

const STATION: [f64; 3] = [100.0, 200.0, 50.0];
const A: f64 = 1.5; // tube half-width
const B: f64 = 1.0; // tube half-height
const LIFT: f64 = 0.5; // tube centre above the station
const NOISE: f64 = 0.02;

fn bearing() -> ([f64; 2], [f64; 2]) {
    let t = 30f64.to_radians();
    ([t.sin(), t.cos()], [t.cos(), -t.sin()]) // along, across (right of along)
}

/// Points on an elliptic tube 16 m long through the station, bearing 30 degrees, noisy.
fn tube(n: usize, seed: u64) -> Vec<[f64; 3]> {
    let (d, p) = bearing();
    let mut rng = Rng(seed);
    (0..n)
        .map(|_| {
            let s = rng.range(-8.0, 8.0);
            let th = rng.range(0.0, std::f64::consts::TAU);
            let (x, z) = (A * th.cos(), LIFT + B * th.sin());
            [
                STATION[0] + d[0] * s + p[0] * x + rng.range(-NOISE, NOISE),
                STATION[1] + d[1] * s + p[1] * x + rng.range(-NOISE, NOISE),
                STATION[2] + z + rng.range(-NOISE, NOISE),
            ]
        })
        .collect()
}

/// A vertical shaft of radius 1.5 m whose axis is just beside the station.
fn shaft(n: usize, seed: u64) -> (Vec<[f64; 3]>, [f64; 2]) {
    let c = [STATION[0] + 0.3, STATION[1] - 0.2];
    let mut rng = Rng(seed);
    let pts = (0..n)
        .map(|_| {
            let th = rng.range(0.0, std::f64::consts::TAU);
            [
                c[0] + 1.5 * th.cos() + rng.range(-NOISE, NOISE),
                c[1] + 1.5 * th.sin() + rng.range(-NOISE, NOISE),
                STATION[2] + rng.range(-10.0, 5.0),
            ]
        })
        .collect();
    (pts, c)
}

fn shuffled(mut v: Vec<[f64; 3]>, seed: u64) -> Vec<[f64; 3]> {
    let mut rng = Rng(seed);
    for i in (1..v.len()).rev() {
        let j = (rng.next() * (i + 1) as f64) as usize;
        v.swap(i, j.min(i));
    }
    v
}

fn length(l: &Polyline) -> f64 {
    l.points
        .windows(2)
        .map(|w| (w[1][0] - w[0][0]).hypot(w[1][1] - w[0][1]))
        .sum()
}

/// Distance from (x, z) to the ellipse x^2/A^2 + z^2/B^2 = 1, by fine sampling.
fn ellipse_dist(x: f64, z: f64) -> f64 {
    (0..7200)
        .map(|i| {
            let t = i as f64 / 7200.0 * std::f64::consts::TAU;
            (A * t.cos() - x).hypot(B * t.sin() - z)
        })
        .fold(f64::INFINITY, f64::min)
}

#[test]
fn tube_plan_gives_two_walls_on_the_true_walls() {
    let pts = tube(80_000, 1);
    let cut = Cut::default();
    let walls = plan_walls(&pts, STATION, &cut);
    assert_eq!(walls.len(), 2, "{walls:?}");
    let (d, p) = bearing();
    let zc = cut.height - LIFT;
    let half = A * (1.0 - (zc / B).powi(2)).sqrt();
    let mut sides = Vec::new();
    let mut worst: f64 = 0.0;
    for w in &walls {
        assert!(!w.closed);
        assert!(length(w) > 6.0, "wall too short: {}", length(w));
        let mut side = 0.0;
        for v in &w.points {
            let rel = [v[0] - STATION[0], v[1] - STATION[1]];
            let off = rel[0] * p[0] + rel[1] * p[1];
            let along = rel[0] * d[0] + rel[1] * d[1];
            let err = (off.abs() - half).abs();
            // The last half metre before the cloud's cut-off end sees only part of the sloping
            // band, so it may lean; it must still be near.
            if along.abs() <= 7.5 {
                worst = worst.max(err);
            } else {
                assert!(err < 0.2, "ragged end off by {err}");
            }
            side += off.signum();
        }
        sides.push(side.signum());
    }
    assert!(worst < 0.05, "plan wall off by {worst}");
    assert_ne!(sides[0], sides[1], "both walls on one side");
}

#[test]
fn tube_profile_gives_floor_and_ceiling() {
    let pts = tube(80_000, 2);
    let (d, _) = bearing();
    let lines = profile_walls(&pts, STATION, d, 0.25);
    assert_eq!(lines.len(), 2, "{lines:?}");
    let (floor, ceiling) = (&lines[0], &lines[1]);
    for (line, z) in [(floor, LIFT - B), (ceiling, LIFT + B)] {
        assert!(!line.closed);
        let first = line.points.first().unwrap()[0];
        let last = line.points.last().unwrap()[0];
        assert!(first < -7.5 && last > 7.5, "spans {first}..{last}");
        for v in &line.points {
            assert!((v[1] - z).abs() < 0.05, "profile z {} vs {z}", v[1]);
        }
    }
}

#[test]
fn tube_section_is_a_closed_outline_on_the_ellipse() {
    let pts = tube(80_000, 3);
    let (d, _) = bearing();
    let sec = section_outline(&pts, STATION, d, 0.3).expect("an outline");
    assert!(sec.closed);
    assert!(sec.points.len() >= 8);
    let worst = sec
        .points
        .iter()
        .map(|v| ellipse_dist(v[0], v[1] - LIFT))
        .fold(0.0, f64::max);
    assert!(worst < 0.05, "section off by {worst}");
}

#[test]
fn shaft_plan_is_one_closed_ring() {
    let (pts, c) = shaft(60_000, 4);
    let walls = plan_walls(&pts, STATION, &Cut::default());
    assert_eq!(walls.len(), 1, "{walls:?}");
    assert!(walls[0].closed);
    for v in &walls[0].points {
        let r = (v[0] - c[0]).hypot(v[1] - c[1]);
        assert!((r - 1.5).abs() < 0.05, "ring radius {r}");
    }
    // The other views need no bearing either and never panic.
    assert!(section_outline(&pts, STATION, [1.0, 0.0], 0.3).is_some());
    assert!(!profile_walls(&pts, STATION, [0.0, 1.0], 0.25).is_empty());
}

#[test]
fn shuffled_input_gives_identical_output() {
    let pts = tube(30_000, 5);
    let mix = shuffled(pts.clone(), 99);
    let (d, _) = bearing();
    let cut = Cut::default();
    assert_eq!(
        plan_walls(&pts, STATION, &cut),
        plan_walls(&mix, STATION, &cut)
    );
    assert_eq!(
        profile_walls(&pts, STATION, d, 0.25),
        profile_walls(&mix, STATION, d, 0.25)
    );
    assert_eq!(
        section_outline(&pts, STATION, d, 0.3),
        section_outline(&mix, STATION, d, 0.3)
    );
    let (sp, _) = shaft(20_000, 6);
    let smix = shuffled(sp.clone(), 7);
    assert_eq!(
        plan_walls(&sp, STATION, &cut),
        plan_walls(&smix, STATION, &cut)
    );
}

#[test]
fn nan_points_are_ignored() {
    let pts = tube(20_000, 8);
    let mut dirty = pts.clone();
    dirty.push([f64::NAN, 0.0, 0.0]);
    dirty.push([STATION[0], STATION[1], f64::INFINITY]);
    dirty.insert(10, [STATION[0], f64::NAN, STATION[2] + 1.0]);
    let (d, _) = bearing();
    let cut = Cut::default();
    assert_eq!(
        plan_walls(&pts, STATION, &cut),
        plan_walls(&dirty, STATION, &cut)
    );
    assert_eq!(
        profile_walls(&pts, STATION, d, 0.25),
        profile_walls(&dirty, STATION, d, 0.25)
    );
    assert_eq!(
        section_outline(&pts, STATION, d, 0.3),
        section_outline(&dirty, STATION, d, 0.3)
    );
}

#[test]
fn empty_sparse_and_bad_input_give_empty() {
    let cut = Cut::default();
    let none: Vec<[f64; 3]> = Vec::new();
    assert!(plan_walls(&none, STATION, &cut).is_empty());
    assert!(profile_walls(&none, STATION, [1.0, 0.0], 0.25).is_empty());
    assert!(section_outline(&none, STATION, [1.0, 0.0], 0.3).is_none());

    let few = &tube(5, 9);
    assert!(plan_walls(few, STATION, &cut).is_empty());
    assert!(profile_walls(few, STATION, [1.0, 0.0], 0.25).is_empty());
    assert!(section_outline(few, STATION, [1.0, 0.0], 0.3).is_none());

    let all_nan = vec![[f64::NAN; 3]; 100];
    assert!(plan_walls(&all_nan, STATION, &cut).is_empty());
    assert!(profile_walls(&all_nan, STATION, [1.0, 0.0], 0.25).is_empty());
    assert!(section_outline(&all_nan, STATION, [1.0, 0.0], 0.3).is_none());

    // Every point on the station itself, and every point identical.
    let same = vec![STATION; 500];
    assert!(plan_walls(&same, [STATION[0], STATION[1], STATION[2] - 1.0], &cut).is_empty());
    let _ = section_outline(&same, STATION, [1.0, 0.0], 0.3);
    let _ = profile_walls(&same, STATION, [1.0, 0.0], 0.25);

    let pts = tube(5_000, 10);
    let nan = [f64::NAN, 0.0, 0.0];
    assert!(plan_walls(&pts, nan, &cut).is_empty());
    let thin = Cut {
        height: 1.0,
        thickness: 0.0,
    };
    assert!(plan_walls(&pts, STATION, &thin).is_empty());
    let bad = Cut {
        height: f64::NAN,
        thickness: 0.3,
    };
    assert!(plan_walls(&pts, STATION, &bad).is_empty());
    assert!(profile_walls(&pts, STATION, [0.0, 0.0], 0.25).is_empty());
    assert!(profile_walls(&pts, STATION, [1.0, 0.0], 0.0).is_empty());
    assert!(profile_walls(&pts, STATION, [f64::NAN, 1.0], 0.25).is_empty());
    assert!(section_outline(&pts, STATION, [0.0, 0.0], 0.3).is_none());
    assert!(section_outline(&pts, STATION, [1.0, 0.0], -1.0).is_none());
    // A slice above the passage has nothing in it.
    let high = Cut {
        height: 10.0,
        thickness: 0.3,
    };
    assert!(plan_walls(&pts, STATION, &high).is_empty());
}

#[test]
fn types_round_trip_through_json() {
    let line = Polyline {
        points: vec![[1.0, 2.0], [3.5, -4.0]],
        closed: true,
    };
    let back: Polyline = serde_json::from_str(&serde_json::to_string(&line).unwrap()).unwrap();
    assert_eq!(back, line);
    let cut = Cut::default();
    let back: Cut = serde_json::from_str(&serde_json::to_string(&cut).unwrap()).unwrap();
    assert_eq!(back, cut);
}

#[test]
fn half_seen_section_is_an_open_arc_with_no_chord() {
    // Only the right-hand half of the tube was seen (the left side occluded).
    let (_, p) = bearing();
    let pts: Vec<[f64; 3]> = tube(80_000, 11)
        .into_iter()
        .filter(|q| (q[0] - STATION[0]) * p[0] + (q[1] - STATION[1]) * p[1] > 0.05)
        .collect();
    let (d, _) = bearing();
    let sec = section_outline(&pts, STATION, d, 0.3).expect("an arc");
    assert!(!sec.closed, "a half-seen outline must not close");
    for w in sec.points.windows(2) {
        let jump = (w[1][0] - w[0][0]).hypot(w[1][1] - w[0][1]);
        assert!(jump < 0.6, "chord of {jump} m across the unseen part");
    }
    let worst = sec
        .points
        .iter()
        .map(|v| ellipse_dist(v[0], v[1] - LIFT))
        .fold(0.0, f64::max);
    assert!(worst < 0.05, "arc off by {worst}");
    // It spans most of the seen half: from near the floor to near the ceiling.
    let zs: Vec<f64> = sec.points.iter().map(|v| v[1]).collect();
    let lo = zs.iter().copied().fold(f64::INFINITY, f64::min);
    let hi = zs.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    assert!(lo < LIFT - 0.8 && hi > LIFT + 0.8, "arc spans {lo}..{hi}");
}

#[test]
fn absurd_profile_coordinates_are_skipped_not_overflowed() {
    let mut pts = tube(20_000, 12);
    let (d, _) = bearing();
    let clean = profile_walls(&pts, STATION, d, 0.25);
    pts.push([1e300, 1e300, 0.0]);
    pts.push([-1e300, -1e300, 0.0]);
    pts.push([f64::MAX, 0.0, 0.0]);
    assert_eq!(profile_walls(&pts, STATION, d, 0.25), clean);
    // A tiny step makes every bin index huge: still no panic.
    let _ = profile_walls(&pts, STATION, d, 1e-300);
}

#[test]
fn two_million_points_run_quickly() {
    // Big clouds: only the slice is copied and sorted. Debug builds take a few seconds.
    let pts = tube(2_000_000, 13);
    let (d, _) = bearing();
    let t = std::time::Instant::now();
    assert_eq!(plan_walls(&pts, STATION, &Cut::default()).len(), 2);
    assert!(section_outline(&pts, STATION, d, 0.3).is_some());
    assert_eq!(profile_walls(&pts, STATION, d, 0.25).len(), 2);
    eprintln!("2M points, all three cuts: {:?}", t.elapsed());
}
