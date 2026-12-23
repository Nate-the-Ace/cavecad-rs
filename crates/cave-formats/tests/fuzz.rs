//! A survey-import fuzzer (spec: docs/superpowers/specs/2026-12-24-fuzz-suite-design.md, F1). Starting from the golden
//! test files it breaks them in many ways -- byte flips, truncation, lines duplicated, deleted and swapped, junk
//! numbers, invalid UTF-8, huge lines -- and it writes random survey-ish text in every format, and damages TopoDroid
//! archives. Whatever it does, reading must never panic, and what comes out is either a refusal or a survey whose
//! numbers can be drawn: finite, except a shot reading left as NaN, the readers' "not a number" (it is kept, left off
//! the map and reported). The survey then goes on to the next step Import takes, [`to_document`], which must accept it.
//!
//! The seed comes from `FUZZ_SEED` (default 7); a failure prints the seed, the case and the smallest input that still
//! fails, so it can be replayed. The TopoDroid zip itself is unzipped by the app's caller (the browser), so the
//! archive cases damage what the zip holds: its members' bytes and names.
//!
//! The always-run tests hold every case to never panicking and to being taken by the document. The bugs the fuzzer
//! found are kept as `#[ignore]`d tests, each with its smallest input and with the fuzz cases that find it (the same
//! generators, every number held to being finite): run them with `-- --ignored` once a fix is in.

use cave_doc::ActorId;
use cave_formats::topodroid::{read_archive, read_tdr};
use cave_formats::{FORMATS, Format, Lrud, Survey, detect, read, read_any, th2, to_document};
use serde_json::Value;
use std::cell::Cell;
use std::collections::HashMap;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::Once;

// ---- the house pattern: a seeded LCG, quiet panics while a case runs, the seed and the input in every failure

struct Rng(u64);
impl Rng {
    fn new(salt: u64) -> Rng {
        let mut r = Rng(seed() ^ salt.wrapping_mul(0x9e37_79b9_7f4a_7c15));
        r.next();
        r
    }
    fn next(&mut self) -> u64 {
        self.0 = self
            .0
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        self.0 >> 33
    }
    fn below(&mut self, n: usize) -> usize {
        (self.next() as usize) % n.max(1)
    }
    fn chance(&mut self, one_in: usize) -> bool {
        self.below(one_in) == 0
    }
    fn pick<'a, T>(&mut self, xs: &'a [T]) -> &'a T {
        &xs[self.below(xs.len())]
    }
}

fn seed() -> u64 {
    std::env::var("FUZZ_SEED")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(7)
}

thread_local! {
    static QUIET: Cell<bool> = const { Cell::new(false) };
    static STRICT: Cell<bool> = const { Cell::new(false) };
}

/// Whether this test also holds every number to being finite (the `#[ignore]`d tests, while the bugs they found stand),
/// or only to never panicking and being taken by the document.
fn strict() -> bool {
    STRICT.with(Cell::get)
}

fn set_strict(on: bool) {
    STRICT.with(|s| s.set(on));
}

/// Panics inside a case are caught and reported with their input; the default hook would print each one first.
fn quiet_hook() {
    static ONCE: Once = Once::new();
    ONCE.call_once(|| {
        let default = std::panic::take_hook();
        std::panic::set_hook(Box::new(move |info| {
            if !QUIET.with(Cell::get) {
                default(info);
            }
        }));
    });
}

/// Runs one case; `Err` holds the panic's message.
fn run(f: impl FnOnce()) -> Result<(), String> {
    quiet_hook();
    QUIET.with(|q| q.set(true));
    let out = catch_unwind(AssertUnwindSafe(f));
    QUIET.with(|q| q.set(false));
    out.map_err(|e| {
        e.downcast_ref::<&str>()
            .map(|s| s.to_string())
            .or_else(|| e.downcast_ref::<String>().cloned())
            .unwrap_or_else(|| "(panic without a message)".into())
    })
}

/// The smallest input that still fails: whole lines dropped first, then ever smaller runs of bytes.
fn shrink(input: &[u8], fails: &dyn Fn(&[u8]) -> bool) -> Vec<u8> {
    let mut cur = input.to_vec();
    let mut budget = 3000usize;
    // lines
    let mut lines: Vec<Vec<u8>> = cur
        .split_inclusive(|b| *b == b'\n')
        .map(<[u8]>::to_vec)
        .collect();
    let mut chunk = lines.len().div_ceil(2).max(1);
    while budget > 0 {
        let mut i = 0;
        let mut progress = false;
        while i < lines.len() && budget > 0 {
            budget -= 1;
            let mut trial = lines.clone();
            trial.drain(i..(i + chunk).min(lines.len()));
            if fails(&trial.concat()) {
                lines = trial;
                progress = true;
            } else {
                i += chunk;
            }
        }
        if chunk == 1 && !progress {
            break;
        }
        if !progress {
            chunk = (chunk / 2).max(1);
        }
    }
    cur = lines.concat();
    // bytes
    let mut chunk = cur.len().div_ceil(2).max(1);
    while budget > 0 {
        let mut i = 0;
        let mut progress = false;
        while i < cur.len() && budget > 0 {
            budget -= 1;
            let mut trial = cur.clone();
            trial.drain(i..(i + chunk).min(cur.len()));
            if fails(&trial) {
                cur = trial;
                progress = true;
            } else {
                i += chunk;
            }
        }
        if chunk == 1 && !progress {
            break;
        }
        if !progress {
            chunk = (chunk / 2).max(1);
        }
    }
    cur
}

fn shown(bytes: &[u8]) -> String {
    let s = format!("{:?}", String::from_utf8_lossy(bytes));
    if s.len() > 3000 {
        format!(
            "{}... ({} bytes)",
            &s[..s.floor_char_boundary(3000)],
            bytes.len()
        )
    } else {
        s
    }
}

// ---- the inputs: every file the golden tests read

fn golden() -> Value {
    let path = format!("{}/tests/golden/cases.json", env!("CARGO_MANIFEST_DIR"));
    serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap()
}

/// (file name, text): the golden survey files, the unit tests' parse inputs, and the Therion project's files.
fn survey_files() -> Vec<(String, String)> {
    let g = golden();
    let mut out = Vec::new();
    for f in g["files"].as_array().unwrap() {
        out.push((
            f["name"].as_str().unwrap().to_string(),
            f["input"].as_str().unwrap().to_string(),
        ));
    }
    for (i, c) in g["unit"].as_array().unwrap().iter().enumerate() {
        if c["op"] == "parse"
            && let (Some(fmt), Some(text)) = (c["format"].as_str(), c["input"].as_str())
            && let Some(f) = Format::from_id(fmt)
        {
            out.push((format!("unit{i}.{}", f.extensions()[0]), text.to_string()));
        }
    }
    for (path, text) in g["therionProject"]["files"].as_object().unwrap() {
        out.push((path.clone(), text.as_str().unwrap().to_string()));
    }
    out
}

fn th2_files() -> Vec<String> {
    let path = format!("{}/tests/golden/th2.json", env!("CARGO_MANIFEST_DIR"));
    let v: Value = serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    v.as_array()
        .unwrap()
        .iter()
        .map(|c| c["input"].as_str().unwrap().to_string())
        .collect()
}

fn format_of(name: &str) -> Format {
    let ext = name.rsplit('.').next().unwrap_or("").to_ascii_lowercase();
    FORMATS
        .into_iter()
        .find(|f| f.extensions().contains(&ext.as_str()))
        .unwrap_or(Format::Survex)
}

// ---- damage

const JUNK_NUMBERS: [&str; 22] = [
    "NaN",
    "nan",
    "inf",
    "-inf",
    "Infinity",
    "-Infinity",
    "1e309",
    "-1e309",
    "1e308",
    "-0",
    "-0.0",
    "1,5",
    "0x10",
    "1e-400",
    "99999999999999999999999",
    "--",
    "-",
    ".",
    "1.2.3",
    "+",
    "1e",
    "4.9e-324",
];

/// The numbers in a text: maximal runs of number characters that hold a digit, as byte ranges.
fn number_spans(t: &[u8]) -> Vec<(usize, usize)> {
    let is_num = |b: u8| b.is_ascii_digit() || matches!(b, b'.' | b'-' | b'+' | b'e' | b'E');
    let mut out = Vec::new();
    let mut i = 0;
    while i < t.len() {
        if is_num(t[i]) {
            let s = i;
            while i < t.len() && is_num(t[i]) {
                i += 1;
            }
            if t[s..i].iter().any(u8::is_ascii_digit) {
                out.push((s, i));
            }
        } else {
            i += 1;
        }
    }
    out
}

fn junk_number(rng: &mut Rng, t: &mut Vec<u8>) {
    let spans = number_spans(t);
    if spans.is_empty() {
        return;
    }
    let (a, b) = *rng.pick(&spans);
    t.splice(a..b, rng.pick(&JUNK_NUMBERS).bytes());
}

fn lines_of(t: &[u8]) -> Vec<Vec<u8>> {
    t.split_inclusive(|b| *b == b'\n')
        .map(<[u8]>::to_vec)
        .collect()
}

/// A line of 100 000 characters of one kind.
fn huge_line(rng: &mut Rng) -> Vec<u8> {
    let unit: &str = rng.pick(&[
        "9", "1 2 ", "A", " ", "*", "a,", "\t", "é", "-", "\"", "#", "<",
    ]);
    let mut s = unit.repeat(100_000 / unit.len());
    s.push('\n');
    s.into_bytes()
}

/// One to three kinds of damage to a text in format `f`; returns what was done.
fn damage(rng: &mut Rng, t: &mut Vec<u8>, f: Format, huge: bool) -> Vec<&'static str> {
    let mut done = Vec::new();
    for _ in 0..1 + rng.below(3) {
        let kind = rng.below(12);
        done.push(match kind {
            0 => {
                for _ in 0..1 + rng.below(8) {
                    if !t.is_empty() {
                        let at = rng.below(t.len());
                        t[at] ^= 1 << rng.below(8);
                    }
                }
                "byte flips"
            }
            1 => {
                t.truncate(rng.below(t.len() + 1));
                "truncated"
            }
            2 => {
                let mut l = lines_of(t);
                if !l.is_empty() {
                    let i = rng.below(l.len());
                    let x = l[i].clone();
                    for _ in 0..1 + rng.below(3) {
                        l.insert(i, x.clone());
                    }
                }
                *t = l.concat();
                "line duplicated"
            }
            3 => {
                let mut l = lines_of(t);
                for _ in 0..1 + rng.below(4) {
                    if !l.is_empty() {
                        let i = rng.below(l.len());
                        l.remove(i);
                    }
                }
                *t = l.concat();
                "lines deleted"
            }
            4 => {
                let mut l = lines_of(t);
                if l.len() > 1 {
                    let (i, j) = (rng.below(l.len()), rng.below(l.len()));
                    l.swap(i, j);
                }
                *t = l.concat();
                "lines swapped"
            }
            5 | 6 => {
                for _ in 0..1 + rng.below(4) {
                    junk_number(rng, t);
                }
                "junk numbers"
            }
            7 => {
                let bad: &[u8] = rng.pick(&[
                    &[0xff][..],
                    &[0xc3],
                    &[0xed, 0xa0, 0x80],
                    &[0xf4, 0x90, 0x80, 0x80],
                    &[0xe2, 0x82],
                    &[0x00],
                    &[0xef, 0xbb, 0xbf],
                ]);
                let at = rng.below(t.len() + 1);
                t.splice(at..at, bad.iter().copied());
                "invalid UTF-8"
            }
            8 if huge => {
                let mut l = lines_of(t);
                let at = rng.below(l.len() + 1);
                l.insert(at, huge_line(rng));
                *t = l.concat();
                "huge line"
            }
            8 | 9 => {
                let mut l = lines_of(t);
                for _ in 0..1 + rng.below(3) {
                    let at = rng.below(l.len() + 1);
                    let mut line = survey_line(rng, f).into_bytes();
                    line.push(b'\n');
                    l.insert(at, line);
                }
                *t = l.concat();
                "random lines"
            }
            10 => {
                let to: &[u8] =
                    rng.pick(&[&b"\r"[..], b"\r\n", b"", "\u{2028}".as_bytes(), b"\x0c"]);
                let mut out = Vec::with_capacity(t.len());
                for &b in t.iter() {
                    if b == b'\n' {
                        out.extend_from_slice(to);
                    } else {
                        out.push(b);
                    }
                }
                *t = out;
                "line ends changed"
            }
            _ => {
                // a token repeated or a line cut in half
                let mut l = lines_of(t);
                if !l.is_empty() {
                    let i = rng.below(l.len());
                    let cut = rng.below(l[i].len() + 1);
                    l[i].truncate(cut);
                }
                *t = l.concat();
                "line cut short"
            }
        });
    }
    done
}

// ---- random survey-ish text, format by format

const NAMES: [&str; 14] = [
    "A1", "A2", "B", "1", "2", "0", "x.y", "S@sub", "a-b", "ü", "東1", "\"q\"", "*", "",
];
const WORDS: [&str; 12] = [
    "-", "--", "*", "/", "<", ">", "#", ";", "\"", "...", "\t", "\u{2028}",
];

fn number(rng: &mut Rng) -> String {
    match rng.below(10) {
        0 => rng.pick(&JUNK_NUMBERS).to_string(),
        1 => format!("{}", rng.below(1000)),
        2 => format!("-{}.{}", rng.below(400), rng.below(100)),
        _ => format!("{}.{:02}", rng.below(400), rng.below(100)),
    }
}

fn token(rng: &mut Rng) -> String {
    match rng.below(6) {
        0 | 1 => rng.pick(&NAMES).to_string(),
        2 => rng.pick(&WORDS).to_string(),
        _ => number(rng),
    }
}

fn row(rng: &mut Rng, sep: &str) -> String {
    let n = rng.below(12);
    let mut v: Vec<String> = vec![rng.pick(&NAMES).to_string(), rng.pick(&NAMES).to_string()];
    for _ in 0..n {
        v.push(token(rng));
    }
    v.join(sep)
}

fn survey_line(rng: &mut Rng, f: Format) -> String {
    if rng.chance(3) {
        return row(rng, if f == Format::Csv { "," } else { " " });
    }
    match f {
        Format::Compass => match rng.below(8) {
            0 => format!("SURVEY NAME: {}", token(rng)),
            1 => format!(
                "SURVEY DATE: {} {} {}  COMMENT: x",
                number(rng),
                number(rng),
                number(rng)
            ),
            2 => format!(
                "DECLINATION: {}  FORMAT: {}  CORRECTIONS: {} {} {}",
                number(rng),
                rng.pick(&[
                    "DDDDLRUDLADN",
                    "DMMDLRUDLAD",
                    "DDDDUDLRLADNF",
                    "Q",
                    "",
                    "DDDDLRUDLADBNT"
                ]),
                number(rng),
                number(rng),
                number(rng)
            ),
            3 => "FROM TO LENGTH BEARING INC LEFT UP DOWN RIGHT FLAGS COMMENTS".into(),
            4 => "\x0c".into(),
            5 => format!("SURVEY TEAM:\n{}", token(rng)),
            6 => format!(
                "{} {} {} {} {} {} #|{}#",
                token(rng),
                token(rng),
                number(rng),
                number(rng),
                number(rng),
                number(rng),
                rng.pick(&["L", "P", "X", "C", "LPXC", ""])
            ),
            _ => row(rng, " "),
        },
        Format::Walls => match rng.below(8) {
            0 => {
                let opts = [
                    "Feet",
                    "Meters",
                    "Order=DAV",
                    "Order=ENU",
                    "Order=VAD",
                    "Decl=",
                    "LRUD=T",
                    "LRUD=F:UDLR",
                    "TypeAB=C",
                    "TypeVB=C,2",
                    "Case=Upper",
                    "Prefix=x",
                    "A=Grads",
                    "V=Percent",
                    "Units=",
                    "INCH=",
                    "Tape=IT",
                    "Vectors",
                    "CT",
                    "RECT",
                ];
                let mut s = "#Units".to_string();
                for _ in 0..1 + rng.below(4) {
                    s.push(' ');
                    s += rng.pick(&opts);
                    if s.ends_with('=') {
                        s += &number(rng);
                    }
                }
                s
            }
            1 => format!(
                "#Fix {} {} {} {}",
                token(rng),
                number(rng),
                number(rng),
                number(rng)
            ),
            2 => format!("#Prefix{} {}", rng.pick(&["", "1", "2", "3"]), token(rng)),
            3 => rng
                .pick(&["#[", "#]", "#Segment /a", "#Date 2020-01-01", "#Flag A1 /F"])
                .to_string(),
            4 => format!(
                "{} {} {} {}/{} {}/{} <{},{},{},{}>",
                token(rng),
                token(rng),
                number(rng),
                number(rng),
                number(rng),
                number(rng),
                number(rng),
                number(rng),
                number(rng),
                number(rng),
                number(rng)
            ),
            5 => format!(
                "{} <{},{},{},{}>",
                token(rng),
                number(rng),
                number(rng),
                number(rng),
                number(rng)
            ),
            6 => format!(
                "{} {} {} {} {} *{} {} {} {} {}*",
                token(rng),
                token(rng),
                number(rng),
                number(rng),
                number(rng),
                number(rng),
                number(rng),
                number(rng),
                number(rng),
                number(rng)
            ),
            _ => row(rng, " "),
        },
        Format::Survex => match rng.below(10) {
            0 => format!("*begin {}", token(rng)),
            1 => "*end".into(),
            2 => format!(
                "*units {} {} {}",
                rng.pick(&[
                    "length", "tape", "compass", "clino", "left", "bearing", "gradient", "depth"
                ]),
                rng.pick(&["", "2", "0.5", "-1", "1e309", "NaN"]),
                rng.pick(&[
                    "feet", "metres", "yards", "grads", "degrees", "percent", "minutes", "quads",
                    "x"
                ])
            ),
            3 => {
                let styles = [
                    "normal",
                    "diving",
                    "cartesian",
                    "cylpolar",
                    "nosurvey",
                    "passage",
                    "topofil",
                ];
                let cols = [
                    "from",
                    "to",
                    "tape",
                    "compass",
                    "clino",
                    "depth",
                    "fromdepth",
                    "todepth",
                    "northing",
                    "easting",
                    "altitude",
                    "station",
                    "left",
                    "right",
                    "up",
                    "down",
                    "ignore",
                    "ignoreall",
                    "newline",
                    "direction",
                    "counter",
                    "fromcount",
                    "tocount",
                    "backcompass",
                    "backclino",
                ];
                let mut s = format!("*data {}", rng.pick(&styles));
                for _ in 0..rng.below(9) {
                    s.push(' ');
                    s += rng.pick(&cols);
                }
                s
            }
            4 => format!(
                "*calibrate {} {} {}",
                rng.pick(&["tape", "compass", "clino", "declination", "depth", "x"]),
                number(rng),
                number(rng)
            ),
            5 => format!(
                "*fix {} {} {} {}",
                token(rng),
                number(rng),
                number(rng),
                number(rng)
            ),
            6 => format!(
                "*{} {} {}",
                rng.pick(&[
                    "equate",
                    "alias station",
                    "flags",
                    "date",
                    "team",
                    "sd",
                    "declination",
                    "case",
                    "infer",
                    "set",
                    "export",
                    "title",
                    "require",
                    "cs",
                    "ref",
                    "instrument"
                ]),
                token(rng),
                token(rng)
            ),
            7 => format!(
                "*include {}",
                rng.pick(&[
                    "self.svx",
                    "PitfallCave.svx",
                    "\"x\"",
                    "../a",
                    "",
                    "TestCave_Survex.svx"
                ])
            ),
            8 => format!(
                "*declination auto {} {} {}",
                number(rng),
                number(rng),
                number(rng)
            ),
            _ => row(rng, "\t"),
        },
        Format::Therion => match rng.below(10) {
            0 => format!("survey {} -title \"x\"", token(rng)),
            1 => rng
                .pick(&[
                    "endsurvey",
                    "centreline",
                    "centerline",
                    "endcentreline",
                    "endcenterline",
                    "encoding utf-8",
                    "encoding iso8859-2",
                ])
                .to_string(),
            2 => {
                let cols = [
                    "from",
                    "to",
                    "length",
                    "tape",
                    "compass",
                    "bearing",
                    "clino",
                    "gradient",
                    "depth",
                    "fromdepth",
                    "todepth",
                    "station",
                    "left",
                    "right",
                    "up",
                    "down",
                    "northing",
                    "easting",
                    "altitude",
                    "dimensions",
                    "newline",
                    "backcompass",
                    "backclino",
                    "ignore",
                    "ignoreall",
                ];
                let mut s = format!(
                    "data {}",
                    rng.pick(&[
                        "normal",
                        "diving",
                        "cartesian",
                        "cylpolar",
                        "dimensions",
                        "nosurvey",
                        "topofil"
                    ])
                );
                for _ in 0..rng.below(9) {
                    s.push(' ');
                    s += rng.pick(&cols);
                }
                s
            }
            3 => format!(
                "units {} {} {}",
                rng.pick(&["length", "compass", "clino", "left right up down"]),
                rng.pick(&["", "2", "0.5", "NaN"]),
                rng.pick(&[
                    "feet", "meters", "yards", "grads", "degrees", "percent", "x"
                ])
            ),
            4 => format!(
                "fix {} {} {} {}",
                token(rng),
                number(rng),
                number(rng),
                number(rng)
            ),
            5 => format!(
                "{} {} {}",
                rng.pick(&[
                    "equate",
                    "extend",
                    "station",
                    "team",
                    "date",
                    "declination",
                    "calibrate",
                    "flags",
                    "mark",
                    "cs",
                    "grade",
                    "instrument",
                    "infer",
                    "sd",
                    "walls"
                ]),
                token(rng),
                token(rng)
            ),
            6 => format!(
                "input {}",
                rng.pick(&[
                    "self.th",
                    "therion_project/passages/lower.th",
                    "x.th2",
                    "",
                    "\"a b\""
                ])
            ),
            7 => format!(
                "{} {} {} {} {}",
                token(rng),
                token(rng),
                number(rng),
                number(rng),
                number(rng)
            ),
            8 => format!(
                "declination {} {}",
                number(rng),
                rng.pick(&["degrees", "grads", "", "x"])
            ),
            _ => row(rng, " "),
        },
        Format::Csv => match rng.below(5) {
            0 => {
                let cols = [
                    "from",
                    "to",
                    "distance",
                    "azimuth",
                    "inclination",
                    "left",
                    "right",
                    "up",
                    "down",
                    "notes",
                    "trip",
                    "x",
                    "",
                ];
                let mut v = vec!["from", "to", "distance"];
                for _ in 0..rng.below(8) {
                    v.push(rng.pick(&cols));
                }
                v.join(rng.pick(&[",", "\t", ";"]))
            }
            1 => format!(
                "# {} {}",
                rng.pick(&[
                    "unit:",
                    "units",
                    "declination:",
                    "cave:",
                    "date:",
                    "team:",
                    "Units: m"
                ]),
                token(rng)
            ),
            2 => format!("\"{}\",\"{}\",{}", token(rng), token(rng), number(rng)),
            _ => row(rng, ","),
        },
    }
}

/// A whole random file in format `f`.
fn survey_text(rng: &mut Rng, f: Format) -> String {
    let mut s = String::new();
    if f == Format::Compass {
        s += "CAVE\nSURVEY NAME: X\nSURVEY DATE: 1 1 2020\nSURVEY TEAM:\n\nDECLINATION: 0.00  FORMAT: DDDDLRUDLADN\n\nFROM TO LENGTH BEARING INC LEFT UP DOWN RIGHT FLAGS COMMENTS\n\n";
    }
    if f == Format::Csv {
        s += "from,to,distance,azimuth,inclination,left,right,up,down\n";
    }
    for _ in 0..rng.below(40) {
        s += &survey_line(rng, f);
        s.push_str(rng.pick(&["\n", "\n", "\n", "\r\n", "\r"]));
    }
    s
}

// ---- the invariant

fn finite_or_missing(v: Option<f64>) -> bool {
    v.is_none_or(f64::is_finite)
}

fn finite_list(v: &Option<Vec<f64>>) -> bool {
    v.as_ref().is_none_or(|v| v.iter().all(|x| x.is_finite()))
}

fn lrud_ok(l: &Option<Lrud>) -> Option<&'static str> {
    let l = l.as_ref()?;
    let ok = [l.left, l.right, l.up, l.down]
        .into_iter()
        .all(finite_or_missing)
        && [&l.left_all, &l.right_all, &l.up_all, &l.down_all]
            .into_iter()
            .all(finite_list);
    (!ok).then_some("a start LRUD is not a finite number")
}

/// What is wrong with a survey's numbers, if anything. A shot's tape, compass or clino may be NaN (the readers' "not a
/// number": the leg is kept and left off the map) but never infinite; every other number is finite or absent.
fn survey_problems(s: &Survey) -> Vec<String> {
    let mut out = Vec::new();
    let reading = |x: f64| !x.is_infinite();
    if !s.declination.is_finite() {
        out.push(format!("survey declination {}", s.declination));
    }
    for (i, sh) in s.shots.iter().enumerate() {
        let what = format!("shot {i} ({} to {})", sh.from, sh.to);
        for (name, v) in [
            ("distance", sh.distance),
            ("azimuth", sh.azimuth),
            ("inclination", sh.inclination),
        ] {
            if !reading(v) {
                out.push(format!("{what}: {name} {v}"));
            }
        }
        for (name, v) in [
            ("back azimuth", sh.back_azimuth),
            ("back inclination", sh.back_inclination),
            ("left", sh.left),
            ("right", sh.right),
            ("up", sh.up),
            ("down", sh.down),
            ("declination", sh.declination),
        ] {
            if !finite_or_missing(v) {
                out.push(format!("{what}: {name} {v:?}"));
            }
        }
        if ![&sh.left_all, &sh.right_all, &sh.up_all, &sh.down_all]
            .into_iter()
            .all(finite_list)
        {
            out.push(format!("{what}: an LRUD reading is not finite"));
        }
    }
    for (name, f) in s.fixed.iter() {
        if ![f.x, f.y, f.z].into_iter().all(finite_or_missing) {
            out.push(format!("fixed {name}: {:?} {:?} {:?}", f.x, f.y, f.z));
        }
    }
    out.extend(lrud_ok(&s.start_lrud).map(String::from));
    for (i, t) in s.trips.iter().enumerate() {
        if !t.declination.is_finite() {
            out.push(format!("trip {i} declination {}", t.declination));
        }
        out.extend(lrud_ok(&t.start_lrud).map(|m| format!("trip {i}: {m}")));
    }
    out
}

fn check_sketch(k: &th2::Sketch) {
    if strict() {
        let bad = sketch_problems(k);
        assert!(
            bad.is_empty(),
            "sketch numbers not finite: {}",
            bad.join("; ")
        );
    }
}

fn sketch_problems(k: &th2::Sketch) -> Vec<String> {
    let mut out = Vec::new();
    let p = |x: f64, y: f64| x.is_finite() && y.is_finite();
    for (i, s) in k.scraps.iter().enumerate() {
        if !finite_or_missing(s.projection_angle)
            || s.scale
                .as_ref()
                .is_some_and(|c| !c.units_per_drawing.is_finite())
        {
            out.push(format!("scrap {i}: projection angle or scale not finite"));
        }
        if s.stations.iter().any(|t| !p(t.x, t.y)) {
            out.push(format!("scrap {i}: a station is not at a finite point"));
        }
        for l in &s.lines {
            for g in &l.segs {
                let ok = p(g.to[0], g.to[1])
                    && g.c1.is_none_or(|c| p(c[0], c[1]))
                    && g.c2.is_none_or(|c| p(c[0], c[1]));
                if !ok {
                    out.push(format!(
                        "scrap {i}: a {} line has a point not finite: {g:?}",
                        l.kind
                    ));
                }
            }
        }
        for pt in &s.points {
            if !p(pt.x, pt.y) || !finite_or_missing(pt.orientation) {
                out.push(format!("scrap {i}: a {} point is not finite", pt.kind));
            }
        }
        if s.sections.iter().any(|r| !p(r.x, r.y)) {
            out.push(format!("scrap {i}: a section reference is not finite"));
        }
    }
    out
}

/// The survey's numbers are sound, and Import's next step takes it: into a document, and (now and then) back out and
/// written in a format.
fn check_survey(s: &Survey, deep: bool, export: Option<Format>) {
    if strict() {
        let bad = survey_problems(s);
        assert!(bad.is_empty(), "numbers not finite: {}", bad.join("; "));
    }
    if deep {
        let doc = to_document(s, ActorId(1));
        assert!(
            doc.is_ok(),
            "the document refused the survey: {}",
            doc.err().unwrap()
        );
        if let (Some(f), Ok(doc)) = (export, doc) {
            let mut back = cave_formats::from_document(&doc);
            let _ = f.write(&mut back);
        }
    }
}

/// Reads a text the ways Import does: by name and content, as a project or with its includes, and as every format.
fn read_all(
    name: &str,
    text: &str,
    files: &HashMap<String, String>,
    deep: bool,
    export: Option<Format>,
) {
    let reader = |p: &str| {
        let p = p.replace('\\', "/");
        let base = p.rsplit('/').next().unwrap_or(&p).to_string();
        files
            .get(&p)
            .or_else(|| files.get(&base))
            .or_else(|| {
                files
                    .iter()
                    .find(|(k, _)| k.ends_with(&base))
                    .map(|(_, v)| v)
            })
            .cloned()
    };
    match read_any(name, text, &reader) {
        Ok((label, s)) => {
            assert!(!label.is_empty());
            check_survey(&s, deep, export);
        }
        Err(e) => assert!(!e.is_empty(), "a refusal without a sentence"),
    }
    let _ = detect(name, text);
    if let Some(r) = read(name, text) {
        check_survey(&r.survey, false, None);
    }
}

fn read_as(f: Format, text: &str) {
    check_survey(&f.parse(text), false, None);
}

/// Reports a failing text case: the seed, the case, what was done, and the smallest text that still fails.
fn fail_text(
    test: &str,
    case: usize,
    what: &str,
    msg: &str,
    bytes: &[u8],
    still: &dyn Fn(&[u8]) -> bool,
) -> ! {
    let small = shrink(bytes, still);
    panic!(
        "{test}: case {case} (FUZZ_SEED={}) {what}\n  {msg}\n  smallest failing input ({} bytes): {}",
        seed(),
        small.len(),
        shown(&small)
    )
}

// ---- the tests

/// `mak`: every case read as a Compass project (`x.mak`) as well; otherwise the name is the file's own now and then
/// swapped for one that does not say the format, or says the wrong one.
fn damaged_survey_files(strict: bool, mak: bool) {
    set_strict(strict);
    let files = survey_files();
    let by_name: HashMap<String, String> = files.iter().cloned().collect();
    let mut rng = Rng::new(1);
    let mut read_ok = 0;
    for case in 0..1200 {
        let (name, text) = rng.pick(&files).clone();
        let f = format_of(&name);
        let mut bytes = text.into_bytes();
        let huge = rng.chance(60);
        let done = damage(&mut rng, &mut bytes, f, huge);
        // now and then a name that does not say the format, or says the wrong one
        let name = match rng.below(8) {
            0 => "survey.txt".to_string(),
            1 => format!("x.{}", rng.pick(&FORMATS).extensions()[0]),
            2 => rng.pick(&["thconfig", "x.wpj", "", ".", "a."]).to_string(),
            _ => name,
        };
        let other = *rng.pick(&FORMATS);
        let deep = rng.chance(4);
        let export = rng.chance(3).then(|| *rng.pick(&FORMATS));
        let go = |b: &[u8]| {
            let t = String::from_utf8_lossy(b);
            read_all(&name, &t, &by_name, deep, export);
            read_as(other, &t);
            if mak {
                read_all("x.mak", &t, &by_name, false, None);
            }
        };
        if let Err(msg) = run(|| go(&bytes)) {
            let what = format!("{name}: {}; also read as {}", done.join(", "), other.id());
            fail_text("damaged_survey_files", case, &what, &msg, &bytes, &|b| {
                run(|| go(b)).is_err()
            });
        }
        if read_any(&name, &String::from_utf8_lossy(&bytes), &|_| None).is_ok() {
            read_ok += 1;
        }
    }
    // a damaged file is mostly still read (its extension says what it is); refusals are too rare to count on
    assert!(read_ok > 0, "nothing was read");
}

fn junk_numbers_anywhere(strict: bool) {
    set_strict(strict);
    let files = survey_files();
    let by_name: HashMap<String, String> = files.iter().cloned().collect();
    let mut rng = Rng::new(2);
    for case in 0..600 {
        let (name, text) = rng.pick(&files).clone();
        let mut bytes = text.into_bytes();
        let n = 1 + rng.below(12);
        for _ in 0..n {
            junk_number(&mut rng, &mut bytes);
        }
        let deep = rng.chance(3);
        let go = |b: &[u8]| read_all(&name, &String::from_utf8_lossy(b), &by_name, deep, None);
        if let Err(msg) = run(|| go(&bytes)) {
            let what = format!("{name}: {n} numbers made junk");
            fail_text("junk_numbers", case, &what, &msg, &bytes, &|b| {
                run(|| go(b)).is_err()
            });
        }
    }
}

fn random_survey_text(strict: bool) {
    set_strict(strict);
    let mut rng = Rng::new(3);
    let empty = HashMap::new();
    for case in 0..1000 {
        let f = *rng.pick(&FORMATS);
        let text = survey_text(&mut rng, f);
        // a file including itself, as its own include
        let mut files = HashMap::new();
        files.insert("self.svx".to_string(), text.clone());
        files.insert("self.th".to_string(), text.clone());
        let name = format!("self.{}", f.extensions()[0]);
        let deep = rng.chance(4);
        let export = rng.chance(4).then(|| *rng.pick(&FORMATS));
        let go = |b: &[u8]| {
            let t = String::from_utf8_lossy(b);
            read_all(&name, &t, &files, deep, export);
            read_all("thconfig", &t, &empty, false, None);
            read_as(f, &t);
        };
        if let Err(msg) = run(|| go(text.as_bytes())) {
            let what = format!("random {} text", f.id());
            fail_text(
                "random_survey_text",
                case,
                &what,
                &msg,
                text.as_bytes(),
                &|b| run(|| go(b)).is_err(),
            );
        }
    }
}

fn huge_lines(strict: bool) {
    set_strict(strict);
    let mut rng = Rng::new(4);
    let files = survey_files();
    let empty = HashMap::new();
    for case in 0..30 {
        let (name, text) = rng.pick(&files).clone();
        let mut l = lines_of(text.as_bytes());
        let at = rng.below(l.len() + 1);
        l.insert(at, huge_line(&mut rng));
        let bytes = l.concat();
        let go = |b: &[u8]| read_all(&name, &String::from_utf8_lossy(b), &empty, false, None);
        if let Err(msg) = run(|| go(&bytes)) {
            fail_text(
                "huge_lines",
                case,
                &format!("{name} with a 100k-character line"),
                &msg,
                &bytes,
                &|b| run(|| go(b)).is_err(),
            );
        }
    }
}

fn damaged_sketches(strict: bool) {
    set_strict(strict);
    let seeds = th2_files();
    let mut rng = Rng::new(5);
    for case in 0..500 {
        let mut bytes = rng.pick(&seeds).clone().into_bytes();
        let huge = rng.chance(80);
        let done = damage(&mut rng, &mut bytes, Format::Therion, huge);
        let go = |b: &[u8]| {
            let k = th2::parse(&String::from_utf8_lossy(b));
            check_sketch(&k);
        };
        if let Err(msg) = run(|| go(&bytes)) {
            fail_text(
                "damaged_sketches",
                case,
                &done.join(", "),
                &msg,
                &bytes,
                &|b| run(|| go(b)).is_err(),
            );
        }
    }
}

// ---- TopoDroid archives

/// Writes what Java's `DataOutputStream` would, for building `.tdr` files (as the reader's own unit tests do).
#[derive(Default)]
struct Out(Vec<u8>);
impl Out {
    fn tag(&mut self, c: u8) -> &mut Self {
        self.0.push(c);
        self
    }
    fn byte(&mut self, b: u8) -> &mut Self {
        self.0.push(b);
        self
    }
    fn int(&mut self, v: i32) -> &mut Self {
        self.0.extend(v.to_be_bytes());
        self
    }
    fn float(&mut self, v: f32) -> &mut Self {
        self.0.extend(v.to_be_bytes());
        self
    }
    fn utf(&mut self, s: &str) -> &mut Self {
        self.0.extend((s.len() as u16).to_be_bytes());
        self.0.extend(s.as_bytes());
        self
    }
    fn pt(&mut self, x: f32, y: f32) -> &mut Self {
        self.float(x).float(y).byte(0)
    }
}

/// A plan drawing as TopoDroid `version` writes it: a wall, a pool, a clay symbol, a label and two station names.
fn tdr(v: i32) -> Vec<u8> {
    let mut o = Out::default();
    let lvl = |o: &mut Out, gt: bool| {
        if if gt { v > 401090 } else { v >= 401090 } {
            o.int(1);
        }
        if if gt { v > 401160 } else { v >= 401160 } {
            o.int(0);
        }
    };
    o.tag(b'V').int(v);
    o.tag(b'I')
        .float(0.0)
        .float(0.0)
        .float(100.0)
        .float(100.0)
        .int(0);
    o.tag(b'S')
        .utf("cave-1p")
        .int(1)
        .utf("clay")
        .utf("wall")
        .utf("water");
    o.tag(b'N').int(0);
    o.tag(b'L').utf("wall");
    if v >= 401147 {
        o.utf("");
    }
    o.byte(0).byte(0).int(0);
    if v >= 602055 {
        o.int(-1);
    }
    lvl(&mut o, false);
    if v >= 604088 {
        o.int(0);
    }
    o.utf("").int(2).pt(100.0, 100.0).pt(300.0, 100.0);
    o.tag(b'A').utf("water");
    if v >= 401147 {
        o.utf("");
    }
    o.utf("a").int(1).byte(1).float(0.0);
    lvl(&mut o, false);
    if v >= 604096 {
        o.int(0);
    }
    if v >= 604098 {
        o.utf("");
    }
    o.int(3).pt(150.0, 150.0).pt(170.0, 150.0).pt(160.0, 170.0);
    o.tag(b'P').float(200.0).float(140.0).utf("clay");
    if v >= 401147 {
        o.utf("");
    }
    o.float(0.0).int(-2);
    lvl(&mut o, false);
    if v >= 303066 {
        o.utf("");
    }
    o.utf("");
    o.tag(b'T').float(120.0).float(130.0);
    if v > 207043 {
        o.float(0.0);
    }
    o.int(0);
    lvl(&mut o, true);
    o.utf("Big Room").utf("");
    o.tag(b'F');
    for (x, name) in [(100.0, "0"), (300.0, "1")] {
        o.tag(b'X').float(x).float(120.0).utf(name);
        lvl(&mut o, false);
        if v >= 207038 {
            o.int(-1);
        }
    }
    o.tag(b'E');
    o.0
}

const SQL: &str = "INSERT into surveys values( 1, \"cave\", \"2024.06.01\", \"Ann, Bo\", 1080.0000, \"note\", \"0\", 0, 0, 0 );
INSERT into shots values( 1, 1, \"0\", \"1\", 10.00, 90.00, 0.00, 0, 0, 0, 0, 1, 0, 0, 0, \"\", 0, 0, 0, 0.00, \"\" );
INSERT into shots values( 1, 2, \"\", \"\", 10.02, 90.10, 0.10, 0, 0, 0, 0, 2, 0, 1, 0, \"\", 0, 0, 0, 0.00, \"\" );
INSERT into shots values( 1, 3, \"\", \"\", 9.98, 89.90, -0.10, 0, 0, 0, 0, 2, 0, 1, 0, \"\", 0, 0, 0, 0.00, \"\" );
INSERT into shots values( 1, 4, \"\", \"1\", 2.00, 0.00, 10.00, 0, 0, 0, 0, 2, 0, 0, 0, \"\", 0, 0, 0, 0.00, \"\" );
INSERT into shots values( 1, 5, \"1\", \"2\", 99.00, 0.00, 0.00, 0, 0, 0, 0, 1, 0, 0, 1, \"\", 0, 0, 0, 0.00, \"\" );
INSERT into shots values( 1, 6, \"1\", \"3\", 5.00, 0.00, 0.00, 0, 0, 0, 0, 1, 4, 0, 0, \"\", 0, 0, 0, 0.00, \"\" );
INSERT into plots values( 1, 1, \"1p\", 1, 0, \"0\", \"\", 0, 0, 1, 0, 0, \"\", \"\", 0, 0, -1.00 );
INSERT into plots values( 1, 2, \"1s\", 2, 0, \"0\", \"\", 0, 0, 1, 0, 0, \"\", \"\", 0, 0, -1.00 );
INSERT into plots values( 1, 3, \"xx3\", 5, 0, \"1\", \"2\", 0, 0, 1, 45.0, 10.0, \"\", \"\", 0, 0, 0.50 );
INSERT into fixeds values( 1, 1, \"0\", -85.0, 37.0, 300.00, 270.00 \"\", 0, 2, \"\", 0.000000, 0.000000, 0.0, 2, 2 );
";

const VERSIONS: [i32; 6] = [207040, 303070, 401150, 401170, 602060, 604100];

fn sql_line(rng: &mut Rng) -> String {
    let table = rng.pick(&[
        "surveys", "shots", "plots", "fixeds", "stations", "photos", "audios", "sensors", "x",
    ]);
    let mut v = Vec::new();
    for _ in 0..rng.below(24) {
        v.push(match rng.below(4) {
            0 => format!("\"{}\"", rng.pick(&NAMES)),
            1 => rng.pick(&JUNK_NUMBERS).to_string(),
            2 => format!("{}", rng.below(12) as i64 - 2),
            _ => number(rng),
        });
    }
    format!("INSERT into {table} values( {} );\n", v.join(", "))
}

fn archive_files(rng: &mut Rng) -> Vec<(String, Vec<u8>)> {
    let v = *rng.pick(&VERSIONS);
    let manifest = format!(
        "6.4.10 {v}\n{}\ncave\n2024.06.01\n",
        rng.pick(&["61", "20", "42", "43", "25"])
    );
    vec![
        ("manifest".into(), manifest.into_bytes()),
        ("survey.sql".into(), SQL.as_bytes().to_vec()),
        ("cave-1p.tdr".into(), tdr(v)),
        ("cave-1s.tdr".into(), tdr(*rng.pick(&VERSIONS))),
        ("cave-xx3.tdr".into(), tdr(v)),
    ]
}

/// One to three kinds of damage to an archive's members; returns what was done.
fn damage_archive(rng: &mut Rng, files: &mut Vec<(String, Vec<u8>)>) -> Vec<String> {
    let mut done = Vec::new();
    for _ in 0..1 + rng.below(3) {
        if files.is_empty() {
            break;
        }
        let i = rng.below(files.len());
        let name = files[i].0.clone();
        done.push(match rng.below(11) {
            0 | 1 => {
                let d = damage(rng, &mut files[i].1, Format::Csv, false);
                format!("{name}: {}", d.join(", "))
            }
            2 => {
                let b = &mut files[i].1;
                b.truncate(rng.below(b.len() + 1));
                format!("{name}: truncated to {} bytes", b.len())
            }
            3 => {
                let b = &mut files[i].1;
                for _ in 0..1 + rng.below(6) {
                    if !b.is_empty() {
                        let at = rng.below(b.len());
                        b[at] = rng.next() as u8;
                    }
                }
                format!("{name}: bytes overwritten")
            }
            4 => {
                // a big count or length where the drawing expects a small one
                let b = &mut files[i].1;
                if b.len() > 4 {
                    let at = rng.below(b.len() - 4);
                    let n: i32 = *rng.pick(&[i32::MAX, i32::MIN, -1, 0x7fff, 1 << 24, 0xffff]);
                    b[at..at + 4].copy_from_slice(&n.to_be_bytes());
                }
                format!("{name}: a big number written in")
            }
            5 => {
                let to = rng
                    .pick(&[
                        "Survey.SQL",
                        "survey.sql.bak",
                        "dir/survey.sql",
                        "survey.sql/",
                        "",
                        "\\",
                        "MANIFEST",
                        "x/manifest",
                        "cave-1p.TDR",
                        "cave-9p.tdr",
                        "../survey.sql",
                        "survey.sql\0",
                    ])
                    .to_string();
                files[i].0 = to.clone();
                format!("{name} renamed {to:?}")
            }
            6 => {
                files.remove(i);
                format!("{name} left out")
            }
            7 => {
                let mut x = files[i].clone();
                x.1 = files[rng.below(files.len())].1.clone();
                files.push(x);
                format!("{name} twice, the second with another member's bytes")
            }
            8 => {
                let mut sql = String::new();
                for _ in 0..1 + rng.below(8) {
                    sql += &sql_line(rng);
                }
                let j = files
                    .iter()
                    .position(|(n, _)| n == "survey.sql")
                    .unwrap_or(i);
                files[j].1.extend(sql.into_bytes());
                "random rows added".into()
            }
            9 => {
                let j = files.iter().position(|(n, _)| n == "manifest").unwrap_or(i);
                files[j].1 = format!(
                    "{}\n{}\n",
                    rng.pick(&["6.4.10 604100", "", "x", "1 2 3"]),
                    rng.pick(&[
                        "-5",
                        "0",
                        "99999999999999999999",
                        "abc",
                        "",
                        "9223372036854775807",
                        "61"
                    ])
                )
                .into_bytes();
                "manifest replaced".into()
            }
            _ => {
                files[i].1.clear();
                format!("{name} empty")
            }
        });
    }
    done
}

fn check_archive(files: &[(String, Vec<u8>)], deep: bool) {
    match read_archive(files) {
        Ok(a) => {
            check_survey(&a.survey, deep, None);
            if !strict() {
                return;
            }
            assert!(
                a.bearing_shift.is_finite(),
                "bearing shift {}",
                a.bearing_shift
            );
            for p in &a.plots {
                assert!(
                    p.azimuth.is_finite() && p.clino.is_finite() && finite_or_missing(p.intercept),
                    "plot {}: facing {} {} {:?}",
                    p.name,
                    p.azimuth,
                    p.clino,
                    p.intercept
                );
                if let Some(k) = &p.sketch {
                    check_sketch(k);
                }
            }
        }
        Err(e) => assert!(!e.is_empty(), "a refusal without a sentence"),
    }
}

fn damaged_topodroid_archives(strict: bool) {
    set_strict(strict);
    let mut rng = Rng::new(6);
    let (mut refused, mut read_ok) = (0, 0);
    for case in 0..800 {
        let mut files = archive_files(&mut rng);
        let done = damage_archive(&mut rng, &mut files);
        let deep = rng.chance(4);
        if let Err(msg) = run(|| check_archive(&files, deep)) {
            // shrink each member in turn, the rest held as they are
            let mut small = files.clone();
            for k in 0..small.len() {
                let fails = |b: &[u8]| {
                    let mut t = small.clone();
                    t[k].1 = b.to_vec();
                    run(|| check_archive(&t, deep)).is_err()
                };
                let b = shrink(&small[k].1, &fails);
                small[k].1 = b;
            }
            let members: Vec<String> = small
                .iter()
                .map(|(n, b)| format!("{n:?}: {}", shown(b)))
                .collect();
            panic!(
                "damaged_topodroid_archives: case {case} (FUZZ_SEED={}) {}\n  {msg}\n  smallest failing members:\n    {}",
                seed(),
                done.join("; "),
                members.join("\n    ")
            );
        }
        if read_archive(&files).is_ok() {
            read_ok += 1;
        } else {
            refused += 1;
        }
    }
    assert!(
        read_ok > 0 && refused > 0,
        "{read_ok} read, {refused} refused"
    );
}

fn damaged_topodroid_drawings(strict: bool) {
    set_strict(strict);
    let mut rng = Rng::new(7);
    for case in 0..800 {
        let mut b = tdr(*rng.pick(&VERSIONS));
        let what = match rng.below(4) {
            0 => {
                b.truncate(rng.below(b.len() + 1));
                "truncated"
            }
            1 => {
                for _ in 0..1 + rng.below(6) {
                    let at = rng.below(b.len());
                    b[at] = rng.next() as u8;
                }
                "bytes overwritten"
            }
            2 => {
                let at = rng.below(b.len() - 4);
                let n: i32 = *rng.pick(&[i32::MAX, i32::MIN, -1, 0x7fff, 1 << 24]);
                b[at..at + 4].copy_from_slice(&n.to_be_bytes());
                "a big number written in"
            }
            _ => {
                // floats that are not numbers
                let at = rng.below(b.len() - 4);
                let x: f32 =
                    *rng.pick(&[f32::NAN, f32::INFINITY, f32::NEG_INFINITY, f32::MAX, -0.0]);
                b[at..at + 4].copy_from_slice(&x.to_be_bytes());
                "a float made NaN or infinite"
            }
        };
        let projection = *rng.pick(&["plan", "extended", "elevation", "none"]);
        let go = |b: &[u8]| {
            let k = read_tdr(b, "1p", projection);
            check_sketch(&k);
        };
        if let Err(msg) = run(|| go(&b)) {
            let small = shrink(&b, &|x| run(|| go(x)).is_err());
            panic!(
                "damaged_topodroid_drawings: case {case} (FUZZ_SEED={}) {what} ({projection})\n  {msg}\n  smallest failing .tdr ({} bytes): {:?}",
                seed(),
                small.len(),
                small
            );
        }
    }
}

// ---- the tests: never a panic, and Import's next step takes what was read

#[test]
fn damaged_survey_files_never_panic() {
    damaged_survey_files(false, false);
}

#[test]
fn junk_numbers_anywhere_never_panic() {
    junk_numbers_anywhere(false);
}

#[test]
fn random_survey_text_never_panics() {
    random_survey_text(false);
}

#[test]
fn huge_lines_never_panic() {
    huge_lines(false);
}

#[test]
fn damaged_sketches_never_panic() {
    damaged_sketches(false);
}

#[test]
fn damaged_topodroid_archives_never_panic() {
    damaged_topodroid_archives(false);
}

#[test]
fn damaged_topodroid_drawings_never_panic() {
    damaged_topodroid_drawings(false);
}

// ---- bugs this fuzzer found, waiting for a fix (the source is left as it is): each has its smallest input, and the
// fuzz cases that find it

#[test]
#[ignore = "bug: a Compass .mak statement starting with a non-ASCII character panics (MakOptions::read, st[1..])"]
fn a_compass_project_with_a_byte_order_mark_is_read() {
    for text in ["\u{feff}#CAVE.DAT;\n", "é", "\u{fffd}"] {
        let out = run(|| {
            let _ = read_any("cave.mak", text, &|_| None);
        });
        assert!(out.is_ok(), "{text:?} as cave.mak: {}", out.unwrap_err());
    }
}

#[test]
#[ignore = "bug: a Compass .mak statement starting with a non-ASCII character panics (MakOptions::read, st[1..])"]
fn damaged_survey_files_read_as_a_compass_project_never_panic() {
    damaged_survey_files(false, true);
}

#[test]
#[ignore = "bug: the survey readers keep infinite numbers (Infinity, 1e309); the document drops them silently"]
fn every_reader_turns_infinity_into_a_finite_number_or_none() {
    let cases = [
        (
            "cave.dat",
            "SURVEY NAME: A\nDECLINATION: 0\n\nA1 A2 10 0 0 Infinity 1 1 1\n",
        ),
        (
            "cave.dat",
            "SURVEY NAME: A\nDECLINATION: 0\n\nA1 A2 1e309 0 0 1 1 1 1\n",
        ),
        ("cave.srv", "#Units Meters\nA1 A2 1e309 0 0\n"),
        ("cave.srv", "#Fix A1 1e309 0 0\nA1 A2 1 0 0\n"),
        (
            "cave.svx",
            "*data normal from to tape compass clino\nA1 A2 1e309 0 0\n",
        ),
        (
            "cave.svx",
            "*fix A1 1e309 0 0\n*data normal from to tape compass clino\nA1 A2 1 0 0\n",
        ),
        (
            "cave.th",
            "centreline\ndata normal from to length compass clino\nA1 A2 1e309 0 0\nendcentreline\n",
        ),
        (
            "cave.csv",
            "from,to,distance,azimuth,inclination,left\nA1,A2,1,0,0,Infinity\n",
        ),
        (
            "cave.csv",
            "#declination:Infinity\nfrom,to,distance,azimuth,inclination\nA1,A2,1,0,0\n",
        ),
    ];
    let mut bad = Vec::new();
    for (name, text) in cases {
        let (_, s) = read_any(name, text, &|_| None).unwrap();
        let p = survey_problems(&s);
        if !p.is_empty() {
            bad.push(format!("{name} {text:?}: {}", p.join("; ")));
        }
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

#[test]
#[ignore = "bug: the survey readers keep infinite numbers (Infinity, 1e309); the document drops them silently"]
fn damaged_survey_files_finite() {
    damaged_survey_files(true, false);
}

#[test]
#[ignore = "bug: the survey readers keep infinite numbers (Infinity, 1e309); the document drops them silently"]
fn junk_numbers_anywhere_finite() {
    junk_numbers_anywhere(true);
}

#[test]
#[ignore = "bug: the survey readers keep infinite numbers (Infinity, 1e309); the document drops them silently"]
fn random_survey_text_finite() {
    random_survey_text(true);
}

#[test]
fn huge_lines_finite() {
    huge_lines(true);
}

#[test]
#[ignore = "bug: the .th2 reader keeps a scrap scale that overflows to NaN or infinity (-scale [0 0 1 0 0 0 0 1e308])"]
fn a_sketch_scale_that_overflows_is_refused_or_finite() {
    let k = th2::parse(
        "scrap s1 -projection plan -scale [0 0 1 0 0 0 0 1e308 m]\npoint 0 0 station -name A1\nendscrap\n",
    );
    let bad = sketch_problems(&k);
    assert!(bad.is_empty(), "{}", bad.join("; "));
}

#[test]
#[ignore = "bug: the .th2 reader keeps a scrap scale that overflows to NaN or infinity (-scale [0 0 1 0 0 0 0 1e308])"]
fn damaged_sketches_finite() {
    damaged_sketches(true);
}

#[test]
#[ignore = "bug: the TopoDroid .tdr reader keeps NaN and infinite floats as sketch coordinates"]
fn a_drawing_with_nan_coordinates_is_refused_or_finite() {
    // TopoDroid 6.4's drawing with its first station name's x a NaN
    let mut b = tdr(604100);
    let at = b.windows(3).rposition(|w| w == [0, 1, b'0']).unwrap() - 8;
    b[at..at + 4].copy_from_slice(&f32::NAN.to_be_bytes());
    let bad = sketch_problems(&read_tdr(&b, "1p", "plan"));
    assert!(bad.is_empty(), "{}", bad.join("; "));
}

#[test]
#[ignore = "bug: the TopoDroid .tdr reader keeps NaN and infinite floats as sketch coordinates"]
fn damaged_topodroid_archives_finite() {
    damaged_topodroid_archives(true);
}

#[test]
#[ignore = "bug: the TopoDroid .tdr reader keeps NaN and infinite floats as sketch coordinates"]
fn damaged_topodroid_drawings_finite() {
    damaged_topodroid_drawings(true);
}
