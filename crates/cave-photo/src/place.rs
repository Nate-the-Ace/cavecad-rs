//! Placing a depth clip by Capture's station cards (spec Part G, "Placed by station cards"). While a depth clip records,
//! the phone finds the CURRENT, FORWARD and REAR cards and keeps each one's place in its own tracked frame (the depth
//! file's `cards`, in `cave_depth::cards::CardSeen` form). Here those places are matched to the survey's stations:
//! - CURRENT on the station the clip was taken at: the standing station, or one of its neighbours when the cards fit
//!   that better (a person's chosen station is the only one tried);
//! - FORWARD and REAR on that station's neighbours along a leg.
//!
//! Every assignment is tried and the best fit kept (`cave_depth::cards::fit_turn_shift`, scale locked); a north-aligned frame
//! (ARKit `.gravityAndHeading`) needs only a shift, so one card is enough there. A card farther from its station than
//! `cave_depth::cards::misfit_limit` allows is not used and is named. With no usable card the clip is placed by the compass at
//! its standing station and the reason is given. The placement is derived each time from the depth file and the survey,
//! never stored; only a person's choice of station is (`PhotoStationChosen`).

use cave_depth::cards::{
    CARD_CURRENT, CARD_FORWARD, CARD_REAR, CardSeen, Rigid, capture_to_survey, fit_turn_shift,
    misfit_limit,
};
use cave_doc::Document;
use cave_id::Id;
use cave_survey::{Params, Vec3};
use serde::Serialize;

/// A station as placement sees it: its id, label and survey position.
#[derive(Clone, Debug, PartialEq)]
pub struct Station {
    /// Its id.
    pub id: Id,
    /// Its label.
    pub label: String,
    /// Survey position, metres (x east, y north, z up).
    pub pos: Vec3,
}

/// The cave's stations with their positions (loop-closure adjusted, raw where the adjustment does not converge; in
/// survey order) and the station pairs joined by a leg.
pub fn survey_stations(doc: &Document) -> (Vec<Station>, Vec<(Id, Id)>) {
    let ex = cave_survey::extract(doc);
    let r = cave_survey::resolve(&ex.legs, &ex.fixed);
    let adj = Some(cave_survey::adjust(&ex.legs, &r, &Params::default())).filter(|a| a.adjusted);
    let mut placed: Vec<_> = r.stations.iter().collect();
    placed.sort_by_key(|(_, p)| p.seq);
    let stations = placed
        .into_iter()
        .map(|(id, p)| Station {
            id: *id,
            label: doc
                .entity(*id)
                .map(|e| e.text(cave_doc::Field::StationLabel))
                .unwrap_or_default(),
            pos: adj
                .as_ref()
                .and_then(|a| a.stations.get(id).copied())
                .unwrap_or(p.pos),
        })
        .collect();
    // A station tie is no passage: a clip is never placed along one.
    let legs = ex
        .legs
        .iter()
        .filter(|l| !ex.ties.contains(&l.shot))
        .map(|l| (l.from, l.to))
        .collect();
    (stations, legs)
}

/// A card used to place a clip.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct CardUse {
    /// CURRENT, FORWARD or REAR.
    pub word: String,
    /// The station it was on (id).
    pub station: String,
    /// That station's label.
    pub label: String,
    /// How far the placed card is from its station, metres.
    pub off_m: f64,
}

/// How a clip is placed (derived each time, never stored).
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct ClipPlace {
    /// Placed by its cards; otherwise by the compass at the standing station.
    pub by_cards: bool,
    /// The station it was taken at: the CURRENT card's when placed by cards, else the standing station (id).
    pub station: Option<String>,
    /// That station's label.
    pub label: String,
    /// The cards used, CURRENT first.
    pub used: Vec<CardUse>,
    /// The largest distance left between a used card and its station, metres.
    pub residual_m: f64,
    /// Cards seen but not used, each with why.
    pub dropped: Vec<String>,
    /// Why it is not placed by cards ('' when it is).
    pub why: String,
}

/// A placement and, when placed by cards, the transform from the survey axes of the capture frame
/// (`cave_depth::cards::capture_to_survey`) to the survey.
#[derive(Clone, Debug, PartialEq)]
pub struct Placed {
    /// The placement.
    pub place: ClipPlace,
    /// The transform, when placed by cards.
    pub rigid: Option<Rigid>,
}

/// Two cards must be at least this far apart sideways to fix the direction between them (as Capture's card chaining used).
const SIDEWAYS_M: f64 = 0.30;

fn word(id: u32) -> &'static str {
    match id {
        CARD_CURRENT => "CURRENT",
        CARD_FORWARD => "FORWARD",
        _ => "REAR",
    }
}

struct Fit {
    rigid: Rigid,
    residual: f64,
    limit: f64,
    offs: Vec<f64>,
}

/// Fits cards (survey axes of the capture frame) onto stations: turn and shift when two or more are spread sideways,
/// shift alone in a north-aligned frame. `None` when the direction cannot be fixed.
fn fit(pairs: &[(Vec3, Vec3)], north_aligned: bool) -> Option<Fit> {
    if pairs.is_empty() {
        return None;
    }
    let most = |f: &dyn Fn(Vec3) -> f64| {
        pairs
            .iter()
            .flat_map(|a| pairs.iter().map(move |b| (a.1, b.1)))
            .map(|(a, b)| f(b.minus(a)))
            .fold(0.0, f64::max)
    };
    let spread = most(&|v: Vec3| v.horizontal());
    let separation = most(&|v: Vec3| v.norm());
    let rigid = if pairs.len() >= 2 && spread >= SIDEWAYS_M {
        fit_turn_shift(pairs)?.0
    } else if north_aligned {
        let n = pairs.len() as f64;
        let d = pairs.iter().fold(Vec3::new(0.0, 0.0, 0.0), |a, (s, t)| {
            let m = t.minus(*s);
            Vec3::new(a.x + m.x / n, a.y + m.y / n, a.z + m.z / n)
        });
        Rigid { yaw: 0.0, shift: d }
    } else {
        return None;
    };
    let offs: Vec<f64> = pairs
        .iter()
        .map(|(s, t)| rigid.apply(*s).minus(*t).norm())
        .collect();
    let residual = offs.iter().copied().fold(0.0, f64::max);
    Some(Fit {
        rigid,
        residual,
        limit: misfit_limit(separation),
        offs,
    })
}

/// Places a clip by its `cards` (capture frame). `standing`: the photo's station; `chosen`: a person picked it (then it
/// is the only CURRENT tried). `north_aligned`: the frame's north is true north (iOS).
pub fn place_clip(
    stations: &[Station],
    legs: &[(Id, Id)],
    standing: Option<Id>,
    chosen: bool,
    cards: &[CardSeen],
    north_aligned: bool,
) -> Placed {
    let at = |id: Id| stations.iter().find(|s| s.id == id);
    let compass = |why: String, dropped: Vec<String>| Placed {
        place: ClipPlace {
            by_cards: false,
            station: standing.map(|s| s.to_string()),
            label: standing
                .and_then(at)
                .map(|s| s.label.clone())
                .unwrap_or_default(),
            used: Vec::new(),
            residual_m: 0.0,
            dropped,
            why,
        },
        rigid: None,
    };
    let seen: Vec<(u32, Vec3)> = [CARD_CURRENT, CARD_FORWARD, CARD_REAR]
        .iter()
        .filter_map(|&id| {
            cards
                .iter()
                .find(|c| c.id == id)
                .map(|c| (id, capture_to_survey(c.point)))
        })
        .collect();
    let Some(standing_id) = standing.filter(|s| at(*s).is_some()) else {
        return compass("its station is not in the survey yet".into(), Vec::new());
    };
    if seen.is_empty() {
        return compass("no station card seen".into(), Vec::new());
    }
    let neighbours = |s: Id| -> Vec<Id> {
        let mut v: Vec<Id> = legs
            .iter()
            .filter_map(|&(a, b)| {
                if a == s {
                    Some(b)
                } else if b == s {
                    Some(a)
                } else {
                    None
                }
            })
            .filter(|n| at(*n).is_some())
            .collect();
        v.sort();
        v.dedup();
        v
    };
    let currents: Vec<Id> = if chosen {
        vec![standing_id]
    } else {
        std::iter::once(standing_id)
            .chain(neighbours(standing_id))
            .collect()
    };
    // (cards used with their stations, cards dropped with their stations, the fit)
    /// Cards with the stations they are put on.
    type Cards = Vec<(u32, Id)>;
    type Try = (Cards, Cards, Fit);
    let mut best: Option<Try> = None;
    let mut worst_miss: Option<(u32, Id, f64)> = None;
    let mut could_fit = false;
    // some assignment at the standing station had two or more cards that could not fix the direction (one above
    // the other at a pitch): that is the reason given, before any disagreement of another assignment
    let mut stacked = false;
    for &c in &currents {
        let nb = neighbours(c);
        let options = |id: u32| -> Vec<Option<Id>> {
            if seen.iter().any(|s| s.0 == id) && !nb.is_empty() {
                nb.iter().map(|&n| Some(n)).collect()
            } else {
                vec![None]
            }
        };
        for f in options(CARD_FORWARD) {
            for r in options(CARD_REAR) {
                if f.is_some() && f == r {
                    continue;
                }
                let full: Vec<(u32, Id)> = seen
                    .iter()
                    .filter_map(|&(id, _)| match id {
                        CARD_CURRENT => Some((id, c)),
                        CARD_FORWARD => f.map(|s| (id, s)),
                        _ => r.map(|s| (id, s)),
                    })
                    .collect();
                // the full set, then each set with one card left out
                let mut sets: Vec<(Cards, Cards)> = vec![(full.clone(), Vec::new())];
                if full.len() > 1 {
                    for k in 0..full.len() {
                        let mut kept = full.clone();
                        let out = kept.remove(k);
                        sets.push((kept, vec![out]));
                    }
                }
                for (used, dropped) in sets {
                    let pairs: Vec<(Vec3, Vec3)> = used
                        .iter()
                        .map(|&(id, s)| {
                            (
                                seen.iter().find(|x| x.0 == id).unwrap().1,
                                at(s).unwrap().pos,
                            )
                        })
                        .collect();
                    let Some(fit) = fit(&pairs, north_aligned) else {
                        if c == standing_id && dropped.is_empty() && used.len() >= 2 {
                            stacked = true;
                        }
                        continue;
                    };
                    if c == standing_id {
                        could_fit = true; // the reasons given refer to the standing station's own cards
                    }
                    if fit.residual > fit.limit {
                        let (k, off) = fit
                            .offs
                            .iter()
                            .copied()
                            .enumerate()
                            .fold((0, 0.0), |m, (i, o)| if o > m.1 { (i, o) } else { m });
                        if c == standing_id
                            && dropped.is_empty()
                            && worst_miss.is_none_or(|w| off < w.2)
                        {
                            worst_miss = Some((used[k].0, used[k].1, off));
                        }
                        continue;
                    }
                    let rank = |t: &Try| {
                        (
                            t.1.len(),
                            t.0.first().is_some_and(|u| u.1 != standing_id),
                            t.2.residual,
                        )
                    };
                    let cand: Try = (used, dropped, fit);
                    if best.as_ref().is_none_or(|b| {
                        rank(&cand).partial_cmp(&rank(b)) == Some(std::cmp::Ordering::Less)
                    }) {
                        best = Some(cand);
                    }
                }
            }
        }
    }
    let label = |s: Id| at(s).map(|x| x.label.clone()).unwrap_or_default();
    let Some((used, dropped, fit)) = best else {
        let why = match worst_miss.filter(|_| !stacked) {
            Some((id, s, off)) => format!(
                "cards disagree: the {} card is {off:.1} m from where {} should be",
                word(id),
                label(s)
            ),
            None if !could_fit && seen.len() == 1 => {
                "one card seen, and this phone's frame has no north: the direction cannot be fixed"
                    .into()
            }
            None => {
                "the cards are straight above each other, so the direction cannot be fixed".into()
            }
        };
        return compass(why, Vec::new());
    };
    let dropped_words: Vec<String> = dropped
        .iter()
        .map(|&(id, s)| {
            let p = seen.iter().find(|x| x.0 == id).unwrap().1;
            let off = fit.rigid.apply(p).minus(at(s).unwrap().pos).norm();
            format!(
                "{} card is {off:.1} m from where {} should be, so it was not used",
                word(id),
                label(s)
            )
        })
        .collect();
    let current = used
        .iter()
        .find(|u| u.0 == CARD_CURRENT)
        .map(|u| u.1)
        .unwrap_or(standing_id);
    Placed {
        place: ClipPlace {
            by_cards: true,
            station: Some(current.to_string()),
            label: label(current),
            used: used
                .iter()
                .zip(&fit.offs)
                .map(|(&(id, s), &off)| CardUse {
                    word: word(id).into(),
                    station: s.to_string(),
                    label: label(s),
                    off_m: off,
                })
                .collect(),
            residual_m: fit.residual,
            dropped: dropped_words,
            why: String::new(),
        },
        rigid: Some(fit.rigid),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use cave_doc::ActorId;

    fn st(name: &str, x: f64, y: f64, z: f64) -> Station {
        Station {
            id: Id::from_name(name),
            label: name.into(),
            pos: Vec3::new(x, y, z),
        }
    }

    /// A3 - A4 - A5 along a passage.
    fn passage() -> (Vec<Station>, Vec<(Id, Id)>) {
        let s = vec![
            st("A3", 0.0, 0.0, 0.0),
            st("A4", 5.0, 1.0, 0.0),
            st("A5", 9.0, 4.0, 1.0),
        ];
        let legs = vec![(s[0].id, s[1].id), (s[1].id, s[2].id)];
        (s, legs)
    }

    /// The capture-frame point that a frame turned by `yaw` and shifted puts on survey point `v`.
    fn seen_at(frame: &Rigid, v: Vec3) -> [f64; 3] {
        let a = frame.inverse().apply(v); // survey axes of the capture frame
        [a.x, a.z, -a.y] // back out of capture_to_survey: (x, y, z) = (a.x, a.z, -a.y)
    }

    fn card(id: u32, p: [f64; 3]) -> CardSeen {
        CardSeen {
            id,
            word: word(id).into(),
            point: p,
            corners: Vec::new(),
            sightings: 12,
            spread_m: 0.01,
        }
    }

    fn frame() -> Rigid {
        Rigid {
            yaw: 37f64.to_radians(),
            shift: Vec3::new(120.0, -40.0, 3.0),
        }
    }

    #[test]
    fn three_cards_place_the_clip_on_its_survey() {
        let (s, legs) = passage();
        let f = frame();
        let cards = [
            card(CARD_CURRENT, seen_at(&f, s[1].pos)),
            card(CARD_FORWARD, seen_at(&f, s[2].pos)),
            card(CARD_REAR, seen_at(&f, s[0].pos)),
        ];
        let p = place_clip(&s, &legs, Some(s[1].id), false, &cards, false);
        assert!(
            p.place.by_cards
                && p.place.label == "A4"
                && p.place.used.len() == 3
                && p.place.residual_m < 1e-6,
            "{:?}",
            p.place
        );
        let r = p.rigid.unwrap();
        for c in &cards {
            let to = r.apply(capture_to_survey(c.point));
            assert!(
                s.iter().any(|x| to.minus(x.pos).norm() < 1e-6),
                "each card lands on its station"
            );
        }
    }

    #[test]
    fn the_current_cards_station_wins() {
        let (s, legs) = passage();
        let f = frame();
        // the person stood at A5 (CURRENT there, REAR on A4), the session still said A4
        let cards = [
            card(CARD_CURRENT, seen_at(&f, s[2].pos)),
            card(CARD_REAR, seen_at(&f, s[1].pos)),
        ];
        let p = place_clip(&s, &legs, Some(s[1].id), false, &cards, false);
        assert!(p.place.by_cards && p.place.label == "A5", "{:?}", p.place);
        let chosen = place_clip(&s, &legs, Some(s[1].id), true, &cards, false);
        assert_eq!(
            chosen.place.label, "A4",
            "a person's choice is the only station tried"
        );
    }

    #[test]
    fn a_card_that_disagrees_is_dropped_and_named() {
        let (s, legs) = passage();
        let f = frame();
        let off = Vec3::new(s[2].pos.x + 0.6, s[2].pos.y, s[2].pos.z);
        let cards = [
            card(CARD_CURRENT, seen_at(&f, s[1].pos)),
            card(CARD_FORWARD, seen_at(&f, off)),
            card(CARD_REAR, seen_at(&f, s[0].pos)),
        ];
        let p = place_clip(&s, &legs, Some(s[1].id), false, &cards, false);
        assert!(p.place.by_cards && p.place.used.len() == 2, "{:?}", p.place);
        assert_eq!(
            p.place.dropped,
            vec!["FORWARD card is 0.6 m from where A5 should be, so it was not used".to_string()]
        );
    }

    #[test]
    fn without_cards_or_north_the_compass_places_it_and_says_why() {
        let (s, legs) = passage();
        let f = frame();
        let none = place_clip(&s, &legs, Some(s[1].id), false, &[], true);
        assert!(
            !none.place.by_cards
                && none.place.why == "no station card seen"
                && none.place.label == "A4"
        );
        let one = [card(CARD_CURRENT, seen_at(&f, s[1].pos))];
        let p = place_clip(&s, &legs, Some(s[1].id), false, &one, false);
        assert!(
            !p.place.by_cards && p.place.why.contains("the direction cannot be fixed"),
            "{:?}",
            p.place
        );
        // north-aligned (iOS): one card places by a shift; the frame is not turned
        let north = Rigid {
            yaw: 0.0,
            shift: Vec3::new(10.0, 2.0, -1.0),
        };
        let q = place_clip(
            &s,
            &legs,
            Some(s[1].id),
            false,
            &[card(CARD_CURRENT, seen_at(&north, s[1].pos))],
            true,
        );
        assert!(q.place.by_cards && q.rigid.unwrap().yaw == 0.0 && q.place.residual_m < 1e-9);
        assert!(
            !place_clip(&s, &legs, None, false, &one, true)
                .place
                .by_cards,
            "a waiting photo is not placed"
        );
    }

    #[test]
    fn plumbline_pit_cards_straight_above_each_other_need_north() {
        let path = format!(
            "{}/../cave-survey/tests/golden/PlumblinePit.json",
            env!("CARGO_MANIFEST_DIR")
        );
        let doc = cave_fixture::from_shot_list(&std::fs::read_to_string(path).unwrap(), ActorId(1))
            .unwrap();
        let (s, legs) = survey_stations(&doc);
        // a pitch: a leg whose ends are within 30 cm sideways
        let (top, bottom) = legs
            .iter()
            .filter_map(|&(a, b)| {
                Some((s.iter().find(|x| x.id == a)?, s.iter().find(|x| x.id == b)?))
            })
            .find(|(a, b)| {
                b.pos.minus(a.pos).horizontal() < SIDEWAYS_M && (b.pos.z - a.pos.z).abs() > 2.0
            })
            .expect("Plumbline Pit has a free-hanging pitch");
        let f = frame();
        let cards = [
            card(CARD_CURRENT, seen_at(&f, top.pos)),
            card(CARD_FORWARD, seen_at(&f, bottom.pos)),
        ];
        let p = place_clip(&s, &legs, Some(top.id), false, &cards, false);
        assert!(
            !p.place.by_cards && p.place.why.contains("straight above each other"),
            "{:?}",
            p.place
        );
        let north = Rigid {
            yaw: 0.0,
            shift: Vec3::new(3.0, 4.0, 5.0),
        };
        let cards = [
            card(CARD_CURRENT, seen_at(&north, top.pos)),
            card(CARD_FORWARD, seen_at(&north, bottom.pos)),
        ];
        let q = place_clip(&s, &legs, Some(top.id), false, &cards, true);
        assert!(
            q.place.by_cards && q.rigid.unwrap().yaw == 0.0 && q.place.residual_m < 1e-6,
            "with north: a shift, no invented turn"
        );
    }

    #[test]
    fn moving_a_photo_marks_its_station_as_chosen() {
        let path = format!(
            "{}/../cave-survey/tests/golden/PlumblinePit.json",
            env!("CARGO_MANIFEST_DIR")
        );
        let mut doc =
            cave_fixture::from_shot_list(&std::fs::read_to_string(path).unwrap(), ActorId(1))
                .unwrap();
        let (s, _) = survey_stations(&doc);
        let p = Id::from_name("chosen");
        let add = crate::add(
            &doc,
            p,
            &crate::NewPhoto {
                ext: "mov".into(),
                sha: "ab".repeat(32),
                size: 5,
                seconds: Some(3.0),
                station: Some(s[0].id),
                ..crate::NewPhoto::default()
            },
        )
        .unwrap();
        doc.edit(add).unwrap();
        assert!(
            !doc.entity(p)
                .unwrap()
                .flag(cave_doc::Field::PhotoStationChosen)
        );
        doc.edit(crate::move_to(&doc, &[p], s[1].id).unwrap())
            .unwrap();
        assert!(
            doc.entity(p)
                .unwrap()
                .flag(cave_doc::Field::PhotoStationChosen)
        );
    }
}
