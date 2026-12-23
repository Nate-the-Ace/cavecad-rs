//! Reading and writing the standard cave survey data formats: Compass (.dat), Walls (.srv), Survex
//! (.svx), Therion (.th) and plain CSV; and reading TopoDroid's own survey ZIP ([`topodroid`]).
//!
//! A port of the old CaveCAD's format readers, which were checked against real files over years; the
//! golden tests here hold this port to what they did, call for call. Every reader turns text into one
//! [`Survey`] (the old app's survey shape) and every writer turns a [`Survey`] back into text. "Ask for
//! a file, not for a format": [`detect`] picks the format from the file's name and content.
//!
//! A format detail read wrong does not fail -- it draws a plausible but WRONG map -- so what each
//! reader does not understand it reports as a [`Finding`] rather than passing over in silence.
//!
//! Pure and wasm32-safe: text in, text out. A Therion file's `input` lines are followed through a
//! function the caller supplies ([`therion::parse_with_inputs`]).

pub mod compass;
pub mod csv;
mod document;
pub mod js;
mod model;
mod names;
pub mod project;
pub mod survex;
pub mod th2;
pub mod therion;
pub mod topodroid;
pub mod walls;

pub use document::{from_document, to_document, to_document_with};
pub use model::{
    FEET_PER_METER, Finding, Fixed, GeoRef, Lrud, LrudEntry, PLUMB_DEG, Shot, SketchInput, Survey,
    Trip, applied_declination, convert, lrud_entry_text, normalize_azimuth, parse_lrud_entry,
};
pub use project::{ProjectFormat, ProjectRead, detect_project, read_project};

/// A survey data format.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Format {
    /// Compass .dat
    Compass,
    /// Walls .srv
    Walls,
    /// Survex .svx
    Survex,
    /// Therion .th
    Therion,
    /// Plain CSV with CaveCAD's header comments
    Csv,
}

/// Every format, in the order a file dialog lists them.
pub const FORMATS: [Format; 5] = [
    Format::Compass,
    Format::Walls,
    Format::Survex,
    Format::Therion,
    Format::Csv,
];

impl Format {
    /// The short name ("compass", "walls", "survex", "therion", "csv").
    pub fn id(self) -> &'static str {
        match self {
            Format::Compass => "compass",
            Format::Walls => "walls",
            Format::Survex => "survex",
            Format::Therion => "therion",
            Format::Csv => "csv",
        }
    }

    /// The format with this short name.
    pub fn from_id(id: &str) -> Option<Format> {
        FORMATS.into_iter().find(|f| f.id() == id)
    }

    /// What people call it.
    pub fn label(self) -> &'static str {
        match self {
            Format::Compass => "Compass (.dat)",
            Format::Walls => "Walls (.srv)",
            Format::Survex => "Survex (.svx)",
            Format::Therion => "Therion (.th)",
            Format::Csv => "CSV (.csv)",
        }
    }

    /// The file extensions it is saved with, the first being the one written.
    pub fn extensions(self) -> &'static [&'static str] {
        match self {
            Format::Compass => &["dat"],
            Format::Walls => &["srv"],
            Format::Survex => &["svx"],
            Format::Therion => &["th"],
            Format::Csv => &["csv", "txt", "tsv"],
        }
    }

    /// Reads a file of this format.
    pub fn parse(self, content: &str) -> Survey {
        let content = without_bom(content);
        let mut survey = match self {
            Format::Compass => compass::parse(content),
            Format::Walls => walls::parse(content),
            Format::Survex => survex::parse(content),
            Format::Therion => therion::parse(content),
            Format::Csv => csv::parse(content),
        };
        finite_numbers(&mut survey);
        survey
    }

    /// Writes a survey in this format. The writers first make sure the survey has its trip table
    /// (which is why they take it mutably), exactly as the old ones did.
    ///
    /// A station name this format cannot hold is renamed first (see `names`), and the renames are
    /// added to the survey's findings for whoever is exporting.
    pub fn write(self, survey: &mut Survey) -> String {
        let renamed = names::make_safe(self, survey);
        if !renamed.is_empty() {
            let shown: Vec<String> = renamed
                .iter()
                .take(6)
                .map(|(a, b)| format!("\"{a}\" as {b}"))
                .collect();
            survey.add_finding(
                "warning",
                "export-renamed",
                format!(
                    "{} station name{} cannot be written in {} as {} stand{}, so {} written {}{}.",
                    renamed.len(),
                    if renamed.len() == 1 { "" } else { "s" },
                    self.label(),
                    if renamed.len() == 1 { "it" } else { "they" },
                    if renamed.len() == 1 { "s" } else { "" },
                    if renamed.len() == 1 {
                        "it is"
                    } else {
                        "they are"
                    },
                    shown.join(", "),
                    if renamed.len() > 6 { ", ..." } else { "" }
                ),
            );
        }
        match self {
            Format::Compass => compass::write(survey),
            Format::Walls => walls::write(survey),
            Format::Survex => survex::write(survey),
            Format::Therion => therion::write(survey),
            Format::Csv => csv::write(survey),
        }
    }
}

/// Picks a file's format from its name and content: an extension whose content does not say
/// otherwise wins; when they disagree the content wins; `None` when neither can tell.
pub fn detect(file_name: &str, content: &str) -> Option<Format> {
    let content = without_bom(content);
    let ext = extension(file_name);
    let by_content = detect_by_content(content);
    for f in FORMATS {
        if f.extensions().contains(&ext.as_str()) {
            return match by_content {
                None => Some(f),
                Some(c) if c == f => Some(f),
                // Walls' markers are "#units", "#fix"...: in a Therion file "#" starts a comment,
                // so a commented-out "#fix" is not a reason to read a .th as Walls
                Some(Format::Walls) if f == Format::Therion => Some(f),
                Some(c) => Some(c),
            };
        }
    }
    by_content
}

/// `\.([A-Za-z0-9]+)$`, lower-cased.
fn extension(name: &str) -> String {
    match name.rfind('.') {
        Some(i)
            if i + 1 < name.len() && name[i + 1..].bytes().all(|b| b.is_ascii_alphanumeric()) =>
        {
            name[i + 1..].to_ascii_lowercase()
        }
        _ => String::new(),
    }
}

/// `/^\s*<marker>(word)<then>/im`: whether, at the start of some line and after white space (which
/// may run over line ends, as `\s` does), `marker` and one of `words` (case-insensitive) appear and
/// `then` accepts everything after the word.
fn line_starts(head: &str, marker: &str, words: &[&str], then: impl Fn(&str) -> bool) -> bool {
    let mut starts = vec![0];
    for (i, c) in head.char_indices() {
        if matches!(c, '\n' | '\r' | '\u{2028}' | '\u{2029}') {
            starts.push(i + c.len_utf8());
        }
    }
    for at in starts {
        let t = js::trim_start(&head[at..]);
        let Some(rest) = t.strip_prefix(marker) else {
            continue;
        };
        for w in words {
            if rest
                .get(..w.len())
                .is_some_and(|x| x.eq_ignore_ascii_case(w))
                && then(&rest[w.len()..])
            {
                return true;
            }
        }
    }
    false
}

/// Detection by content alone; `None` if nothing is unmistakable.
pub fn detect_by_content(content: &str) -> Option<Format> {
    let content = without_bom(content);
    // the first 4000 characters (UTF-16 units in the old code; characters here)
    let end = content
        .char_indices()
        .nth(4000)
        .map_or(content.len(), |(i, _)| i);
    let head = &content[..end];
    let any = |_: &str| true;
    if line_starts(
        head,
        "*",
        &[
            "begin",
            "data",
            "units",
            "fix",
            "calibrate",
            "declination",
            "flags",
            "alias",
            "date",
            "team",
        ],
        any,
    ) {
        return Some(Format::Survex);
    }
    if line_starts(
        head,
        "#",
        &["units", "prefix", "fix", "date", "segment"],
        any,
    ) {
        return Some(Format::Walls);
    }
    let upper = head.to_ascii_uppercase();
    if upper.contains("SURVEY NAME:") && upper.contains("DECLINATION:") {
        return Some(Format::Compass);
    }
    // a keyword, then white space, then something
    let word_then_more = |rest: &str| {
        let t = js::trim_start(rest);
        t.len() < rest.len() && !t.is_empty()
    };
    if line_starts(
        head,
        "",
        &["survey", "centreline", "centerline", "encoding"],
        word_then_more,
    ) {
        return Some(Format::Therion);
    }
    let csv_header = |rest: &str| {
        let t = js::trim_start(rest);
        let Some(t) = t.strip_prefix(',') else {
            return false;
        };
        let t = js::trim_start(t);
        if !t.get(..2).is_some_and(|w| w.eq_ignore_ascii_case("to")) {
            return false;
        }
        let t = js::trim_start(&t[2..]);
        let Some(t) = t.strip_prefix(',') else {
            return false;
        };
        let t = js::trim_start(t);
        t.get(..8)
            .is_some_and(|w| w.eq_ignore_ascii_case("distance"))
    };
    if line_starts(head, "", &["from"], csv_header) {
        return Some(Format::Csv);
    }
    None
}

/// A survey read from a file, with the format it was read as.
pub struct Read {
    /// The format.
    pub format: Format,
    /// What was in it.
    pub survey: Survey,
}

/// Detects a file's format and reads it; `None` when the format cannot be told.
pub fn read(file_name: &str, content: &str) -> Option<Read> {
    let format = detect(file_name, content)?;
    Some(Read {
        format,
        survey: format.parse(content),
    })
}

/// Reads a survey file, or a project file and the data files it names, following every reference
/// (`*include`, Therion `input`, a project's file list) through `read`, which answers a path's
/// text or `None`. Returns what it was read as, and the survey; an error when the file is not
/// survey data CaveCAD can read.
pub fn read_any(
    file_name: &str,
    text: &str,
    read: &dyn Fn(&str) -> Option<String>,
) -> Result<(String, Survey), String> {
    let text = without_bom(text);
    // every file an include, input or project names may start with a byte-order mark too
    let read = &|p: &str| read(p).map(without_bom_owned);
    if let Some(project) = detect_project(file_name, text) {
        let mut r = read_project(project, file_name, text, read);
        let n = r.files.len();
        unusable_tapes(&mut r.survey);
        return Ok((
            format!(
                "{} ({n} file{})",
                project.label(),
                if n == 1 { "" } else { "s" }
            ),
            r.survey,
        ));
    }
    let Some(format) = detect(file_name, text) else {
        return Err(format!(
            "{file_name} is not a survey file CaveCAD can read. It reads Compass (.dat, .mak), Walls (.srv, .wpj), Survex (.svx), Therion (.th, thconfig) and CSV."
        ));
    };
    let mut survey = match format {
        Format::Therion => therion::parse_with_inputs(text, file_name, read),
        Format::Survex => survex::parse_with_includes(text, file_name, read),
        f => f.parse(text),
    };
    finite_numbers(&mut survey);
    unusable_tapes(&mut survey);
    Ok((format.label().to_string(), survey))
}

/// The text without the UTF-8 byte-order mark some Windows programs put at its start.
pub(crate) fn without_bom(text: &str) -> &str {
    text.strip_prefix('\u{feff}').unwrap_or(text)
}

/// [`without_bom`] for text the caller hands over.
pub(crate) fn without_bom_owned(text: String) -> String {
    match text.strip_prefix('\u{feff}') {
        Some(rest) => rest.to_string(),
        None => text,
    }
}

/// Every number a reader kept that is not finite (an "Infinity", or a figure too large for a
/// number, such as 1e309), made something the next steps can take. A shot's tape, compass or clino
/// becomes NaN, the readers' "not a number" (the leg is kept, left off the map, and reported as
/// such); any other number -- a wall reading, a backsight, a fixed coordinate, a declination -- is
/// taken as absent (a declination as 0), and the person is told which.
pub(crate) fn finite_numbers(survey: &mut Survey) {
    let mut bad: Vec<String> = Vec::new();
    for s in &mut survey.shots {
        for reading in [&mut s.distance, &mut s.azimuth, &mut s.inclination] {
            if reading.is_infinite() {
                *reading = f64::NAN;
            }
        }
        let on = if s.splay {
            format!("on the splay from {}", s.from)
        } else {
            format!("on the leg {} to {}", s.from, s.to)
        };
        for (v, name) in [
            (&mut s.back_azimuth, "back compass reading"),
            (&mut s.back_inclination, "back clino reading"),
            (&mut s.declination, "declination"),
        ] {
            finite_or_none(v, &mut bad, || format!("the {name} {on}"));
        }
        let mut walls = Lrud {
            left: s.left,
            right: s.right,
            up: s.up,
            down: s.down,
            left_all: s.left_all.take(),
            right_all: s.right_all.take(),
            up_all: s.up_all.take(),
            down_all: s.down_all.take(),
            ..Lrud::default()
        };
        finite_lrud(&mut walls, &on, &mut bad);
        (s.left, s.right, s.up, s.down) = (walls.left, walls.right, walls.up, walls.down);
        (s.left_all, s.right_all, s.up_all, s.down_all) = (
            walls.left_all,
            walls.right_all,
            walls.up_all,
            walls.down_all,
        );
    }
    // a start LRUD is at the first station of the survey (or of the trip); the survey's is often
    // a trip's too, and is told once
    let first_of = |trip: Option<usize>| {
        survey
            .shots
            .iter()
            .find(|s| trip.is_none_or(|t| s.trip == t))
            .map_or("the start".to_string(), |s| s.from.clone())
    };
    let starts: Vec<String> = (0..survey.trips.len()).map(|i| first_of(Some(i))).collect();
    let first = first_of(None);
    if let Some(l) = &mut survey.start_lrud {
        finite_lrud(l, &format!("at {first}"), &mut bad);
    }
    for (i, t) in survey.trips.iter_mut().enumerate() {
        let at = if t.name.is_empty() {
            format!("trip {}", i + 1)
        } else {
            format!("trip {}", t.name)
        };
        if let Some(l) = &mut t.start_lrud {
            let mut more = Vec::new();
            finite_lrud(l, &format!("at {}", starts[i]), &mut more);
            bad.extend(
                more.into_iter()
                    .filter(|m| !bad.contains(m))
                    .collect::<Vec<_>>(),
            );
        }
        if !t.declination.is_finite() {
            t.declination = 0.0;
            bad.push(format!("the declination of {at}"));
        }
    }
    if !survey.declination.is_finite() {
        survey.declination = 0.0;
        bad.push("the survey's declination".into());
    }
    let names: Vec<String> = survey.fixed.iter().map(|(k, _)| k.to_string()).collect();
    for name in names {
        if let Some(f) = survey.fixed.get_mut(&name) {
            for (v, axis) in [
                (&mut f.x, "east"),
                (&mut f.y, "north"),
                (&mut f.z, "elevation"),
            ] {
                finite_or_none(v, &mut bad, || {
                    format!("the fixed {axis} coordinate of {name}")
                });
            }
        }
    }
    if bad.is_empty() {
        return;
    }
    let shown: Vec<&str> = bad.iter().take(5).map(String::as_str).collect();
    survey.add_finding(
        "warning",
        "number-not-finite",
        format!(
            "{} number{} too large to use, or Infinity, so {} ignored: {}{}. Check the notes.",
            bad.len(),
            if bad.len() == 1 { " is" } else { "s are" },
            if bad.len() == 1 { "it is" } else { "they are" },
            shown.join(", "),
            if bad.len() > 5 { ", ..." } else { "" },
        ),
    );
}

/// `v` made absent when it is not finite, and `what` it was noted in `bad`.
fn finite_or_none(v: &mut Option<f64>, bad: &mut Vec<String>, what: impl FnOnce() -> String) {
    if v.is_some_and(|x| !x.is_finite()) {
        *v = None;
        bad.push(what());
    }
}

/// [`finite_or_none`] for a set of wall readings (`where_` says whose, as "on the leg A1 to A2").
fn finite_lrud(l: &mut Lrud, where_: &str, bad: &mut Vec<String>) {
    for (v, name) in [
        (&mut l.left, "left wall reading"),
        (&mut l.right, "right wall reading"),
        (&mut l.up, "up reading"),
        (&mut l.down, "down reading"),
    ] {
        finite_or_none(v, bad, || format!("the {name} {where_}"));
    }
    for (v, name) in [
        (&mut l.left_all, "left wall readings"),
        (&mut l.right_all, "right wall readings"),
        (&mut l.up_all, "up readings"),
        (&mut l.down_all, "down readings"),
    ] {
        if let Some(list) = v
            && list.iter().any(|x| !x.is_finite())
        {
            list.retain(|x| x.is_finite());
            if list.is_empty() {
                *v = None;
            }
            bad.push(format!("one of the {name} {where_}"));
        }
    }
}

/// Says which legs have a tape reading nothing can be drawn from (negative, or not a number), in
/// any format: they are kept, and left off the map, and without this nobody would know why.
fn unusable_tapes(survey: &mut Survey) {
    let bad: Vec<String> = survey
        .shots
        .iter()
        .filter(|s| !s.splay && !(s.distance.is_finite() && s.distance >= 0.0))
        .map(|s| format!("{} to {}", s.from, s.to))
        .collect();
    if bad.is_empty() {
        return;
    }
    let shown: Vec<&str> = bad.iter().take(5).map(String::as_str).collect();
    survey.add_finding(
        "warning",
        "tape-unusable",
        format!(
            "{} leg{} a tape reading that is negative or not a number ({}{}), so {} not drawn: check the notes.",
            bad.len(),
            if bad.len() == 1 { " has" } else { "s have" },
            shown.join(", "),
            if bad.len() > 5 { ", ..." } else { "" },
            if bad.len() == 1 { "it is" } else { "they are" }
        ),
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_byte_order_mark_is_read_past_in_every_format() {
        let compass = "\u{feff}SURVEY NAME: A\nDECLINATION: 0\n\nFROM TO LENGTH BEARING INC LEFT UP DOWN RIGHT\n\nA1 A2 10 0 0 1 1 1 1\n";
        let (label, s) = read_any("cave.dat", compass, &|_| None).unwrap();
        assert_eq!(label, Format::Compass.label());
        assert_eq!(s.shots.len(), 1);
        assert_eq!(detect("survey.txt", compass), Some(Format::Compass));
        let svx = "\u{feff}*begin a\n*data normal from to tape compass clino\n1 2 10 0 0\n*end a\n";
        assert_eq!(detect("survey.txt", svx), Some(Format::Survex));
        assert_eq!(Format::Survex.parse(svx).shots.len(), 1);
    }

    #[test]
    fn numbers_that_are_not_finite_are_ignored_and_reported() {
        let text = "SURVEY NAME: A\nDECLINATION: 0\n\nFROM TO LENGTH BEARING INC LEFT UP DOWN RIGHT\n\nA1 A2 1e309 0 0 Infinity 1 1 1\n";
        let (_, s) = read_any("cave.dat", text, &|_| None).unwrap();
        assert!(
            s.shots[0].distance.is_nan(),
            "an unusable tape is NaN, as before"
        );
        // Compass's LRUD here are the first station's: the start of the survey
        let start = s.trips[0]
            .start_lrud
            .as_ref()
            .or(s.start_lrud.as_ref())
            .unwrap();
        assert_eq!((start.left, start.up), (None, Some(1.0)));
        let codes: Vec<&str> = s.findings().iter().map(|f| f.code.as_str()).collect();
        assert!(codes.contains(&"tape-unusable"), "{codes:?}");
        let f = s
            .findings()
            .iter()
            .find(|f| f.code == "number-not-finite")
            .unwrap();
        assert!(
            f.message.starts_with("1 number is")
                && f.message.contains("the left wall reading at A1"),
            "{}",
            f.message
        );
        let (_, s) = read_any(
            "cave.svx",
            "*fix A1 1e309 0 0\n*data normal from to tape compass clino\nA1 A2 1 0 0\n",
            &|_| None,
        )
        .unwrap();
        assert_eq!(s.fixed.get("A1").and_then(|f| f.x), None);
        assert!(s.findings().iter().any(|f| f.code == "number-not-finite"
            && f.message.contains("the fixed east coordinate of A1")));
    }
}
