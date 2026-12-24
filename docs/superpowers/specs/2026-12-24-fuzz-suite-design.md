# Whole-app fuzz suite

Date: 2026-12-24. Branch `feat/fuzz-suite` (cut from `feat/sheet-tools`). Nathan (2026-12-23): "fuzz test the entirety
CaveCAD to make sure it's robust enough to handle errant inputs, cancelled inputs, and the like. we can automate that and
run a handful of different seeds"; he chose Playwright for the interface fuzzer and to build the suite after Map Style
and the sheet tools. Built overnight with his blanket go-ahead: the decisions below are Claude's calls for review.

## Shape (house pattern)

Every fuzzer copies `crates/cave-sqlite/tests/fuzz.rs`: a tiny seeded LCG, seed from `FUZZ_SEED` (fixed default so CI-
style runs are stable), `catch_unwind` per case, a failure message that prints the seed and the failing input so it can
be replayed, no new dependencies, each test well under a few seconds in debug.

## Engine fuzzers (Rust, this branch)

- F1 **Survey imports** (`crates/cave-formats/tests/fuzz.rs`): mutate the real test files (golden cases, real-data
  fixtures) — byte flips, truncations, duplicated/deleted/swapped lines, junk numbers (NaN, inf, 1e309, -0), wrong
  encodings, huge lines — and generate random survey-ish text per format (Compass .dat, Walls .srv, Survex .svx, Therion
  .th, CSV, TopoDroid ZIP). Invariant: never panics; returns a refusal or a survey whose numbers are finite.
- F2 **Edits from other devices** (`crates/cave-doc/tests/fuzz_ops.rs`): random valid op sequences from several actors
  applied in shuffled orders converge; junk ops (unknown fields, wrong value types, references to missing ids,
  duplicates, replays, out-of-order clocks, truncated serialized ops) are refused or ignored without panic and never
  corrupt the document.
- F3 **Engine doors** (`crates/cave-wasm/src/fuzz_doors.rs`, an in-crate test: the style and sheet doors live in private modules): on Pitfall Cave and Plumbline Pit, random
  sequences of the doors the app calls — drawing, editing and deleting lines, notebook edits, station edits, sheets and
  frames, Map Style, undo/redo in every scope (including with nothing to undo), opening/new cave — with junk ids, junk
  JSON, NaN/inf numbers, empty and huge strings. "Cancelled input" is modelled as interrupted sequences: begin a group
  and never end it, undo mid-edit, delete the thing being edited, edit a deleted id. Invariant: no panic; every door
  returns `ok`/a value or an `error: …` string; after each step the scene, palette and sheet doors still answer.

## Runner

`tools/fuzz.sh [seeds…]` runs every fuzz test with each seed (default: the fixed seed plus 4 random ones it prints),
reports per-test pass/fail with the seed to replay, and exits non-zero on any failure.

## Interface fuzzer (Playwright) — waiting for Nathan

Needs `npm i -D @playwright/test` and a browser download, so it waits for Nathan's go-ahead in the morning. Plan: a
seeded monkey that drives the dev build (random clicks, keys, drags, Escape mid-tool, panel close/reopen, ribbon tabs,
tool switching), fails on console errors/unhandled rejections/engine panics (`readonly.ts` fault) or a frozen page, and
replays by seed; `tools/fuzz.sh --ui` runs it.
