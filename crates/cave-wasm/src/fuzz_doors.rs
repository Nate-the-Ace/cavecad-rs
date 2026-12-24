//! F3 of the fuzz suite (docs/superpowers/specs/2026-12-24-fuzz-suite-design.md): the engine's doors, called natively in
//! random sequences on Pitfall Cave and Plumbline Pit with errant arguments (unknown, garbage and deleted ids, junk JSON,
//! NaN/inf/-0/huge numbers, empty, huge and odd unicode strings) and cancelled input (a group begun and never ended, undo
//! in the middle of an edit, the thing being edited deleted and then edited, another cave opened mid-sequence).
//! Whatever is done, no door panics, a door that refuses says `error: …`, and afterwards the scene, the palette and the
//! sheet list still answer with JSON. Here rather than in `tests/` because the style and sheet doors live in private
//! modules. Seeded from `FUZZ_SEED`; a failure prints the seed, the run and the doors called, so it can be replayed.

use crate::layers::*;
use crate::sheets::*;
use crate::style::*;
use crate::*;
use serde_json::Value;
use std::panic::{AssertUnwindSafe, catch_unwind};

const PITFALL: &str = include_str!("../../cave-survey/tests/golden/PitfallCave.json");
const PLUMBLINE: &str = include_str!("../../cave-survey/tests/golden/PlumblinePit.json");

struct Rng(u64);
impl Rng {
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
    /// True one time in `n`.
    fn one_in(&mut self, n: usize) -> bool {
        self.below(n) == 0
    }
    fn pick<T: Clone>(&mut self, from: &[T]) -> T {
        from[self.below(from.len())].clone()
    }
}

fn seed() -> u64 {
    std::env::var("FUZZ_SEED")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(7)
}

fn panic_text(e: &(dyn std::any::Any + Send)) -> String {
    e.downcast_ref::<&str>()
        .map(|s| s.to_string())
        .or_else(|| e.downcast_ref::<String>().cloned())
        .unwrap_or_else(|| "(not a string)".into())
}

fn short(s: &str) -> String {
    if s.chars().count() > 160 {
        format!(
            "{}… ({} chars)",
            s.chars().take(160).collect::<String>(),
            s.chars().count()
        )
    } else {
        s.to_string()
    }
}

/// A cave with its sample section sketches (or not), as `open_demo` takes it.
fn cave_json(text: &str, samples: bool) -> String {
    let mut v: Value = serde_json::from_str(text).unwrap();
    v["sampleSections"] = Value::Bool(samples);
    v.to_string()
}

/// The ids the doors can be given: what the open cave has now, and what it (or another cave) had once.
#[derive(Default)]
struct Pools {
    lines: Vec<String>,
    stations: Vec<String>,
    shots: Vec<String>,
    trips: Vec<String>,
    sheets: Vec<String>,
    frames: Vec<(String, String)>,
    runs: Vec<String>,
    kinds: Vec<String>,
    dead: Vec<String>,
}

const SCOPES: &[&str] = &[
    "map", "profile", "section", "notebook", "stations", "sheets", "settings", "scans", "layers",
    "cave", "", "junk", "🦇", "MAP",
];

const PRESET_NAMES: &[&str] = &[
    "Classic ink",
    "Field sketch",
    "Blueprint",
    "Print B&W",
    "",
    "No such preset",
];

struct Fuzz {
    rng: Rng,
    /// `FUZZ_SEED` (or the default), to replay with.
    seed: u64,
    started: std::time::Instant,
    slowest: (std::time::Duration, String),
    refused: usize,
    run: usize,
    log: Vec<String>,
    pools: Pools,
    calls: std::collections::BTreeMap<&'static str, usize>,
}

impl Fuzz {
    /// `salt` tells the tests apart, so each has its own sequence from the one seed.
    fn new(seed: u64, salt: u64) -> Self {
        Fuzz {
            rng: Rng(seed.wrapping_mul(1_000_003).wrapping_add(salt)),
            seed,
            started: std::time::Instant::now(),
            slowest: Default::default(),
            refused: 0,
            run: 0,
            log: Vec::new(),
            pools: Pools::default(),
            calls: Default::default(),
        }
    }

    fn fail(&self, what: &str) -> ! {
        panic!(
            "FUZZ_SEED={} run {}: {what}\ndoors called this run:\n  {}",
            self.seed,
            self.run,
            self.log.join("\n  ")
        );
    }

    /// Calls one door: it must not panic, and a refusal must read `error: …`.
    fn door(&mut self, name: &'static str, args: String, f: impl FnOnce() -> String) -> String {
        *self.calls.entry(name).or_default() += 1;
        self.log.push(format!("{name}({})", short(&args)));
        let t = std::time::Instant::now();
        let out = match catch_unwind(AssertUnwindSafe(f)) {
            Ok(out) => out,
            Err(e) => self.fail(&format!("{name} panicked: {}", panic_text(&*e))),
        };
        let took = t.elapsed();
        if took > self.slowest.0 {
            self.slowest = (took, format!("{name}({})", short(&args)));
        }
        if out.to_lowercase().starts_with("error") && !out.starts_with("error: ") {
            self.fail(&format!(
                "{name} refused without `error: `: {}",
                short(&out)
            ));
        }
        if out.starts_with("error: ") {
            self.refused += 1;
        }
        out
    }

    /// After every step: the scene, palette and sheet list still answer with JSON; the id pools follow the cave.
    fn check_and_refresh(&mut self) {
        // the unadjusted scene costs as much as the adjusted one; it is read every fourth step
        let raw = self.rng.one_in(4);
        let got = catch_unwind(|| {
            let scene_adj = scene(true, "{}");
            let scene_raw = if raw { scene(false, "{}") } else { "{}".into() };
            (
                scene_adj,
                scene_raw,
                palette(),
                sheets_list(),
                map_lines(true, ""),
                profile_runs(true),
            )
        });
        let (scene_adj, scene_raw, pal, sheets, lines, runs) = match got {
            Ok(x) => x,
            Err(e) => self.fail(&format!(
                "a reader panicked after the step: {}",
                panic_text(&*e)
            )),
        };
        let parse = |what: &str, s: &str| -> Value {
            serde_json::from_str(s)
                .unwrap_or_else(|e| self.fail(&format!("{what} is not JSON ({e}): {}", short(s))))
        };
        let scene_v = parse("scene", &scene_adj);
        parse("scene (unadjusted)", &scene_raw);
        let pal_v = parse("palette", &pal);
        let sheets_v = parse("sheets_list", &sheets);
        let lines_v = parse("map_lines", &lines);
        let runs_v = parse("profile_runs", &runs);

        let strings = |v: &Value, field: &str| -> Vec<String> {
            v.as_array()
                .map(|a| {
                    a.iter()
                        .filter_map(|x| x[field].as_str().map(String::from))
                        .collect()
                })
                .unwrap_or_default()
        };
        let mut next = Pools {
            lines: strings(&lines_v, "id"),
            stations: strings(&scene_v["stations"], "id"),
            shots: strings(&scene_v["legs"], "shot"),
            trips: strings(&scene_v["trips"], "id"),
            sheets: strings(&sheets_v, "id"),
            frames: Vec::new(),
            runs: strings(&runs_v, "key"),
            kinds: strings(&pal_v, "key"),
            dead: std::mem::take(&mut self.pools.dead),
        };
        if let Some(splays) = scene_v["splay_shots"].as_array() {
            next.shots.extend(
                splays
                    .iter()
                    .take(10)
                    .filter_map(|s| s.as_str().map(String::from)),
            );
        }
        for s in sheets_v.as_array().into_iter().flatten() {
            let sheet = s["id"].as_str().unwrap_or_default();
            for f in s["frames"].as_array().into_iter().flatten() {
                next.frames.push((
                    sheet.to_string(),
                    f["id"].as_str().unwrap_or_default().to_string(),
                ));
            }
        }
        // whatever went away is kept to be used again, as an id of a deleted thing
        let old = std::mem::take(&mut self.pools);
        for (was, now) in [
            (old.lines, &next.lines),
            (old.stations, &next.stations),
            (old.shots, &next.shots),
            (old.trips, &next.trips),
            (old.sheets, &next.sheets),
        ] {
            for id in was {
                if !now.contains(&id) && !next.dead.contains(&id) {
                    next.dead.push(id);
                }
            }
        }
        if next.dead.len() > 300 {
            next.dead.drain(..100);
        }
        if next.kinds.is_empty() {
            next.kinds.push("wall".into());
        }
        self.pools = next;
    }

    // ---- arguments

    fn junk_text(&mut self) -> String {
        match self.rng.below(12) {
            0 => String::new(),
            1 => "x".repeat(100_000),
            2 => "Höhle 洞窟 🦇 \u{202e}rtl\u{200b}\u{0}".into(),
            3 => "\n\t \r".into(),
            4 => "{\"a\":".into(),
            5 => "error: not really".into(),
            6 => "null".into(),
            7 => "-0".into(),
            8 => "NaN".into(),
            9 => "e\u{301}\u{fe0f}".repeat(500),
            10 => "../../etc/passwd".into(),
            _ => "\u{feff}".into(),
        }
    }

    fn text(&mut self) -> String {
        if self.rng.one_in(3) {
            self.junk_text()
        } else {
            format!("note {}", self.rng.below(1000))
        }
    }

    fn junk_id(&mut self) -> String {
        match self.rng.below(9) {
            0..=2 if !self.pools.dead.is_empty() => {
                let dead = self.pools.dead.clone();
                self.rng.pick(&dead)
            }
            3 => {
                // well formed, but nothing has it
                const ALPHA: &[u8] = b"0123456789ABCDEFGHJKMNPQRSTVWXYZ";
                (0..26).map(|_| ALPHA[self.rng.below(32)] as char).collect()
            }
            4 => "sheet-999".into(),
            5 => "main".into(),
            6 => "-1".into(),
            _ => self.junk_text(),
        }
    }

    fn id_from(&mut self, pool: &[String]) -> String {
        if pool.is_empty() || self.rng.one_in(4) {
            self.junk_id()
        } else {
            self.rng.pick(pool)
        }
    }
    fn line(&mut self) -> String {
        let p = self.pools.lines.clone();
        self.id_from(&p)
    }
    fn station(&mut self) -> String {
        let p = self.pools.stations.clone();
        self.id_from(&p)
    }
    fn shot(&mut self) -> String {
        let p = self.pools.shots.clone();
        self.id_from(&p)
    }
    fn trip(&mut self) -> String {
        let p = self.pools.trips.clone();
        self.id_from(&p)
    }
    fn sheet(&mut self) -> String {
        let p = self.pools.sheets.clone();
        self.id_from(&p)
    }
    fn run_key(&mut self) -> String {
        let p = self.pools.runs.clone();
        self.id_from(&p)
    }
    fn kind(&mut self) -> String {
        if self.rng.one_in(5) {
            self.junk_text()
        } else {
            let p = self.pools.kinds.clone();
            self.rng.pick(&p)
        }
    }
    fn frame(&mut self) -> (String, String) {
        if self.pools.frames.is_empty() || self.rng.one_in(4) {
            (self.sheet(), self.junk_id())
        } else {
            let p = self.pools.frames.clone();
            self.rng.pick(&p)
        }
    }
    fn scope(&mut self) -> String {
        self.rng.pick(SCOPES).to_string()
    }

    fn num(&mut self) -> f64 {
        match self.rng.below(12) {
            0 => f64::NAN,
            1 => f64::INFINITY,
            2 => f64::NEG_INFINITY,
            3 => -0.0,
            4 => 1e308,
            5 => -1e308,
            6 => 5e-324,
            7 => 0.0,
            _ => (self.rng.below(2000) as f64 - 1000.0) / 7.0,
        }
    }

    /// A number as a person might type it.
    fn num_text(&mut self) -> String {
        match self.rng.below(8) {
            0 => "NaN".into(),
            1 => "inf".into(),
            2 => "1e309".into(),
            3 => String::new(),
            4 => "abc".into(),
            5 => "-0".into(),
            _ => format!("{}", self.num()),
        }
    }

    /// A number for JSON: JSON has no NaN or infinity, so the edges are huge and tiny ones (and some that overflow).
    fn json_num(&mut self) -> String {
        match self.rng.below(8) {
            0 => "1e308".into(),
            1 => "-1e308".into(),
            2 => "1e400".into(),
            3 => "-0.0".into(),
            4 => "5e-324".into(),
            _ => format!("{}", (self.rng.below(2000) as f64 - 1000.0) / 7.0),
        }
    }

    fn points(&mut self) -> String {
        match self.rng.below(10) {
            0 => self.junk_json(),
            1 => "[]".into(),
            2 => "[[1]]".into(),
            3 => "[[1,2,3]]".into(),
            4 => {
                let n = 2000;
                let pts: Vec<String> = (0..n).map(|i| format!("[{i},{}]", i % 7)).collect();
                format!("[{}]", pts.join(","))
            }
            _ => {
                let n = self.rng.below(8);
                let pts: Vec<String> = (0..n)
                    .map(|_| {
                        if self.rng.one_in(6) {
                            format!("[{},{}]", self.json_num(), self.json_num())
                        } else {
                            format!(
                                "[{},{}]",
                                self.rng.below(200) as f64 - 100.0,
                                self.rng.below(300) as f64 - 250.0
                            )
                        }
                    })
                    .collect();
                format!("[{}]", pts.join(","))
            }
        }
    }

    fn widths(&mut self) -> String {
        match self.rng.below(5) {
            0 | 1 => String::new(),
            2 => "[1,2,3]".into(),
            3 => format!("[{},{}]", self.json_num(), self.json_num()),
            _ => self.junk_json(),
        }
    }

    fn junk_json(&mut self) -> String {
        match self.rng.below(12) {
            0 => String::new(),
            1 => "{".into(),
            2 => "null".into(),
            3 => "[]".into(),
            4 => "{}".into(),
            5 => "1".into(),
            6 => "\"x\"".into(),
            7 => "{\"name\":null,\"paper\":7,\"turned\":\"yes\"}".into(),
            8 => format!("[{}]", "[".repeat(200)),
            9 => format!("{{\"a\":\"{}\"}}", "y".repeat(100_000)),
            10 => "{\"frames\":[{}],\"id\":\"\"}".into(),
            _ => format!("{{\"unknown\":{},\"🦇\":[true,null]}}", self.json_num()),
        }
    }

    fn maybe_junk_json(&mut self, good: String) -> String {
        if self.rng.one_in(4) {
            self.junk_json()
        } else {
            good
        }
    }

    // ---- one step

    fn open(&mut self, plumbline: bool) {
        // the sample section sketches make opening Pitfall Cave several times slower, so only now and then
        let samples = self.rng.one_in(6);
        let json = cave_json(if plumbline { PLUMBLINE } else { PITFALL }, samples);
        let name = if plumbline {
            "Plumbline Pit"
        } else {
            "Pitfall Cave"
        };
        self.door("open_demo", format!("{name}, samples {samples}"), || {
            open_demo(&json)
        });
    }

    /// One random door with random (often junk) arguments.
    fn step(&mut self) {
        let r = &mut self.rng;
        let adj = r.one_in(2);
        let b = r.one_in(2);
        match self.rng.below(78) {
            0 => {
                let plumb = self.rng.one_in(2);
                if self.rng.one_in(3) {
                    let j = self.junk_json();
                    self.door("open_demo", short(&j), || open_demo(&j));
                } else {
                    self.open(plumb);
                }
            }
            1 => {
                let (n, t, u) = (
                    self.text(),
                    self.text(),
                    self.rng.pick(&["m", "ft", "", "🦇"]),
                );
                self.door("new_cave", format!("{n:?}, {t:?}, {u:?}"), || {
                    new_cave(&n, &t, u)
                });
            }
            2 => {
                let f = self.maybe_junk_json("{\"hidden\":[\"wall\"]}".into());
                self.door("scene", format!("{adj}, {f:?}"), || scene(adj, &f));
            }
            3 => {
                self.door("map_lines", format!("{adj}"), || map_lines(adj, ""));
            }
            4..=7 => {
                let (k, p, w, t, s) = (
                    self.kind(),
                    self.points(),
                    self.widths(),
                    self.text(),
                    self.text(),
                );
                self.door(
                    "add_map_line",
                    format!("{k:?}, {p:?}, {w:?}, {b}, {adj}, {t:?}, {s:?}"),
                    || add_map_line(&k, &p, &w, b, adj, &t, &s),
                );
            }
            8 | 9 => {
                let (id, p, w) = (self.line(), self.points(), self.widths());
                self.door("edit_line", format!("{id}, {p:?}, {w:?}, {adj}"), || {
                    edit_line(&id, &p, &w, adj)
                });
            }
            10 => {
                let (id, p, t) = (self.line(), self.points(), self.text());
                self.door("edit_line_text", format!("{id}, {p:?}, {t:?}"), || {
                    edit_line_text(&id, &p, &t, adj)
                });
            }
            11 | 12 => {
                let id = self.line();
                self.door("delete_line", id.clone(), || delete_line(&id));
            }
            13 => {
                let (id, k) = (self.line(), self.kind());
                self.door("set_line_kind", format!("{id}, {k:?}"), || {
                    set_line_kind(&id, &k)
                });
            }
            14 => {
                let (id, s) = (self.line(), self.text());
                self.door("set_line_style", format!("{id}, {s:?}"), || {
                    set_line_style(&id, &s)
                });
            }
            15 => {
                let (id, t) = (self.line(), self.text());
                self.door("set_line_text", format!("{id}, {t:?}"), || {
                    set_line_text(&id, &t)
                });
            }
            16 => {
                let (id, t) = (self.line(), self.text());
                self.door("set_line_note", format!("{id}, {t:?}"), || {
                    set_line_note(&id, &t)
                });
            }
            17 => {
                let id = self.line();
                self.door("set_line_closed", format!("{id}, {b}"), || {
                    set_line_closed(&id, b)
                });
            }
            18 => {
                let id = self.line();
                self.door("set_line_flip", format!("{id}, {b}"), || {
                    set_line_flip(&id, b)
                });
            }
            19 => {
                let id = self.line();
                let f = self
                    .rng
                    .pick(&["", "1", "0101", "abc", "1111111111111111111111"]);
                self.door("set_line_straight", format!("{id}, {f:?}"), || {
                    set_line_straight(&id, f)
                });
            }
            20 => {
                let (sc, id, v) = (
                    self.rng.pick(&["sheets", "map", ""]),
                    self.line(),
                    self.num_text(),
                );
                let part = self.rng.pick(&[
                    "color", "weight", "opacity", "linetype", "taper", "junk", "",
                ]);
                self.door(
                    "set_line_look_in",
                    format!("{sc}, {id}, {part}, {v:?}"),
                    || set_line_look_in(sc, &id, part, &v),
                );
            }
            21 => {
                let id = self.line();
                self.door("line_info", id.clone(), || line_info(&id));
            }
            22 => {
                let (from, to) = (self.line(), self.line());
                let to = self.maybe_junk_json(format!("[\"{to}\"]"));
                self.door("copy_item_look", format!("{from}, {to:?}"), || {
                    copy_item_look(&from, &to)
                });
            }
            23 => {
                let id = self.line();
                self.door("item_look_to_layer", id.clone(), || item_look_to_layer(&id));
            }
            24 | 25 => {
                let (t, f, to) = (self.trip(), self.station(), self.text());
                let f = if self.rng.one_in(2) { self.text() } else { f };
                self.door(
                    "notebook_add_shot",
                    format!("{t}, {f:?}, {to:?}, {b}"),
                    || notebook_add_shot(&t, &f, &to, b),
                );
            }
            26 => {
                let s = self.shot();
                self.door("notebook_remove_shot", s.clone(), || {
                    notebook_remove_shot(&s)
                });
            }
            27 | 28 => {
                let s = self.shot();
                let w = self
                    .rng
                    .pick(&["distance", "az_fs", "az_bs", "inc_fs", "inc_bs", "junk"]);
                let v = self.num_text();
                self.door("notebook_set_reading", format!("{s}, {w}, {v:?}"), || {
                    notebook_set_reading(&s, w, &v)
                });
            }
            29 => {
                let (s, n) = (self.station(), self.text());
                self.door("notebook_rename_station", format!("{s}, {n:?}"), || {
                    notebook_rename_station(&s, &n)
                });
            }
            30 => {
                let (s, t) = (self.station(), self.text());
                let s = if self.rng.one_in(2) { self.shot() } else { s };
                self.door("notebook_set_note", format!("{s}, {t:?}"), || {
                    notebook_set_note(&s, &t)
                });
            }
            31 => {
                let (t, v) = (self.trip(), self.text());
                let f = self
                    .rng
                    .pick(&["name", "date", "team", "instruments", "junk", ""]);
                self.door(
                    "notebook_set_trip_field",
                    format!("{t}, {f}, {v:?}"),
                    || notebook_set_trip_field(&t, f, &v),
                );
            }
            32 => {
                let (t, d) = (self.trip(), self.num());
                self.door("notebook_set_declination", format!("{t}, {d}"), || {
                    notebook_set_declination(&t, d)
                });
            }
            33 => {
                let n = self.text();
                self.door("notebook_new_trip", format!("{n:?}"), || {
                    notebook_new_trip(&n)
                });
            }
            34 => {
                let t = self.trip();
                self.door("notebook_remove_trip", t.clone(), || {
                    notebook_remove_trip(&t)
                });
            }
            35 => {
                let t = self.trip();
                self.door("notebook_page", t.clone(), || notebook_page(&t));
            }
            36 => {
                let s = self.shot();
                let good = format!(
                    "{{\"distance\":{},\"azimuth\":{},\"inclination\":{},\"exclude_from_plot\":{b}}}",
                    self.json_num(),
                    self.json_num(),
                    self.json_num()
                );
                let e = self.maybe_junk_json(good);
                self.door("set_shot", format!("{s}, {e:?}"), || set_shot(&s, &e));
            }
            37 => {
                let (s, n) = (self.station(), self.text());
                self.door("rename_station", format!("{s}, {n:?}"), || {
                    rename_station(&s, &n)
                });
            }
            38 => {
                let (s, t) = (self.station(), self.text());
                self.door("set_station_note", format!("{s}, {t:?}"), || {
                    set_station_note(&s, &t)
                });
            }
            39 => {
                let s = self.station();
                self.door("set_station_benchmark", format!("{s}, {b}"), || {
                    set_station_benchmark(&s, b)
                });
            }
            40 => {
                let s = self.station();
                let st = self.rng.pick(&["lead", "done", "push", "", "junk"]);
                self.door("set_station_status", format!("{s}, {st}"), || {
                    set_station_status(&s, st)
                });
            }
            41 => {
                let s = self.station();
                let good = format!(
                    "{{\"left\":{},\"right\":{},\"up\":{},\"down\":{}}}",
                    self.json_num(),
                    self.json_num(),
                    self.json_num(),
                    self.json_num()
                );
                let w = self.maybe_junk_json(good);
                self.door("set_station_walls", format!("{s}, {w:?}"), || {
                    set_station_walls(&s, &w)
                });
            }
            42 => {
                let s = self.station();
                self.door("station_detail", format!("{s}, {adj}"), || {
                    station_detail(&s, adj)
                });
            }
            43 => {
                let s = self.shot();
                self.door("shot_detail", s.clone(), || shot_detail(&s));
            }
            44 | 45 => {
                let n = self.text();
                let p = self
                    .rng
                    .pick(&["ANSI B -- 17 x 11", "Letter", "", "junk paper"]);
                let (cx, cy, fpi) = (self.num(), self.num(), self.num());
                self.door(
                    "sheet_new",
                    format!("{n:?}, {p}, {b}, {cx}, {cy}, {fpi}"),
                    || sheet_new(&n, p, b, cx, cy, fpi),
                );
            }
            46 => {
                let s = self.sheet();
                let good = serde_json::json!({"name": self.text(), "paper": "Letter", "turned": b})
                    .to_string();
                let e = self.maybe_junk_json(good);
                self.door("sheet_set", format!("{s}, {e:?}"), || sheet_set(&s, &e));
            }
            47 | 48 if self.rng.one_in(3) => {
                // viewframe layer overrides: VP Show and looks, trips, and the sheet-wide helpers
                let (s, f) = self.frame();
                let (l, t) = (self.junk_id(), self.junk_id());
                let good = format!(
                    "{{\"layers\":{{{l:?}:{{\"show\":{b},\"color\":\"#a0b0c0\",\"weight\":{},\"opacity\":{}}}}},\"trips\":{{{t:?}:{b}}}}}",
                    self.json_num(),
                    self.json_num(),
                );
                let e = self.maybe_junk_json(good);
                let list = self.maybe_junk_json(format!("[{l:?}]"));
                match self.rng.below(3) {
                    0 => self.door("sheet_set_frame", format!("{s}, {f}, {e:?}"), || {
                        sheet_set_frame(&s, &f, &e)
                    }),
                    1 => self.door("sheet_hide_except", format!("{s}, {f}, {list:?}"), || {
                        sheet_hide_except(&s, &f, &list)
                    }),
                    _ => {
                        let f = if b { String::new() } else { f };
                        self.door(
                            "sheet_remove_overrides",
                            format!("{s}, {f}, {list:?}"),
                            || sheet_remove_overrides(&s, &f, &list),
                        )
                    }
                };
            }
            47 | 48 => {
                let (s, f) = self.frame();
                let run = self.run_key();
                let good = format!(
                    "{{\"feet_per_inch\":{},\"twist\":{},\"locked\":{b},\"label\":{},\"hidden\":[\"wall\"]{}}}",
                    self.json_num(),
                    self.json_num(),
                    serde_json::to_string(&self.text()).unwrap(),
                    if self.rng.one_in(3) {
                        format!(",\"run\":{}", serde_json::to_string(&run).unwrap())
                    } else {
                        String::new()
                    }
                );
                let e = self.maybe_junk_json(good);
                self.door("sheet_set_frame", format!("{s}, {f}, {e:?}"), || {
                    sheet_set_frame(&s, &f, &e)
                });
            }
            49 => {
                let (s, run) = (self.sheet(), self.run_key());
                let run = if self.rng.one_in(3) {
                    String::new()
                } else {
                    run
                };
                self.door("sheet_add_profile", format!("{s}, {run:?}"), || {
                    sheet_add_profile(&s, &run)
                });
            }
            50 => {
                let s = self.sheet();
                self.door("sheet_add_inset", s.clone(), || sheet_add_inset(&s));
            }
            51 => {
                let s = self.sheet();
                let k = self
                    .rng
                    .pick(&["title", "bar", "key", "legend", "north", "junk", ""]);
                self.door("sheet_set_piece", format!("{s}, {k}, {b}"), || {
                    sheet_set_piece(&s, k, b)
                });
            }
            52 | 53 => {
                let s = self.sheet();
                let n = self.rng.pick(&[-1, 0, 3, 1000, i32::MIN, i32::MAX]);
                self.door("sheet_render", format!("{s}, {n}"), || sheet_render(&s, n));
            }
            54 => {
                let s = self.sheet();
                self.door("sheet_remove", s.clone(), || sheet_remove(&s));
            }
            55 => {
                let (s, t) = (self.sheet(), self.text());
                let f = self
                    .rng
                    .pick(&["caveName", "surveyors", "date", "junk", ""]);
                self.door("sheet_set_title", format!("{s}, {f}, {t:?}"), || {
                    sheet_set_title(&s, f, &t)
                });
            }
            56 => {
                // a stored sheet put back with junk in it
                let j = if self.rng.one_in(2) {
                    let mut v: Value = serde_json::from_str(&sheets_list()).unwrap_or(Value::Null);
                    if let Some(first) = v.get_mut(0) {
                        first["frames"][0]["rect"] = serde_json::json!([1e308, -1e308, 0, 0]);
                        first["frames"][0]["feet_per_inch"] = serde_json::json!(-5);
                        first["pieces"] =
                            serde_json::json!([{"kind": "🦇", "frame": "nope", "at": [1, 2]}]);
                        first["paper"] = serde_json::json!("no paper");
                        first.take().to_string()
                    } else {
                        self.junk_json()
                    }
                } else {
                    self.junk_json()
                };
                self.door("sheet_put", short(&j), || sheet_put(&j));
            }
            57 => {
                let (w, h, f) = (self.num(), self.num(), self.num());
                let n = self.text();
                let lines = self.maybe_junk_json("[]".into());
                let paper = self.rng.below(40);
                let legend = self.rng.below(256) as u8;
                self.door(
                    "sheet_plan",
                    format!("{w}, {h}, {paper}, {f}, {n:?}, {lines:?}, {legend}"),
                    || sheet_plan(w, h, paper, 1, f, &n, &lines, b, !b, b, !b, legend),
                );
            }
            58 | 59 => {
                let k = self.kind();
                let part = self.rng.pick(&[
                    "color",
                    "weight",
                    "opacity",
                    "linetype",
                    "mask",
                    "maskscale",
                    "font",
                    "italic",
                    "case",
                    "spacing",
                    "size",
                    "taper",
                    "junk",
                    "",
                ]);
                let v = match self.rng.below(3) {
                    0 => self.num_text(),
                    1 => self
                        .rng
                        .pick(&["#ff0000", "#zzz", "dashed", "serif", "upper", "1", ""])
                        .to_string(),
                    _ => self.junk_text(),
                };
                self.door("set_kind_look", format!("{k:?}, {part}, {v:?}"), || {
                    set_kind_look(&k, part, &v)
                });
            }
            60 => {
                let part = self.rng.pick(&[
                    "fill.mode",
                    "fill.color",
                    "fill.opacity",
                    "fill.edge",
                    "texture",
                    "overlap.gap",
                    "overlap.light",
                    "overlap.soft",
                    "ink.on",
                    "ink.wobble",
                    "ink.taper",
                    "junk",
                    "",
                ]);
                let v = if self.rng.one_in(2) {
                    self.num_text()
                } else {
                    self.junk_text()
                };
                self.door("set_sheet_look", format!("{part}, {v:?}"), || {
                    set_sheet_look(part, &v)
                });
            }
            61 => {
                let part = self.rng.pick(&["title", "north", "bar", "junk", ""]);
                let v = self
                    .rng
                    .pick(&["boxed", "banner", "rose", "dual", "minimal", "", "🦇"]);
                self.door("set_page_look", format!("{part}, {v}"), || {
                    set_page_look(part, v)
                });
            }
            62 => {
                let p = self.rng.pick(PRESET_NAMES);
                self.door("apply_preset", p.to_string(), || apply_preset(p));
            }
            63 => {
                let good = format!(
                    "{{\"base\":\"Blueprint\",\"paper\":\"#123\",\"parts\":[[\"wall\",\"weight\",{}],[\"🦇\",\"x\",\"y\"]]}}",
                    serde_json::to_string(&self.num_text()).unwrap()
                );
                let j = self.maybe_junk_json(good);
                self.door("apply_own_preset", short(&j), || apply_own_preset(&j));
            }
            64 => {
                let k = self.kind();
                self.door("clear_kind_look", format!("{k:?}"), || clear_kind_look(&k));
            }
            65 => {
                let c = self.rng.pick(&["#ffffff", "#000", "white", "", "#gggggg"]);
                self.door("set_paper", c.to_string(), || set_paper(c));
            }
            66 => {
                let ops = match self.rng.below(3) {
                    0 => self.junk_json(),
                    1 => "[{\"actor\":1,\"counter\":1,\"action\":\"junk\"}]".into(),
                    _ => sync_outbox(),
                };
                self.door("sync_apply", short(&ops), || sync_apply(&ops).to_string());
            }
            67 | 68 => {
                let s = self.scope();
                let n = 1 + self.rng.below(4);
                for _ in 0..n {
                    self.door("undo", s.clone(), || undo(&s).to_string());
                }
            }
            69 => {
                let s = self.scope();
                self.door("redo", s.clone(), || redo(&s).to_string());
            }
            70 => {
                if self.rng.one_in(2) {
                    self.door("begin_edit_group", String::new(), || {
                        begin_edit_group();
                        "ok".into()
                    });
                } else {
                    self.door("end_edit_group", String::new(), || {
                        end_edit_group();
                        "ok".into()
                    });
                }
            }
            72..=77 => self.layer_step(),
            _ => match self.rng.below(5) {
                0 => {
                    let (run, k, p, w) =
                        (self.run_key(), self.kind(), self.points(), self.widths());
                    self.door(
                        "add_profile_sketch",
                        format!("{run}, {k}, {p:?}, {w:?}"),
                        || add_profile_sketch(&run, &k, &p, &w, b, adj, "", ""),
                    );
                }
                1 => {
                    let (st, k, p, w) = (self.station(), self.kind(), self.points(), self.widths());
                    self.door(
                        "add_section_sketch",
                        format!("{st}, {k}, {p:?}, {w:?}"),
                        || add_section_sketch(&st, &k, &p, &w, b, adj, "", ""),
                    );
                }
                2 => {
                    let st = self.station();
                    let v = self.scope();
                    let (a, bb, c) = (self.num(), self.num(), self.num());
                    self.door(
                        "place_section",
                        format!("{st}, {v}, {a}, {bb}, {c}"),
                        || place_section(&st, &v, a, bb, c),
                    );
                }
                3 => {
                    let n = self.num();
                    self.door("set_drawing_scale", format!("{n}"), || set_drawing_scale(n));
                }
                _ => {
                    let (run, st) = (self.run_key(), self.station());
                    self.door("profile_band", run.clone(), || profile_band(&run, adj));
                    self.door("section_at", st.clone(), || section_at(adj, &st, b, "{}"));
                    let sc = self.scope();
                    self.door("edit_state", sc.clone(), || edit_state(&sc));
                }
            },
        }
    }

    /// Ids out of a layer reader's JSON array (`field` of each entry).
    fn ids_in(&mut self, json: &str, field: &str) -> Vec<String> {
        let v: Value = serde_json::from_str(json).unwrap_or_else(|e| {
            self.fail(&format!(
                "a layer reader is not JSON ({e}): {}",
                short(json)
            ))
        });
        v.as_array()
            .into_iter()
            .flatten()
            .filter_map(|x| x[field].as_str().map(String::from))
            .collect()
    }

    /// Ids as a JSON array for a door that takes a pick: some from `pool`, some junk, or junk JSON.
    fn pick_json(&mut self, pool: &[String]) -> String {
        if self.rng.one_in(5) {
            return self.junk_json();
        }
        let n = self.rng.below(4);
        let ids: Vec<String> = (0..n).map(|_| self.id_from(pool)).collect();
        serde_json::to_string(&ids).unwrap_or_default()
    }

    /// One random layer door (`layers.rs`) with ids the cave has now, deleted ones and junk.
    fn layer_step(&mut self) {
        let list = self.door("layers_list", String::new(), layers_list);
        let layers = if list.starts_with("error: ") {
            Vec::new()
        } else {
            self.ids_in(&list, "id")
        };
        let groups_json = self.door("layer_groups", String::new(), layer_groups);
        let groups = self.ids_in(&groups_json, "id");
        let states_json = self.door("layer_states", String::new(), layer_states);
        let states = self.ids_in(&states_json, "id");
        let on = self.rng.one_in(2);
        const PARTS: &[&str] = &[
            "show",
            "lock",
            "plot",
            "name",
            "note",
            "color",
            "weight",
            "linetype",
            "opacity",
            "mask",
            "maskscale",
            "font",
            "italic",
            "case",
            "spacing",
            "size",
            "taper",
            "",
            "junk",
            "SHOW",
        ];
        match self.rng.below(14) {
            0..=2 => {
                let (l, part) = (self.id_from(&layers), self.rng.pick(PARTS));
                let v = match self.rng.below(4) {
                    0 => self.rng.pick(&["1", "0", "on", "off", "maybe"]).to_string(),
                    1 => self.num_text(),
                    2 => self
                        .rng
                        .pick(&["#336699", "red", "dashed", "solid", "serif"])
                        .to_string(),
                    _ => self.text(),
                };
                self.door("layer_set", format!("{l}, {part:?}, {v:?}"), || {
                    layer_set(&l, part, &v)
                });
            }
            3 => {
                let mut pool = self.pools.lines.clone();
                pool.extend(self.pools.stations.iter().take(3).cloned());
                let (ids, n) = (self.pick_json(&pool), self.text());
                let made = self.door("layer_new_from", format!("{ids:?}, {n:?}"), || {
                    layer_new_from(&ids, &n)
                });
                if !made.starts_with("error: ") && self.rng.one_in(3) {
                    self.door("layer_delete", made.clone(), || layer_delete(&made));
                }
            }
            4 => {
                let pool = self.pools.lines.clone();
                let (ids, l, sc) = (self.pick_json(&pool), self.id_from(&layers), self.scope());
                self.door("layer_move", format!("{ids:?}, {l}, {sc:?}"), || {
                    layer_move(&ids, &l, &sc)
                });
            }
            5 => {
                let l = self.id_from(&layers);
                self.door("layer_delete", l.clone(), || layer_delete(&l));
            }
            6 => {
                let n = self.text();
                let parent = if self.rng.one_in(2) {
                    String::new()
                } else {
                    self.id_from(&groups)
                };
                self.door("layer_group_new", format!("{n:?}, {parent}"), || {
                    layer_group_new(&n, &parent)
                });
            }
            7 => {
                let (g, n) = (self.id_from(&groups), self.text());
                if self.rng.one_in(2) {
                    self.door("layer_group_rename", format!("{g}, {n:?}"), || {
                        layer_group_rename(&g, &n)
                    });
                } else {
                    self.door("layer_group_delete", g.clone(), || layer_group_delete(&g));
                }
            }
            8 => {
                let (l, g) = (self.id_from(&layers), self.id_from(&groups));
                self.door("layer_file", format!("{l}, {g}, {on}"), || {
                    layer_file(&l, &g, on)
                });
            }
            9 => {
                let n = self.text();
                self.door("layer_state_save", format!("{n:?}"), || {
                    layer_state_save(&n)
                });
            }
            10 => {
                let (st, n) = (self.id_from(&states), self.text());
                match self.rng.below(3) {
                    0 => self.door("layer_state_apply", st.clone(), || layer_state_apply(&st)),
                    1 => self.door("layer_state_delete", st.clone(), || layer_state_delete(&st)),
                    _ => self.door("layer_state_rename", format!("{st}, {n:?}"), || {
                        layer_state_rename(&st, &n)
                    }),
                };
            }
            11 => {
                if self.rng.one_in(4) {
                    let j = if self.rng.one_in(2) {
                        self.junk_json()
                    } else {
                        let t = self.trip();
                        serde_json::json!({"types": ["wall", self.text()], "trips": [t]})
                            .to_string()
                    };
                    self.door("layers_adopt", format!("{j:?}"), || layers_adopt(&j));
                } else if self.rng.one_in(3) {
                    self.door("layer_unisolate", String::new(), layer_unisolate);
                } else {
                    let ids = self.pick_json(&layers);
                    self.door("layer_isolate", format!("{ids:?}"), || layer_isolate(&ids));
                }
            }
            12 => {
                let t = self.trip();
                let out = self.door("trip_layers", t.clone(), || trip_layers(&t));
                if !out.starts_with("error: ") && serde_json::from_str::<Value>(&out).is_err() {
                    self.fail(&format!("trip_layers is not JSON: {}", short(&out)));
                }
                let ids = self.pick_json(&layers);
                self.door("layers_of", format!("{ids:?}"), || layers_of(&ids));
                let l = self.id_from(&layers);
                self.door("layer_things", l.clone(), || layer_things(&l));
                let part = self.rng.pick(&["show", "lock", "plot", "", "junk"]);
                self.door("trip_switch", format!("{t}, {part:?}, {on}"), || {
                    trip_switch(&t, part, on)
                });
            }
            _ => {
                let (t, l) = (self.trip(), self.id_from(&layers));
                let part = self.rng.pick(&["show", "lock", "plot", "", "junk"]);
                self.door(
                    "trip_layer_switch",
                    format!("{t}, {l}, {part:?}, {on}"),
                    || trip_layer_switch(&t, &l, part, on),
                );
            }
        }
    }

    /// Cancelled input: a short scripted interruption with the ids the cave has now.
    fn cancelled(&mut self) {
        match self.rng.below(6) {
            0 => {
                // begin a group, draw and edit, undo mid-group, edit again, and never end the group
                self.door("begin_edit_group", String::new(), || {
                    begin_edit_group();
                    "ok".into()
                });
                self.door("add_map_line", "wall, 3 points".into(), || {
                    add_map_line("wall", "[[0,0],[5,5],[10,0]]", "", false, true, "", "")
                });
                let id = last_added_id();
                self.door("edit_line", id.clone(), || {
                    edit_line(&id, "[[0,0],[6,6],[12,0]]", "", true)
                });
                self.door("undo", "map".into(), || undo("map").to_string());
                self.door("edit_line", id.clone(), || {
                    edit_line(&id, "[[1,1],[2,2]]", "", true)
                });
                self.door("set_line_kind", id.clone(), || set_line_kind(&id, "ledge"));
                self.door("redo", "map".into(), || redo("map").to_string());
            }
            1 => {
                // delete the line being edited, then go on editing it
                self.door("add_map_line", "pit, closed".into(), || {
                    add_map_line("pit", "[[0,0],[5,0],[5,5],[0,5]]", "", true, true, "", "")
                });
                let id = last_added_id();
                self.door("delete_line", id.clone(), || delete_line(&id));
                self.door("edit_line", id.clone(), || {
                    edit_line(&id, "[[0,0],[1,1]]", "", true)
                });
                self.door("set_line_text", id.clone(), || set_line_text(&id, "gone"));
                self.door("set_line_closed", id.clone(), || {
                    set_line_closed(&id, false)
                });
                self.door("set_line_look_in", id.clone(), || {
                    set_line_look_in("sheets", &id, "color", "#ff0000")
                });
                self.door("line_info", id.clone(), || line_info(&id));
                self.door("undo", "map".into(), || undo("map").to_string());
                self.door("undo", "map".into(), || undo("map").to_string());
                self.door("redo", "map".into(), || redo("map").to_string());
                self.door("delete_line", id.clone(), || delete_line(&id));
            }
            2 => {
                // begin a group and switch caves in the middle of it, then use the old cave's ids
                let (line, station, shot, sheet) =
                    (self.line(), self.station(), self.shot(), self.sheet());
                self.door("begin_edit_group", String::new(), || {
                    begin_edit_group();
                    "ok".into()
                });
                self.door("set_kind_look", "wall weight 2".into(), || {
                    set_kind_look("wall", "weight", "2")
                });
                let plumb = self.rng.one_in(2);
                self.open(plumb);
                self.door("edit_line", line.clone(), || {
                    edit_line(&line, "[[0,0],[1,1]]", "", true)
                });
                self.door("rename_station", station.clone(), || {
                    rename_station(&station, "X1")
                });
                self.door("notebook_set_reading", shot.clone(), || {
                    notebook_set_reading(&shot, "distance", "3")
                });
                self.door("sheet_set_piece", sheet.clone(), || {
                    sheet_set_piece(&sheet, "key", true)
                });
                for s in SCOPES {
                    self.door("undo", s.to_string(), || undo(s).to_string());
                }
                if self.rng.one_in(2) {
                    self.door("end_edit_group", String::new(), || {
                        end_edit_group();
                        "ok".into()
                    });
                }
            }
            3 => {
                // a sheet made, removed, then edited; and its frame changed after removal
                let id = self.door("sheet_new", "F".into(), || {
                    sheet_new("F", "Letter", false, 0.0, 0.0, 0.0)
                });
                let frame = self.door("sheet_add_inset", id.clone(), || sheet_add_inset(&id));
                self.door("sheet_remove", id.clone(), || sheet_remove(&id));
                self.door("sheet_set_frame", id.clone(), || {
                    sheet_set_frame(&id, &frame, "{\"twist\":45}")
                });
                self.door("sheet_render", id.clone(), || sheet_render(&id, -1));
                self.door("undo", "sheets".into(), || undo("sheets").to_string());
                self.door("sheet_render", id.clone(), || sheet_render(&id, -1));
                self.door("undo", "sheets".into(), || undo("sheets").to_string());
                self.door("undo", "sheets".into(), || undo("sheets").to_string());
                self.door("sheet_set_frame", id.clone(), || {
                    sheet_set_frame(&id, &frame, "{\"locked\":true}")
                });
                self.door("redo", "sheets".into(), || redo("sheets").to_string());
            }
            4 => {
                // a shot added, removed, then its reading set; undone past the start
                let (trip, from) = (self.trip(), self.station());
                self.door("notebook_add_shot", trip.clone(), || {
                    notebook_add_shot(&trip, &from, "NEW1", false)
                });
                self.check_and_refresh();
                let shot = self.shot();
                self.door("notebook_remove_shot", shot.clone(), || {
                    notebook_remove_shot(&shot)
                });
                self.door("notebook_set_reading", shot.clone(), || {
                    notebook_set_reading(&shot, "az_fs", "400")
                });
                for _ in 0..4 {
                    self.door("undo", "notebook".into(), || undo("notebook").to_string());
                }
                self.door("redo", "notebook".into(), || redo("notebook").to_string());
            }
            _ => {
                // undo and redo everywhere until there is nothing left, then more
                for s in SCOPES {
                    for _ in 0..8 {
                        self.door("undo", s.to_string(), || undo(s).to_string());
                    }
                    for _ in 0..3 {
                        self.door("redo", s.to_string(), || redo(s).to_string());
                    }
                }
            }
        }
    }

    fn runs(&mut self, runs: usize, steps: usize, plumbline: bool) {
        for run in 0..runs {
            self.run = run;
            self.log.clear();
            // a group left open by the run before is left open sometimes: a cave opened mid-group
            if self.rng.one_in(2) {
                end_edit_group();
            }
            self.open(plumbline);
            self.check_and_refresh();
            for _ in 0..steps {
                if self.rng.one_in(8) {
                    self.cancelled();
                } else {
                    self.step();
                }
                self.check_and_refresh();
            }
        }
        end_edit_group();
    }
}

fn report(f: &Fuzz) {
    eprintln!(
        "FUZZ_SEED={}: {} doors called ({} refused), {} distinct, {:.1?}; slowest {:.1?} {}",
        f.seed,
        f.calls.values().sum::<usize>(),
        f.refused,
        f.calls.len(),
        f.started.elapsed(),
        f.slowest.0,
        short(&f.slowest.1)
    );
}

/// One share of the random runs on a cave. A debug build takes about 25 ms a step on Pitfall Cave (most of it the scene
/// read after every step), so the runs are split over several tests the harness runs side by side.
fn shard(plumbline: bool, shard: u64, runs: usize) {
    let mut f = Fuzz::new(seed(), shard + 100 * u64::from(plumbline));
    f.runs(runs, 40, plumbline);
    report(&f);
    assert!(f.calls.len() >= 45, "only {} doors reached", f.calls.len());
}

#[test]
fn doors_on_pitfall_never_panic_1() {
    shard(false, 1, 12);
}

#[test]
fn doors_on_pitfall_never_panic_2() {
    shard(false, 2, 12);
}

#[test]
fn doors_on_pitfall_never_panic_3() {
    shard(false, 3, 12);
}

#[test]
fn doors_on_pitfall_never_panic_4() {
    shard(false, 4, 12);
}

#[test]
fn doors_on_plumbline_never_panic_1() {
    shard(true, 1, 20);
}

#[test]
fn doors_on_plumbline_never_panic_2() {
    shard(true, 2, 20);
}

#[test]
fn doors_with_no_cave_open_never_panic() {
    let mut f = Fuzz::new(seed(), 1000);
    for run in 0..40 {
        f.run = run;
        f.log.clear();
        DOC.with(|d| *d.borrow_mut() = None);
        f.check_and_refresh();
        for _ in 0..30 {
            f.step();
            f.check_and_refresh();
        }
    }
    report(&f);
}
