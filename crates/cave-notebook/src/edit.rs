//! What a person writes on the page, as document actions. Nothing is applied here: the caller
//! makes one undoable edit of the actions returned.

use crate::page::{applied_declination, trip_shots};
use cave_doc::{Action, Document, Field, Kind, Value};
use cave_draw::{
    DrawError, Walls, WallsSource, factor_of, set_walls_at, shot_now, walls_at, walls_source,
};
use cave_id::{Id, IdSource};

/// Why an edit was refused. Nothing changes when one is.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum EditError {
    /// There is no such trip.
    NoSuchTrip,
    /// There is no such shot.
    NoSuchShot,
    /// There is no such station.
    NoSuchStation,
    /// A value that cannot be right (a negative tape, a clino past vertical, a blank name, ...).
    Invalid(&'static str),
    /// Another station already has that name.
    NameTaken,
    /// Moving a shot would give its station the walls the named trip already holds for its own start station.
    StartWallsTaken(String),
}

impl From<DrawError> for EditError {
    fn from(_: DrawError) -> Self {
        EditError::Invalid("that value is out of range")
    }
}

/// One of the five readings of a shot.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reading {
    /// Tape.
    Distance,
    /// Foresight compass (magnetic).
    AzimuthFs,
    /// Backsight compass (magnetic).
    AzimuthBs,
    /// Foresight clino.
    InclinationFs,
    /// Backsight clino.
    InclinationBs,
}

fn shot_entity(doc: &Document, shot: Id) -> Result<&cave_doc::Entity, EditError> {
    doc.entity(shot)
        .filter(|e| e.kind() == Kind::Shot)
        .ok_or(EditError::NoSuchShot)
}

/// Sets one reading of a shot: metres for the tape, degrees for the rest. A compass reading is what
/// the compass said (magnetic); the trip's declination turns it into the true bearing the survey keeps.
/// `None` clears it (not measured).
pub fn set_reading(
    doc: &Document,
    shot: Id,
    which: Reading,
    value: Option<f64>,
) -> Result<Vec<Action>, EditError> {
    let e = shot_entity(doc, shot)?;
    let trip = e.reference(Field::ShotTrip).and_then(|t| doc.entity(t));
    let decl = applied_declination(e, trip);
    let mut edit = shot_now(doc, shot).ok_or(EditError::NoSuchShot)?;
    let true_bearing = |v: Option<f64>| v.map(|m| (m + decl).rem_euclid(360.0));
    match which {
        Reading::Distance => edit.distance = value,
        Reading::AzimuthFs => edit.azimuth = true_bearing(value),
        Reading::AzimuthBs => edit.back_azimuth = true_bearing(value),
        Reading::InclinationFs => edit.inclination = value,
        Reading::InclinationBs => edit.back_inclination = value,
    }
    Ok(cave_draw::set_shot(doc, shot, edit)?)
}

/// Sets the passage dimensions beside a station line. `target` is the shot that arrives at the
/// station, or the station itself (written where its dimensions live: the trip's opening row).
pub fn set_walls(doc: &Document, target: Id, walls: Walls) -> Result<Vec<Action>, EditError> {
    let kind = doc.entity(target).map(|e| e.kind());
    match kind {
        Some(Kind::Shot) => {
            let trip = doc
                .entity(target)
                .and_then(|e| e.reference(Field::ShotTrip));
            let src = WallsSource {
                entity: target,
                trip: false,
                factor: cave_draw::factor_of(doc, trip),
            };
            Ok(set_walls_at(doc, src, walls)?)
        }
        Some(Kind::Station) => {
            let src = walls_source(doc, target).ok_or(EditError::NoSuchStation)?;
            Ok(set_walls_at(doc, src, walls)?)
        }
        _ => Err(EditError::NoSuchStation),
    }
}

/// Sets the note on a line: `source` is the shot or trip the page gave for it.
pub fn set_notes(doc: &Document, source: Id, text: &str) -> Result<Vec<Action>, EditError> {
    Ok(cave_draw::set_note(doc, source, text)?)
}

/// A header field of a trip.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TripField {
    /// The trip's name.
    Name,
    /// The date, `YYYY-MM-DD` or empty.
    Date,
    /// Who was on the trip.
    Team,
    /// What they measured with.
    Instruments,
}

fn is_date(s: &str) -> bool {
    let b = s.as_bytes();
    b.len() == 10
        && b.iter().enumerate().all(|(i, c)| {
            if i == 4 || i == 7 {
                *c == b'-'
            } else {
                c.is_ascii_digit()
            }
        })
}

/// Renames the cave. The cave's name is kept on its first trip (where the shelf and every title read it), so that is
/// the trip changed. Nothing to do when the name is already that; refused when it is blank or the cave has no trip.
pub fn set_cave_name(doc: &Document, name: &str) -> Result<Vec<Action>, EditError> {
    let name: String = name.trim().chars().take(200).collect();
    if name.is_empty() {
        return Err(EditError::Invalid("a cave needs a name"));
    }
    let first = crate::trips(doc)
        .first()
        .map(|t| t.id)
        .ok_or(EditError::NoSuchTrip)?;
    if doc
        .entity(first)
        .is_some_and(|e| e.text(Field::TripCaveName) == name)
    {
        return Ok(Vec::new());
    }
    Ok(vec![Action::Set {
        id: first,
        field: Field::TripCaveName,
        value: Value::Text(name),
    }])
}

/// Sets a header field of a trip (only written when it changes).
pub fn set_trip_field(
    doc: &Document,
    trip: Id,
    which: TripField,
    text: &str,
) -> Result<Vec<Action>, EditError> {
    let t = doc
        .entity(trip)
        .filter(|e| e.kind() == Kind::Trip)
        .ok_or(EditError::NoSuchTrip)?;
    let text: String = text.trim().chars().take(200).collect();
    let field = match which {
        TripField::Name => Field::TripName,
        TripField::Date => {
            if !text.is_empty() && !is_date(&text) {
                return Err(EditError::Invalid("a date is written 2025-03-02"));
            }
            Field::TripDate
        }
        TripField::Team => Field::TripTeam,
        TripField::Instruments => Field::TripInstruments,
    };
    if t.text(field) == text {
        return Ok(Vec::new());
    }
    Ok(vec![Action::Set {
        id: trip,
        field,
        value: Value::Text(text),
    }])
}

/// Changes the declination a trip's compass readings are corrected by. The page's cells hold what
/// the compass read, so every bearing in the trip turns by the difference (the whole trip swings).
/// A changed value is recorded as typed (`TripDeclinationSource` = `user`).
pub fn set_trip_declination(doc: &Document, trip: Id, new: f64) -> Result<Vec<Action>, EditError> {
    let t = doc
        .entity(trip)
        .filter(|e| e.kind() == Kind::Trip)
        .ok_or(EditError::NoSuchTrip)?;
    if !new.is_finite() || new.abs() > 90.0 {
        return Err(EditError::Invalid(
            "declination is between -90 and 90 degrees",
        ));
    }
    let mut actions = Vec::new();
    for shot in trip_shots(doc, trip) {
        let Some(e) = doc.entity(shot) else { continue };
        let d = new - applied_declination(e, Some(t));
        for field in [Field::ShotAzimuth, Field::ShotBackAzimuth] {
            if let Some(a) = e.number(field)
                && d.abs() > 1e-9
            {
                actions.push(Action::Set {
                    id: shot,
                    field,
                    value: Value::Number(Some((a + d).rem_euclid(360.0))),
                });
            }
        }
        if e.number(Field::ShotDeclination).is_some() {
            // Its bearing is now a `new` bearing, which is what the trip's value says.
            actions.push(Action::Set {
                id: shot,
                field: Field::ShotDeclination,
                value: Value::Number(None),
            });
        }
    }
    if t.number(Field::TripDeclination) != Some(new) {
        actions.push(Action::Set {
            id: trip,
            field: Field::TripDeclination,
            value: Value::Number(Some(new)),
        });
        if t.text(Field::TripDeclinationSource) != "user" {
            // typed here, so the trip's Info says "typed", not the file's or IGRF's
            actions.push(Action::Set {
                id: trip,
                field: Field::TripDeclinationSource,
                value: Value::Text("user".into()),
            });
        }
    }
    Ok(actions)
}

fn station_named(doc: &Document, name: &str) -> Option<Id> {
    doc.ids_of(Kind::Station).into_iter().find(|id| {
        doc.entity(*id)
            .is_some_and(|e| e.text(Field::StationLabel) == name)
    })
}

fn max_order(doc: &Document, kind: Kind, field: Field) -> f64 {
    doc.ids_of(kind)
        .into_iter()
        .filter_map(|id| doc.entity(id).and_then(|e| e.number(field)))
        .fold(-1.0, f64::max)
}

/// Adds a shot at the end of a trip's page, from the station named `from` (made if it is new) to the
/// station named `to` (made if it is new; an existing name joins that station and closes a loop).
/// A splay has no `to`. Its readings start empty. Returns the new shot's id with the actions.
pub fn add_shot(
    doc: &Document,
    ids: &mut dyn IdSource,
    trip: Id,
    from: &str,
    to: &str,
    splay: bool,
) -> Result<(Id, Vec<Action>), EditError> {
    doc.entity(trip)
        .filter(|e| e.kind() == Kind::Trip)
        .ok_or(EditError::NoSuchTrip)?;
    let (from, to) = (from.trim(), to.trim());
    if from.is_empty() {
        return Err(EditError::Invalid("a shot starts at a named station"));
    }
    if !splay && to.is_empty() {
        return Err(EditError::Invalid("a shot ends at a named station"));
    }
    if !splay && from == to {
        return Err(EditError::Invalid("a shot joins two different stations"));
    }
    let mut actions = Vec::new();
    let mut station = |name: &str, actions: &mut Vec<Action>| -> Id {
        station_named(doc, name).unwrap_or_else(|| {
            let id = ids.next_id();
            actions.push(Action::Create {
                id,
                kind: Kind::Station,
            });
            actions.push(Action::Set {
                id,
                field: Field::StationLabel,
                value: Value::Text(name.into()),
            });
            id
        })
    };
    let from_id = station(from, &mut actions);
    let to_id = (!splay).then(|| station(to, &mut actions));
    let id = ids.next_id();
    actions.push(Action::Create {
        id,
        kind: Kind::Shot,
    });
    let mut set = |field, value| actions.push(Action::Set { id, field, value });
    set(Field::ShotTrip, Value::Ref(Some(trip)));
    set(Field::ShotFrom, Value::Ref(Some(from_id)));
    if let Some(to_id) = to_id {
        set(Field::ShotTo, Value::Ref(Some(to_id)));
    }
    if splay {
        set(Field::ShotSplay, Value::Flag(true));
    }
    set(
        Field::ShotOrder,
        Value::Number(Some(max_order(doc, Kind::Shot, Field::ShotOrder) + 1.0)),
    );
    Ok((id, actions))
}

/// Revises which stations a shot joins and whether it is a leg or a splay (the phone's Previous shot): `from` and `to`
/// are station names, each made if it is new as [`add_shot`] does; an empty `to` makes it a splay. Its readings, note,
/// trip and place in survey order stay. Nothing when it already reads so. Stations it no longer joins stay in the
/// document, as [`remove_shot`] leaves them.
pub fn revise_shot(
    doc: &Document,
    ids: &mut dyn IdSource,
    shot: Id,
    from: &str,
    to: &str,
) -> Result<Vec<Action>, EditError> {
    let e = shot_entity(doc, shot)?;
    let (from, to) = (from.trim(), to.trim());
    if from.is_empty() {
        return Err(EditError::Invalid("a shot starts at a named station"));
    }
    if from == to {
        return Err(EditError::Invalid("a shot joins two different stations"));
    }
    let splay = to.is_empty();
    let mut actions = Vec::new();
    let mut station = |name: &str, actions: &mut Vec<Action>| -> Id {
        station_named(doc, name).unwrap_or_else(|| {
            let id = ids.next_id();
            actions.push(Action::Create {
                id,
                kind: Kind::Station,
            });
            actions.push(Action::Set {
                id,
                field: Field::StationLabel,
                value: Value::Text(name.into()),
            });
            id
        })
    };
    let from_id = station(from, &mut actions);
    let to_id = (!splay).then(|| station(to, &mut actions));
    if e.reference(Field::ShotFrom) != Some(from_id) {
        actions.push(Action::Set {
            id: shot,
            field: Field::ShotFrom,
            value: Value::Ref(Some(from_id)),
        });
    }
    if e.reference(Field::ShotTo) != to_id {
        actions.push(Action::Set {
            id: shot,
            field: Field::ShotTo,
            value: Value::Ref(to_id),
        });
    }
    if e.flag(Field::ShotSplay) != splay {
        actions.push(Action::Set {
            id: shot,
            field: Field::ShotSplay,
            value: Value::Flag(splay),
        });
    }
    Ok(actions)
}

/// Takes a shot off the page. Its stations stay in the document, whatever else touches them.
pub fn remove_shot(doc: &Document, shot: Id) -> Result<Vec<Action>, EditError> {
    shot_entity(doc, shot)?;
    Ok(vec![Action::Remove {
        id: shot,
        kind: Kind::Shot,
    }])
}

/// Renames a station (its label: identity does not change, so every page and drawing follows).
pub fn rename_station(doc: &Document, station: Id, name: &str) -> Result<Vec<Action>, EditError> {
    let e = doc
        .entity(station)
        .filter(|e| e.kind() == Kind::Station)
        .ok_or(EditError::NoSuchStation)?;
    let name = name.trim();
    if name.is_empty() {
        return Err(EditError::Invalid("a station needs a name"));
    }
    if e.text(Field::StationLabel) == name {
        return Ok(Vec::new());
    }
    if station_named(doc, name).is_some_and(|other| other != station) {
        return Err(EditError::NameTaken);
    }
    Ok(vec![Action::Set {
        id: station,
        field: Field::StationLabel,
        value: Value::Text(name.into()),
    }])
}

/// Moves a shot onto another trip's page without moving the cave (spec 2026-12-14-survey-drawn-registry, decision
/// 10): its tape and walls are turned into the new trip's unit so they stay the same in metres, and when the new trip's
/// declination differs from the one its bearing was reduced with, the shot keeps that one as its own, so its true
/// bearing and the compass reading on the page both stay. Its place in survey order (which is cave-wide) is kept.
/// Refused when the two trips hold the tape differently (slope or horizontal), which would move where it lands. When
/// the shot is what makes its from-station read the old trip's opening row, those walls go with it onto the new trip's
/// opening row (refused, [`EditError::StartWallsTaken`], when that row already holds others).
pub fn move_shot_to_trip(doc: &Document, shot: Id, trip: Id) -> Result<Vec<Action>, EditError> {
    let e = shot_entity(doc, shot)?;
    let to = doc
        .entity(trip)
        .filter(|t| t.kind() == Kind::Trip)
        .ok_or(EditError::NoSuchTrip)?;
    let from_id = e.reference(Field::ShotTrip);
    if from_id == Some(trip) {
        return Ok(Vec::new());
    }
    let from = from_id.and_then(|t| doc.entity(t));
    let horizontal = |t: Option<&cave_doc::Entity>| {
        t.is_some_and(|t| t.text(Field::TripTapeMode) == "horizontal")
    };
    if horizontal(from) != horizontal(Some(to)) {
        return Err(EditError::Invalid(
            "the two trips hold the tape differently (slope and horizontal)",
        ));
    }
    let mut actions = vec![Action::Set {
        id: shot,
        field: Field::ShotTrip,
        value: Value::Ref(Some(trip)),
    }];
    actions.extend(start_walls_for_move(doc, e, from_id, trip, &actions)?);
    let (was, now) = (factor_of(doc, from_id), factor_of(doc, Some(trip)));
    if (was - now).abs() > 1e-12 {
        for field in [
            Field::ShotDistance,
            Field::ShotLeft,
            Field::ShotRight,
            Field::ShotUp,
            Field::ShotDown,
        ] {
            if let Some(v) = e.number(field) {
                actions.push(Action::Set {
                    id: shot,
                    field,
                    value: Value::Number(Some(v * was / now)),
                });
            }
        }
    }
    let used = applied_declination(e, from);
    if e.number(Field::ShotDeclination).is_none()
        && (used - applied_declination(e, Some(to))).abs() > 1e-9
    {
        actions.push(Action::Set {
            id: shot,
            field: Field::ShotDeclination,
            value: Value::Number(Some(used)),
        });
    }
    Ok(actions)
}

/// When the moved shot is what makes its from-station read its trip's opening row (the station's first leaving shot,
/// with nothing arriving at it), the station would read the new trip's opening row after the move. The old walls are
/// copied there (in the new trip's unit) when it is empty; a new trip whose opening row already holds other walls, or
/// whose opening row another station reads, refuses the move.
fn start_walls_for_move(
    doc: &Document,
    e: &cave_doc::Entity,
    from_trip: Option<Id>,
    trip: Id,
    moving: &[Action],
) -> Result<Vec<Action>, EditError> {
    let (Some(station), Some(old)) = (e.reference(Field::ShotFrom), from_trip) else {
        return Ok(Vec::new());
    };
    let Some(before) = walls_source(doc, station).filter(|s| s.trip && s.entity == old) else {
        return Ok(Vec::new());
    };
    let mut after = doc.clone();
    if after.edit(moving.to_vec()).is_err() {
        return Ok(Vec::new());
    }
    let Some(now) = walls_source(&after, station).filter(|s| s.trip && s.entity == trip) else {
        return Ok(Vec::new());
    };
    let (held, there) = (walls_at(doc, before), walls_at(doc, now));
    if same_walls(held, there) {
        return Ok(Vec::new());
    }
    let name = || {
        let n = doc
            .entity(trip)
            .map(|t| t.text(Field::TripName))
            .unwrap_or_default();
        if n.trim().is_empty() {
            "the other trip".to_string()
        } else {
            n.trim().to_string()
        }
    };
    if !same_walls(there, Walls::default()) {
        return Err(EditError::StartWallsTaken(name()));
    }
    let shared = doc.ids_of(Kind::Station).into_iter().any(|s| {
        s != station && walls_source(&after, s).is_some_and(|src| src.trip && src.entity == trip)
    });
    if shared {
        return Err(EditError::StartWallsTaken(name()));
    }
    Ok(set_walls_at(doc, now, held)?)
}

fn same_walls(a: Walls, b: Walls) -> bool {
    let num = |x: Option<f64>, y: Option<f64>| match (x, y) {
        (None, None) => true,
        (Some(x), Some(y)) => (x - y).abs() < 1e-9,
        _ => false,
    };
    num(a.left, b.left)
        && num(a.right, b.right)
        && num(a.up, b.up)
        && num(a.down, b.down)
        && num(a.left_near, b.left_near)
        && num(a.right_near, b.right_near)
        && num(a.up_near, b.up_near)
        && num(a.down_near, b.down_near)
        && (a.left_open, a.right_open, a.up_open, a.down_open)
            == (b.left_open, b.right_open, b.up_open, b.down_open)
}

/// Starts a new trip after the last one, in the same unit and declination. Returns its id with the actions.
pub fn new_trip(
    doc: &Document,
    ids: &mut dyn IdSource,
    name: &str,
) -> Result<(Id, Vec<Action>), EditError> {
    let last = doc
        .ids_of(Kind::Trip)
        .into_iter()
        .max_by(|a, b| {
            let order = |id: &Id| {
                doc.entity(*id)
                    .and_then(|e| e.number(Field::TripOrder))
                    .unwrap_or(f64::MAX)
            };
            order(a).total_cmp(&order(b)).then(a.cmp(b))
        })
        .and_then(|id| doc.entity(id));
    let id = ids.next_id();
    let mut actions = vec![
        Action::Create {
            id,
            kind: Kind::Trip,
        },
        Action::Set {
            id,
            field: Field::TripName,
            value: Value::Text(name.trim().chars().take(200).collect()),
        },
        Action::Set {
            id,
            field: Field::TripOrder,
            value: Value::Number(Some(max_order(doc, Kind::Trip, Field::TripOrder) + 1.0)),
        },
    ];
    if let Some(last) = last {
        actions.push(Action::Set {
            id,
            field: Field::TripDistanceUnit,
            value: Value::Text(last.text(Field::TripDistanceUnit)),
        });
        if last.number(Field::TripDeclination).is_some() {
            actions.push(Action::Set {
                id,
                field: Field::TripDeclination,
                value: Value::Number(last.number(Field::TripDeclination)),
            });
        }
    }
    Ok((id, actions))
}

/// What deleting a trip would remove, for the confirm dialog.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TripRemoval {
    /// Shots on the trip.
    pub shots: usize,
    /// Stations no other trip's shots use.
    pub stations: usize,
    /// Drawn things (section features, map lines, profile sketches, symbols, text) that go with it.
    pub drawn: usize,
}

struct Removal {
    drawn: Vec<(Id, Kind)>,
    shots: Vec<Id>,
    stations: Vec<Id>,
    carry: Vec<Action>,
}

fn plan_removal(doc: &Document, trip: Id) -> Result<Removal, EditError> {
    doc.entity(trip)
        .filter(|e| e.kind() == Kind::Trip)
        .ok_or(EditError::NoSuchTrip)?;
    let order = crate::page::trips(doc);
    if order.len() < 2 {
        return Err(EditError::Invalid("a cave needs at least one trip"));
    }
    let ends = |e: &cave_doc::Entity| [e.reference(Field::ShotFrom), e.reference(Field::ShotTo)];
    let mut shots = Vec::new();
    let mut used = std::collections::BTreeSet::new();
    let mut candidates = std::collections::BTreeSet::new();
    for id in doc.ids_of(Kind::Shot) {
        let Some(e) = doc.entity(id) else { continue };
        let set = if e.reference(Field::ShotTrip) == Some(trip) {
            shots.push(id);
            &mut candidates
        } else {
            &mut used
        };
        set.extend(ends(e).into_iter().flatten());
    }
    let stations: Vec<Id> = candidates.difference(&used).copied().collect();
    let gone = |id: Option<Id>| id.is_some_and(|i| stations.contains(&i));
    let mut drawn = Vec::new();
    for id in doc.ids_of(Kind::Feature) {
        let Some(e) = doc.entity(id) else { continue };
        let anchored = match e.get(Field::FeatureAnchored) {
            Value::Anchored(Some(a)) => a.stations().into_iter().any(|s| gone(Some(s))),
            _ => false,
        };
        if e.reference(Field::FeatureTrip) == Some(trip)
            || gone(e.reference(Field::FeatureStation))
            || anchored
        {
            drawn.push((id, Kind::Feature));
        }
    }
    for (kind, field) in [
        (Kind::Symbol, Field::SymbolTrip),
        (Kind::Text, Field::TextTrip),
    ] {
        for id in doc.ids_of(kind) {
            if doc
                .entity(id)
                .is_some_and(|e| e.reference(field) == Some(trip))
            {
                drawn.push((id, kind));
            }
        }
    }
    // The cave's name and unit are read from the first trip; hand them on if it goes.
    let mut carry = Vec::new();
    if order[0].id == trip {
        let next = order[1].id;
        let (from, to) = (doc.entity(trip), doc.entity(next));
        for field in [Field::TripCaveName, Field::TripDistanceUnit] {
            let value = from.map(|e| e.text(field)).unwrap_or_default();
            if !value.is_empty() && to.is_some_and(|e| e.text(field).is_empty()) {
                carry.push(Action::Set {
                    id: next,
                    field,
                    value: Value::Text(value),
                });
            }
        }
    }
    // The scan pages kept on it (their matches, outlines and looks) go to the next trip (the one
    // before when it is the last), so deleting a trip never takes a placed page with it.
    let at = order.iter().position(|t| t.id == trip).unwrap_or(0);
    let heir = order
        .get(at + 1)
        .or_else(|| at.checked_sub(1).and_then(|i| order.get(i)))
        .map(|t| t.id);
    if let Some(heir) = heir {
        carry.extend(cave_scans::hand_on(doc, trip, heir));
    }
    Ok(Removal {
        drawn,
        shots,
        stations,
        carry,
    })
}

/// Counts what [`remove_trip`] would take. Changes nothing.
pub fn trip_removal(doc: &Document, trip: Id) -> Result<TripRemoval, EditError> {
    let r = plan_removal(doc, trip)?;
    Ok(TripRemoval {
        shots: r.shots.len(),
        stations: r.stations.len(),
        drawn: r.drawn.len(),
    })
}

/// Removes a trip with its shots, the stations only it uses (with their notes and marks), and
/// everything drawn on them; the scan pages kept on it move to the next trip
/// ([`cave_scans::hand_on`]). A cave keeps at least one trip. One list, so one undo step.
pub fn remove_trip(doc: &Document, trip: Id) -> Result<Vec<Action>, EditError> {
    let r = plan_removal(doc, trip)?;
    let mut actions = r.carry;
    actions.extend(
        r.drawn
            .into_iter()
            .map(|(id, kind)| Action::Remove { id, kind }),
    );
    actions.extend(r.shots.into_iter().map(|id| Action::Remove {
        id,
        kind: Kind::Shot,
    }));
    // another trip that starts at a station going with this one no longer has a start (never a dangling reference)
    for other in doc.ids_of(Kind::Trip) {
        if other != trip
            && doc
                .entity(other)
                .and_then(|e| e.reference(Field::TripStartStation))
                .is_some_and(|s| r.stations.contains(&s))
        {
            actions.push(Action::Set {
                id: other,
                field: Field::TripStartStation,
                value: Value::Ref(None),
            });
        }
    }
    actions.extend(r.stations.into_iter().map(|id| Action::Remove {
        id,
        kind: Kind::Station,
    }));
    // the trip's team goes with it, every place on it (one under a merged-away caver too); the cavers stay in the cave
    actions.extend(
        cave_team::places(doc, trip)
            .into_iter()
            .map(|id| Action::Remove {
                id,
                kind: Kind::TripMember,
            }),
    );
    actions.push(Action::Remove {
        id: trip,
        kind: Kind::Trip,
    });
    Ok(actions)
}

/// A brand new cave: a document with one empty trip (named `trip`), in `unit` (`ft` or `m`) and with
/// the cave's `name` kept on that first trip. Everything else is built up from here, shot by shot.
pub fn new_cave(
    actor: cave_doc::ActorId,
    ids: &mut dyn IdSource,
    name: &str,
    trip: &str,
    unit: &str,
) -> Result<Document, EditError> {
    let mut doc = Document::new(actor);
    let id = ids.next_id();
    let text = |f, s: &str| Action::Set {
        id,
        field: f,
        value: Value::Text(s.trim().chars().take(200).collect()),
    };
    let actions = vec![
        Action::Create {
            id,
            kind: Kind::Trip,
        },
        text(Field::TripName, trip),
        text(Field::TripCaveName, name),
        text(
            Field::TripDistanceUnit,
            if unit == "ft" { "ft" } else { "m" },
        ),
        Action::Set {
            id,
            field: Field::TripOrder,
            value: Value::Number(Some(0.0)),
        },
    ];
    doc.edit(actions)
        .map_err(|_| EditError::Invalid("a new cave could not be started"))?;
    doc.take_outbox();
    Ok(doc)
}
