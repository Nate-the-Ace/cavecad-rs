# Section Grid Sheet Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers-extended-cc:subagent-driven-development (recommended) or superpowers-extended-cc:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** A sheet that prints cross sections of the whole cave or of picked stations in a grid at one common scale, and a demo Pitfall Cave that opens with realistic generated section sketches to show on it.

**Architecture:** A new pure crate `cave-samples` turns each station's measured section outline into seeded, curvy `section-sketch` strokes (wall, ledges, water, breakdown, sediment, formations); `open_demo` applies them when the demo JSON asks. `cave-sheet` gains section viewframes (`Viewframe.shows = "section:<id>"`) and `generate_sections`, which lays one-size cells at one scale over as many sheets as needed; `cave-wasm` resolves the stations and stores the sheets under the existing `sheet:` / `sheetgen:` blobs with undo scope `sheets`. The web app draws section frames in `sheet-draw.ts` and adds a "Section grid" contextual ribbon tab.

**Tech Stack:** Rust 2024 workspace (`crates/*`), wasm-bindgen (`cave-wasm`), Svelte 5 + TypeScript (`apps/web`), canvas 2D drawing.

**Spec:** `docs/superpowers/specs/2026-12-03-section-grid-sheet-design.md`

**User decisions (already made):**
- "it needs to be a panel in cavecad just like the current sheets panel, ribbon, and items like viewframes."
- Sample sketches: "Baked into demo Pitfall (Recommended)".
- Features: "Ledges & floor steps, Water, Breakdown & sediment, Formations".
- Selection: "Checklist + map pick (Recommended)".
- Scale: "Best fit, then override (Recommended)".
- Cell extras: "Station label, Station mark, LRUD ticks, Cell border".
- Mockup approved as drawn (one cell size for all cells).
- Branch: `feat/section-grid-sheet`.

**Ground rules for every task** (from `CLAUDE.md`):
- PATH first: `export PATH=/opt/homebrew/opt/rustup/bin:$PATH`.
- Format only touched crates: `cargo fmt -p <crate>` (never the whole workspace).
- Never commit the unrelated handbook files that are uncommitted in the working tree (`apps/web/src/App.svelte`, `apps/web/src/handbook/*`, `apps/web/src/lib/handbook-*`, `apps/web/src/lib/workspace.svelte.ts`, `apps/web/src/panels/HandbookPanel.svelte`, `apps/web/tests/handbook.check.ts`, `apps/web/tests/markdown.check.ts`, `tools/handbook-clips*`). Always `git add` explicit paths.
- After adding or renaming a public Rust item: `python3 tools/make_code_index.py` and commit `docs/CODE-INDEX.md` with it.
- Commit messages end with `Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>`.

---

## File map

| File | Change | Responsibility |
| --- | --- | --- |
| `crates/cave-samples/Cargo.toml` | create | new crate manifest |
| `crates/cave-samples/src/lib.rs` | create | `sample_sections`, `station_strokes`, `Stroke`, seeding |
| `crates/cave-samples/src/shape.rs` | create | pure 2D helpers: wall from outline, spans, clip below a level |
| `crates/cave-samples/src/features.rs` | create | character of a section and its feature strokes |
| `crates/cave-samples/tests/samples.rs` | create | Pitfall / Plumbline / Stairstep tests |
| `crates/cave-wasm/Cargo.toml` | modify | depend on `cave-samples` |
| `crates/cave-wasm/src/lib.rs` | modify | `open_demo` applies samples when `sampleSections` is true |
| `apps/web/src/lib/demos.ts` | modify | Pitfall JSON gets `sampleSections: true` |
| `crates/cave-sheet/src/sheetset.rs` | modify | `Viewframe.shows`, `Placed.shows`, cell border and label in `render`, `generate_sections`, `best_section_scale`, `section_cell` |
| `crates/cave-sheet/tests/sections.rs` | create | section grid tests |
| `crates/cave-wasm/src/sheets.rs` | modify | `sheet_generate_sections` |
| `apps/web/src/lib/engine.ts` | modify | types (`shows`, `SectionGridParams`, `SectionGridResult`), binding, `Scope` gets `sheets` |
| `apps/web/src/lib/sheet-draw.ts` | modify | draw section frames |
| `apps/web/src/lib/sheet-export.ts` | modify | pass the section lookup to `drawStoredSheet` |
| `apps/web/src/lib/section-grid.svelte.ts` | create | the grid store: params, regenerate, toggle a station, new grid |
| `apps/web/src/components/SectionGridTab.svelte` | create | contextual ribbon tab parts |
| `apps/web/src/lib/inspectors.ts` | modify | `sectiongrid` inspector entry |
| `apps/web/src/lib/cave.svelte.ts` | modify | `PickKind` gets `sectiongrid` |
| `apps/web/src/components/SheetGroup.svelte` | modify | `part === 'sections'`: New section grid button |
| `apps/web/src/components/Ribbon.svelte` | modify | Sheets tab gets the Section grid group |
| `apps/web/src/panels/SheetPanel.svelte` | modify | PanelUndo, section lookup, pick checklist, map pick, Escape |
| `docs/DESIGN.md` | modify | decision record |

---

### Task 1: `cave-samples` crate with the curvy wall

**Goal:** A new pure crate that turns a measured section outline into a seeded curvy closed wall passing exactly through every measured vertex.

**Files:**
- Create: `crates/cave-samples/Cargo.toml`
- Create: `crates/cave-samples/src/lib.rs`
- Create: `crates/cave-samples/src/shape.rs`

**Acceptance Criteria:**
- [ ] `cargo test -p cave-samples` passes.
- [ ] `wall(&outline, &mut rng)` contains every outline vertex exactly (bit-equal) and has `4 * outline.len()` points.
- [ ] Every added point lies on or outside the straight edge it bulges from (distance from the station is ≥ the edge's straight-line point at the same `t`, minus 1e-9).
- [ ] The same seed gives the same wall; a different seed gives a different wall.
- [ ] `cargo build --target wasm32-unknown-unknown -p cave-samples` succeeds.

**Verify:** `cargo test -p cave-samples shape` → `test result: ok. 4 passed`

**Steps:**

- [ ] **Step 1: Create the manifest**

`crates/cave-samples/Cargo.toml`:

```toml
[package]
name = "cave-samples"
edition.workspace = true
version.workspace = true
publish.workspace = true

[lints]
workspace = true

[dependencies]
cave-id = { path = "../cave-id" }
cave-doc = { path = "../cave-doc" }
cave-draw = { path = "../cave-draw" }
cave-scene = { path = "../cave-scene" }

[dev-dependencies]
cave-fixture = { path = "../cave-fixture" }
```

- [ ] **Step 2: Write `shape.rs` with failing tests first**

`crates/cave-samples/src/shape.rs`:

```rust
//! Pure 2D helpers for sample sections: points are `[across, up]` metres from the station.

/// A small seeded random stream (splitmix64): the same seed always gives the same numbers.
#[derive(Clone, Debug)]
pub struct Rng(u64);

impl Rng {
    /// A stream starting from `seed`.
    pub fn new(seed: u64) -> Self {
        Rng(seed)
    }
    /// The next number in `[0, 1)`.
    pub fn next(&mut self) -> f64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^= z >> 31;
        (z >> 11) as f64 / (1u64 << 53) as f64
    }
    /// A number in `[lo, hi)`.
    pub fn range(&mut self, lo: f64, hi: f64) -> f64 {
        lo + (hi - lo) * self.next()
    }
    /// True with probability `p`.
    pub fn chance(&mut self, p: f64) -> bool {
        self.next() < p
    }
}

/// FNV-1a of some text: turns a station id into a seed without using list position.
pub fn hash(text: &str) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for b in text.bytes() {
        h ^= u64::from(b);
        h = h.wrapping_mul(0x0100_0000_01b3);
    }
    h
}

/// A curvy closed wall through every vertex of `outline` (angle order, closed, the station inside):
/// three points between each pair of vertices, pushed away from the station by a seeded bulge.
pub fn wall(outline: &[[f64; 2]], rng: &mut Rng) -> Vec<[f64; 2]> {
    let n = outline.len();
    let mut out = Vec::with_capacity(n * 4);
    for i in 0..n {
        let a = outline[i];
        let b = outline[(i + 1) % n];
        out.push(a);
        let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
        let len = (dx * dx + dy * dy).sqrt();
        if len < 1e-9 {
            continue;
        }
        // the edge's normal that points away from the station (the origin)
        let (mut nx, mut ny) = (dy / len, -dx / len);
        let mid = [(a[0] + b[0]) / 2.0, (a[1] + b[1]) / 2.0];
        if nx * mid[0] + ny * mid[1] < 0.0 {
            nx = -nx;
            ny = -ny;
        }
        let amp = rng.range(0.08, 0.22) * len;
        let phase = rng.range(0.0, std::f64::consts::TAU);
        for t in [0.25, 0.5, 0.75] {
            let bulge = amp * (std::f64::consts::PI * t).sin();
            let wobble = 0.03 * len * (phase + t * 9.0).sin().abs();
            let push = bulge + wobble;
            out.push([a[0] + dx * t + nx * push, a[1] + dy * t + ny * push]);
        }
    }
    out
}

/// Where a horizontal line at height `y` crosses the closed polygon: the leftmost and rightmost crossing.
pub fn span_at(poly: &[[f64; 2]], y: f64) -> Option<(f64, f64)> {
    let mut xs = Vec::new();
    let n = poly.len();
    for i in 0..n {
        let (a, b) = (poly[i], poly[(i + 1) % n]);
        if (a[1] <= y && b[1] > y) || (b[1] <= y && a[1] > y) {
            let t = (y - a[1]) / (b[1] - a[1]);
            xs.push(a[0] + t * (b[0] - a[0]));
        }
    }
    let lo = xs.iter().cloned().fold(f64::INFINITY, f64::min);
    let hi = xs.iter().cloned().fold(f64::NEG_INFINITY, f64::max);
    (xs.len() >= 2).then_some((lo, hi))
}

/// Where a vertical line at `x` crosses the closed polygon: the lowest (floor) and highest (ceiling) crossing.
pub fn floor_ceiling_at(poly: &[[f64; 2]], x: f64) -> Option<(f64, f64)> {
    let swapped: Vec<[f64; 2]> = poly.iter().map(|p| [p[1], p[0]]).collect();
    span_at(&swapped, x)
}

/// The part of the closed polygon below height `level` (Sutherland-Hodgman against one line).
pub fn below(poly: &[[f64; 2]], level: f64) -> Vec<[f64; 2]> {
    let mut out = Vec::new();
    let n = poly.len();
    for i in 0..n {
        let (a, b) = (poly[i], poly[(i + 1) % n]);
        let (ina, inb) = (a[1] <= level, b[1] <= level);
        if ina {
            out.push(a);
        }
        if ina != inb {
            let t = (level - a[1]) / (b[1] - a[1]);
            out.push([a[0] + t * (b[0] - a[0]), level]);
        }
    }
    out
}

/// The bounding box `[min_x, min_y, max_x, max_y]`.
pub fn bounds(poly: &[[f64; 2]]) -> [f64; 4] {
    poly.iter().fold(
        [f64::INFINITY, f64::INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY],
        |b, p| [b[0].min(p[0]), b[1].min(p[1]), b[2].max(p[0]), b[3].max(p[1])],
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    const DIAMOND: [[f64; 2]; 4] = [[3.0, 0.0], [0.0, 2.0], [-1.5, 0.0], [0.0, -1.0]];

    #[test]
    fn shape_wall_goes_through_every_measured_point() {
        let w = wall(&DIAMOND, &mut Rng::new(7));
        assert_eq!(w.len(), 16);
        for v in DIAMOND {
            assert!(w.contains(&v), "{v:?} missing");
        }
    }

    #[test]
    fn shape_wall_bulges_outward_never_inward() {
        let w = wall(&DIAMOND, &mut Rng::new(7));
        for i in 0..4 {
            let (a, b) = (DIAMOND[i], DIAMOND[(i + 1) % 4]);
            for (k, t) in [0.25, 0.5, 0.75].iter().enumerate() {
                let p = w[i * 4 + 1 + k];
                let straight = [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t];
                let r = (p[0] * p[0] + p[1] * p[1]).sqrt();
                let r0 = (straight[0] * straight[0] + straight[1] * straight[1]).sqrt();
                assert!(r >= r0 - 1e-9, "edge {i} t {t}: {r} < {r0}");
            }
        }
    }

    #[test]
    fn shape_same_seed_same_wall_other_seed_other_wall() {
        assert_eq!(wall(&DIAMOND, &mut Rng::new(1)), wall(&DIAMOND, &mut Rng::new(1)));
        assert_ne!(wall(&DIAMOND, &mut Rng::new(1)), wall(&DIAMOND, &mut Rng::new(2)));
    }

    #[test]
    fn shape_spans_and_clipping() {
        let sq = [[-1.0, -1.0], [1.0, -1.0], [1.0, 1.0], [-1.0, 1.0]];
        assert_eq!(span_at(&sq, 0.0), Some((-1.0, 1.0)));
        assert_eq!(floor_ceiling_at(&sq, 0.0), Some((-1.0, 1.0)));
        assert_eq!(span_at(&sq, 5.0), None);
        let low = below(&sq, 0.0);
        assert_eq!(bounds(&low), [-1.0, -1.0, 1.0, 0.0]);
    }
}
```

- [ ] **Step 3: Create `lib.rs` with only the module for now**

`crates/cave-samples/src/lib.rs`:

```rust
//! Sample drawings for the demo caves: seeded, realistic cross-section sketches built from each
//! station's measured outline, so sheets and views have something real-looking to show. Pure (no
//! clock, no OS entropy); the same document and seed always give the same drawings.

pub mod shape;
```

- [ ] **Step 4: Run the tests**

Run: `cargo test -p cave-samples shape`
Expected: `test result: ok. 4 passed`

- [ ] **Step 5: wasm build and clippy**

Run: `cargo build --target wasm32-unknown-unknown -p cave-samples && cargo clippy -p cave-samples --all-targets -- -D warnings`
Expected: both finish with no errors or warnings.

- [ ] **Step 6: Commit**

```bash
cargo fmt -p cave-samples
python3 tools/make_code_index.py
git add crates/cave-samples Cargo.lock docs/CODE-INDEX.md
git commit -m "cave-samples: seeded curvy section wall through the measured outline

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>"
```

```json:metadata
{"files": ["crates/cave-samples/Cargo.toml", "crates/cave-samples/src/lib.rs", "crates/cave-samples/src/shape.rs"], "verifyCommand": "cargo test -p cave-samples shape", "acceptanceCriteria": ["cargo test -p cave-samples passes", "wall contains every outline vertex exactly and has 4*n points", "added points never inside the straight edge", "same seed same wall, other seed other wall", "wasm32 build of cave-samples succeeds"], "modelTier": "standard"}
```

---

### Task 2: Features and `sample_sections`

**Goal:** For every outlined station, build the wall plus character-driven features (ledges, water, breakdown, sediment, formations) as `section-sketch` actions filed under the station's trip.

**Files:**
- Create: `crates/cave-samples/src/features.rs`
- Modify: `crates/cave-samples/src/lib.rs`
- Create: `crates/cave-samples/tests/samples.rs`

**Acceptance Criteria:**
- [ ] On Pitfall, after applying `sample_sections`, every station that `section_stations` reports `outlined` has ≥ 1 `wall` sketch and the wall's stored fit points include every vertex of that station's outline (within 1 mm).
- [ ] Across Pitfall's sections at least one each of: `ledge`, `fill-water`, one of `fill-blocks`/`fill-debris`, one of `fill-sand`/`fill-clay`, one of `sym-stalactite`/`sym-stalagmite`/`flowstone`/`dripline`.
- [ ] Two documents built from the same JSON give identical sketch geometry (kind, points, closed) per station label.
- [ ] `station_strokes` for a station gives the same strokes as that station's sketches after `sample_sections` (order independence: a station's strokes depend only on its id, outline and seed).
- [ ] Plumbline Pit and Stairstep: `sample_sections` returns actions that apply without error and no sketch point is NaN.

**Verify:** `cargo test -p cave-samples` → all pass (4 unit + 5 integration).

**Steps:**

- [ ] **Step 1: Write the integration tests first**

`crates/cave-samples/tests/samples.rs`:

```rust
//! Sample sections on the synthetic test caves.

use cave_doc::{ActorId, Document};
use cave_id::SeqIds;
use cave_samples::{sample_sections, station_strokes};
use cave_scene::{ViewFilter, section_at, section_stations};
use std::collections::BTreeMap;

fn cave(name: &str) -> Document {
    let path = format!("{}/../cave-survey/tests/golden/{name}.json", env!("CARGO_MANIFEST_DIR"));
    cave_fixture::from_shot_list(&std::fs::read_to_string(path).unwrap(), ActorId(1)).unwrap()
}

fn with_samples(name: &str) -> Document {
    let mut doc = cave(name);
    let actions = sample_sections(&doc, &mut SeqIds::new(99), 1);
    doc.edit(actions).unwrap();
    doc
}

/// label -> sorted list of (kind, points rounded to 0.1 mm, closed)
fn sketches(doc: &Document) -> BTreeMap<String, Vec<(String, Vec<[i64; 2]>, bool)>> {
    let f = ViewFilter::default();
    let mut out = BTreeMap::new();
    for s in section_stations(doc, true, false, &f) {
        let sec = section_at(doc, true, &s.id, false, &f).unwrap();
        let mut v: Vec<_> = sec
            .sketches
            .iter()
            .map(|k| {
                let pts = k.points.iter().map(|p| [(p[0] * 1e4).round() as i64, (p[1] * 1e4).round() as i64]).collect();
                (k.kind.clone(), pts, k.closed)
            })
            .collect();
        v.sort();
        out.insert(sec.label, v);
    }
    out
}

#[test]
fn every_outlined_pitfall_station_gets_a_wall_through_its_measured_outline() {
    let doc = with_samples("PitfallCave");
    let f = ViewFilter::default();
    let mut walls = 0;
    for s in section_stations(&doc, true, false, &f).into_iter().filter(|s| s.outlined) {
        let sec = section_at(&doc, true, &s.id, false, &f).unwrap();
        let wall = sec.sketches.iter().find(|k| k.kind == "wall").unwrap_or_else(|| panic!("{} has no wall", sec.label));
        assert!(wall.closed);
        for v in &sec.outline {
            assert!(
                wall.points.iter().any(|p| (p[0] - v[0]).abs() < 1e-3 && (p[1] - v[1]).abs() < 1e-3),
                "{}: wall misses {v:?}",
                sec.label
            );
        }
        walls += 1;
    }
    assert!(walls > 20, "only {walls} walls");
}

#[test]
fn pitfall_shows_every_kind_of_feature() {
    let doc = with_samples("PitfallCave");
    let kinds: Vec<String> = sketches(&doc).values().flatten().map(|(k, _, _)| k.clone()).collect();
    let any = |ks: &[&str]| ks.iter().any(|k| kinds.iter().any(|x| x == k));
    assert!(any(&["ledge"]), "no ledge");
    assert!(any(&["fill-water"]), "no water");
    assert!(any(&["fill-blocks", "fill-debris"]), "no breakdown");
    assert!(any(&["fill-sand", "fill-clay"]), "no sediment");
    assert!(any(&["sym-stalactite", "sym-stalagmite", "flowstone", "dripline"]), "no formations");
}

#[test]
fn the_same_cave_gets_the_same_sketches() {
    assert_eq!(sketches(&with_samples("PitfallCave")), sketches(&with_samples("PitfallCave")));
}

#[test]
fn a_stations_strokes_depend_only_on_that_station() {
    let plain = cave("PitfallCave");
    let doc = with_samples("PitfallCave");
    let f = ViewFilter::default();
    for s in section_stations(&plain, true, false, &f).into_iter().filter(|s| s.outlined) {
        let sec = section_at(&plain, true, &s.id, false, &f).unwrap();
        let mut alone: Vec<_> = station_strokes(&s.id, &sec.outline, 1).into_iter().map(|k| (k.kind, k.closed)).collect();
        let after = section_at(&doc, true, &s.id, false, &f).unwrap();
        let mut stored: Vec<_> = after.sketches.iter().map(|k| (k.kind.clone(), k.closed)).collect();
        alone.sort();
        stored.sort();
        assert_eq!(alone, stored, "{}", sec.label);
    }
}

#[test]
fn vertical_caves_get_sane_sketches() {
    let f = ViewFilter::default();
    for name in ["PlumblinePit", "StairstepCave"] {
        let doc = with_samples(name);
        for s in section_stations(&doc, true, false, &f) {
            let sec = section_at(&doc, true, &s.id, false, &f).unwrap();
            for k in &sec.sketches {
                // finite and within a kilometre of the station (a NaN fails is_finite)
                assert!(k.points.iter().all(|p| p[0].is_finite() && p[1].is_finite() && p[0].abs() < 1000.0 && p[1].abs() < 1000.0), "{name} {}", sec.label);
            }
        }
    }
}
```

- [ ] **Step 2: Run to see it fail**

Run: `cargo test -p cave-samples --test samples`
Expected: compile error `unresolved imports cave_samples::sample_sections, cave_samples::station_strokes`.

- [ ] **Step 3: Write `features.rs`**

`crates/cave-samples/src/features.rs`:

```rust
//! What a section looks like (its character) and the strokes that show it.

use crate::Stroke;
use crate::shape::{Rng, below, bounds, floor_ceiling_at, span_at};

/// The look of a passage at a station, from its proportions and a seeded draw.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Character {
    /// Much taller than wide.
    Canyon,
    /// Much wider than tall.
    LowWide,
    /// Anything else.
    Plain,
}

/// The character of a wall outline: canyon when taller than twice its width, low and wide when wider
/// than three times its height.
pub fn character(wall: &[[f64; 2]]) -> Character {
    let b = bounds(wall);
    let (w, h) = (b[2] - b[0], b[3] - b[1]);
    if h > 2.0 * w {
        Character::Canyon
    } else if w > 3.0 * h {
        Character::LowWide
    } else {
        Character::Plain
    }
}

fn open(kind: &str, points: Vec<[f64; 2]>) -> Stroke {
    Stroke { kind: kind.into(), points, closed: false }
}

fn area(kind: &str, points: Vec<[f64; 2]>) -> Option<Stroke> {
    (points.len() >= 3).then(|| Stroke { kind: kind.into(), points, closed: true })
}

/// A ledge sticking out of the left (`side < 0`) or right wall at height `y`.
fn ledge(wall: &[[f64; 2]], y: f64, side: f64, rng: &mut Rng) -> Option<Stroke> {
    let (lo, hi) = span_at(wall, y)?;
    let width = hi - lo;
    let reach = width * rng.range(0.18, 0.32);
    let x0 = if side < 0.0 { lo } else { hi };
    let dir = if side < 0.0 { 1.0 } else { -1.0 };
    let drop = width * 0.04;
    Some(open(
        "ledge",
        vec![[x0, y], [x0 + dir * reach * 0.6, y - drop], [x0 + dir * reach, y - drop * 1.5]],
    ))
}

/// Every feature stroke for a section whose wall is `wall` (the wall itself not included).
pub fn features(wall: &[[f64; 2]], rng: &mut Rng) -> Vec<Stroke> {
    let b = bounds(wall);
    let (floor, ceiling, h) = (b[1], b[3], b[3] - b[1]);
    let mut out = Vec::new();
    match character(wall) {
        Character::Canyon => {
            for (k, t) in [0.3, 0.55, 0.8].iter().enumerate() {
                let side = if k % 2 == 0 { -1.0 } else { 1.0 };
                out.extend(ledge(wall, floor + h * t, side, rng));
            }
        }
        Character::LowWide => {
            // breakdown: blocks heaped on the floor, debris between
            out.extend(area("fill-blocks", below(wall, floor + h * rng.range(0.25, 0.4))));
            if rng.chance(0.5) {
                out.extend(area("fill-debris", below(wall, floor + h * 0.12)));
            }
        }
        Character::Plain => {
            let n = if rng.chance(0.5) { 1 } else { 2 };
            for k in 0..n {
                let side = if k == 0 { -1.0 } else { 1.0 };
                out.extend(ledge(wall, floor + h * rng.range(0.25, 0.6), side, rng));
            }
        }
    }
    // water: a pool in a low floor, or now and then anywhere
    let wet = -floor < 0.6 || rng.chance(0.2);
    if wet && !out.iter().any(|s| s.kind.starts_with("fill-")) {
        let level = floor + h * rng.range(0.08, 0.2);
        if let Some(pool) = area("fill-water", below(wall, level)) {
            out.push(pool);
            if let Some((lo, hi)) = span_at(wall, level) {
                out.push(open("water-line", vec![[lo, level], [hi, level]]));
            }
        }
    } else if rng.chance(0.33) && !out.iter().any(|s| s.kind.starts_with("fill-")) {
        let kind = if rng.chance(0.5) { "fill-sand" } else { "fill-clay" };
        out.extend(area(kind, below(wall, floor + h * rng.range(0.06, 0.12))));
    }
    // formations, now and then
    if rng.chance(0.3) {
        for _ in 0..rng.range(1.0, 4.0) as usize {
            let x = b[0] + (b[2] - b[0]) * rng.range(0.25, 0.75);
            if let Some((f, c)) = floor_ceiling_at(wall, x) {
                let len = (c - f) * rng.range(0.08, 0.18);
                out.push(open("sym-stalactite", vec![[x, c], [x, c - len]]));
                if rng.chance(0.5) {
                    out.push(open("sym-stalagmite", vec![[x, f], [x, f + len * 0.8]]));
                }
            }
        }
        if let Some((lo, hi)) = span_at(wall, ceiling - h * 0.08) {
            out.push(open("dripline", vec![[lo + (hi - lo) * 0.15, ceiling - h * 0.08], [hi - (hi - lo) * 0.15, ceiling - h * 0.08]]));
        }
        let left: Vec<[f64; 2]> = {
            let mut v: Vec<[f64; 2]> = wall
                .iter()
                .filter(|p| p[0] < 0.0 && p[1] > floor + h * 0.05 && p[1] < floor + h * 0.6)
                .map(|p| [p[0] + 0.05, p[1]])
                .collect();
            v.sort_by(|a, b| b[1].total_cmp(&a[1]));
            v
        };
        if left.len() >= 2 {
            out.push(open("flowstone", left));
        }
    }
    out
}
```

Note: `water-line` must be a palette type. Before writing, check: `grep -n '"water-line"\|"waterline"\|"flowline"' crates/cave-style/src/lib.rs`. If no water-line type exists, use the type the palette lists for a flowline (the line at `cave-style/src/lib.rs` around line 455 captioned "Flowline (water flow)") and change both `"water-line"` strings to that id.

- [ ] **Step 4: Fill in `lib.rs`**

Replace `crates/cave-samples/src/lib.rs` with:

```rust
//! Sample drawings for the demo caves: seeded, realistic cross-section sketches built from each
//! station's measured outline, so sheets and views have something real-looking to show. Pure (no
//! clock, no OS entropy); the same document and seed always give the same drawings.

pub mod features;
pub mod shape;

use cave_doc::{Action, Document};
use cave_id::{Id, IdSource};
use cave_scene::{ViewFilter, section_at, section_stations, section_trip};
use shape::{Rng, hash, wall};

/// One stroke of a sample section, `[across, up]` metres from the station.
#[derive(Clone, Debug, PartialEq)]
pub struct Stroke {
    /// The palette type (`wall`, `ledge`, `fill-water`, `sym-stalactite`, ...).
    pub kind: String,
    /// Fit points (a symbol has two: where it sits and its aim).
    pub points: Vec<[f64; 2]>,
    /// The curve loops back to its first point.
    pub closed: bool,
}

/// Every stroke of the sample section at one station: the wall through `outline` and its features.
/// Depends only on the station id, its outline and `seed`, never on other stations.
pub fn station_strokes(station: &str, outline: &[[f64; 2]], seed: u64) -> Vec<Stroke> {
    if outline.len() < 3 {
        return Vec::new();
    }
    let mut rng = Rng::new(hash(station) ^ seed);
    let w = wall(outline, &mut rng);
    let mut out = vec![Stroke { kind: "wall".into(), points: w.clone(), closed: true }];
    out.extend(features::features(&w, &mut rng));
    out
}

/// Actions that add a sample section sketch at every station with a measured outline, each filed under
/// the trip that surveyed the station. Apply them with `doc.edit` as one edit.
pub fn sample_sections(doc: &Document, ids: &mut impl IdSource, seed: u64) -> Vec<Action> {
    let filter = ViewFilter::default();
    let mut actions = Vec::new();
    for s in section_stations(doc, true, false, &filter).into_iter().filter(|s| s.outlined) {
        let Some(sec) = section_at(doc, true, &s.id, false, &filter) else { continue };
        let Ok(station) = s.id.parse::<Id>() else { continue };
        let trip = section_trip(doc, true, &s.id);
        for k in station_strokes(&s.id, &sec.outline, seed) {
            let Ok((_, a)) = cave_draw::section_sketch(doc, ids, &k.kind, station, &k.points, None, trip) else {
                continue;
            };
            if let Ok(a) = cave_draw::with_closed(a, k.closed) {
                actions.extend(a);
            }
        }
    }
    actions
}
```

- [ ] **Step 5: Run all crate tests**

Run: `cargo test -p cave-samples`
Expected: `test result: ok` for the unit tests (4) and `tests/samples.rs` (5). If `pitfall_shows_every_kind_of_feature` fails on one kind, change the seed passed in `with_samples` and in `a_stations_strokes_depend_only_on_that_station` together (both use `1`; keep them equal) until every kind appears, and use that seed in Task 3 too. Do not change probabilities to force a pass.

- [ ] **Step 6: Clippy, wasm, commit**

```bash
cargo fmt -p cave-samples
cargo clippy -p cave-samples --all-targets -- -D warnings
cargo build --target wasm32-unknown-unknown -p cave-samples
python3 tools/make_code_index.py
git add crates/cave-samples docs/CODE-INDEX.md
git commit -m "cave-samples: sample sections with ledges, water, breakdown, sediment and formations

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>"
```

```json:metadata
{"files": ["crates/cave-samples/src/features.rs", "crates/cave-samples/src/lib.rs", "crates/cave-samples/tests/samples.rs"], "verifyCommand": "cargo test -p cave-samples", "acceptanceCriteria": ["every outlined Pitfall station has a closed wall through all outline vertices within 1 mm", "Pitfall has ledge, fill-water, breakdown fill, sediment fill and a formation", "same JSON gives identical sketch geometry", "station_strokes equals the stored kinds per station", "Plumbline and Stairstep apply without error and no NaN"], "modelTier": "standard"}
```

---

### Task 3: Demo Pitfall opens with sample sections

**Goal:** `open_demo` applies the sample sections when the demo JSON says `"sampleSections": true`, and the web app's Pitfall demo says so.

**Files:**
- Modify: `crates/cave-wasm/Cargo.toml`
- Modify: `crates/cave-wasm/src/lib.rs:143-166` (`open_demo`) and its tests module
- Modify: `apps/web/src/lib/demos.ts:8-16`

**Acceptance Criteria:**
- [ ] `open_demo` of Pitfall JSON with `"sampleSections": true` leaves section sketches in the open cave; without the flag it leaves none.
- [ ] The sketches are one edit with undo scope `section` (one Undo in the Cross Section panel removes them all).
- [ ] `npm run check` in `apps/web` has no new errors.

**Verify:** `cargo test -p cave-wasm demo_` → the two new tests pass.

**Steps:**

- [ ] **Step 1: Add the dependency**

In `crates/cave-wasm/Cargo.toml` under `[dependencies]`, after the `cave-fixture` line, add:

```toml
cave-samples = { path = "../cave-samples" }
```

- [ ] **Step 2: Failing tests**

In `crates/cave-wasm/src/lib.rs`, inside the existing `#[cfg(test)] mod tests` (the one that calls `open_demo(CAVE)` around line 2296), add:

```rust
    fn pitfall_json(samples: bool) -> String {
        let text = include_str!("../../cave-survey/tests/golden/PitfallCave.json");
        let mut v: serde_json::Value = serde_json::from_str(text).unwrap();
        v["sampleSections"] = serde_json::Value::Bool(samples);
        v.to_string()
    }

    fn section_sketch_count() -> usize {
        let list: Vec<serde_json::Value> = serde_json::from_str(&section_stations(true, false, "{}")).unwrap();
        list.iter().map(|s| s["sketches"].as_u64().unwrap_or(0) as usize).sum()
    }

    #[test]
    fn demo_with_sample_sections_has_sketches() {
        assert!(!open_demo(&pitfall_json(true)).starts_with("error"));
        assert!(section_sketch_count() > 20);
        assert!(undo("section"));
        assert_eq!(section_sketch_count(), 0);
    }

    #[test]
    fn demo_without_the_flag_has_none() {
        assert!(!open_demo(&pitfall_json(false)).starts_with("error"));
        assert_eq!(section_sketch_count(), 0);
    }
```

Check `section_stations`'s wasm signature first (`grep -n "pub fn section_stations" -A3 crates/cave-wasm/src/lib.rs`) and match its argument order; the web binding calls it as `section_stations(adjusted, fillGaps, filter)`.

Run: `cargo test -p cave-wasm demo_`
Expected: `demo_with_sample_sections_has_sketches` FAILS (count is 0).

- [ ] **Step 3: Apply the samples in `open_demo`**

Replace the `Ok(doc) => { ... }` arm of `open_demo` with:

```rust
        Ok(doc) => {
            let scene = cave_scene::build(&doc, true);
            let summary = format!(
                "{} stations, {} legs, {} loop closures",
                scene.stations.len(),
                scene.legs.len(),
                scene.closures.len()
            );
            tracing::info!(source = "import", "opened demo cave: {summary}");
            install(doc);
            let wants_samples = serde_json::from_str::<serde_json::Value>(json)
                .is_ok_and(|v| v["sampleSections"].as_bool() == Some(true));
            if wants_samples {
                DOC.with(|d| {
                    let mut slot = d.borrow_mut();
                    if let Some(doc) = slot.as_mut() {
                        let actions = cave_samples::sample_sections(doc, &mut random_ids(), 1);
                        match doc.edit(actions) {
                            Ok(edit) => record_edit("section", &edit),
                            Err(e) => tracing::warn!(source = "import", "sample sections not added: {e:?}"),
                        }
                    }
                });
            }
            summary
        }
```

(If Task 2 settled on a seed other than `1`, use that seed here.)

- [ ] **Step 4: Run the tests**

Run: `cargo test -p cave-wasm demo_`
Expected: both pass. Then `cargo test -p cave-wasm` → all pass (existing `open_demo(CAVE)` tests unaffected).

- [ ] **Step 5: The web demo asks for samples**

In `apps/web/src/lib/demos.ts` replace the `named` helper and the `DEMOS` export with:

```ts
/** The test file with the cave named as people see it ("Pitfall Cave", not the file's "PITFALL CAVE (TEST)"), so a copy made from it carries that name. `samples` asks the engine to add sample section sketches. */
const named = (json: string, title: string, samples: boolean) =>
  JSON.stringify({ ...JSON.parse(json), name: title.replace(/ \(.*\)$/, ''), ...(samples ? { sampleSections: true } : {}) });

export const DEMOS: { id: string; title: string; json: string }[] = [
  { id: 'pitfall', title: 'Pitfall Cave (4 trips, 5 loops)', json: pitfall },
  { id: 'fingerprint', title: 'Fingerprint Cave', json: fingerprint },
  { id: 'plumbline', title: 'Plumbline Pit (vertical)', json: plumbline },
  { id: 'stairstep', title: 'Stairstep Cave', json: stairstep },
].map((d) => ({ ...d, json: named(d.json, d.title, d.id === 'pitfall') }));
```

Run: `cd apps/web && npm run check`
Expected: `svelte-check found 0 errors` (warnings unchanged from before).

- [ ] **Step 6: Commit**

```bash
cargo fmt -p cave-wasm
cargo clippy -p cave-wasm --all-targets -- -D warnings
git add crates/cave-wasm/Cargo.toml crates/cave-wasm/src/lib.rs apps/web/src/lib/demos.ts Cargo.lock
git commit -m "demo Pitfall opens with sample cross-section sketches

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>"
```

```json:metadata
{"files": ["crates/cave-wasm/Cargo.toml", "crates/cave-wasm/src/lib.rs", "apps/web/src/lib/demos.ts"], "verifyCommand": "cargo test -p cave-wasm demo_", "acceptanceCriteria": ["sampleSections true gives sketches, absent gives none", "one Undo in scope section removes them all", "svelte-check 0 errors"], "modelTier": "standard"}
```

---

### Task 4: Section viewframes in `cave-sheet` (model and render)

**Goal:** A viewframe can show a station's cross section; `render` draws a section cell's border and centred label (each can be hidden) instead of the map frame's corner label.

**Files:**
- Modify: `crates/cave-sheet/src/sheetset.rs` (Viewframe ~26-50, Placed ~133-150, `render` ~254-338, `generate` ~501, `blank` ~601)
- Create: `crates/cave-sheet/tests/sections.rs`

**Acceptance Criteria:**
- [ ] A sheet JSON without `shows` parses and its frames have `shows == ""`.
- [ ] `Placed` carries `shows` through `render`.
- [ ] A section frame renders a `Rect` exactly `[rect[0]-CELL_PAD, rect[1]-CELL_PAD-CELL_LABEL] .. [rect[2]+CELL_PAD, rect[3]+CELL_PAD]` and a `Text` of its label below the frame; with `hidden` containing `border` / `label` those shapes are absent.
- [ ] A map frame still gets its label at the top-left corner as before (existing tests pass).

**Verify:** `cargo test -p cave-sheet` → all pass, including the 3 new tests in `tests/sections.rs`.

**Steps:**

- [ ] **Step 1: Failing tests**

`crates/cave-sheet/tests/sections.rs`:

```rust
//! Section grid sheets: section viewframes, their cells, and laying them out at one scale.

use cave_sheet::Shape;
use cave_sheet::sheetset::*;
use cave_sheet::title::Values;

fn section_sheet(hidden: &[&str]) -> SheetDef {
    SheetDef {
        id: "s".into(),
        name: "Sections 1".into(),
        paper: cave_sheet::papers()[1].name.to_string(),
        turned: false,
        frames: vec![Viewframe {
            id: "s-a7".into(),
            rect: [2.0, 3.0, 4.0, 6.0],
            center: [0.0, 0.0],
            feet_per_inch: 10.0,
            twist: 0.0,
            locked: false,
            hidden: hidden.iter().map(|s| s.to_string()).collect(),
            clip: vec![],
            label: "A7".into(),
            shows: "section:abc".into(),
        }],
        pieces: vec![],
        values: Values::new(),
        band: true,
        auto: None,
    }
}

#[test]
fn an_old_sheet_without_shows_reads_as_a_map_frame() {
    let json = r#"{"id":"x","name":"x","paper":"ANSI B -- 17 x 11","frames":[{"id":"main","rect":[0.5,0.5,16.5,10.5],"center":[0,0],"feet_per_inch":50}]}"#;
    let def: SheetDef = serde_json::from_str(json).unwrap();
    assert_eq!(def.frames[0].shows, "");
}

#[test]
fn a_section_cell_has_a_border_and_a_label_below() {
    let r = render(&section_sheet(&[]), &Context::default()).unwrap();
    assert_eq!(r.frames[0].shows, "section:abc");
    let border = Shape::Rect {
        a: [2.0 - CELL_PAD, 3.0 - CELL_PAD - CELL_LABEL],
        b: [4.0 + CELL_PAD, 6.0 + CELL_PAD],
    };
    assert!(r.shapes.contains(&border), "no cell border");
    let label = r.shapes.iter().find_map(|s| match s {
        Shape::Text { at, s, .. } if s == "A7" => Some(*at),
        _ => None,
    });
    let at = label.expect("no label");
    assert!(at[1] < 3.0 && at[1] > 3.0 - CELL_PAD - CELL_LABEL, "label not under the frame: {at:?}");
}

#[test]
fn cell_extras_can_be_hidden() {
    let r = render(&section_sheet(&["border", "label"]), &Context::default()).unwrap();
    assert!(!r.shapes.iter().any(|s| matches!(s, Shape::Text { s, .. } if s == "A7")));
    let border = Shape::Rect {
        a: [2.0 - CELL_PAD, 3.0 - CELL_PAD - CELL_LABEL],
        b: [4.0 + CELL_PAD, 6.0 + CELL_PAD],
    };
    assert!(!r.shapes.contains(&border));
}
```

Run: `cargo test -p cave-sheet --test sections`
Expected: compile errors (`no field shows`, `CELL_PAD` not found).

- [ ] **Step 2: Add the field and constants**

In `sheetset.rs`, add to `Viewframe` after `label`:

```rust
    /// What the frame shows: empty for the map, `section:<station id>` for that station's cross section.
    #[serde(default)]
    pub shows: String,
```

Add to `Placed` after `label`:

```rust
    /// What the frame shows (see [`Viewframe::shows`]).
    pub shows: String,
```

Add near the top of `sheetset.rs` (after `fn yes()`):

```rust
/// Paper kept clear round a section's drawing inside its cell, inches.
pub const CELL_PAD: f64 = 0.12;
/// Height of the label line under a section's drawing, inches.
pub const CELL_LABEL: f64 = 0.22;
/// Gap between neighbouring section cells, inches.
pub const CELL_GAP: f64 = 0.08;

/// True when a frame shows a cross section rather than the map.
pub fn is_section(f: &Viewframe) -> bool {
    f.shows.starts_with("section:")
}
```

In `generate` and `blank`, add `shows: String::new(),` to each `Viewframe { ... }` literal. In `render`, add `shows: f.shows.clone(),` to the `Placed { ... }` literal.

- [ ] **Step 3: Cell border and label in `render`**

Replace the loop at the end of `render`:

```rust
    for f in &def.frames {
        if !f.label.is_empty() {
            shapes.push(Shape::Text {
                at: [f.rect[0] + 0.08, f.rect[3] - 0.08 - TEXT.heading],
                h: TEXT.heading,
                s: f.label.to_uppercase(),
            });
        }
    }
```

with:

```rust
    for f in &def.frames {
        let hides = |k: &str| f.hidden.iter().any(|h| h == k);
        if is_section(f) {
            if !hides("border") {
                shapes.push(Shape::Rect {
                    a: [f.rect[0] - CELL_PAD, f.rect[1] - CELL_PAD - CELL_LABEL],
                    b: [f.rect[2] + CELL_PAD, f.rect[3] + CELL_PAD],
                });
            }
            if !hides("label") && !f.label.is_empty() {
                let h = TEXT.body;
                let len = text_len(&f.label, h);
                shapes.push(Shape::Text {
                    at: [(f.rect[0] + f.rect[2]) / 2.0 - len / 2.0, f.rect[1] - CELL_PAD - CELL_LABEL + 0.05],
                    h,
                    s: f.label.clone(),
                });
            }
        } else if !f.label.is_empty() {
            shapes.push(Shape::Text {
                at: [f.rect[0] + 0.08, f.rect[3] - 0.08 - TEXT.heading],
                h: TEXT.heading,
                s: f.label.to_uppercase(),
            });
        }
    }
```

Check `TEXT.body` exists (`grep -n "pub body" crates/cave-sheet/src/lib.rs`); if the field is named differently, use the body-text field of `Text`.

- [ ] **Step 4: Run the tests**

Run: `cargo test -p cave-sheet`
Expected: all pass (new 3 plus the existing ones).

- [ ] **Step 5: Commit**

```bash
cargo fmt -p cave-sheet
cargo clippy -p cave-sheet --all-targets -- -D warnings
python3 tools/make_code_index.py
git add crates/cave-sheet/src/sheetset.rs crates/cave-sheet/tests/sections.rs docs/CODE-INDEX.md
git commit -m "cave-sheet: viewframes can show a station's cross section, with cell border and label

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>"
```

```json:metadata
{"files": ["crates/cave-sheet/src/sheetset.rs", "crates/cave-sheet/tests/sections.rs"], "verifyCommand": "cargo test -p cave-sheet", "acceptanceCriteria": ["sheet JSON without shows parses with shows empty", "Placed carries shows", "section frame renders border rect and label below, hideable", "map frame label unchanged"], "modelTier": "standard"}
```

---

### Task 5: `generate_sections` and best-fit scale

**Goal:** Lay picked sections into one-size cells at one shared scale, row by row in the given order, over as many sheets as needed; pick the most detailed scale that leaves at least 3 columns.

**Files:**
- Modify: `crates/cave-sheet/src/sheetset.rs` (append after `generate`)
- Modify: `crates/cave-sheet/tests/sections.rs`

**Acceptance Criteria:**
- [ ] Every frame of every generated sheet has the same `feet_per_inch` and the same `center`.
- [ ] No two cells (frame rect grown by `CELL_PAD`/`CELL_LABEL`) overlap; every cell lies inside the margin box above the footer band.
- [ ] Sections keep the given order, row by row from the top-left; when they don't fit, a second sheet `Sections 2` with id `generated_id(group, "S2")` holds the rest.
- [ ] Only the first sheet has a `title` piece; every sheet has a `bar` piece; no sheet has a `north` piece.
- [ ] `best_section_scale` on boxes 2 m wide and 3 m tall on ANSI B imperial picks `10.0` ft/in; on a 30 m tall canyon it picks a coarser scale that still gives ≥ 3 columns.

**Verify:** `cargo test -p cave-sheet --test sections` → 6 passed.

**Steps:**

- [ ] **Step 1: Failing tests** — append to `crates/cave-sheet/tests/sections.rs`:

```rust
fn boxes(n: usize, l: f64, r: f64, u: f64, d: f64) -> Vec<SectionBox> {
    (0..n)
        .map(|i| SectionBox { station: format!("id{i}"), label: format!("A{i}"), extent: [l, r, u, d] })
        .collect()
}

fn ansi_b() -> &'static str {
    cave_sheet::papers()[1].name
}

fn make(sections: &[SectionBox], fpi: f64) -> Vec<SheetDef> {
    generate_sections(&SectionGen {
        sections,
        paper: ansi_b(),
        turned: false,
        feet_per_inch: fpi,
        group: "sections-1",
        values: &Values::new(),
        hidden: &[],
        title: true,
    })
}

fn cell(f: &Viewframe) -> [f64; 4] {
    [f.rect[0] - CELL_PAD, f.rect[1] - CELL_PAD - CELL_LABEL, f.rect[2] + CELL_PAD, f.rect[3] + CELL_PAD]
}

#[test]
fn every_cell_shares_one_scale_and_one_centre_and_none_overlap() {
    let mut s = boxes(10, 1.0, 1.5, 2.0, 0.5);
    s[3].extent = [3.0, 1.0, 9.0, 1.0]; // one tall canyon
    let sheets = make(&s, 10.0);
    let frames: Vec<&Viewframe> = sheets.iter().flat_map(|d| &d.frames).collect();
    assert_eq!(frames.len(), 10);
    assert!(frames.iter().all(|f| f.feet_per_inch == 10.0 && f.center == frames[0].center));
    for d in &sheets {
        let area = default_rect(d, &effective_values(d, &Default::default())).unwrap();
        for (i, a) in d.frames.iter().enumerate() {
            let ca = cell(a);
            assert!(ca[0] >= area[0] - 1e-9 && ca[1] >= area[1] - 1e-9 && ca[2] <= area[2] + 1e-9 && ca[3] <= area[3] + 1e-9, "cell outside {ca:?} {area:?}");
            for b in &d.frames[i + 1..] {
                let cb = cell(b);
                let apart = ca[2] <= cb[0] + 1e-9 || cb[2] <= ca[0] + 1e-9 || ca[3] <= cb[1] + 1e-9 || cb[3] <= ca[1] + 1e-9;
                assert!(apart, "{} overlaps {}", a.label, b.label);
            }
        }
    }
}

#[test]
fn cells_fill_row_by_row_and_spill_to_a_second_sheet() {
    let s = boxes(40, 1.0, 1.0, 1.5, 0.5);
    let sheets = make(&s, 10.0);
    assert!(sheets.len() >= 2, "expected overflow, got {}", sheets.len());
    assert_eq!(sheets[1].id, generated_id("sections-1", "S2"));
    assert_eq!(sheets[1].name, "Sections 2");
    let first = &sheets[0].frames;
    assert_eq!(first[0].label, "A0");
    assert!(first[1].rect[0] > first[0].rect[0] && (first[1].rect[3] - first[0].rect[3]).abs() < 1e-9, "second cell is not to the right");
    let labels: Vec<&str> = sheets.iter().flat_map(|d| d.frames.iter().map(|f| f.label.as_str())).collect();
    let want: Vec<String> = (0..40).map(|i| format!("A{i}")).collect();
    assert_eq!(labels, want.iter().map(|s| s.as_str()).collect::<Vec<_>>());
    assert!(sheets[0].pieces.iter().any(|p| p.kind == "title"));
    assert!(!sheets[1].pieces.iter().any(|p| p.kind == "title"));
    assert!(sheets.iter().all(|d| d.pieces.iter().any(|p| p.kind == "bar") && !d.pieces.iter().any(|p| p.kind == "north")));
}

#[test]
fn best_fit_is_the_most_detailed_scale_that_leaves_three_columns() {
    let small = boxes(6, 1.0, 1.0, 2.0, 1.0);
    assert_eq!(best_section_scale(&small, ansi_b(), false, false, true), 10.0);
    let mut tall = small.clone();
    tall[0].extent = [2.0, 2.0, 30.0, 1.0];
    let fpi = best_section_scale(&tall, ansi_b(), false, false, true);
    assert!(fpi > 10.0, "a 31 m canyon cannot be 1\"=10'");
    let sheets = make(&tall, fpi);
    let d = &sheets[0];
    let area = default_rect(d, &effective_values(d, &Default::default())).unwrap();
    let (cw, _) = section_cell(&tall, fpi);
    assert!(((area[2] - area[0] + CELL_GAP) / (cw + CELL_GAP)).floor() >= 3.0);
}
```

Run: `cargo test -p cave-sheet --test sections`
Expected: compile errors (`SectionBox`, `SectionGen`, `generate_sections`, `best_section_scale`, `section_cell` not found).

- [ ] **Step 2: Implement** — append to `sheetset.rs` after `generate`:

```rust
/// A section to lay on a grid: the station, its label and how far its drawing reaches from the
/// station, `[left, right, up, down]` metres (all positive).
#[derive(Clone, Debug, PartialEq)]
pub struct SectionBox {
    /// The station's id as text.
    pub station: String,
    /// The station's label.
    pub label: String,
    /// `[left, right, up, down]` metres.
    pub extent: [f64; 4],
}

/// What to lay out as a grid of sections.
#[derive(Clone, Debug)]
pub struct SectionGen<'a> {
    /// The sections, in the order they go on the paper.
    pub sections: &'a [SectionBox],
    /// A paper's name from [`papers`].
    pub paper: &'a str,
    /// The paper is turned (portrait).
    pub turned: bool,
    /// Feet of cave per inch of paper, shared by every cell.
    pub feet_per_inch: f64,
    /// The set these sheets belong to.
    pub group: &'a str,
    /// The words of the title block.
    pub values: &'a Values,
    /// Cell extras switched off on every frame (`label`, `mark`, `lrud`, `border`).
    pub hidden: &'a [String],
    /// A title block on the first sheet.
    pub title: bool,
}

/// The union of every section's reach, `[left, right, up, down]` metres (at least 0.1 m each).
fn union(sections: &[SectionBox]) -> [f64; 4] {
    let mut u = [0.1_f64; 4];
    for s in sections {
        for i in 0..4 {
            u[i] = u[i].max(s.extent[i]);
        }
    }
    u
}

/// A grid cell's size in inches `(w, h)` at a scale: the union of all sections, padding and label line.
pub fn section_cell(sections: &[SectionBox], feet_per_inch: f64) -> (f64, f64) {
    let k = FT_PER_M / feet_per_inch;
    let u = union(sections);
    ((u[0] + u[1]) * k + 2.0 * CELL_PAD, (u[2] + u[3]) * k + 2.0 * CELL_PAD + CELL_LABEL)
}

fn section_sheet(g: &SectionGen, n: usize) -> SheetDef {
    let mut pieces = Vec::new();
    if g.title && n == 1 {
        pieces.push(PieceDef { kind: "title".into(), frame: String::new(), at: None });
    }
    pieces.push(PieceDef { kind: "bar".into(), frame: String::new(), at: None });
    let tile = format!("S{n}");
    SheetDef {
        id: generated_id(g.group, &tile),
        name: format!("Sections {n}"),
        paper: g.paper.to_string(),
        turned: g.turned,
        frames: Vec::new(),
        pieces,
        values: g.values.clone(),
        band: true,
        auto: Some(Auto { group: g.group.to_string(), tile, edited: false, overlap_in: 0.0, matches: Vec::new() }),
    }
}

/// How many cells fit across and down the usable box of `def`, at least one each.
fn fit_cells(def: &SheetDef, cw: f64, ch: f64) -> Option<([f64; 4], usize, usize)> {
    let area = default_rect(def, &effective_values(def, &BTreeMap::new()))?;
    let cols = (((area[2] - area[0]) + CELL_GAP) / (cw + CELL_GAP)).floor().max(1.0) as usize;
    let rows = (((area[3] - area[1]) + CELL_GAP) / (ch + CELL_GAP)).floor().max(1.0) as usize;
    Some((area, cols, rows))
}

/// Sheets holding every section in one-size cells at one scale, row by row from the top left, the
/// first with the title block, every one with a scale bar; as many sheets as the sections need.
pub fn generate_sections(g: &SectionGen) -> Vec<SheetDef> {
    if g.sections.is_empty() || g.feet_per_inch <= 0.0 {
        return Vec::new();
    }
    let (cw, ch) = section_cell(g.sections, g.feet_per_inch);
    let u = union(g.sections);
    let center = [(u[1] - u[0]) / 2.0, (u[2] - u[3]) / 2.0];
    let mut out = Vec::new();
    let mut rest = g.sections;
    while !rest.is_empty() {
        let mut def = section_sheet(g, out.len() + 1);
        let Some((area, cols, rows)) = fit_cells(&def, cw, ch) else { return out };
        let take = (cols * rows).min(rest.len());
        for (i, s) in rest[..take].iter().enumerate() {
            let (c, r) = ((i % cols) as f64, (i / cols) as f64);
            let x0 = area[0] + c * (cw + CELL_GAP);
            let top = area[3] - r * (ch + CELL_GAP);
            def.frames.push(Viewframe {
                id: format!("s-{}", s.station),
                rect: [x0 + CELL_PAD, top - ch + CELL_LABEL + CELL_PAD, x0 + cw - CELL_PAD, top - CELL_PAD],
                center,
                feet_per_inch: g.feet_per_inch,
                twist: 0.0,
                locked: false,
                hidden: g.hidden.to_vec(),
                clip: Vec::new(),
                label: s.label.clone(),
                shows: format!("section:{}", s.station),
            });
        }
        rest = &rest[take..];
        out.push(def);
    }
    out
}

/// The most detailed plot scale (of the metric or imperial kind) at which the sections' cells leave at
/// least three columns on the first sheet and a cell fits its height; the coarsest of that kind if none does.
pub fn best_section_scale(sections: &[SectionBox], paper: &str, turned: bool, metric: bool, title: bool) -> f64 {
    let mut rows: Vec<f64> = crate::scales().into_iter().filter(|s| s.metric == metric).map(|s| s.feet_per_inch).collect();
    rows.sort_by(f64::total_cmp);
    let probe = section_sheet(
        &SectionGen { sections, paper, turned, feet_per_inch: 1.0, group: "probe", values: &Values::new(), hidden: &[], title },
        1,
    );
    for fpi in &rows {
        let (cw, ch) = section_cell(sections, *fpi);
        if let Some((area, cols, _)) = fit_cells(&probe, cw, ch)
            && cols >= 3
            && ch <= area[3] - area[1] + 1e-9
            && cw * 3.0 + CELL_GAP * 2.0 <= area[2] - area[0] + 1e-9
        {
            return *fpi;
        }
    }
    rows.last().copied().unwrap_or(50.0)
}
```

Make sure `FT_PER_M` and `Values` are imported at the top of `sheetset.rs` (`FT_PER_M` already is; `Values` is via `crate::title::{self, Values}` — already imported).

- [ ] **Step 3: Run the tests**

Run: `cargo test -p cave-sheet`
Expected: all pass, `tests/sections.rs` reports 6 passed (3 from Task 4 + 3 here).

- [ ] **Step 4: Commit**

```bash
cargo fmt -p cave-sheet
cargo clippy -p cave-sheet --all-targets -- -D warnings
python3 tools/make_code_index.py
git add crates/cave-sheet/src/sheetset.rs crates/cave-sheet/tests/sections.rs docs/CODE-INDEX.md
git commit -m "cave-sheet: section grids at one scale, with a best-fit scale

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>"
```

```json:metadata
{"files": ["crates/cave-sheet/src/sheetset.rs", "crates/cave-sheet/tests/sections.rs"], "verifyCommand": "cargo test -p cave-sheet --test sections", "acceptanceCriteria": ["all frames share feet_per_inch and center", "cells never overlap and stay inside the margin box above the band", "order kept row by row; overflow to Sections 2 with id generated_id(group,S2)", "title only on first sheet, bar on all, no north", "best fit 10 ft/in for small boxes; coarser with >=3 columns for a 31 m canyon"], "modelTier": "standard"}
```

---

### Task 6: `sheet_generate_sections` in `cave-wasm`

**Goal:** One engine call that resolves which stations (all sketched / by trip / picked), measures each section's reach, picks the scale, generates and merges the sheets, stores the params, all as one `sheets` edit.

**Files:**
- Modify: `crates/cave-wasm/src/sheets.rs`

**Acceptance Criteria:**
- [ ] With demo Pitfall (sample sections), mode `all` stores ≥ 1 sheet whose frames all show `section:` and whose labels follow `section_stations` order.
- [ ] Mode `pick` with two station ids gives exactly those two frames, in survey order whatever order they were given in.
- [ ] `feet_per_inch: 0` resolves to `best_section_scale`; the result JSON has `scale`, `sheets`, `sections`, `kept`, `too_big`.
- [ ] `undo("sheets")` removes the generated sheets and the params blob.
- [ ] Regenerating keeps a sheet whose `auto.edited` is true.

**Verify:** `cargo test -p cave-wasm section_grid` → 3 passed.

**Steps:**

- [ ] **Step 1: Failing tests** — at the end of `crates/cave-wasm/src/sheets.rs` add (or extend an existing tests module there):

```rust
#[cfg(test)]
mod section_grid_tests {
    use super::*;

    fn open_pitfall() {
        let text = include_str!("../../cave-survey/tests/golden/PitfallCave.json");
        let mut v: serde_json::Value = serde_json::from_str(text).unwrap();
        v["sampleSections"] = serde_json::Value::Bool(true);
        assert!(!crate::open_demo(&v.to_string()).starts_with("error"));
    }

    fn params(mode: &str, stations: &[&str]) -> String {
        serde_json::json!({
            "group": "sections-1", "paper": "ANSI B -- 17 x 11", "turned": false, "feet_per_inch": 0.0,
            "metric": false, "mode": mode, "trip": "", "stations": stations, "hidden": [], "title": true, "values": {}
        })
        .to_string()
    }

    fn stored() -> Vec<SheetDef> {
        serde_json::from_str(&sheets_list()).unwrap()
    }

    #[test]
    fn section_grid_all_sketched_in_survey_order() {
        open_pitfall();
        let r: serde_json::Value = serde_json::from_str(&sheet_generate_sections(&params("all", &[]))).unwrap();
        assert!(r["sheets"].as_u64().unwrap() >= 1);
        assert!(r["scale"].as_f64().unwrap() > 0.0);
        let sheets = stored();
        let frames: Vec<_> = sheets.iter().flat_map(|s| s.frames.clone()).collect();
        assert!(frames.iter().all(|f| f.shows.starts_with("section:")));
        let order: Vec<String> = DOC.with(|d| {
            let doc = d.borrow();
            cave_scene::section_stations(doc.as_ref().unwrap(), true, false, &cave_scene::ViewFilter::default())
                .into_iter()
                .filter(|s| s.sketches > 0)
                .map(|s| s.label)
                .collect()
        });
        let labels: Vec<String> = frames.iter().map(|f| f.label.clone()).collect();
        assert_eq!(labels, order);
        assert!(crate::undo("sheets"));
        assert!(stored().is_empty());
        assert_eq!(sheet_gen_params("sections-1"), "null");
    }

    #[test]
    fn section_grid_pick_keeps_survey_order() {
        open_pitfall();
        let list = DOC.with(|d| cave_scene::section_stations(d.borrow().as_ref().unwrap(), true, false, &cave_scene::ViewFilter::default()));
        let (a, b) = (&list[5].id, &list[2].id);
        sheet_generate_sections(&params("pick", &[a, b]));
        let frames: Vec<_> = stored().into_iter().flat_map(|s| s.frames).collect();
        assert_eq!(frames.len(), 2);
        assert_eq!(frames[0].shows, format!("section:{}", list[2].id));
        assert_eq!(frames[1].shows, format!("section:{}", list[5].id));
    }

    #[test]
    fn section_grid_keeps_a_hand_edited_sheet() {
        open_pitfall();
        sheet_generate_sections(&params("all", &[]));
        let mut s = stored().remove(0);
        s.auto.as_mut().unwrap().edited = true;
        s.frames.truncate(1);
        assert_eq!(sheet_put(&serde_json::to_string(&s).unwrap()), "ok");
        let r: serde_json::Value = serde_json::from_str(&sheet_generate_sections(&params("all", &[]))).unwrap();
        assert!(r["kept"].as_array().unwrap().iter().any(|k| k == &serde_json::Value::String(s.id.clone())));
        assert_eq!(stored().into_iter().find(|x| x.id == s.id).unwrap().frames.len(), 1);
    }
}
```

Run: `cargo test -p cave-wasm section_grid`
Expected: compile error `cannot find function sheet_generate_sections`.

- [ ] **Step 2: Implement** — add to `sheets.rs` (imports: extend the `cave_sheet::sheetset::{...}` use with `SectionBox, SectionGen`):

```rust
fn sections_kind() -> String {
    "sections".into()
}

/// How a grid of sections is made; kept in the cave (under `sheetgen:<group>`) so Regenerate repeats it.
#[derive(Clone, Serialize, Deserialize)]
struct SectionGridParams {
    #[serde(default = "sections_kind")]
    kind: String,
    group: String,
    paper: String,
    #[serde(default)]
    turned: bool,
    /// Feet of cave per inch; 0 for the best fit.
    #[serde(default)]
    feet_per_inch: f64,
    /// Best fit picks among metric scales (the display unit is metric).
    #[serde(default)]
    metric: bool,
    /// `all` (every station with a sketch), `trip` (those of one trip) or `pick`.
    mode: String,
    /// The trip's id for `trip`.
    #[serde(default)]
    trip: String,
    /// Station ids for `pick` (ids, never labels).
    #[serde(default)]
    stations: Vec<String>,
    /// Cell extras switched off: `label`, `mark`, `lrud`, `border`.
    #[serde(default)]
    hidden: Vec<String>,
    #[serde(default = "yes_flag")]
    title: bool,
    #[serde(default)]
    values: Values,
}

fn yes_flag() -> bool {
    true
}

/// The sections a grid holds, in survey order, with how far each drawing reaches from its station.
fn section_boxes(doc: &Document, p: &SectionGridParams) -> Vec<SectionBox> {
    let f = cave_scene::ViewFilter::default();
    cave_scene::section_stations(doc, true, false, &f)
        .into_iter()
        .filter(|s| match p.mode.as_str() {
            "pick" => p.stations.contains(&s.id),
            "trip" => s.sketches > 0 && cave_scene::section_trip(doc, true, &s.id).is_some_and(|t| t.to_string() == p.trip),
            _ => s.sketches > 0,
        })
        .filter_map(|s| {
            let sec = cave_scene::section_at(doc, true, &s.id, false, &f)?;
            let pts = sec.sketches.iter().flat_map(|k| k.points.iter()).chain(sec.measured.iter());
            let mut e = [0.3_f64; 4];
            for q in pts {
                e[0] = e[0].max(-q[0]);
                e[1] = e[1].max(q[0]);
                e[2] = e[2].max(q[1]);
                e[3] = e[3].max(-q[1]);
            }
            Some(SectionBox { station: s.id, label: s.label, extent: e })
        })
        .collect()
}

/// Lays the chosen cross sections in a grid at one scale over as many sheets as they need and stores
/// them (see `SectionGridParams`, JSON). Sheets a person changed by hand are kept. Returns
/// `{sheets, sections, scale, kept, too_big}` or `error: ...`.
#[wasm_bindgen]
pub fn sheet_generate_sections(params: &str) -> String {
    let r = with_doc(|doc| {
        let mut p = serde_json::from_str::<SectionGridParams>(params).map_err(|e| e.to_string())?;
        p.kind = sections_kind();
        let paper = cave_sheet::papers().into_iter().find(|x| x.name == p.paper).ok_or("unknown paper")?;
        let boxes = section_boxes(doc, &p);
        let fpi = if p.feet_per_inch > 0.0 {
            p.feet_per_inch
        } else {
            sheetset::best_section_scale(&boxes, paper.name, p.turned, p.metric, p.title)
        };
        let made = sheetset::generate_sections(&SectionGen {
            sections: &boxes,
            paper: paper.name,
            turned: p.turned,
            feet_per_inch: fpi,
            group: &p.group,
            values: &p.values,
            hidden: &p.hidden,
            title: p.title,
        });
        let (cw, ch) = sheetset::section_cell(&boxes, fpi);
        let (pw, ph) = if p.turned { (paper.h, paper.w) } else { (paper.w, paper.h) };
        let too_big = !boxes.is_empty() && (cw > pw - 2.0 * cave_sheet::MARGIN_INCHES || ch > ph - 2.0 * cave_sheet::MARGIN_INCHES);
        let count = made.len();
        let (changes, kept) = sheetset::merge(&all(doc), made, &p.group);
        let mut actions = Vec::new();
        for c in changes {
            match c {
                Change::Put(s) => {
                    let text = serde_json::to_string(&s).map_err(|e| e.to_string())?;
                    actions.extend(blobs::put(doc, &format!("{PREFIX}{}", s.id), &text));
                }
                Change::Remove(id) => actions.extend(blobs::remove(doc, &format!("{PREFIX}{id}"))),
            }
        }
        let kept_params = serde_json::to_string(&p).map_err(|e| e.to_string())?;
        actions.extend(blobs::put(doc, &format!("{GEN_PREFIX}{}", p.group), &kept_params));
        apply(doc, actions)?;
        Ok(serde_json::json!({"sheets": count, "sections": boxes.len(), "scale": fpi, "kept": kept, "too_big": too_big}))
    });
    match r {
        Ok(v) => v.to_string(),
        Err(e) => format!("error: {e}"),
    }
}
```

If `MARGIN_INCHES` is not re-exported at the crate root, it is: `cave_sheet::MARGIN_INCHES` (see `crates/cave-sheet/src/lib.rs:16`). If `cave_scene` is not yet a dependency of `cave-wasm` it is (line 21 of its Cargo.toml).

- [ ] **Step 3: Run the tests**

Run: `cargo test -p cave-wasm section_grid`
Expected: 3 passed. Then `cargo test -p cave-wasm` → all pass.

- [ ] **Step 4: Commit**

```bash
cargo fmt -p cave-wasm
cargo clippy -p cave-wasm --all-targets -- -D warnings
python3 tools/make_code_index.py
git add crates/cave-wasm/src/sheets.rs docs/CODE-INDEX.md
git commit -m "cave-wasm: sheet_generate_sections (all sketched, by trip or picked; one undo)

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>"
```

```json:metadata
{"files": ["crates/cave-wasm/src/sheets.rs"], "verifyCommand": "cargo test -p cave-wasm section_grid", "acceptanceCriteria": ["mode all stores section frames in section_stations order", "mode pick gives exactly the picked stations in survey order", "fpi 0 uses best_section_scale; result has scale, sheets, sections, kept, too_big", "undo sheets removes sheets and params", "hand-edited sheet kept on regenerate"], "modelTier": "standard"}
```

---

### Task 7: Web engine bindings, `sheets` undo scope, Sheet panel undo

**Goal:** The web app can call the new engine function, knows about `shows`, and the Sheet panel has its own Undo/Redo for scope `sheets`.

**Files:**
- Modify: `apps/web/src/lib/engine.ts` (import list line 3; `Scope` line 45; `Viewframe` ~165; `PlacedFrame` ~212; sheet methods ~913-920)
- Modify: `apps/web/src/panels/SheetPanel.svelte` (bar ~370; `onKey`)

**Acceptance Criteria:**
- [ ] `npm run check` → 0 errors.
- [ ] Sheet panel bar shows `PanelUndo` for scope `sheets`; Ctrl/Cmd+Z in the panel calls `engine.undo('sheets')`, Shift+Ctrl/Cmd+Z calls `engine.redo('sheets')`.
- [ ] `engine.sheetGenerateSections(p)` returns the parsed result object or an `error: ...` string.

**Verify:** `cd apps/web && npm run check` → `svelte-check found 0 errors`.

**Steps:**

- [ ] **Step 1: Types and binding** — in `engine.ts`:

Add `sheet_generate_sections` to the big import list on line 3 (after `sheet_generate`).

Change `Scope` to:

```ts
export type Scope = 'profile' | 'section' | 'map' | 'stations' | 'notebook' | 'scans' | 'settings' | 'sheets';
```

Add to `interface Viewframe` after `label: string;`:

```ts
  /** What the frame shows: '' for the map, `section:<station id>` for that station's cross section. */
  shows: string;
```

Add the same `shows: string;` line to `interface PlacedFrame`.

After the `GenResult` interface add:

```ts
/** How a grid of cross sections is made (kept in the cave under the group). */
export interface SectionGridParams {
  kind?: 'sections';
  group: string;
  paper: string;
  turned: boolean;
  /** Feet of cave per inch; 0 for the best fit. */
  feet_per_inch: number;
  /** Best fit picks among metric scales. */
  metric: boolean;
  mode: 'all' | 'trip' | 'pick';
  /** The trip's id for mode `trip`. */
  trip: string;
  /** Station ids for mode `pick`. */
  stations: string[];
  /** Cell extras switched off: 'label' | 'mark' | 'lrud' | 'border'. */
  hidden: string[];
  title: boolean;
  values: Record<string, TitleValue>;
}
/** What laying out a section grid did. */
export interface SectionGridResult {
  sheets: number;
  sections: number;
  scale: number;
  kept: string[];
  too_big: boolean;
}
```

Add to the `engine` object after `sheetGenerate`:

```ts
  /** Lays cross sections in a grid at one scale and stores the sheets; sheets changed by hand are kept. */
  sheetGenerateSections: (p: SectionGridParams): SectionGridResult | string => {
    const r = sheet_generate_sections(JSON.stringify(p));
    return r.startsWith('error') ? r : (JSON.parse(r) as SectionGridResult);
  },
```

Also check `apps/web/src/lib/readonly.ts`: if it lists mutating engine methods that a read-only (class) student may not call, add `'sheetGenerateSections'` next to `'sheetGenerate'` in the same list (`grep -n "sheetGenerate" apps/web/src/lib/readonly.ts`).

- [ ] **Step 2: Panel undo** — in `SheetPanel.svelte` add the import:

```ts
  import PanelUndo from '../components/PanelUndo.svelte';
```

In the `.bar` div, add as its first child:

```svelte
    <PanelUndo scope="sheets" label="sheets" />
```

At the start of the existing `onKey(e: KeyboardEvent)` function body add:

```ts
    const mod = e.metaKey || e.ctrlKey;
    if (mod && e.key.toLowerCase() === 'z') {
      e.preventDefault();
      if (e.shiftKey) engine.redo('sheets');
      else engine.undo('sheets');
      changed();
      return;
    }
```

Import `changed` from `'../lib/cave.svelte'` if it is not imported yet. Check `PanelUndo.svelte`'s props (`grep -n "let {" apps/web/src/components/PanelUndo.svelte`) and match its prop names.

- [ ] **Step 3: Check and commit**

Run: `cd apps/web && npm run check`
Expected: 0 errors.

```bash
git add apps/web/src/lib/engine.ts apps/web/src/panels/SheetPanel.svelte apps/web/src/lib/readonly.ts
git commit -m "web: section grid engine binding; the Sheet panel gets its own undo and redo

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>"
```

(Leave `readonly.ts` out of `git add` if it did not change.)

```json:metadata
{"files": ["apps/web/src/lib/engine.ts", "apps/web/src/panels/SheetPanel.svelte"], "verifyCommand": "cd apps/web && npm run check", "acceptanceCriteria": ["svelte-check 0 errors", "Sheet panel has PanelUndo scope sheets and Ctrl/Cmd+Z / Shift+Ctrl/Cmd+Z handling", "engine.sheetGenerateSections returns result object or error string"], "modelTier": "standard"}
```

---

### Task 8: Draw section frames on sheets (screen, PNG, print)

**Goal:** `drawStoredSheet` draws a section frame as its station's sketches through the frame's transform, with the station mark and LRUD ticks unless hidden; the cell border and label come from the engine's shapes.

**Files:**
- Modify: `apps/web/src/lib/sheet-draw.ts` (`drawStoredSheet`)
- Modify: `apps/web/src/lib/sheet-export.ts:46`
- Modify: `apps/web/src/panels/SheetPanel.svelte` (both `drawStoredSheet` calls, ~217 and ~309)

**Acceptance Criteria:**
- [ ] `npm run check` → 0 errors.
- [ ] A section frame draws: every sketch of `sectionAt(station)` styled by kind; a cross at the station unless `hidden` has `mark`; small open circles at `measured` points unless `hidden` has `lrud`; no map walls or legs; no extra frame border or corner label from the web side (the engine's cell border/label shapes are the only ones).
- [ ] Map frames draw exactly as before.
- [ ] PNG/Print go through the same function (sheet-export passes the same lookup).

**Verify:** `cd apps/web && npm run check` → 0 errors; browser check in Task 10.

**Steps:**

- [ ] **Step 1: Change `drawStoredSheet`** — in `sheet-draw.ts` add `StationSection` to the type import from `./engine`, then change the signature to take a lookup as its last parameter:

```ts
export function drawStoredSheet(g: CanvasRenderingContext2D, sheet: RenderedSheet, scene: Scene | null, lines: ProfileSketch3d[], px: number, look: (kind: string, style?: string, pxPerM?: number) => Look, chosen = '', colour = false, section: (station: string) => StationSection | null = () => null): void {
```

Inside the `for (const f of sheet.frames)` loop, right after `g.clip();` and `const w = ...; const hidden = new Set(f.hidden);`, insert a section branch before `if (scene) {`:

```ts
    if (f.shows.startsWith('section:')) {
      const sec = section(f.shows.slice('section:'.length));
      if (sec) {
        drawStrokes(
          g,
          sec.sketches.map((k) => ({ id: k.id, kind: k.kind, points: k.points, widths: k.widths ?? undefined, closed: k.closed, text: k.text, style: k.style })),
          toPx,
          printLook,
          w,
          '',
          [],
        );
        if (!hidden.has('lrud')) {
          g.lineWidth = Math.max(1, px / 120);
          g.strokeStyle = colour ? look('passage-wall').color : ink;
          for (const m of sec.measured) {
            const [x, y] = toPx(m[0], m[1]);
            g.beginPath();
            g.arc(x, y, 0.025 * px, 0, Math.PI * 2);
            g.stroke();
          }
        }
        if (!hidden.has('mark')) {
          const [x, y] = toPx(0, 0);
          const s = 0.05 * px;
          g.lineWidth = Math.max(1, px / 100);
          g.strokeStyle = ink;
          g.beginPath();
          g.moveTo(x - s, y);
          g.lineTo(x + s, y);
          g.moveTo(x, y - s);
          g.lineTo(x, y + s);
          g.stroke();
        }
        g.strokeStyle = ink;
      }
      g.restore();
      if (f.id === chosen) {
        g.lineWidth = Math.max(1, px / 90);
        g.strokeStyle = '#188cff';
        g.strokeRect(f.rect[0] * px, H - f.rect[3] * px, (f.rect[2] - f.rect[0]) * px, (f.rect[3] - f.rect[1]) * px);
        g.strokeStyle = ink;
      }
      continue;
    }
```

Check the element type `drawStrokes` expects (`grep -n "export function drawStrokes" -A12 apps/web/src/lib/section-glyph.ts`) and the `SectionSketch` fields in `engine.ts` (`grep -n "export interface SectionSketch" -A12 apps/web/src/lib/engine.ts`); map `widths` (`number[] | null` in the engine type) to what `drawStrokes` takes.

- [ ] **Step 2: Pass the lookup from the panel and the export**

In `SheetPanel.svelte`, add near the other helpers:

```ts
  /** A station's cross section for a section frame (adjusted, gaps not filled, as the Cross Section panel shows it). */
  const sectionOf = (station: string) => engine.sectionAt(true, station, false);
```

and add `, sectionOf` as the last argument of both `drawStoredSheet(...)` calls.

In `sheet-export.ts:46` change the call to:

```ts
    if (g) drawStoredSheet(g, stored, scene, lines, dpi, looks({ pxPerMm: dpi / 25.4 }, true), '', sheetInk.colour, (station) => engine.sectionAt(true, station, false));
```

- [ ] **Step 3: Check and commit**

Run: `cd apps/web && npm run check`
Expected: 0 errors.

```bash
git add apps/web/src/lib/sheet-draw.ts apps/web/src/lib/sheet-export.ts apps/web/src/panels/SheetPanel.svelte
git commit -m "web: sheets draw section frames (sketches, station mark, LRUD ticks)

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>"
```

```json:metadata
{"files": ["apps/web/src/lib/sheet-draw.ts", "apps/web/src/lib/sheet-export.ts", "apps/web/src/panels/SheetPanel.svelte"], "verifyCommand": "cd apps/web && npm run check", "acceptanceCriteria": ["svelte-check 0 errors", "section frame draws sketches, mark and lrud unless hidden, no map walls/legs, no web-side border or corner label", "map frames unchanged", "export passes the same lookup"], "modelTier": "standard"}
```

---

### Task 9: Section grid ribbon tab, New section grid, pick mode

**Goal:** A person makes a section grid from the Sheets tab, then changes it from a "Section grid" contextual tab (Sections / Scale / Paper / Cell / Grid with Done); in Pick mode a checklist shows in the Sheet panel and clicking a station on the Map ticks or unticks it.

**Files:**
- Create: `apps/web/src/lib/section-grid.svelte.ts`
- Create: `apps/web/src/components/SectionGridTab.svelte`
- Modify: `apps/web/src/lib/cave.svelte.ts:44` (`PickKind`)
- Modify: `apps/web/src/lib/inspectors.ts:45` (add entry and import)
- Modify: `apps/web/src/components/SheetGroup.svelte` (part `sections`)
- Modify: `apps/web/src/components/Ribbon.svelte:128-133` (Sheets tab group)
- Modify: `apps/web/src/panels/SheetPanel.svelte` (pick on choose, checklist, map pick, Escape)

**Acceptance Criteria:**
- [ ] Sheets tab has a "Section grid" group whose button makes a grid of every sketched station (best fit, the Sheets tab's paper, metric when the unit is metric) and shows its first sheet in the Sheet panel.
- [ ] Choosing a section-grid sheet in the Sheet panel shows the "Section grid" contextual tab; its controls change the stored params and regenerate as one `sheets` edit each.
- [ ] The tab's groups fit the fixed ribbon height (each part is at most two 22 px rows plus the group name; uses `var(--ribbon-body)`).
- [ ] Pick mode: the panel shows a checklist of every station that can be cut (survey order, ticked = in the grid); ticking or a map click on a station toggles it and regenerates; Done or Escape ends pick mode and lets go of the tab.
- [ ] `npm run check` → 0 errors; `npm run test:commands` still passes.

**Verify:** `cd apps/web && npm run check && npm run test:commands` → 0 errors, commands check passes.

**Steps:**

- [ ] **Step 1: The store** — `apps/web/src/lib/section-grid.svelte.ts`:

```ts
// The section grid being worked on: which group of sheets, whether stations are being picked, and the
// actions the ribbon tab and the Sheet panel share. The grid itself lives in the cave (sheetgen:<group>).
import { cave, changed, setPick, clearPick } from './cave.svelte';
import { engine, type SectionGridParams, type SectionGridResult } from './engine';

/** The grid picked in the Sheet panel ('' when none), whether map clicks pick stations for it, and a grid the ribbon asked the panel to show. */
export const grid = $state({ group: '', picking: false, show: '' });

/** True when a sheet belongs to a section grid. */
export function isSectionGroup(group: string | undefined): boolean {
  if (!group) return false;
  const p = engine.sheetGenParams(group) as unknown as { kind?: string } | null;
  return p?.kind === 'sections';
}

/** The stored settings of a section grid, or null. */
export function gridParams(group: string): SectionGridParams | null {
  const p = engine.sheetGenParams(group) as unknown as SectionGridParams | null;
  return p && p.kind === 'sections' ? p : null;
}

/** Changes the grid's settings and lays it out again (one undoable edit). Returns what happened or an error. */
export function regrid(group: string, change: (p: SectionGridParams) => void): SectionGridResult | string {
  const p = gridParams(group);
  if (!p) return 'error: no such section grid';
  change(p);
  const r = engine.sheetGenerateSections(p);
  if (typeof r === 'string') engine.log('warn', 'sheet', r);
  else if (r.too_big) engine.log('warn', 'sheet', 'A section is bigger than the paper at this scale: pick a smaller scale or a bigger paper.');
  changed();
  return r;
}

/** A new grid of every sketched station; returns its group id, or an error. */
export function newSectionGrid(paper: string, metric: boolean): string {
  const taken = new Set(engine.sheetsList().map((s) => s.auto?.group ?? ''));
  let n = 1;
  while (taken.has(`sections-${n}`)) n++;
  const group = `sections-${n}`;
  const r = engine.sheetGenerateSections({ kind: 'sections', group, paper, turned: false, feet_per_inch: 0, metric, mode: 'all', trip: '', stations: [], hidden: [], title: true, values: {} });
  if (typeof r === 'string') return r;
  if (r.sections === 0) engine.log('info', 'sheet', 'No station has a section sketch yet: pick stations with Pick, or sketch in the Cross Section panel.');
  changed();
  return group;
}

/** Puts a station in the picked list or takes it out (mode becomes Pick). */
export function toggleStation(group: string, station: string) {
  regrid(group, (p) => {
    if (p.mode !== 'pick') {
      // start from what the grid shows now
      p.stations = engine.sheetsList().filter((s) => s.auto?.group === group).flatMap((s) => s.frames.map((f) => f.shows.replace('section:', '')));
      p.mode = 'pick';
    }
    p.stations = p.stations.includes(station) ? p.stations.filter((s) => s !== station) : [...p.stations, station];
  });
}

/** Shows the grid's tab. */
export function openGrid(group: string) {
  grid.group = group;
  setPick('sectiongrid', group);
}

/** Ends work on the grid (Done, Escape). */
export function doneGrid() {
  grid.picking = false;
  grid.group = '';
  if (cave.pick.kind === 'sectiongrid') clearPick();
}
```

- [ ] **Step 2: Pick kind and inspector** — in `cave.svelte.ts` line 44:

```ts
export type PickKind = '' | 'station' | 'leg' | 'splay' | 'halo' | 'viewframe' | 'scan' | 'sectiongrid';
```

In `inspectors.ts` add `import SectionGridTab from '../components/SectionGridTab.svelte';` and, after the `viewframe` entry:

```ts
  sectiongrid: {
    title: 'Section grid',
    groups: [
      { name: 'Sections', part: 'sections' },
      { name: 'Scale', part: 'scale' },
      { name: 'Paper', part: 'paper' },
      { name: 'Cell', part: 'cell' },
      { name: 'Grid', part: 'grid' },
    ],
    component: SectionGridTab,
  },
```

Run `grep -rn "PickKind\b" apps/web/src --include=*.ts --include=*.svelte` and fix any exhaustive `switch`/`Record<PickKind,...>` that now needs a `sectiongrid` case (svelte-check will name them).

- [ ] **Step 3: The tab** — `apps/web/src/components/SectionGridTab.svelte`:

```svelte
<script lang="ts">
  // The Section grid tab: which sections, the one scale they share, the paper, what each cell shows, Regenerate and Done.
  import { RefreshCw, Check } from '@lucide/svelte';
  import { cave } from '../lib/cave.svelte';
  import { engine } from '../lib/engine';
  import { orderedScales } from '../lib/sheet.svelte';
  import { doneGrid, grid, gridParams, regrid } from '../lib/section-grid.svelte';

  let { part }: { part: string; kind?: string } = $props();
  const p = $derived.by(() => {
    void cave.version;
    return grid.group ? gridParams(grid.group) : null;
  });
  const opts = $derived.by(() => {
    try {
      return engine.sheetOptions();
    } catch {
      return null;
    }
  });
  const scales = $derived(opts ? orderedScales(opts.scales, cave.units, p?.feet_per_inch ?? 0) : []);
  const trips = $derived.by(() => {
    void cave.version;
    try {
      return engine.notebookTrips();
    } catch {
      return [];
    }
  });
  const sheets = $derived.by(() => {
    void cave.version;
    return engine.sheetsList().filter((s) => s.auto?.group === grid.group);
  });
  const cells = $derived(sheets.reduce((n, s) => n + s.frames.length, 0));
  const fitLabel = $derived(sheets[0]?.frames[0] ? scales.find((s) => Math.abs(s.feet_per_inch - sheets[0].frames[0].feet_per_inch) < 1e-6)?.label ?? '' : '');
  const set = (change: Parameters<typeof regrid>[1]) => grid.group && regrid(grid.group, change);
  const extra = (k: string) => !(p?.hidden ?? []).includes(k);
  const toggleExtra = (k: string, on: boolean) => set((q) => void (q.hidden = on ? q.hidden.filter((h) => h !== k) : [...q.hidden, k]));
</script>

{#if !p}
  <div class="row muted">No section grid picked.</div>
{:else if part === 'sections'}
  <div class="col">
    <div class="row">
      <button class="pick" class:on={p.mode === 'all'} onclick={() => { grid.picking = false; set((q) => void (q.mode = 'all')); }}>All sketched</button>
      <button class="pick" class:on={p.mode === 'pick'} onclick={() => { grid.picking = true; set((q) => void (q.mode = 'pick')); }}>Pick ({p.mode === 'pick' ? p.stations.length : cells})</button>
    </div>
    <div class="row">
      <button class="pick" class:on={p.mode === 'trip'} onclick={() => { grid.picking = false; set((q) => { q.mode = 'trip'; if (!q.trip && trips[0]) q.trip = trips[0].id; }); }}>By trip</button>
      <select value={p.trip} disabled={p.mode !== 'trip'} onchange={(e) => set((q) => void (q.trip = e.currentTarget.value))} aria-label="Trip">
        {#each trips as t}<option value={t.id}>{t.name || t.date || t.id}</option>{/each}
      </select>
    </div>
  </div>
{:else if part === 'scale'}
  <div class="col">
    <select value={p.feet_per_inch} onchange={(e) => set((q) => void (q.feet_per_inch = Number(e.currentTarget.value)))} aria-label="Scale">
      <option value={0}>Best fit{fitLabel ? `: ${fitLabel}` : ''}</option>
      {#each scales as s}<option value={s.feet_per_inch}>{s.label}</option>{/each}
    </select>
    <span class="muted">Same scale every cell</span>
  </div>
{:else if part === 'paper'}
  <div class="col">
    <select value={p.paper} onchange={(e) => set((q) => void (q.paper = e.currentTarget.value))} aria-label="Paper">
      {#each opts?.papers ?? [] as pp}<option value={pp.name}>{pp.name}</option>{/each}
    </select>
    <span class="muted">{cells} cells · {sheets.length} sheet{sheets.length === 1 ? '' : 's'}</span>
  </div>
{:else if part === 'cell'}
  <div class="grid2">
    <label><input type="checkbox" checked={extra('label')} onchange={(e) => toggleExtra('label', e.currentTarget.checked)} /> Label</label>
    <label><input type="checkbox" checked={extra('lrud')} onchange={(e) => toggleExtra('lrud', e.currentTarget.checked)} /> LRUD ticks</label>
    <label><input type="checkbox" checked={extra('mark')} onchange={(e) => toggleExtra('mark', e.currentTarget.checked)} /> Station mark</label>
    <label><input type="checkbox" checked={extra('border')} onchange={(e) => toggleExtra('border', e.currentTarget.checked)} /> Border</label>
  </div>
{:else if part === 'grid'}
  <div class="row">
    <button class="tool" title="Lay the grid out again (sheets you changed by hand are kept)" onclick={() => set(() => {})}><RefreshCw size={22} strokeWidth={1.6} /><span>Regenerate</span></button>
    <button class="tool" title="Done (Esc)" onclick={doneGrid}><Check size={22} strokeWidth={1.6} /><span>Done</span></button>
  </div>
{/if}

<style>
  .row { display: flex; align-items: center; gap: 4px; height: 22px; font-size: 12px; white-space: nowrap; }
  .col { display: flex; flex-direction: column; justify-content: center; gap: 4px; height: 100%; font-size: 12px; min-width: 150px; overflow: hidden; }
  .grid2 { display: grid; grid-template-columns: auto auto; gap: 4px 10px; align-content: center; height: 100%; font-size: 12px; white-space: nowrap; }
  .muted { color: var(--muted); font-size: 11px; }
  select { height: 22px; box-sizing: border-box; padding: 0 6px; background: var(--panel-2); color: var(--text); border: 1px solid var(--line); border-radius: var(--radius); font: inherit; min-width: 0; }
  .pick { height: 22px; padding: 0 8px; font: inherit; font-size: 12px; color: var(--text); background: var(--panel-2); border: 1px solid var(--line); border-radius: var(--radius); cursor: pointer; }
  .pick.on { border-color: var(--accent); background: color-mix(in srgb, var(--accent) 22%, var(--panel-2)); }
  .tool { display: flex; flex-direction: column; align-items: center; gap: 4px; min-width: 58px; box-sizing: border-box; height: calc(var(--ribbon-body) - 1px); justify-content: center; overflow: hidden; padding: 4px 8px; background: none; border: 0; border-radius: var(--radius); cursor: pointer; font-size: 12px; color: var(--text); }
  .tool:hover { background: var(--panel-2); }
</style>
```

Check the notebook trips binding (`grep -n "notebookTrips" -A2 apps/web/src/lib/engine.ts`) and use its real field names for id/name/date in the `<option>`.

- [ ] **Step 4: Sheets tab button** — in `SheetGroup.svelte`, change the prop type to `part: 'paper' | 'title' | 'pieces' | 'save' | 'sections'`, import `{ Grid3x3 }` from `@lucide/svelte` and `{ grid, newSectionGrid }` from `'../lib/section-grid.svelte'`, and add before the final `{:else}`:

```svelte
{:else if part === 'sections'}
  <div class="btns">
    <button class="tool" title="A sheet of cross sections in a grid, all at one scale: every station with a section sketch to start with" onclick={() => {
      const paper = opts?.papers[sheet.paper]?.name ?? '';
      const g = newSectionGrid(paper, cave.units === 'metric');
      if (g.startsWith('error')) tell(g);
      else { grid.show = g; showPanel('sheet'); }
    }}><Grid3x3 size={22} strokeWidth={1.6} /><span>New section grid</span></button>
  </div>
```

In `Ribbon.svelte` Sheets tab (line ~131), add after the `Show` group:

```ts
      { name: 'Section grid', items: [], custom: SheetGroup, props: { part: 'sections' } },
```

- [ ] **Step 5: Sheet panel** — in `SheetPanel.svelte`:

Imports:

```ts
  import { grid, isSectionGroup, openGrid, doneGrid, gridParams, toggleStation } from '../lib/section-grid.svelte';
  import { setPick } from '../lib/cave.svelte';
```

When the ribbon asks for a new grid (`grid.show`), choose its first sheet once it is in `stored`; when a sheet is chosen, a grid's sheet shows the grid's tab and any other sheet lets go of it. The second effect tracks only `chosen`, so a refresh of `stored` never closes the tab:

```ts
  // the ribbon asked to show a new grid: choose its first sheet once it is stored
  $effect(() => {
    const want = grid.show;
    const list = stored;
    if (!want) return;
    const first = list.find((d) => d.auto?.group === want);
    if (first) untrack(() => { grid.show = ''; chosen = first.id; });
  });
  // choosing a sheet: a grid's sheet shows the grid's tab, any other lets go of it
  $effect(() => {
    const id = chosen;
    untrack(() => {
      const g = stored.find((d) => d.id === id)?.auto?.group;
      if (g && isSectionGroup(g)) openGrid(g);
      else if (grid.group && !grid.show) doneGrid();
    });
  });
```

Map pick: while picking, a station picked anywhere (the Map) toggles it in the grid and the tab comes back:

```ts
  $effect(() => {
    const { kind, id } = cave.pick;
    if (!grid.picking || kind !== 'station' || !id) return;
    untrack(() => {
      toggleStation(grid.group, id);
      setPick('sectiongrid', grid.group);
    });
  });
```

Before relying on this, confirm a map click on a station calls `setPick`/`togglePick('station', <station id>)` with the station's id (not its label): `grep -n "togglePick('station'\|setPick('station'" -r apps/web/src`. If it passes a label, look the id up with `engine.sectionStations(true, false).find((s) => s.label === id)?.id`.

Checklist (only while picking): add inside the `.sheetpanel` div after the `.bar` div:

```svelte
  {#if grid.picking && grid.group}
    {@const p = gridParams(grid.group)}
    <div class="picklist" role="group" aria-label="Stations in the grid">
      <div class="muted">Pick stations (or click them on the map)</div>
      {#each engine.sectionStations(true, false) as s (s.id)}
        <label><input type="checkbox" checked={p?.stations.includes(s.id) ?? false} onchange={() => toggleStation(grid.group, s.id)} /> {s.label}{s.sketches ? '' : ' ·'}</label>
      {/each}
    </div>
  {/if}
```

with style:

```css
  .picklist { position: absolute; top: 40px; left: 8px; bottom: 28px; width: 120px; overflow: auto; z-index: 2; background: var(--panel); border: 1px solid var(--line); border-radius: var(--radius); padding: 6px; font-size: 12px; display: flex; flex-direction: column; gap: 2px; }
  .picklist .muted { color: var(--muted); font-size: 11px; margin-bottom: 4px; }
```

Escape: at the start of `onKey`, before the undo handling, add:

```ts
    if (e.key === 'Escape' && grid.group) {
      doneGrid();
      return;
    }
```

(Keep the panel's existing Escape behaviour for viewframes working: if `onKey` already handles Escape for `vf.inside`, put this branch after that one.)

`void cave.version` must be read wherever the checklist reads the params so it refreshes after each edit; the `{@const}` above re-runs because `toggleStation` calls `changed()`; if it does not refresh, wrap the checklist data in a `$derived.by(() => { void cave.version; ... })`.

- [ ] **Step 6: Check and commit**

Run: `cd apps/web && npm run check && npm run test:commands`
Expected: 0 errors; commands check passes.

```bash
git add apps/web/src/lib/section-grid.svelte.ts apps/web/src/components/SectionGridTab.svelte apps/web/src/lib/cave.svelte.ts apps/web/src/lib/inspectors.ts apps/web/src/components/SheetGroup.svelte apps/web/src/components/Ribbon.svelte apps/web/src/panels/SheetPanel.svelte
git commit -m "web: Section grid tab, New section grid, and picking stations from a list or the map

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>"
```

Note: `apps/web/src/lib/workspace.svelte.ts` is NOT touched by this task (it holds unrelated uncommitted handbook work); do not add it.

```json:metadata
{"files": ["apps/web/src/lib/section-grid.svelte.ts", "apps/web/src/components/SectionGridTab.svelte", "apps/web/src/lib/cave.svelte.ts", "apps/web/src/lib/inspectors.ts", "apps/web/src/components/SheetGroup.svelte", "apps/web/src/components/Ribbon.svelte", "apps/web/src/panels/SheetPanel.svelte"], "verifyCommand": "cd apps/web && npm run check && npm run test:commands", "acceptanceCriteria": ["Sheets tab New section grid makes a best-fit grid of sketched stations and shows it", "choosing a section-grid sheet shows the Section grid tab; controls regenerate as one sheets edit", "tab parts fit the fixed ribbon height", "pick mode checklist and map click toggle stations; Done/Escape end it", "svelte-check 0 errors and test:commands passes"], "modelTier": "complex"}
```

---

### Task 10: Full checks, browser pass, design record

**Goal:** Everything passes the project's pre-commit checks, the feature works in the real app on Pitfall (and does not break Plumbline Pit), and `docs/DESIGN.md` records the decisions.

**Files:**
- Modify: `docs/DESIGN.md` (append a dated section)

**Acceptance Criteria:**
- [ ] `cargo fmt --check -p cave-samples -p cave-sheet -p cave-wasm`, `cargo clippy --all-targets -- -D warnings`, `cargo test`, the wasm32 build line from `CLAUDE.md` plus `-p cave-samples -p cave-sheet`, `python3 tools/make_code_index.py --check`, and `npx svelte-check` in `apps/web` all succeed.
- [ ] In the dev app (`npm run dev` in `apps/web`, http://localhost:5173) on a fresh demo Pitfall: the Cross Section panel shows a sample sketch at a station; Sheets > New section grid shows a sheet of cells with walls, a station cross, LRUD circles, labels and borders, and a scale bar; changing Scale changes every cell; Pick + clicking two stations on the Map leaves a grid of those two; each Cell checkbox hides its extra; the Sheet panel's Undo restores the previous grid; PNG export shows the same picture.
- [ ] On demo Plumbline Pit, New section grid with Pick of two shaft stations draws without errors in the console.
- [ ] `docs/DESIGN.md` has a "2026-12-03: Section grid sheets" entry.

**Verify:** the commands above, each exit code 0; screenshots taken during the browser pass.

**Steps:**

- [ ] **Step 1: Run every check**

```bash
export PATH=/opt/homebrew/opt/rustup/bin:$PATH
cargo fmt --check -p cave-samples -p cave-sheet -p cave-wasm
cargo clippy --all-targets -- -D warnings
cargo test
cargo build --target wasm32-unknown-unknown -p cave-id -p cave-store -p cave-log -p cave-geom -p cave-doc -p cave-survey -p cave-notebook -p cave-scans -p cave-pattern -p cave-snap -p cave-geo -p cave-oplog -p cave-lidar -p cave-samples -p cave-sheet
python3 tools/make_code_index.py --check
cd apps/web && npx svelte-check
```

Expected: every command exits 0. Fix anything that fails in the task that owns the file, then re-run.

- [ ] **Step 2: Browser pass** — start the dev server through the app's preview (`.claude/launch.json` entry running `npm run dev` in `apps/web`, port 5173), open a fresh demo Pitfall, and walk through each item of the second acceptance criterion, taking a screenshot of the Sheet panel after New section grid and after Pick. Read the console for errors (`read_console_messages` with `onlyErrors`). Then open demo Plumbline Pit and do the Plumbline criterion.

- [ ] **Step 3: Design record** — append to `docs/DESIGN.md`:

```markdown
## 2026-12-03: Section grid sheets

- A viewframe can show a station's cross section (`Viewframe.shows = "section:<station id>"`); an
  old sheet without the field reads as a map frame. A section grid is ordinary sheets of such frames
  made by `cave_sheet::sheetset::generate_sections`: one cell size (the union of every picked
  section's reach) and one scale for every cell, row by row in survey order, more sheets when they do
  not fit, title block on the first, a scale bar on each, no north arrow. Best fit is the most
  detailed scale of the display unit's kind that leaves three columns. The grid's settings (all
  sketched / by trip / picked station ids, scale, paper, hidden cell extras) are kept under
  `sheetgen:<group>`, so Regenerate repeats it and hand-edited sheets are kept.
- Section Grid tab (contextual, while a grid's sheet is chosen): Sections, Scale, Paper, Cell (label,
  station mark, LRUD ticks, border), Grid (Regenerate, Done/Escape). Pick shows a station checklist
  in the Sheet panel and a map click ticks a station. The Sheet panel now has its own Undo/Redo
  (scope `sheets`).
- Demo Pitfall opens with sample cross-section sketches (`cave-samples`, seeded from station ids):
  curvy walls through the measured outline, ledges, water, breakdown, sediment and formations. They
  are ordinary sketches (erasable) and one Undo in the Cross Section panel removes them all.
- Not done: per-row cell heights, dragging one cell, sections inset on a map sheet.
```

- [ ] **Step 4: Commit**

```bash
git add docs/DESIGN.md
git commit -m "docs: section grid sheets decision record

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>"
```

```json:metadata
{"files": ["docs/DESIGN.md"], "verifyCommand": "cargo test && cd apps/web && npx svelte-check", "acceptanceCriteria": ["fmt, clippy, cargo test, wasm32 build, index check and svelte-check all exit 0", "browser pass on Pitfall: sample sketch, New section grid cells with extras and scale bar, scale change, map pick, cell toggles, panel undo, PNG", "Plumbline Pit pick of two shaft stations draws with no console errors", "DESIGN.md has the 2026-12-03 entry"], "modelTier": "standard"}
```

---

## Self-review notes

- Spec coverage: Part 1 (Tasks 1-3), model and render (Task 4), generator and best fit (Task 5), storage and station resolution (Task 6), undo scope and bindings (Task 7), rendering (Task 8), UI and pick (Task 9), tests and checks (each task + Task 10). Units: no lengths are typed in this feature (scales are picks), so no `LengthField` is needed. Property registry: sheets and frames are not registry objects (spec section "UI").
- Task 5's Verify counts 6 tests in `tests/sections.rs` (3 from Task 4, 3 from Task 5).
