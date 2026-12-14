//! The rock halo kept in the cave (spec 2026-12-14-sheets-frames-registry decision 25): three settings with
//! defaults, held to their ranges, and two people's changes to different ones both kept.

use cave_doc::{ActorId, Document};
use cave_draw::{
    HALO_DEFAULT, Halo, halo, halo_is_set, set_halo_fade, set_halo_reach, set_halo_show,
};

#[test]
fn a_cave_with_no_halo_reads_the_defaults() {
    let doc = Document::new(ActorId(1));
    assert_eq!(halo(&doc), HALO_DEFAULT);
    assert_eq!(
        HALO_DEFAULT,
        Halo {
            show: true,
            reach: 6.0,
            fade: 0.5
        }
    );
    assert!(!halo_is_set(&doc));
}

#[test]
fn values_are_held_to_their_ranges_and_an_unchanged_one_writes_nothing() {
    let mut doc = Document::new(ActorId(1));
    doc.edit(set_halo_reach(&doc, 99.0).unwrap()).unwrap();
    doc.edit(set_halo_fade(&doc, -1.0).unwrap()).unwrap();
    doc.edit(set_halo_show(&doc, false).unwrap()).unwrap();
    assert_eq!(
        halo(&doc),
        Halo {
            show: false,
            reach: 60.0,
            fade: 0.0
        }
    );
    assert!(halo_is_set(&doc));
    assert!(set_halo_reach(&doc, 60.0).unwrap().is_empty());
    assert!(set_halo_show(&doc, false).unwrap().is_empty());
    assert!(set_halo_reach(&doc, f64::NAN).is_err());
    assert!(set_halo_fade(&doc, f64::INFINITY).is_err());
}

#[test]
fn two_people_changing_distance_and_fade_at_once_both_keep_theirs() {
    let base = Document::new(ActorId(1));
    let copy = |actor: u64| {
        let mut d = Document::new(ActorId(actor));
        for op in base.snapshot() {
            d.apply(&op).unwrap();
        }
        d
    };
    let (mut x, mut y) = (copy(2), copy(3));
    let ax = set_halo_reach(&x, 12.0).unwrap();
    let ox = x.edit(ax).unwrap().ops;
    let ay = set_halo_fade(&y, 0.2).unwrap();
    let oy = y.edit(ay).unwrap().ops;
    let (mut p, mut q) = (copy(4), copy(5));
    for op in ox.iter().chain(&oy) {
        p.apply(op).unwrap();
    }
    for op in oy.iter().chain(&ox) {
        q.apply(op).unwrap();
    }
    assert_eq!(p, q, "either order gives the same cave");
    assert_eq!(
        halo(&p),
        Halo {
            show: true,
            reach: 12.0,
            fade: 0.2
        }
    );
}
