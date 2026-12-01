//! Field names are a public file format: a name is never renamed or removed, and keeps its object kind and value type.
//! To add a field, add its line to `field-names.lock` in the same commit (the test says which). To retire one, mark it
//! deprecated in the enum and keep it here: old caves still contain it.

use cave_doc::Field;

fn declared() -> Vec<String> {
    let src =
        std::fs::read_to_string(format!("{}/src/field.rs", env!("CARGO_MANIFEST_DIR"))).unwrap();
    let body = src
        .split("pub enum Field {")
        .nth(1)
        .expect("the Field enum");
    let body = body.split("\n}\n").next().unwrap();
    body.lines()
        .filter_map(|l| {
            let t = l.trim();
            (!t.starts_with("//")
                && t.ends_with(',')
                && t[..t.len() - 1].chars().all(|c| c.is_ascii_alphanumeric()))
            .then(|| t.trim_end_matches(',').to_string())
        })
        .collect()
}

fn lock() -> Vec<(String, String, String)> {
    std::fs::read_to_string(format!(
        "{}/tests/field-names.lock",
        env!("CARGO_MANIFEST_DIR")
    ))
    .unwrap_or_default()
    .lines()
    .filter(|l| !l.trim().is_empty())
    .map(|l| {
        let mut p = l.split_whitespace();
        (
            p.next().unwrap().to_string(),
            p.next().unwrap().to_string(),
            p.next().unwrap().to_string(),
        )
    })
    .collect()
}

fn parse(name: &str) -> Option<Field> {
    serde_json::from_str(&format!("\"{name}\"")).ok()
}

#[test]
fn no_field_name_was_removed_renamed_or_changed() {
    let names = declared();
    assert!(
        names.len() > 50,
        "found the Field enum ({} names)",
        names.len()
    );
    for (name, kind, vt) in lock() {
        let f = parse(&name).unwrap_or_else(|| panic!("the field {name} was removed or renamed: names are permanent (deprecate, never remove)"));
        assert_eq!(
            format!("{:?}", f.kind()),
            kind,
            "{name}: the kind of object it belongs to changed"
        );
        assert_eq!(
            format!("{:?}", f.value_type()),
            vt,
            "{name}: its value type changed"
        );
    }
}

#[test]
fn every_field_is_in_the_lock() {
    let have: std::collections::BTreeSet<String> = lock().into_iter().map(|l| l.0).collect();
    let missing: Vec<String> = declared()
        .into_iter()
        .filter(|n| !have.contains(n))
        .map(|n| {
            let f = parse(&n).unwrap();
            format!("{n} {:?} {:?}", f.kind(), f.value_type())
        })
        .collect();
    if !missing.is_empty() && std::env::var("FIELD_LOCK_ADD").is_ok() {
        // appends the new lines (never rewrites old ones): FIELD_LOCK_ADD=1 cargo test -p cave-doc --test field_names
        let path = format!("{}/tests/field-names.lock", env!("CARGO_MANIFEST_DIR"));
        let mut text = std::fs::read_to_string(&path).unwrap_or_default();
        for l in &missing {
            text.push_str(l);
            text.push('\n');
        }
        std::fs::write(&path, text).unwrap();
        return;
    }
    assert!(
        missing.is_empty(),
        "add these lines to crates/cave-doc/tests/field-names.lock in the same commit:\n{}",
        missing.join("\n")
    );
}
