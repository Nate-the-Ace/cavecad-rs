//! cave-void: join tests.
use cave_void::Source;
use cave_void::fuse::ClipSample;
use cave_void::join::{W_FULL, join};
use cave_void::survey::Sample;

const S: Sample = Sample {
    d: -0.10,
    source: Source::Lrud,
    leg: 2,
};
const NONE: ClipSample = ClipSample {
    surface: None,
    void_w: 0.0,
    rock_w: 0.0,
    compass: 0.0,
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
fn full_measured_surface_wins() {
    let j = join(
        S,
        Some(ClipSample {
            surface: Some((0.12, W_FULL)),
            ..NONE
        }),
    );
    assert_eq!((j.d, j.source), (0.12, Source::Lidar));
    assert_eq!(
        j.survey_d, -0.10,
        "the survey's own distance is kept for the cut-back volume"
    );
    assert_eq!(
        join(
            S,
            Some(ClipSample {
                surface: Some((0.12, 4.0)),
                compass: 0.8,
                ..NONE
            })
        )
        .source,
        Source::LidarCompass
    );
}

#[test]
fn partial_measured_surface_blends() {
    let j = join(
        S,
        Some(ClipSample {
            surface: Some((0.10, W_FULL / 2.0)),
            ..NONE
        }),
    );
    assert!(j.d.abs() < 1e-12, "halfway between -0.10 and 0.10: {}", j.d);
    assert_eq!(j.source, Source::Lrud, "clip share is a half, not over");
}

#[test]
fn votes_decide_inside_or_outside_only() {
    // rock votes turn survey void to rock, keeping the survey's distance from its wall
    let j = join(
        S,
        Some(ClipSample {
            rock_w: 2.0,
            ..NONE
        }),
    );
    assert_eq!((j.d, j.source), (0.10, Source::Lidar));
    // void votes leave survey void alone
    assert_eq!(
        join(
            S,
            Some(ClipSample {
                void_w: 2.0,
                ..NONE
            })
        ),
        join(S, None)
    );
    // void votes turn survey rock to void
    let rock = Sample { d: 0.05, ..S };
    assert_eq!(
        join(
            rock,
            Some(ClipSample {
                void_w: 2.0,
                ..NONE
            })
        )
        .d,
        -0.05
    );
    // too few votes, or a tie, change nothing
    assert_eq!(
        join(
            S,
            Some(ClipSample {
                rock_w: 0.3,
                ..NONE
            })
        ),
        join(S, None)
    );
    assert_eq!(
        join(
            S,
            Some(ClipSample {
                rock_w: 2.0,
                void_w: 2.0,
                ..NONE
            })
        ),
        join(S, None)
    );
}
