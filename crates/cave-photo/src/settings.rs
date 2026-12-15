//! A person's settings on a photo or clip after it was taken (spec 2026-12-14-media-registry): the trip it was on, when
//! it was taken, a correction of the measured heading and tilt (kept as a turn: the reading never changes), a heading or
//! tilt typed for a photo with no reading (kept as given, never as a turn of a reading that does not exist), and a
//! clip's trim span, poster frame and mute. The clip file is never cut: playback, depth and measuring use the span.

use crate::{PhotoError, photo_entity, set};
use cave_doc::{Action, Document, Entity, Field, Kind, Value};
use cave_id::Id;

/// The shortest trim span kept, seconds. A person's trim narrower than this is refused ([`set_trim`]); ends that two
/// devices set past each other are swapped, and if the span left between them is narrower than this the whole clip
/// plays ([`span_of`]).
pub const MIN_SPAN: f64 = 0.1;

/// An angle as a turn: above -180, up to 180 degrees.
pub fn wrap_turn(deg: f64) -> f64 {
    let d = (deg + 180.0).rem_euclid(360.0) - 180.0;
    if d == -180.0 { 180.0 } else { d }
}

/// True for a time as the app writes it, and nothing else: `YYYY-MM-DDTHH:MM`, optional `:SS` with an optional
/// fraction, then the offset of the zone it was taken in: `Z` or `±HH:MM`. Month 1–12, day 1–31, hour 0–23, minutes
/// and seconds 0–59, offset hours 0–23.
pub fn is_time(s: &str) -> bool {
    let b = s.as_bytes();
    let num = |i: usize, n: usize, lo: u32, hi: u32| -> bool {
        b.get(i..i + n).is_some_and(|d| {
            d.iter().all(u8::is_ascii_digit)
                && (lo..=hi).contains(&d.iter().fold(0u32, |v, c| v * 10 + u32::from(c - b'0')))
        })
    };
    let at = |i: usize, c: u8| b.get(i) == Some(&c);
    if !(num(0, 4, 0, 9999)
        && at(4, b'-')
        && num(5, 2, 1, 12)
        && at(7, b'-')
        && num(8, 2, 1, 31)
        && at(10, b'T')
        && num(11, 2, 0, 23)
        && at(13, b':')
        && num(14, 2, 0, 59))
    {
        return false;
    }
    let mut i = 16;
    if at(i, b':') {
        if !num(i + 1, 2, 0, 59) {
            return false;
        }
        i += 3;
        if at(i, b'.') {
            let digits = b[i + 1..].iter().take_while(|c| c.is_ascii_digit()).count();
            if digits == 0 || digits > 9 {
                return false;
            }
            i += 1 + digits;
        }
    }
    match b.get(i) {
        Some(b'Z') => i + 1 == b.len(),
        Some(b'+' | b'-') => {
            i + 6 == b.len() && num(i + 1, 2, 0, 23) && at(i + 3, b':') && num(i + 4, 2, 0, 59)
        }
        _ => false,
    }
}

fn trip_ok(doc: &Document, trip: Option<Id>) -> Result<(), PhotoError> {
    if let Some(t) = trip {
        doc.entity(t)
            .filter(|e| e.kind() == Kind::Trip)
            .ok_or(PhotoError::NotATrip)?;
    }
    Ok(())
}

/// Moves photos to another trip (`None`: no trip). A photo already on it is left.
pub fn set_trip(
    doc: &Document,
    photos: &[Id],
    trip: Option<Id>,
) -> Result<Vec<Action>, PhotoError> {
    trip_ok(doc, trip)?;
    let mut out = Vec::new();
    for &p in photos {
        if photo_entity(doc, p)?.reference(Field::PhotoTrip) != trip {
            out.push(set(p, Field::PhotoTrip, Value::Ref(trip)));
        }
    }
    Ok(out)
}

/// Sets when a photo was taken: ISO 8601 as the app writes it, with the offset of the zone it was taken in (`Z` counts;
/// a time with no offset is refused, [`is_time`]); empty clears it. Display only: it never orders anything.
pub fn set_taken_at(doc: &Document, photo: Id, iso: &str) -> Result<Vec<Action>, PhotoError> {
    let e = photo_entity(doc, photo)?;
    let t = iso.trim();
    if !t.is_empty() && !is_time(t) {
        return Err(PhotoError::BadTime);
    }
    Ok(if e.text(Field::PhotoTakenAt) == t {
        Vec::new()
    } else {
        vec![set(photo, Field::PhotoTakenAt, Value::Text(t.into()))]
    })
}

/// The heading a photo is shown with, degrees magnetic before the declination: the reading turned by a person's
/// correction, or the heading a person typed for a photo with no reading. `None`: no bearing (nothing invents one).
pub fn heading_of(e: &Entity) -> Option<f64> {
    match e.number(Field::PhotoHeading) {
        Some(h) => Some((h + e.number(Field::PhotoHeadingTurn).unwrap_or(0.0)).rem_euclid(360.0)),
        None => e
            .number(Field::PhotoHeadingGiven)
            .map(|g| g.rem_euclid(360.0)),
    }
}

/// The tilt a photo is shown with: the reading with a person's correction, or the tilt typed for a photo with none; within ±90.
pub fn tilt_of(e: &Entity) -> Option<f64> {
    match e.number(Field::PhotoTilt) {
        Some(t) => Some((t + e.number(Field::PhotoTiltTurn).unwrap_or(0.0)).clamp(-90.0, 90.0)),
        None => e
            .number(Field::PhotoTiltGiven)
            .map(|g| g.clamp(-90.0, 90.0)),
    }
}

/// Sets the correction of a photo's measured heading (degrees, kept within ±180; `None` or 0 removes it). Refused for a
/// photo with no reading: a correction of nothing would invent a bearing.
pub fn set_heading_turn(
    doc: &Document,
    photo: Id,
    turn: Option<f64>,
) -> Result<Vec<Action>, PhotoError> {
    let e = photo_entity(doc, photo)?;
    if e.number(Field::PhotoHeading).is_none() {
        return Err(PhotoError::NoReading);
    }
    let t = turn
        .filter(|t| t.is_finite())
        .map(wrap_turn)
        .filter(|t| t.abs() > 1e-9);
    Ok(if e.number(Field::PhotoHeadingTurn) == t {
        Vec::new()
    } else {
        vec![set(photo, Field::PhotoHeadingTurn, Value::Number(t))]
    })
}

/// Turns photos by `delta` degrees ("Turn all by"): a reading's correction grows by it, a given heading turns by it, a
/// photo with neither is left with none. Their differences are kept.
pub fn turn_heading(doc: &Document, photos: &[Id], delta: f64) -> Result<Vec<Action>, PhotoError> {
    if !delta.is_finite() {
        return Err(PhotoError::BadAngle);
    }
    let mut out = Vec::new();
    for &p in photos {
        let e = photo_entity(doc, p)?;
        if e.number(Field::PhotoHeading).is_some() {
            let now = e.number(Field::PhotoHeadingTurn).unwrap_or(0.0);
            out.extend(set_heading_turn(doc, p, Some(now + delta))?);
        } else if let Some(g) = e.number(Field::PhotoHeadingGiven) {
            out.push(set(
                p,
                Field::PhotoHeadingGiven,
                Value::Number(Some((g + delta).rem_euclid(360.0))),
            ));
        }
    }
    Ok(out)
}

/// Sets the heading of a photo that has no reading (degrees magnetic; `None` clears it): stored as given. Refused for a
/// photo with a reading, which takes a correction instead ([`set_heading_turn`]).
pub fn set_heading_given(
    doc: &Document,
    photo: Id,
    magnetic: Option<f64>,
) -> Result<Vec<Action>, PhotoError> {
    let e = photo_entity(doc, photo)?;
    if e.number(Field::PhotoHeading).is_some() {
        return Err(PhotoError::HasReading);
    }
    let g = magnetic
        .filter(|h| h.is_finite())
        .map(|h| h.rem_euclid(360.0));
    Ok(if e.number(Field::PhotoHeadingGiven) == g {
        Vec::new()
    } else {
        vec![set(photo, Field::PhotoHeadingGiven, Value::Number(g))]
    })
}

/// Sets the correction of a photo's measured tilt (degrees; `None` or 0 removes it). Refused for a photo with no reading.
pub fn set_tilt_turn(
    doc: &Document,
    photo: Id,
    turn: Option<f64>,
) -> Result<Vec<Action>, PhotoError> {
    let e = photo_entity(doc, photo)?;
    if e.number(Field::PhotoTilt).is_none() {
        return Err(PhotoError::NoReading);
    }
    let t = turn
        .filter(|t| t.is_finite())
        .map(|t| t.clamp(-180.0, 180.0))
        .filter(|t| t.abs() > 1e-9);
    Ok(if e.number(Field::PhotoTiltTurn) == t {
        Vec::new()
    } else {
        vec![set(photo, Field::PhotoTiltTurn, Value::Number(t))]
    })
}

/// Tilts photos by `delta` degrees ("Tilt all by"): a reading's correction grows by it, a given tilt moves by it (within
/// ±90), a photo with neither is left with none.
pub fn turn_tilt(doc: &Document, photos: &[Id], delta: f64) -> Result<Vec<Action>, PhotoError> {
    if !delta.is_finite() {
        return Err(PhotoError::BadAngle);
    }
    let mut out = Vec::new();
    for &p in photos {
        let e = photo_entity(doc, p)?;
        if e.number(Field::PhotoTilt).is_some() {
            let now = e.number(Field::PhotoTiltTurn).unwrap_or(0.0);
            out.extend(set_tilt_turn(doc, p, Some(now + delta))?);
        } else if let Some(g) = e.number(Field::PhotoTiltGiven) {
            out.push(set(
                p,
                Field::PhotoTiltGiven,
                Value::Number(Some((g + delta).clamp(-90.0, 90.0))),
            ));
        }
    }
    Ok(out)
}

/// Sets the tilt of a photo that has no reading (degrees, within ±90; `None` clears it). Refused for a photo with a reading.
pub fn set_tilt_given(
    doc: &Document,
    photo: Id,
    tilt: Option<f64>,
) -> Result<Vec<Action>, PhotoError> {
    let e = photo_entity(doc, photo)?;
    if e.number(Field::PhotoTilt).is_some() {
        return Err(PhotoError::HasReading);
    }
    let g = tilt.filter(|t| t.is_finite()).map(|t| t.clamp(-90.0, 90.0));
    Ok(if e.number(Field::PhotoTiltGiven) == g {
        Vec::new()
    } else {
        vec![set(photo, Field::PhotoTiltGiven, Value::Number(g))]
    })
}

/// A clip's length in seconds, or `NotAClip` for a still.
fn clip_len(e: &Entity) -> Result<f64, PhotoError> {
    e.number(Field::PhotoSeconds)
        .filter(|s| *s > 0.0)
        .ok_or(PhotoError::NotAClip)
}

/// The part of a clip that plays, `[in, out]` seconds: unset ends are the clip's ends; ends set past each other (two
/// devices trimmed at once) are taken in order; a span narrower than [`MIN_SPAN`] plays the whole clip. `None` for a still.
pub fn span_of(e: &Entity) -> Option<[f64; 2]> {
    let len = e.number(Field::PhotoSeconds).filter(|s| *s > 0.0)?;
    let a = e.number(Field::PhotoTrimIn).unwrap_or(0.0).clamp(0.0, len);
    let b = e.number(Field::PhotoTrimOut).unwrap_or(len).clamp(0.0, len);
    let (lo, hi) = if a <= b { (a, b) } else { (b, a) };
    Some(if hi - lo < MIN_SPAN {
        [0.0, len]
    } else {
        [lo, hi]
    })
}

/// The poster frame shown, seconds: the one set, pulled into the span, else the middle of the span. `None` for a still.
pub fn poster_of(e: &Entity) -> Option<f64> {
    let [a, b] = span_of(e)?;
    Some(
        e.number(Field::PhotoPoster)
            .map_or((a + b) / 2.0, |p| p.clamp(a, b)),
    )
}

/// Trims a clip to `[start, end]` seconds (`None`: that end of the clip). Both are kept within the clip; an In after the
/// Out is refused ([`PhotoError::TrimOrder`]) and so is a span under [`MIN_SPAN`]. An end at the clip's own end is stored as unset. A poster frame left outside the new span is
/// pulled to its nearest end in the same edit. The file is never cut.
pub fn set_trim(
    doc: &Document,
    photo: Id,
    start: Option<f64>,
    end: Option<f64>,
) -> Result<Vec<Action>, PhotoError> {
    let e = photo_entity(doc, photo)?;
    let len = clip_len(e)?;
    let fin = |v: Option<f64>| v.filter(|x| x.is_finite()).map(|x| x.clamp(0.0, len));
    let (a, b) = (fin(start), fin(end));
    let (lo, hi) = (a.unwrap_or(0.0), b.unwrap_or(len));
    if lo > hi {
        return Err(PhotoError::TrimOrder);
    }
    if hi - lo < MIN_SPAN {
        return Err(PhotoError::BadTrim);
    }
    let a = a.filter(|x| *x > 0.0);
    let b = b.filter(|x| *x < len);
    let mut out = Vec::new();
    if e.number(Field::PhotoTrimIn) != a {
        out.push(set(photo, Field::PhotoTrimIn, Value::Number(a)));
    }
    if e.number(Field::PhotoTrimOut) != b {
        out.push(set(photo, Field::PhotoTrimOut, Value::Number(b)));
    }
    if let Some(p) = e.number(Field::PhotoPoster)
        && !(lo..=hi).contains(&p)
    {
        out.push(set(
            photo,
            Field::PhotoPoster,
            Value::Number(Some(p.clamp(lo, hi))),
        ));
    }
    Ok(out)
}

/// Sets a clip's poster frame (seconds, pulled into its span; `None`: the middle of the span).
pub fn set_poster(doc: &Document, photo: Id, at: Option<f64>) -> Result<Vec<Action>, PhotoError> {
    let e = photo_entity(doc, photo)?;
    clip_len(e)?;
    let [a, b] = span_of(e).ok_or(PhotoError::NotAClip)?;
    let p = at.filter(|x| x.is_finite()).map(|x| x.clamp(a, b));
    Ok(if e.number(Field::PhotoPoster) == p {
        Vec::new()
    } else {
        vec![set(photo, Field::PhotoPoster, Value::Number(p))]
    })
}

/// Makes clips play without sound, or with it again. Playback only: the files keep their sound. Stills in `photos`
/// are skipped (a mixed selection mutes its clips), never an error.
pub fn set_mute(doc: &Document, photos: &[Id], on: bool) -> Result<Vec<Action>, PhotoError> {
    let mut out = Vec::new();
    for &p in photos {
        let e = photo_entity(doc, p)?;
        if clip_len(e).is_err() {
            continue;
        }
        if e.flag(Field::PhotoMute) != on {
            out.push(set(p, Field::PhotoMute, Value::Flag(on)));
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{NewPhoto, Resolver, add, display_heading};
    use cave_doc::ActorId;
    use cave_survey::survey_order;

    fn cave() -> Document {
        let path = format!(
            "{}/../cave-survey/tests/golden/PlumblinePit.json",
            env!("CARGO_MANIFEST_DIR")
        );
        cave_fixture::from_shot_list(&std::fs::read_to_string(path).unwrap(), ActorId(1)).unwrap()
    }

    /// Applies actions as one edit (nothing when there are none).
    macro_rules! go {
        ($doc:ident, $actions:expr $(,)?) => {{
            let actions: Vec<Action> = $actions;
            if !actions.is_empty() {
                $doc.edit(actions).unwrap();
            }
        }};
    }

    fn a2(doc: &Document) -> Id {
        survey_order(doc)
            .into_iter()
            .find(|(_, l)| l == "A2")
            .unwrap()
            .0
    }

    /// Adds a photo at A2 (a clip when `seconds` is given) and gives its id.
    fn photo(
        doc: &mut Document,
        name: &str,
        heading: Option<f64>,
        tilt: Option<f64>,
        seconds: Option<f64>,
    ) -> Id {
        let id = Id::from_name(name);
        let p = NewPhoto {
            ext: if seconds.is_some() { "mov" } else { "jpg" }.into(),
            sha: "ab".repeat(32),
            size: 1000,
            station: Some(a2(doc)),
            heading,
            tilt,
            seconds,
            ..NewPhoto::default()
        };
        go!(doc, add(doc, id, &p).unwrap());
        id
    }

    #[test]
    fn turns_wrap_and_times_are_checked() {
        assert_eq!(wrap_turn(190.0), -170.0);
        assert_eq!(wrap_turn(-190.0), 170.0);
        assert_eq!(wrap_turn(-180.0), 180.0);
        assert_eq!(wrap_turn(540.0), 180.0);
        assert!(is_time("2026-12-13T14:05:00-05:00"));
        assert!(is_time("2026-12-13T15:00:00Z"));
        assert!(is_time("2026-12-13T14:05+01:00"));
        assert!(is_time("2026-12-13T14:05:09.123Z"));
        assert!(is_time("2026-12-13T23:59:59.5+14:00"));
        for bad in [
            "2026-12-13T14:05",
            "2026-12-13T14:05:00",
            "yesterday",
            "2026-12-13",
            "2026-13-13T14:05Z",
            "2026-00-13T14:05Z",
            "2026-12-32T14:05Z",
            "2026-12-00T14:05Z",
            "2026-12-13T24:05Z",
            "2026-12-13T14:60Z",
            "2026-12-13T14:05:60Z",
            "2026-12-13T14:05:00.Z",
            "2026-12-13T14:05:00Zjunk",
            "2026-12-13T14:05:00-0500",
            "2026-12-13T14:05:00-05:00 and more",
            "2026-12-13T14:05:00+5:00",
            "2026-12-13 14:05Z",
        ] {
            assert!(!is_time(bad), "{bad}");
        }
    }

    #[test]
    fn a_correction_turns_the_reading_and_keeps_it() {
        let mut doc = cave();
        let p = photo(&mut doc, "turn-1", Some(350.0), Some(5.0), None);
        go!(doc, set_heading_turn(&doc, p, Some(20.0)).unwrap());
        assert_eq!(heading_of(doc.entity(p).unwrap()), Some(10.0));
        go!(doc, turn_heading(&doc, &[p], 200.0).unwrap());
        let e = doc.entity(p).unwrap();
        assert_eq!(
            e.number(Field::PhotoHeadingTurn),
            Some(-140.0),
            "220 wraps to -140"
        );
        assert_eq!(heading_of(e), Some(210.0));
        let info = Resolver::new(&doc).info(p).unwrap();
        assert_eq!(info.heading, Some(350.0), "the reading is kept");
        assert_eq!(info.heading_turn, -140.0);
        assert_eq!(
            info.shown_heading,
            display_heading(Some(210.0), info.declination)
        );
        go!(doc, set_heading_turn(&doc, p, None).unwrap());
        assert_eq!(
            heading_of(doc.entity(p).unwrap()),
            Some(350.0),
            "cleared: the reading again"
        );
        assert!(
            set_heading_turn(&doc, p, Some(0.0)).unwrap().is_empty(),
            "no turn is no turn"
        );
        go!(doc, set_tilt_turn(&doc, p, Some(90.0)).unwrap());
        assert_eq!(
            tilt_of(doc.entity(p).unwrap()),
            Some(90.0),
            "a tilt stays within ±90"
        );
        go!(doc, turn_tilt(&doc, &[p], -100.0).unwrap());
        assert_eq!(tilt_of(doc.entity(p).unwrap()), Some(-5.0));
        assert_eq!(
            set_heading_given(&doc, p, Some(12.0)),
            Err(PhotoError::HasReading),
            "a photo with a reading takes a turn, never a given heading"
        );
    }

    #[test]
    fn a_photo_with_no_bearing_never_gets_one_invented() {
        let mut doc = cave();
        let p = photo(&mut doc, "pitch-1", None, Some(-84.0), None);
        assert!(
            turn_heading(&doc, &[p], 15.0).unwrap().is_empty(),
            "nothing to turn"
        );
        assert_eq!(
            set_heading_turn(&doc, p, Some(5.0)),
            Err(PhotoError::NoReading)
        );
        assert_eq!(heading_of(doc.entity(p).unwrap()), None);
        assert_eq!(Resolver::new(&doc).info(p).unwrap().shown_heading, None);
        go!(doc, set_heading_given(&doc, p, Some(-30.0)).unwrap());
        assert_eq!(
            heading_of(doc.entity(p).unwrap()),
            Some(330.0),
            "typed: stored as given"
        );
        assert_eq!(doc.entity(p).unwrap().number(Field::PhotoHeadingTurn), None);
        go!(doc, turn_heading(&doc, &[p], 40.0).unwrap());
        assert_eq!(
            heading_of(doc.entity(p).unwrap()),
            Some(10.0),
            "a given heading turns with the rest"
        );
        go!(doc, set_heading_given(&doc, p, None).unwrap());
        assert_eq!(heading_of(doc.entity(p).unwrap()), None);
        let q = photo(&mut doc, "no-tilt", None, None, None);
        assert!(turn_tilt(&doc, &[q], 3.0).unwrap().is_empty());
        go!(doc, set_tilt_given(&doc, q, Some(-120.0)).unwrap());
        assert_eq!(tilt_of(doc.entity(q).unwrap()), Some(-90.0));
    }

    #[test]
    fn a_trim_keeps_its_span_and_pulls_the_poster_in() {
        let mut doc = cave();
        let c = photo(&mut doc, "clip-trim", Some(200.0), Some(0.0), Some(24.0));
        let e = |doc: &Document| doc.entity(c).unwrap().clone();
        assert_eq!(span_of(&e(&doc)), Some([0.0, 24.0]));
        assert_eq!(poster_of(&e(&doc)), Some(12.0), "unset: the middle");
        go!(doc, set_trim(&doc, c, Some(2.0), Some(10.0)).unwrap());
        assert_eq!(span_of(&e(&doc)), Some([2.0, 10.0]));
        assert_eq!(poster_of(&e(&doc)), Some(6.0));
        go!(doc, set_poster(&doc, c, Some(8.0)).unwrap());
        let acts = set_trim(&doc, c, Some(9.0), None).unwrap();
        assert!(
            acts.iter().any(|a| matches!(a, Action::Set { field: Field::PhotoPoster, value: Value::Number(Some(p)), .. } if *p == 9.0)),
            "the poster is pulled to the new In in the same edit"
        );
        go!(doc, acts);
        assert_eq!(span_of(&e(&doc)), Some([9.0, 24.0]));
        assert_eq!(
            e(&doc).number(Field::PhotoTrimOut),
            None,
            "an end at the clip's end is stored as unset"
        );
        assert_eq!(
            set_trim(&doc, c, Some(5.0), Some(5.05)),
            Err(PhotoError::BadTrim)
        );
        assert_eq!(
            set_trim(&doc, c, Some(10.0), Some(4.0)),
            Err(PhotoError::TrimOrder),
            "an In after the Out has its own error"
        );
        assert_eq!(
            PhotoError::TrimOrder.to_string(),
            "the trim's In is after its Out"
        );
        go!(doc, set_trim(&doc, c, Some(-3.0), Some(99.0)).unwrap());
        assert_eq!(span_of(&e(&doc)), Some([0.0, 24.0]), "kept within the clip");
        go!(doc, set_poster(&doc, c, Some(30.0)).unwrap());
        assert_eq!(poster_of(&e(&doc)), Some(24.0));
        go!(doc, set_mute(&doc, &[c], true).unwrap());
        let info = Resolver::new(&doc).info(c).unwrap();
        assert!(info.mute);
        assert_eq!((info.span, info.poster_at), (Some([0.0, 24.0]), Some(24.0)));
        let still = photo(&mut doc, "still-trim", None, None, None);
        assert_eq!(
            set_trim(&doc, still, Some(1.0), None),
            Err(PhotoError::NotAClip)
        );
        assert_eq!(
            set_mute(&doc, &[still, c], false).unwrap().len(),
            1,
            "a still in the selection is skipped; the clip is unmuted"
        );
        assert!(set_mute(&doc, &[still], true).unwrap().is_empty());
        assert_eq!(span_of(doc.entity(still).unwrap()), None);
    }

    #[test]
    fn two_devices_trimming_at_once_agree_and_the_poster_stays_in_the_span() {
        let mut base = cave();
        let c = photo(&mut base, "clip-merge", Some(10.0), None, Some(24.0));
        let mut a = Document::from_json(&base.to_json(), ActorId(10)).unwrap();
        let mut b = Document::from_json(&base.to_json(), ActorId(20)).unwrap();
        go!(a, set_trim(&a, c, Some(12.0), None).unwrap());
        go!(b, set_trim(&b, c, None, Some(6.0)).unwrap());
        go!(b, set_poster(&b, c, Some(3.0)).unwrap());
        let (oa, ob) = (a.take_outbox(), b.take_outbox());
        for op in &ob {
            a.apply(op).unwrap();
        }
        for op in &oa {
            b.apply(op).unwrap();
        }
        assert_eq!(a, b);
        let e = a.entity(c).unwrap();
        assert_eq!(
            span_of(e),
            Some([6.0, 12.0]),
            "ends set past each other are taken in order"
        );
        assert_eq!(
            poster_of(e),
            Some(6.0),
            "the poster is shown inside the span"
        );
    }

    #[test]
    fn trip_and_time() {
        let mut doc = cave();
        let p = photo(&mut doc, "trip-time", None, None, None);
        let trip = Id::from_name("trip-media");
        go!(
            doc,
            vec![Action::Create {
                id: trip,
                kind: Kind::Trip
            }]
        );
        go!(doc, set_trip(&doc, &[p], Some(trip)).unwrap());
        assert_eq!(
            doc.entity(p).unwrap().reference(Field::PhotoTrip),
            Some(trip)
        );
        assert!(
            set_trip(&doc, &[p], Some(trip)).unwrap().is_empty(),
            "already on it"
        );
        assert_eq!(
            set_trip(&doc, &[p], Some(a2(&doc))),
            Err(PhotoError::NotATrip)
        );
        go!(doc, set_trip(&doc, &[p], None).unwrap());
        assert_eq!(doc.entity(p).unwrap().reference(Field::PhotoTrip), None);
        go!(
            doc,
            set_taken_at(&doc, p, " 2026-12-13T14:05:00-05:00 ").unwrap()
        );
        assert_eq!(
            Resolver::new(&doc).info(p).unwrap().taken_at,
            "2026-12-13T14:05:00-05:00"
        );
        assert_eq!(set_taken_at(&doc, p, "soon"), Err(PhotoError::BadTime));
        assert_eq!(
            set_taken_at(&doc, p, "2026-12-13T14:05:00"),
            Err(PhotoError::BadTime),
            "a time with no offset is refused"
        );
        go!(doc, set_taken_at(&doc, p, "2026-12-13T19:05:00Z").unwrap());
        go!(doc, set_taken_at(&doc, p, "").unwrap());
        assert_eq!(Resolver::new(&doc).info(p).unwrap().taken_at, "");
    }

    #[test]
    fn a_retake_drops_the_old_pictures_trim_and_corrections() {
        let mut doc = cave();
        let c = photo(&mut doc, "clip-retake", Some(100.0), Some(2.0), Some(20.0));
        go!(doc, set_trim(&doc, c, Some(3.0), Some(9.0)).unwrap());
        go!(doc, set_heading_turn(&doc, c, Some(12.0)).unwrap());
        go!(doc, set_mute(&doc, &[c], true).unwrap());
        let again = NewPhoto {
            ext: "mov".into(),
            sha: "cd".repeat(32),
            size: 9,
            heading: Some(50.0),
            seconds: Some(8.0),
            ..NewPhoto::default()
        };
        go!(doc, crate::retake(&doc, c, &again).unwrap());
        let info = Resolver::new(&doc).info(c).unwrap();
        assert_eq!(
            (info.span, info.heading_turn, info.mute),
            (Some([0.0, 8.0]), 0.0, true)
        );
    }

    /// Two devices start from `base`, `fa` edits one and `fb` the other; each takes the other's ops and they must agree.
    /// Then the ops of both are applied to fresh copies in 24 seeded random orders: every copy must equal the merge.
    fn merged(
        base: &Document,
        fa: impl FnOnce(&mut Document),
        fb: impl FnOnce(&mut Document),
    ) -> Document {
        let mut a = Document::from_json(&base.to_json(), ActorId(10)).unwrap();
        let mut b = Document::from_json(&base.to_json(), ActorId(20)).unwrap();
        fa(&mut a);
        fb(&mut b);
        let (oa, ob) = (a.take_outbox(), b.take_outbox());
        for op in &ob {
            a.apply(op).unwrap();
        }
        for op in &oa {
            b.apply(op).unwrap();
        }
        assert_eq!(a, b, "the two devices agree");
        let all: Vec<_> = oa.iter().chain(&ob).cloned().collect();
        let mut seed = 0x9E37_79B9_7F4A_7C15u64;
        for _ in 0..24 {
            let mut ops = all.clone();
            for i in (1..ops.len()).rev() {
                seed ^= seed << 13;
                seed ^= seed >> 7;
                seed ^= seed << 17;
                ops.swap(i, (seed % (i as u64 + 1)) as usize);
            }
            let mut c = Document::from_json(&base.to_json(), ActorId(30)).unwrap();
            for op in &ops {
                c.apply(op).unwrap();
            }
            assert_eq!(c, a, "any order of the same ops gives the same cave");
        }
        a
    }

    #[test]
    fn a_heading_turned_on_one_device_and_typed_on_another_agree() {
        let mut base = cave();
        let read = photo(&mut base, "conc-read", Some(100.0), None, None);
        let typed = photo(&mut base, "conc-typed", None, None, None);
        go!(base, set_heading_given(&base, typed, Some(30.0)).unwrap());
        let m = merged(
            &base,
            |a| {
                go!(a, set_heading_turn(a, read, Some(20.0)).unwrap());
                go!(a, set_heading_given(a, typed, Some(50.0)).unwrap());
            },
            |b| go!(b, turn_heading(b, &[read, typed], 15.0).unwrap()),
        );
        // each field is last-writer-wins: one device's value, never a sum of both
        let h = heading_of(m.entity(read).unwrap()).unwrap();
        assert!(h == 120.0 || h == 115.0, "{h}");
        let g = heading_of(m.entity(typed).unwrap()).unwrap();
        assert!(g == 50.0 || g == 45.0, "{g}");
        assert_eq!(
            m.entity(typed).unwrap().number(Field::PhotoHeadingTurn),
            None,
            "a typed heading never becomes a turn"
        );
    }

    #[test]
    fn a_retake_on_one_device_and_a_trim_poster_and_turn_on_another_agree() {
        let mut base = cave();
        let c = photo(&mut base, "conc-retake", Some(100.0), Some(2.0), Some(20.0));
        go!(base, set_trim(&base, c, None, Some(18.0)).unwrap());
        let again = NewPhoto {
            ext: "mov".into(),
            sha: "cd".repeat(32),
            size: 9,
            heading: Some(50.0),
            seconds: Some(8.0),
            ..NewPhoto::default()
        };
        let m = merged(
            &base,
            |a| go!(a, crate::retake(a, c, &again).unwrap()),
            |b| {
                go!(b, set_trim(b, c, Some(4.0), Some(12.0)).unwrap());
                go!(b, set_poster(b, c, Some(6.0)).unwrap());
                go!(b, set_heading_turn(b, c, Some(10.0)).unwrap());
            },
        );
        // The outcome: the new picture is kept; a trim, poster or turn the other device set while the retake was made is
        // kept where its stamp is later than the retake's clearing (fields the retake did not see set are never
        // cleared). Whatever survives is shown within the new clip: the span is clamped to its 8 s.
        let e = m.entity(c).unwrap();
        assert_eq!(e.number(Field::PhotoSeconds), Some(8.0));
        assert_eq!(e.text(Field::PhotoSha), "cd".repeat(32));
        let [lo, hi] = span_of(e).unwrap();
        assert!(0.0 <= lo && lo < hi && hi <= 8.0, "{lo} {hi}");
        let p = poster_of(e).unwrap();
        assert!((lo..=hi).contains(&p));
    }

    #[test]
    fn mute_and_trip_set_on_two_devices_agree() {
        let mut base = cave();
        let c = photo(&mut base, "conc-mute", None, None, Some(10.0));
        let s = photo(&mut base, "conc-still", None, None, None);
        let (t1, t2) = (Id::from_name("trip-conc-1"), Id::from_name("trip-conc-2"));
        go!(
            base,
            vec![
                Action::Create {
                    id: t1,
                    kind: Kind::Trip
                },
                Action::Create {
                    id: t2,
                    kind: Kind::Trip
                }
            ]
        );
        let m = merged(
            &base,
            |a| {
                go!(a, set_mute(a, &[c, s], true).unwrap());
                go!(a, set_trip(a, &[c, s], Some(t1)).unwrap());
            },
            |b| {
                go!(b, set_mute(b, &[c], false).unwrap());
                go!(b, set_trip(b, &[c], Some(t2)).unwrap());
                go!(b, set_trim(b, c, Some(1.0), Some(9.0)).unwrap());
            },
        );
        assert!(m.entity(c).unwrap().flag(Field::PhotoMute));
        assert!(
            !m.entity(s).unwrap().flag(Field::PhotoMute),
            "a still is never muted"
        );
        assert_eq!(m.entity(s).unwrap().reference(Field::PhotoTrip), Some(t1));
        assert!([Some(t1), Some(t2)].contains(&m.entity(c).unwrap().reference(Field::PhotoTrip)));
    }

    #[test]
    fn settings_from_two_devices_in_any_order_give_one_cave() {
        let mut base = cave();
        let c = photo(&mut base, "conc-many", Some(200.0), Some(4.0), Some(24.0));
        let p = photo(&mut base, "conc-many-still", None, None, None);
        merged(
            &base,
            |a| {
                go!(a, set_trim(a, c, Some(12.0), None).unwrap());
                go!(a, turn_heading(a, &[c, p], 10.0).unwrap());
                go!(a, set_tilt_given(a, p, Some(-20.0)).unwrap());
                go!(a, set_taken_at(a, c, "2026-12-13T14:05:00-05:00").unwrap());
                go!(a, set_mute(a, &[c, p], true).unwrap());
            },
            |b| {
                go!(b, set_trim(b, c, None, Some(6.0)).unwrap());
                go!(b, set_poster(b, c, Some(3.0)).unwrap());
                go!(b, turn_heading(b, &[c], -40.0).unwrap());
                go!(b, set_heading_given(b, p, Some(90.0)).unwrap());
                go!(b, turn_tilt(b, &[c], 3.0).unwrap());
                go!(b, set_taken_at(b, c, "2026-12-13T20:00:00Z").unwrap());
            },
        );
    }
}
