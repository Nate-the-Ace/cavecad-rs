//! The rename rule for a clashing station name.

/// A station name given a prefix: the leading letters of a letters-then-digits name are replaced (`A2` with `N` is `N2`,
/// `14` is `N14`). Any other name (`Entrance`) is left as is: `None` (Nathan, 2026-12-12). The prefix is upper-cased;
/// spaces are trimmed.
pub fn rename_label(label: &str, prefix: &str) -> Option<String> {
    let (label, prefix) = (label.trim(), prefix.trim().to_uppercase());
    let digits = label.trim_start_matches(|c: char| c.is_ascii_alphabetic());
    (!digits.is_empty() && digits.chars().all(|c| c.is_ascii_digit()))
        .then(|| format!("{prefix}{digits}"))
}
