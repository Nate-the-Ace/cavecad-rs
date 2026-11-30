//! Pages hidden in CaveCAD. Taking a page away in the app never deletes it: the picture stays wherever it is kept
//! (a folder on disk, this browser, the server, inside a saved cave), and so do its trip links, matches, outline and
//! look. Only its visibility in the app changes, and showing it again brings everything back.
//!
//! Each hidden page is one drawing-wide setting, `scan-hidden:<path>` = `1` (or `0` once shown again), so the mark
//! travels with the cave like any other edit, two people hiding the same page write to the same record, and a CaveCAD
//! that knows nothing of hiding reads the cave unchanged (a setting it does not know is just kept).

use crate::{MAX_MARKS, ScanError, clean_path};
use cave_doc::{Action, Document, Field, Kind, Value};
use cave_id::Id;

/// What every hidden page's setting key starts with: `scan-hidden:<path>`.
pub const HIDDEN_KEY: &str = "scan-hidden:";

/// The id of the setting that says whether a page is hidden (same rule as every named setting:
/// `setting:<key>`), or `None` for a path that is not a plain relative path.
pub fn hidden_id(path: &str) -> Option<Id> {
    Some(Id::from_name(&format!(
        "setting:{HIDDEN_KEY}{}",
        clean_path(path)?
    )))
}

/// Every page hidden in the app, as paths, in path order.
pub fn hidden(doc: &Document) -> Vec<String> {
    let mut out: Vec<String> = doc
        .ids_of(Kind::Setting)
        .into_iter()
        .filter_map(|id| doc.entity(id))
        .filter(|e| e.text(Field::SettingValue).trim() == "1")
        .filter_map(|e| {
            e.text(Field::SettingKey)
                .strip_prefix(HIDDEN_KEY)
                .and_then(clean_path)
        })
        .collect();
    out.sort();
    out.dedup();
    out
}

/// True when the page is hidden in the app.
pub fn is_hidden(doc: &Document, path: &str) -> bool {
    hidden_id(path)
        .and_then(|id| doc.entity(id))
        .is_some_and(|e| e.text(Field::SettingValue).trim() == "1")
}

/// Hides pages in the app, or shows them again (only what changes is written). Nothing about the page itself is
/// touched: its links, placements, outlines and looks stay as they are.
pub fn set_hidden(doc: &Document, paths: &[String], hide: bool) -> Result<Vec<Action>, ScanError> {
    if paths.len() > MAX_MARKS {
        return Err(ScanError::BadPath);
    }
    let mut actions = Vec::new();
    let mut seen = std::collections::BTreeSet::new();
    for raw in paths {
        let path = clean_path(raw).ok_or(ScanError::BadPath)?;
        if !seen.insert(path.clone()) {
            continue;
        }
        let id = hidden_id(&path).ok_or(ScanError::BadPath)?;
        let now = doc.entity(id);
        if now.is_none() && !hide {
            continue; // never hidden: already showing
        }
        if now.is_none() {
            actions.push(Action::Create {
                id,
                kind: Kind::Setting,
            });
        }
        let key = format!("{HIDDEN_KEY}{path}");
        if now.is_none_or(|e| e.text(Field::SettingKey) != key) {
            actions.push(Action::Set {
                id,
                field: Field::SettingKey,
                value: Value::Text(key),
            });
        }
        let want = if hide { "1" } else { "0" };
        if now.is_none_or(|e| e.text(Field::SettingValue) != want) {
            actions.push(Action::Set {
                id,
                field: Field::SettingValue,
                value: Value::Text(want.into()),
            });
        }
    }
    Ok(actions)
}

#[cfg(test)]
mod tests {
    use super::*;
    use cave_doc::{ActorId, History};

    fn p(s: &str) -> String {
        s.to_string()
    }

    fn hide(d: &mut Document, paths: &[&str], on: bool) {
        let paths: Vec<String> = paths.iter().map(|s| p(s)).collect();
        let a = set_hidden(d, &paths, on).unwrap();
        if !a.is_empty() {
            d.edit(a).unwrap();
        }
    }

    /// Hands every op each replica has to the other (in the order it holds them).
    fn swap(a: &mut Document, b: &mut Document) {
        let (from_a, from_b) = (a.snapshot(), b.snapshot());
        for op in &from_b {
            a.apply(op).unwrap();
        }
        for op in &from_a {
            b.apply(op).unwrap();
        }
    }

    #[test]
    fn pages_start_shown_and_hiding_comes_and_goes_with_undo_as_one_edit() {
        let mut d = Document::new(ActorId(1));
        let mut h = History::new();
        assert!(hidden(&d).is_empty());
        let e = d
            .edit(set_hidden(&d, &[p("a/p2.png"), p("a\\p1.png")], true).unwrap())
            .unwrap();
        h.record(&e);
        assert_eq!(hidden(&d), ["a/p1.png", "a/p2.png"]);
        assert!(is_hidden(&d, "a/p1.png"));
        assert!(
            set_hidden(&d, &[p("a/p1.png")], true).unwrap().is_empty(),
            "already hidden"
        );
        assert!(
            set_hidden(&d, &[p("never.png")], false).unwrap().is_empty(),
            "never hidden"
        );
        let e = d
            .edit(set_hidden(&d, &[p("a/p1.png")], false).unwrap())
            .unwrap();
        h.record(&e);
        assert_eq!(hidden(&d), ["a/p2.png"]);
        assert!(!is_hidden(&d, "a/p1.png"));
        h.undo(&mut d).unwrap();
        assert_eq!(hidden(&d), ["a/p1.png", "a/p2.png"]);
        h.undo(&mut d).unwrap();
        assert!(
            hidden(&d).is_empty(),
            "the hiding of two pages was one edit"
        );
        h.redo(&mut d).unwrap();
        assert_eq!(hidden(&d), ["a/p1.png", "a/p2.png"]);
    }

    #[test]
    fn hiding_touches_nothing_about_the_page() {
        let (mut d, trips) = crate::tests::cave();
        d.edit(crate::link(&d, trips[0], "x/p.png").unwrap())
            .unwrap();
        d.edit(crate::set_complete(&d, &[p("x/p.png")], true).unwrap())
            .unwrap();
        let before_links = crate::links(&d);
        hide(&mut d, &["x/p.png"], true);
        assert_eq!(crate::links(&d), before_links, "the trip keeps its link");
        assert_eq!(crate::completed(&d), ["x/p.png"], "and the page its mark");
        hide(&mut d, &["x/p.png"], false);
        assert!(hidden(&d).is_empty());
        assert_eq!(crate::links(&d), before_links);
    }

    #[test]
    fn two_people_hiding_and_showing_in_any_order_agree() {
        // Same page hidden by both, a different page each, one shown again by one of them.
        let script_a: &[(&[&str], bool)] = &[(&["s/one.png"], true), (&["s/two.png"], true)];
        let script_b: &[(&[&str], bool)] = &[
            (&["s/one.png"], true),
            (&["s/three.png"], true),
            (&["s/one.png"], false),
        ];
        let run = |first_a: bool| {
            let (mut a, mut b) = (Document::new(ActorId(1)), Document::new(ActorId(2)));
            for (paths, on) in script_a {
                hide(&mut a, paths, *on);
            }
            for (paths, on) in script_b {
                hide(&mut b, paths, *on);
            }
            if first_a {
                swap(&mut a, &mut b);
            } else {
                swap(&mut b, &mut a);
            }
            assert_eq!(hidden(&a), hidden(&b), "both replicas read the same");
            hidden(&a)
        };
        let one = run(true);
        let two = run(false);
        assert_eq!(one, two, "the order the edits arrive in does not matter");
        assert!(one.contains(&p("s/two.png")) && one.contains(&p("s/three.png")));
        // one record per page, however many people hid it
        let (mut a, mut b) = (Document::new(ActorId(1)), Document::new(ActorId(2)));
        hide(&mut a, &["x.png"], true);
        hide(&mut b, &["x.png"], true);
        swap(&mut a, &mut b);
        assert_eq!(a.ids_of(Kind::Setting).len(), 1);
        assert_eq!(hidden(&a), ["x.png"]);
    }

    #[test]
    fn concurrent_hide_and_show_of_one_page_settle_the_same_everywhere() {
        let (mut a, mut b) = (Document::new(ActorId(1)), Document::new(ActorId(2)));
        hide(&mut a, &["p.png"], true);
        swap(&mut a, &mut b);
        // then, at the same time, a shows it while b shows it and hides it again
        hide(&mut a, &["p.png"], false);
        hide(&mut b, &["p.png"], false);
        hide(&mut b, &["p.png"], true);
        let (mut a2, mut b2) = (a.clone(), b.clone());
        swap(&mut a, &mut b);
        swap(&mut b2, &mut a2);
        assert_eq!(hidden(&a), hidden(&b));
        assert_eq!(hidden(&a), hidden(&a2));
        assert_eq!(hidden(&a2), hidden(&b2));
    }

    #[test]
    fn a_bad_path_is_refused() {
        let d = Document::new(ActorId(1));
        assert_eq!(
            set_hidden(&d, &[p("../x.png")], true),
            Err(ScanError::BadPath)
        );
        let many: Vec<String> = (0..MAX_MARKS + 1).map(|i| format!("{i}.png")).collect();
        assert_eq!(set_hidden(&d, &many, true), Err(ScanError::BadPath));
    }

    #[test]
    fn hiding_survives_a_saved_file_and_the_ops_an_older_app_reads() {
        let mut d = Document::new(ActorId(1));
        hide(&mut d, &["keep/me.png", "keep/shown.png"], true);
        hide(&mut d, &["keep/shown.png"], false);
        let text = cave_dxf::export(&d, &cave_dxf::ExportOptions::default());
        let back = cave_dxf::import(&text, ActorId(2))
            .unwrap()
            .document
            .unwrap();
        assert_eq!(hidden(&back), ["keep/me.png"]);
        // The ops are only the kinds and fields every CaveCAD already knows (a Setting's key and value), so an older
        // app's strict reading of the ops (rooms, .cavecad files) takes them.
        let json = serde_json::to_string(&d.snapshot()).unwrap();
        assert!(!json.contains("Hidden"), "no new field or kind: {json}");
        let ops: Vec<cave_doc::Op> = serde_json::from_str(&json).unwrap();
        let mut fresh = Document::new(ActorId(3));
        for op in &ops {
            fresh.apply(op).unwrap();
        }
        assert_eq!(hidden(&fresh), ["keep/me.png"]);
    }
}
