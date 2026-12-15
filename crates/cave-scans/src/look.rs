//! How a placed scan is drawn in a view: whether "Clean paper" takes the paper and the printed grid out (and
//! how strongly), and how strongly the scan shows. Set per scan, per view (the same page can be clean under the
//! Map and in full colour in a Cross Section), and kept in the cave so everyone sees the same.
//!
//! Stored in the trip's [`Field::TripScanAlign`] map under `look|<view>|<path>` keys, not in a field of its own:
//! a build that does not know looks reads that key's view as `look`, which is never a view, and skips it, so a
//! look never stops an older app from taking the edits it arrives with. Only what differs from the defaults is
//! kept; a look back at the defaults is taken off.

use crate::{ScanError, key, key_checked, split_key, split_piece};
use cave_doc::{Action, Document, Field, Kind, Value};
use cave_id::Id;
use serde::Serialize;

/// The key prefix looks are kept under in the trip's alignment map.
pub const LOOK_MARK: &str = "look";

/// How a scan is drawn in one view.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct Look {
    /// Draw only the pencil and black ink: paper and the printed coloured grid see-through.
    pub clean: bool,
    /// How much "Clean paper" takes out, 0 (keeps the faintest pencil) to 1 (takes the most).
    pub strength: f64,
    /// How strongly the scan shows, 0.05 to 1.
    pub opacity: f64,
}

impl Default for Look {
    fn default() -> Self {
        Look {
            clean: false,
            strength: 0.5,
            opacity: 0.5,
        }
    }
}

/// Lowest opacity a scan may be given (fully hidden is "Show under map" off, not a look).
pub const MIN_OPACITY: f64 = 0.05;

impl Look {
    fn encode(&self) -> String {
        format!(
            "clean={};strength={:.2};opacity={:.2}",
            u8::from(self.clean),
            self.strength,
            self.opacity
        )
    }

    /// Reads a kept look; anything it cannot read stays at the default (a newer build may add more).
    fn decode(text: &str) -> Look {
        let mut l = Look::default();
        for part in text.split(';') {
            let Some((k, v)) = part.split_once('=') else {
                continue;
            };
            match k {
                "clean" => l.clean = v == "1",
                "strength" => {
                    if let Ok(x) = v.parse::<f64>() {
                        l.strength = x.clamp(0.0, 1.0);
                    }
                }
                "opacity" => {
                    if let Ok(x) = v.parse::<f64>() {
                        l.opacity = x.clamp(MIN_OPACITY, 1.0);
                    }
                }
                _ => {}
            }
        }
        l
    }
}

fn look_key(view: &str, path: &str) -> Option<String> {
    Some(format!("{LOOK_MARK}|{}", key(view, path)?))
}

/// True for a key of the alignment map that holds a look of the page `path` (any view, any sketch on it).
pub(crate) fn is_look_of(k: &str, path: &str) -> bool {
    k.strip_prefix(LOOK_MARK)
        .and_then(|r| r.strip_prefix('|'))
        .and_then(split_key)
        .is_some_and(|(_, p)| split_piece(p).0 == path)
}

/// How a scan (a sketch on a page: `path` may carry its piece mark) is drawn on a trip in a view.
pub fn look(doc: &Document, trip: Id, view: &str, path: &str) -> Look {
    doc.entity(trip)
        .filter(|e| e.kind() == Kind::Trip)
        .and_then(|e| {
            e.map(Field::TripScanAlign)
                .get(&look_key(view, path)?)
                .map(|t| Look::decode(t))
        })
        .unwrap_or_default()
}

/// Sets how a scan is drawn on a trip in a view. Strength must be 0 to 1 and opacity 0.05 to 1.
pub fn set_look(
    doc: &Document,
    trip: Id,
    view: &str,
    path: &str,
    want: Look,
) -> Result<Vec<Action>, ScanError> {
    key_checked(view, path)?;
    let k = look_key(view, path).ok_or(ScanError::BadPath)?;
    let ok = want.strength.is_finite()
        && want.opacity.is_finite()
        && (0.0..=1.0).contains(&want.strength)
        && (MIN_OPACITY..=1.0).contains(&want.opacity);
    if !ok {
        return Err(ScanError::BadLook);
    }
    let e = doc
        .entity(trip)
        .filter(|e| e.kind() == Kind::Trip)
        .ok_or(ScanError::NoSuchTrip)?;
    let before = e.map(Field::TripScanAlign);
    let mut map = before.clone();
    // kept as written (two decimals), so reading it back gives exactly what is stored
    let kept = Look::decode(&want.encode());
    if kept == Look::default() {
        map.remove(&k);
    } else {
        map.insert(k, want.encode());
    }
    if map == before {
        return Ok(Vec::new());
    }
    let adding = kept != Look::default();
    let actions = vec![Action::Set {
        id: trip,
        field: Field::TripScanAlign,
        value: Value::Map(map),
    }];
    Ok(if adding {
        crate::with_link(doc, trip, path, actions)
    } else {
        actions
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{link, placements, unlink};
    use cave_doc::ActorId;

    fn cave() -> (Document, Id) {
        let path = format!(
            "{}/../cave-notebook/tests/data/PitfallCave.json",
            env!("CARGO_MANIFEST_DIR")
        );
        let doc = cave_fixture::from_shot_list(&std::fs::read_to_string(path).unwrap(), ActorId(1))
            .unwrap();
        let trip = doc.ids_of(Kind::Trip)[0];
        (doc, trip)
    }

    #[test]
    fn a_look_is_kept_per_view_and_read_back() {
        let (mut d, trip) = cave();
        d.edit(link(&d, trip, "book/p1.jpg").unwrap()).unwrap();
        assert_eq!(
            look(&d, trip, "map", "book/p1.jpg"),
            Look::default(),
            "nothing set: the defaults"
        );
        let clean = Look {
            clean: true,
            strength: 0.7,
            opacity: 0.8,
        };
        d.edit(set_look(&d, trip, "map", "book/p1.jpg", clean).unwrap())
            .unwrap();
        assert_eq!(look(&d, trip, "map", "book/p1.jpg"), clean);
        assert_eq!(
            look(&d, trip, "section:x", "book/p1.jpg"),
            Look::default(),
            "another view keeps its own"
        );
        assert!(
            set_look(&d, trip, "map", "book/p1.jpg", clean)
                .unwrap()
                .is_empty(),
            "the same again changes nothing"
        );
        // back to the defaults: the key is taken off
        d.edit(set_look(&d, trip, "map", "book/p1.jpg", Look::default()).unwrap())
            .unwrap();
        let e = d.entity(trip).unwrap();
        assert!(
            !e.map(Field::TripScanAlign)
                .keys()
                .any(|k| k.starts_with("look|"))
        );
    }

    #[test]
    fn bad_looks_are_refused() {
        let (d, trip) = cave();
        for bad in [
            Look {
                strength: 1.5,
                ..Look::default()
            },
            Look {
                opacity: 0.0,
                ..Look::default()
            },
            Look {
                opacity: f64::NAN,
                ..Look::default()
            },
        ] {
            assert!(set_look(&d, trip, "map", "p.jpg", bad).is_err());
        }
        assert!(
            set_look(&d, trip, "nowhere", "p.jpg", Look::default()).is_err(),
            "not a view"
        );
    }

    #[test]
    fn looks_do_not_disturb_placements_and_go_with_an_unlink() {
        let (mut d, trip) = cave();
        d.edit(link(&d, trip, "book/p1.jpg").unwrap()).unwrap();
        d.edit(
            set_look(
                &d,
                trip,
                "map",
                "book/p1.jpg",
                Look {
                    clean: true,
                    ..Look::default()
                },
            )
            .unwrap(),
        )
        .unwrap();
        // a look alone places nothing (its key's view is "look", never a view)
        assert!(placements(&d, "map", &Default::default()).is_empty());
        assert!(
            is_look_of("look|map|book/p1.jpg", "book/p1.jpg")
                && is_look_of("look|map|book/p1.jpg|#2", "book/p1.jpg")
        );
        assert!(
            !is_look_of("map|book/p1.jpg", "book/p1.jpg")
                && !is_look_of("look|map|book/p2.jpg", "book/p1.jpg")
        );
        d.edit(unlink(&d, trip, "book/p1.jpg").unwrap()).unwrap();
        assert!(
            !d.entity(trip)
                .unwrap()
                .map(Field::TripScanAlign)
                .keys()
                .any(|k| k.starts_with("look|")),
            "unlink takes the look too"
        );
    }

    #[test]
    fn an_unknown_or_damaged_look_reads_as_defaults_where_it_cannot_be_read() {
        let l = Look::decode("clean=1;strength=oops;opacity=2;future=9");
        assert!(l.clean);
        assert_eq!(l.strength, 0.5);
        assert_eq!(l.opacity, 1.0, "clamped");
    }
}
