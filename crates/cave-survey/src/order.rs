//! Matching stations by what people type: the survey order that breaks a tie between equal labels, and the key a
//! typed label is matched by. Shared by every feature that ties something to a station by label (LiDAR shots,
//! station photos), so those crates need not depend on each other.

use crate::{extract, resolve};
use cave_doc::{Document, Field};
use cave_id::Id;

/// A station label as matched against a typed one: lower case, every space removed (`" A 7"` and `"zz9"` are the same station).
pub fn label_key(label: &str) -> String {
    label
        .chars()
        .filter(|c| !c.is_whitespace())
        .flat_map(char::to_lowercase)
        .collect()
}

/// The stations of the cave in survey order (the order the survey reaches them: what breaks a tie between equal labels).
pub fn survey_order(doc: &Document) -> Vec<(Id, String)> {
    let ex = extract(doc);
    let r = resolve(&ex.legs, &ex.fixed);
    let mut placed: Vec<_> = r.stations.iter().collect();
    placed.sort_by_key(|(_, p)| p.seq);
    placed
        .into_iter()
        .map(|(id, _)| {
            (
                *id,
                doc.entity(*id)
                    .map(|e| e.text(Field::StationLabel))
                    .unwrap_or_default(),
            )
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::label_key;

    #[test]
    fn a_label_matches_ignoring_case_and_spaces() {
        assert_eq!(label_key(" A 7 "), "a7");
        assert_eq!(label_key("ZZ9"), label_key("zz 9"));
        assert_eq!(label_key("   "), "");
    }
}
