//! cave-void: join tests.
use cave_void::Source;
use cave_void::join::{W_FULL, join};
use cave_void::survey::Sample;

const S: Sample = Sample {
    d: -0.10,
    source: Source::Lrud,
    leg: 2,
};

#[test]
fn survey_only_without_clips() {
    let j = join(S, None);
    assert_eq!(
        (j.d, j.source, j.leg, j.survey_d),
        (-0.10, Source::Lrud, 2, -0.10)
    );
}

#[test]
fn full_clip_weight_wins() {
    let j = join(S, Some((0.12, W_FULL, 0.0)));
    assert_eq!((j.d, j.source), (0.12, Source::Lidar));
    assert_eq!(
        j.survey_d, -0.10,
        "the survey's own distance is kept for the cut-back volume"
    );
    assert_eq!(join(S, Some((0.12, 4.0, 0.8))).source, Source::LidarCompass);
}

#[test]
fn partial_weight_blends() {
    let j = join(S, Some((0.10, W_FULL / 2.0, 0.0)));
    assert!(j.d.abs() < 1e-12, "halfway between -0.10 and 0.10: {}", j.d);
    assert_eq!(j.source, Source::Lrud, "clip share is a half, not over");
}
