//! Changing a sheet one setting at a time (spec 2026-12-14-sheets-frames-registry): what is refused, what a paper
//! change does to the frames, and a title block field typed and then given back to the notebook.

use cave_sheet::MARGIN_INCHES as M;
use cave_sheet::sheetset::*;
use cave_sheet::title::{Link, Values};
use std::collections::BTreeMap;

const B: &str = "ANSI B -- 17 x 11";
const A4: &str = "ISO A4 -- 297 x 210 mm";

/// A sheet with its main frame filling the default box and a detail frame near the right edge.
fn sheet() -> SheetDef {
    let mut d = blank("s1", "Sheet 1", B, false, [10.0, 20.0], 50.0).unwrap();
    d.frames.push(Viewframe {
        id: "d".into(),
        rect: [12.0, 6.0, 16.0, 9.0],
        center: [5.0, 5.0],
        feet_per_inch: 20.0,
        twist: 0.0,
        locked: false,
        hidden: vec![],
        layers: Default::default(),
        trips: Default::default(),
        clip: vec![],
        label: "Detail".into(),
        label_at: String::new(),
        shows: String::new(),
        extra: Default::default(),
    });
    d
}

/// The same with the detail turned into a section grid's cell.
fn cell() -> SheetDef {
    let mut d = sheet();
    d.frames[1].shows = "section:abc".into();
    d.auto = Some(Auto {
        group: "sections-1".into(),
        tile: "S1".into(),
        edited: false,
        overlap_in: 0.0,
        matches: vec![],
        extra: Default::default(),
    });
    d
}

fn none() -> BTreeMap<String, String> {
    BTreeMap::new()
}

#[test]
fn a_twist_wraps_and_a_scale_out_of_range_is_refused() {
    let mut d = sheet();
    edit_frame(
        &mut d,
        "d",
        &FrameEdit {
            twist: Some(370.0),
            ..Default::default()
        },
    )
    .unwrap();
    assert!((d.frames[1].twist - 10.0).abs() < 1e-9);
    edit_frame(
        &mut d,
        "d",
        &FrameEdit {
            twist: Some(-190.0),
            ..Default::default()
        },
    )
    .unwrap();
    assert!((d.frames[1].twist - 170.0).abs() < 1e-9);
    let before = d.clone();
    assert_eq!(
        edit_frame(
            &mut d,
            "d",
            &FrameEdit {
                feet_per_inch: Some(0.5),
                ..Default::default()
            }
        ),
        Err(SheetError::BadScale),
        "1:6 is under 1:10"
    );
    assert_eq!(
        edit_frame(
            &mut d,
            "d",
            &FrameEdit {
                feet_per_inch: Some(10_000.0),
                ..Default::default()
            }
        ),
        Err(SheetError::BadScale),
        "1:120000 is over 1:100000"
    );
    assert_eq!(
        edit_frame(
            &mut d,
            "d",
            &FrameEdit {
                twist: Some(f64::NAN),
                ..Default::default()
            }
        ),
        Err(SheetError::BadNumber)
    );
    assert_eq!(
        edit_frame(&mut d, "x", &FrameEdit::default()),
        Err(SheetError::NoFrame)
    );
    assert_eq!(d, before, "a refusal changes nothing");
}

#[test]
fn a_locked_frame_keeps_its_scale_and_twist_but_can_be_unlocked_in_the_same_edit() {
    let mut d = sheet();
    edit_frame(
        &mut d,
        "d",
        &FrameEdit {
            locked: Some(true),
            ..Default::default()
        },
    )
    .unwrap();
    let before = d.clone();
    assert_eq!(
        edit_frame(
            &mut d,
            "d",
            &FrameEdit {
                feet_per_inch: Some(10.0),
                ..Default::default()
            }
        ),
        Err(SheetError::Locked)
    );
    assert_eq!(
        edit_frame(
            &mut d,
            "d",
            &FrameEdit {
                twist: Some(5.0),
                ..Default::default()
            }
        ),
        Err(SheetError::Locked)
    );
    assert_eq!(d, before);
    edit_frame(
        &mut d,
        "d",
        &FrameEdit {
            label: Some(" B ".into()),
            hidden: Some(vec!["wall".into(), "wall".into()]),
            ..Default::default()
        },
    )
    .unwrap();
    assert_eq!(
        d.frames[1].label, "B",
        "the label is trimmed; it stays open on a locked frame"
    );
    assert_eq!(
        d.frames[1].hidden,
        vec!["wall".to_string()],
        "kinds are kept once"
    );
    edit_frame(
        &mut d,
        "d",
        &FrameEdit {
            locked: Some(false),
            feet_per_inch: Some(10.0),
            ..Default::default()
        },
    )
    .unwrap();
    assert_eq!(
        (d.frames[1].locked, d.frames[1].feet_per_inch),
        (false, 10.0)
    );
}

#[test]
fn a_section_cell_takes_scale_twist_and_label_from_its_grid_and_a_change_keeps_its_sheet() {
    let mut d = cell();
    for e in [
        FrameEdit {
            feet_per_inch: Some(10.0),
            ..Default::default()
        },
        FrameEdit {
            twist: Some(5.0),
            ..Default::default()
        },
        FrameEdit {
            label: Some("X".into()),
            ..Default::default()
        },
    ] {
        assert_eq!(edit_frame(&mut d, "d", &e), Err(SheetError::FromGrid));
    }
    assert!(!d.auto.as_ref().unwrap().edited);
    edit_frame(
        &mut d,
        "d",
        &FrameEdit {
            hidden: Some(vec![]),
            ..Default::default()
        },
    )
    .unwrap();
    assert!(
        !d.auto.as_ref().unwrap().edited,
        "a change to nothing is not an edit"
    );
    edit_frame(
        &mut d,
        "d",
        &FrameEdit {
            hidden: Some(vec!["lrud".into()]),
            ..Default::default()
        },
    )
    .unwrap();
    assert!(
        d.auto.as_ref().unwrap().edited,
        "a hand-changed cell's sheet is kept when the grid is laid out again"
    );
}

#[test]
fn a_new_paper_refits_the_default_frame_and_keeps_the_others_on_the_paper() {
    let mut d = sheet();
    let centres: Vec<[f64; 2]> = d.frames.iter().map(|f| f.center).collect();
    let detail = d.frames[1].rect;
    edit_sheet(
        &mut d,
        &[],
        &SheetEdit {
            paper: Some(A4.into()),
            turned: Some(true),
            ..Default::default()
        },
    )
    .unwrap();
    let want = default_rect(&d).unwrap();
    assert_eq!(
        d.frames[0].rect, want,
        "the frame that filled the old box fills the new one"
    );
    let (w, h) = paper_size(&d).unwrap();
    let r = d.frames[1].rect;
    assert!((r[2] - r[0] - (detail[2] - detail[0])).abs() < 1e-9);
    assert!(
        (r[3] - r[1] - (detail[3] - detail[1])).abs() < 1e-9,
        "a detail keeps its size in inches"
    );
    assert!(
        r[0] >= M - 1e-9 && r[2] <= w - M + 1e-9 && r[1] >= M - 1e-9 && r[3] <= h - M + 1e-9,
        "and is moved back inside the margin"
    );
    assert_eq!(
        d.frames.iter().map(|f| f.center).collect::<Vec<_>>(),
        centres,
        "no map centre moves"
    );
}

#[test]
fn unband_grows_an_old_banded_main_frame_to_the_whole_box_once() {
    // a sheet as an older version stored it: the band on and the main frame in the box above the furniture
    let mut d = sheet();
    d.band = true;
    let (w, h) = paper_size(&d).unwrap();
    let old = banded_rect(&d, &effective_values(&d, &none())).unwrap();
    assert!(old[1] > M + 1.0, "the old box stood above the furniture");
    d.frames[0].rect = old;
    let detail = d.frames[1].rect;
    let centres: Vec<[f64; 2]> = d.frames.iter().map(|f| f.center).collect();
    let u = unband(&d, &none()).expect("a banded sheet is brought over");
    assert!(!u.band, "the band flag is cleared");
    assert_eq!(
        u.frames[0].rect,
        [M, M, w - M, h - M],
        "the main frame fills the margin box"
    );
    assert_eq!(u.frames[1].rect, detail, "other frames stay");
    assert_eq!(
        u.frames.iter().map(|f| f.center).collect::<Vec<_>>(),
        centres,
        "no map centre moves"
    );
    assert_eq!(unband(&u, &none()), None, "once only");
}

#[test]
fn unband_leaves_a_hand_sized_main_frame_alone() {
    let mut d = sheet();
    d.band = true;
    let old = banded_rect(&d, &effective_values(&d, &none())).unwrap();
    d.frames[0].rect = [old[0] + 1.0, old[1], old[2] - 2.0, old[3]];
    let u = unband(&d, &none()).expect("a banded sheet is brought over");
    assert!(!u.band);
    assert_eq!(u.frames, d.frames, "no frame changes");
}

#[test]
fn a_sheet_name_must_be_given_and_not_taken() {
    let mut d = sheet();
    let other = blank("s2", "Cave Map", B, false, [0.0, 0.0], 50.0).unwrap();
    let others = std::slice::from_ref(&other);
    let name = |n: &str| SheetEdit {
        name: Some(n.into()),
        ..Default::default()
    };
    assert_eq!(
        edit_sheet(&mut d, others, &name("  ")),
        Err(SheetError::EmptyName)
    );
    assert_eq!(
        edit_sheet(&mut d, others, &name("cave map")),
        Err(SheetError::NameTaken("cave map".into())),
        "names that differ only in case would print alike"
    );
    edit_sheet(&mut d, others, &name(" Sheet 1 ")).unwrap();
    assert_eq!(d.name, "Sheet 1", "its own name again is fine");
    assert_eq!(
        edit_sheet(
            &mut d,
            &[],
            &SheetEdit {
                paper: Some("Napkin".into()),
                ..Default::default()
            }
        ),
        Err(SheetError::UnknownPaper)
    );
}

#[test]
fn the_last_frame_of_a_sheet_stays() {
    let mut d = cell();
    assert_eq!(
        remove_frames(&mut d, &["main".into(), "d".into()]),
        Err(SheetError::LastFrame)
    );
    assert_eq!(
        remove_frames(&mut d, &["nope".into()]),
        Err(SheetError::NoFrame)
    );
    remove_frames(&mut d, &["d".into()]).unwrap();
    assert_eq!(d.frames.len(), 1);
    assert!(
        d.auto.as_ref().unwrap().edited,
        "a grid's sheet with a frame taken off is kept"
    );
}

#[test]
fn a_typed_title_field_is_kept_and_clearing_it_follows_the_notebook_again() {
    let filled: BTreeMap<String, String> =
        [("caveName".to_string(), "Pitfall Cave".to_string())].into();
    let mut d = sheet();
    set_title(&mut d.values, "caveName", Some("Pitfall")).unwrap();
    assert_eq!(d.values["caveName"].link, Link::Manual);
    assert_eq!(
        effective_values(&d, &filled)["caveName"],
        "Pitfall",
        "the person's words win"
    );
    set_title(&mut d.values, "caveName", Some("")).unwrap();
    assert_eq!(
        effective_values(&d, &filled)["caveName"],
        "Pitfall Cave",
        "cleared: the notebook's again"
    );
    set_title(&mut d.values, "location", Some("Big Hollow")).unwrap();
    set_title(&mut d.values, "location", None).unwrap();
    assert!(
        !d.values.contains_key("location"),
        "an unlinked field cleared is empty"
    );
    let before: Values = d.values.clone();
    assert_eq!(
        set_title(&mut d.values, "sheetNumber", Some("2")),
        Err(SheetError::UnknownField),
        "the Sheet line is the sheet's name"
    );
    assert_eq!(
        set_title(&mut d.values, "colour", Some("x")),
        Err(SheetError::UnknownField)
    );
    assert_eq!(d.values, before);
}

#[test]
fn a_main_frame_off_the_box_and_a_big_detail_end_on_a_smaller_paper() {
    let mut d = sheet();
    // the main frame no longer equals the box (a title change made the band taller since), and a detail is
    // bigger than A4 portrait's usable box
    d.frames[0].rect[1] += 0.3;
    d.frames[1].rect = [2.0, 1.5, 15.0, 10.0];
    let fpi: Vec<f64> = d.frames.iter().map(|f| f.feet_per_inch).collect();
    edit_sheet(
        &mut d,
        &[],
        &SheetEdit {
            paper: Some(A4.into()),
            turned: Some(true),
            ..Default::default()
        },
    )
    .unwrap();
    let want = default_rect(&d).unwrap();
    assert_eq!(d.frames[0].rect, want, "the main frame fills the new box");
    let (w, h) = paper_size(&d).unwrap();
    for f in &d.frames {
        let r = f.rect;
        assert!(
            r[0] >= M - 1e-9 && r[2] <= w - M + 1e-9 && r[1] >= M - 1e-9 && r[3] <= h - M + 1e-9,
            "frame {} ends on the paper: {r:?} on {w} x {h}",
            f.id
        );
        assert!(r[2] - r[0] <= want[2] - want[0] + 1e-9 && r[3] - r[1] <= want[3] - want[1] + 1e-9);
    }
    assert_eq!(
        d.frames.iter().map(|f| f.feet_per_inch).collect::<Vec<_>>(),
        fpi,
        "no scale changes"
    );
}

#[test]
fn a_frame_within_a_hair_of_the_old_box_counts_as_filling_it() {
    let mut d = sheet();
    let old = d.frames[0].rect;
    d.frames[1].rect = [old[0] + 0.03, old[1] - 0.02, old[2] - 0.04, old[3] + 0.01];
    edit_sheet(
        &mut d,
        &[],
        &SheetEdit {
            paper: Some(A4.into()),
            turned: Some(true),
            ..Default::default()
        },
    )
    .unwrap();
    let (w, h) = paper_size(&d).unwrap();
    assert_eq!(d.frames[1].rect, [M, M, w - M, h - M]);
}

#[test]
fn a_generated_sheets_own_name_paper_or_title_change_keeps_it_from_its_grid() {
    let edit = |d: &mut SheetDef, e: SheetEdit| edit_sheet(d, &[], &e).unwrap();
    let edited = |d: &SheetDef| d.auto.as_ref().unwrap().edited;
    let mut d = cell();
    edit(
        &mut d,
        SheetEdit {
            name: Some("Sheet 1".into()),
            ..Default::default()
        },
    );
    assert!(!edited(&d), "its own name again is no change");
    edit(
        &mut d,
        SheetEdit {
            name: Some("Entrance".into()),
            ..Default::default()
        },
    );
    assert!(edited(&d));
    let mut d = cell();
    set_sheet_title(&mut d, "location", None).unwrap();
    assert!(!edited(&d), "clearing an empty field is no change");
    set_sheet_title(&mut d, "location", Some("Big Hollow")).unwrap();
    assert!(edited(&d));
    let mut d = cell();
    edit(
        &mut d,
        SheetEdit {
            paper: Some(A4.into()),
            ..Default::default()
        },
    );
    assert!(edited(&d));
}

#[test]
fn a_frame_label_goes_where_it_is_put_and_the_default_is_stored_as_nothing() {
    let mut d = sheet();
    let at = |d: &mut SheetDef, v: &str| {
        edit_frame(
            d,
            "d",
            &FrameEdit {
                label_at: Some(v.into()),
                ..Default::default()
            },
        )
    };
    at(&mut d, "bottom-right-out").unwrap();
    assert_eq!(d.frames[1].label_at, "bottom-right-out");
    assert_eq!(at(&mut d, "middle"), Err(SheetError::UnknownLabelPosition));
    assert_eq!(
        d.frames[1].label_at, "bottom-right-out",
        "a refusal changes nothing"
    );
    at(&mut d, "top-left").unwrap();
    assert_eq!(
        d.frames[1].label_at, "",
        "the default reads as an old sheet does"
    );
    assert!(!serde_json::to_string(&d).unwrap().contains("label_at"));
    // a section cell's label is laid out by its grid
    let mut c = cell();
    assert_eq!(at(&mut c, "top-center"), Err(SheetError::FromGrid));
}

#[test]
fn label_positions_sit_inside_or_just_outside_each_edge() {
    let r = [1.0, 2.0, 5.0, 4.0];
    let (len, h) = (1.0, 0.2);
    let o = |a: &str| label_origin(r, a, len, h);
    assert_eq!(o("top-left"), o(""), "empty is the default");
    assert_eq!(o("nonsense"), o("top-left"));
    let [x, y] = o("top-left");
    assert!(x > r[0] && y + h < r[3], "inside the top left corner");
    let [x, y] = o("top-center-out");
    assert!(
        (x + len / 2.0 - 3.0).abs() < 1e-9 && y > r[3],
        "centred, above the top edge"
    );
    let [x, y] = o("bottom-right");
    assert!(x + len < r[2] && y > r[1], "inside the bottom right corner");
    let [x, y] = o("bottom-left-out");
    assert!(
        (x - r[0]).abs() < 1e-9 && y + h < r[1],
        "below the bottom edge, flush left"
    );
    for a in LABEL_POSITIONS {
        let [x, _] = o(a);
        assert!(
            x >= r[0] - 1e-9 && x + len <= r[2] + 1e-9,
            "{a} stays within the frame's width"
        );
    }
}
