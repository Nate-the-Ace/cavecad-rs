# Op-log cave file format v2: implementation plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers-extended-cc:subagent-driven-development (recommended) or superpowers-extended-cc:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** ship the "decide now" core of the v2 cave file (transactions, content hashes, display metadata, carry-through of unknown data, a museum of golden files, a hardened schema) with a lossless v1 to v2 upgrade, and, independently, the browser-storage safety fixes and the testing SOPs.

**Status (2026-12-01):** Part A is implemented on `feat/oplog-v2` (tasks A8 and the v1 museum were dropped: the owner said all existing data is test data; the museum starts at v2; browser stage B1 and the follow-ons in Part D are not built). Part C: property, fuzz and differential tests exist in `crates/cave-sqlite/tests`.

**Spec:** `docs/superpowers/specs/2026-12-01-oplog-format-v2-design.md` (read it first, including section 9, the self-review, and section 10, the open questions: tasks marked **needs Q#** wait on the owner's answer; each has a proposed default so work can start).

**Architecture:** all rules live in the wasm32-safe core `cave-oplog` (canonical encoding, hashing, row model, upgrade logic, upcasters, verification); `cave-sqlite` is the native store; the browser keeps sqlite-wasm and asks the engine (`cave-wasm` `oplog_*`) for everything that is not plain SQL, so native and browser write the same bytes. No SQLite function is used for hashing (sqlite-wasm has none).

**Tech stack:** Rust 2024, rusqlite 0.43 (bundled), sha2 0.10 (already in `cave-oplog`), `proptest` (new dev-dependency of `cave-oplog` and `cave-sqlite`), TypeScript + sqlite-wasm 3.54.1, `node --experimental-strip-types` checks.

## Three independent parts

- **Part A: v2 core** (tasks A0-A13). Ships as one release. A0 must land first and alone.
- **Part B: browser storage** (tasks B1-B7). No format change. Can ship before Part A (spec Q4 proposes this).
- **Part C: testing SOPs** (tasks C1-C3). Used by Part A; the property and fuzz tests are written against the v1 code in C1-C2 *first* so they prove the v2 work keeps behaviour.
- **Part D: follow-ons** (D1-D7, outlined only; each gets its own plan when started).

Order inside the release: A0, C1, C2, then A1...A13. Part B in parallel by a different session (it touches `apps/web/src/lib/shelf.svelte.ts`, `cavedb.ts` consumers and new `apps/web/src/lib/storage-guard.ts`, never the Rust crates, so there are no shared files with Part A except `shelf.svelte.ts` in B1/A12; do B first or rebase).

## Conventions

- Environment: `export PATH=/opt/homebrew/opt/rustup/bin:$PATH` before any cargo command (CLAUDE.md).
- Per task: write the failing test, run it and see it fail, write the code, run it and see it pass, run the task's checks, commit. Commits end with the line `Co-Authored-By: Claude Sonnet 5.5 <noreply@anthropic.com>`.
- Checks per Rust task: `cargo fmt -p <crate>` (never the whole workspace), `cargo clippy --all-targets -- -D warnings`, `cargo test`. Per task touching public items: `python3 tools/make_code_index.py` and commit the result. Wasm line from CLAUDE.md after core changes. Web tasks: `cd apps/web && npx svelte-check --tsconfig ./tsconfig.json && npm test`. CI is off, so these are run by hand.
- Stage only files you changed. Never add entrance-coordinate stripping (CLAUDE.md).
- `FORMAT_VERSION` is bumped to 2 only in task A9, after everything it relies on exists, so main is never half-v2.

## File structure

New:
- `crates/cave-oplog/src/canon.rs`: canonical JSON and op bytes, `op_hash`.
- `crates/cave-oplog/src/txn.rs`: `Txn`, `TxnMeta`, grouping, `undoes` chains, revert planning.
- `crates/cave-oplog/src/upcast.rs`: payload version registry and chain runner.
- `crates/cave-oplog/src/verify.rs`: set hash, checkpoints, `verify`, warnings.
- `crates/cave-oplog/src/upgrade.rs`: v1 rows to v2 rows (pure, store-independent).
- `crates/cave-oplog/src/schema_v2.rs`: `SCHEMA_V2_SQL`, `PRAGMAS_V2`, level flags.
- `crates/cave-oplog/tests/museum/` (golden files, `MANIFEST.sha256`), `crates/cave-oplog/tests/museum.rs`.
- `crates/cave-oplog/tests/props.rs` (property tests), `tests/fuzz.rs` (corruption fuzzer), `tests/differential.rs`.
- `crates/cave-doc/tests/field-names.lock`, `crates/cave-doc/tests/field_names.rs`.
- `apps/web/src/lib/storage-guard.ts` (Part B), `apps/web/tests/storageguard.check.ts`, `apps/web/tests/museum.check.ts`.

Modified: `crates/cave-oplog/src/{lib,row,store,memory,log,legacy,error}.rs`, `crates/cave-sqlite/src/lib.rs`,
`crates/cave-wasm/src/lib.rs` (`oplog_*`, outbox), `crates/cave-doc/src/{document,history}.rs` (txn production),
`apps/web/src/lib/{cavedb,cavefile,cavedb-browser,shelf.svelte,engine,files}.ts`, `CLAUDE.md` (one paragraph), the v1 spec (a pointer).

---

## Part A: v2 core

### Task A0: museum v1 (first, alone, before any v2 code)

**Files:** create `crates/cave-oplog/tests/museum.rs`, `crates/cave-oplog/tests/museum/MANIFEST.sha256`,
`crates/cave-oplog/tests/museum/v1/{PitfallCave,FingerprintCave,PlumblinePit,StairstepCave}.cavecad` and `.expected`.
`cave-oplog` gets dev-dependencies `cave-sqlite`, `cave-fixture`, `cave-survey` is not needed (fixtures come from
`crates/cave-survey/tests/golden/*.json` as in `crates/cave-sqlite/tests/oplog.rs`).

- [ ] **Step 1: write the museum test (it fails: no files).**
```rust
// crates/cave-oplog/tests/museum.rs
const VERSIONS: &[&str] = &["v1"]; // append "v2" in A9; never remove
#[test]
fn every_golden_file_loads_upgrades_and_replays_to_its_digest() {
    for v in VERSIONS { for f in std::fs::read_dir(dir(v)).unwrap().flatten()
        .filter(|f| f.path().extension().is_some_and(|e| e == "cavecad")) {
        let bytes = std::fs::read(f.path()).unwrap();
        let expected = std::fs::read_to_string(f.path().with_extension("expected")).unwrap();
        assert_eq!(digest_of(&bytes), expected.trim(), "{:?}", f.path());
    } }
}
#[test]
fn nothing_in_the_museum_was_changed() { /* sha256 of every file == MANIFEST.sha256 line, and every file is listed */ }
```
`digest_of(bytes)`: open through `cave_sqlite::CaveFile::from_bytes` (A9 swaps in the upgrading opener), `load_document`,
`Document::snapshot()`, sort ops by `format!("{op:?}")`, sha256 of the joined text. Put `digest_of` in a shared test
helper `tests/common/mod.rs` so A9 can reuse it unchanged.
- [ ] **Step 2: run** `cargo test -p cave-oplog --test museum` -> FAIL (`No such file or directory`).
- [ ] **Step 3: generate.** `MUSEUM_ADD=v1 cargo test -p cave-oplog --test museum generate_v1 -- --ignored` runs a test marked
  `#[ignore]` that, for each of the four sample caves, writes `save_document` + `to_file_bytes()` from the **current v1
  code** to `museum/v1/<Cave>.cavecad`, writes `.expected`, appends to `MANIFEST.sha256`, and **refuses to overwrite** an
  existing file (`assert!(!path.exists())`). Run it once.
- [ ] **Step 4: run** `cargo test -p cave-oplog --test museum` -> 2 passed. `ls crates/cave-oplog/tests/museum/v1` -> 8 files.
- [ ] **Step 5: checks, commit** `test(oplog): the museum, with the v1 golden files generated from the shipped format`.
  Expected `git status`: only the new test files and the 8 + 1 data files; nothing in `src/`.

### Task A1: canonical encoding and `op_hash` (spec D2)

**Files:** create `crates/cave-oplog/src/canon.rs`; modify `lib.rs` (`pub mod canon;`).

- [ ] **Step 1: tests first** (in `canon.rs` `#[cfg(test)]`):
```rust
#[test] fn json_is_canonical() {
    for (input, want) in [
        (r#"{"b":1,"a":[true,null,"x"]}"#, r#"{"a":[true,null,"x"],"b":1}"#),
        (r#"{ "v" : 1.0 }"#, r#"{"v":1}"#), (r#"{"v":1e0}"#, r#"{"v":1}"#), (r#"{"v":-0}"#, r#"{"v":0}"#),
        (r#"{"v":0.30000000000000004}"#, r#"{"v":0.30000000000000004}"#), (r#"{"v":1e21}"#, r#"{"v":1e+21}"#),
        (r#"{"v":1e-7}"#, r#"{"v":1e-7}"#), (r#"{"v":"é\u0001\n\"\\"}"#, "{\"v\":\"é\\u0001\\n\\\"\\\\\"}"),
    ] { assert_eq!(canon_json(input).unwrap(), want, "{input}"); }
    assert!(canon_json(r#"{"a":1,"a":2}"#).is_err(), "duplicate keys");
    assert!(canon_json("{").is_err());
}
#[test] fn the_same_op_hashes_equal_however_its_payload_was_written() { /* spaces, key order, 1.0 vs 1 */ }
#[test] fn known_answers_never_change() { /* five fixed OpRows -> five fixed lowercase hex hashes pasted from the first run, then frozen */ }
#[test] fn hash_ignores_txn_recorded_at_and_n() { /* build two OpRows differing only in those -> equal */ }
```
- [ ] **Step 2:** `cargo test -p cave-oplog canon` -> FAIL (module missing).
- [ ] **Step 3: implement.** `canon_json(text) -> Result<String, OplogError>`: parse with a small strict parser of our
  own (do not rely on `serde_json::Value` for key order or number text: it merges duplicates and loses `-0`): tokens ->
  tree `enum J {Null, Bool, Num(f64), Str, Arr, Obj(Vec<(String,J)>)}`, reject duplicate keys, then write per spec D2.
  Number writer: `if x.fract()==0.0 && x.abs()<=9007199254740992.0 { (x as i64).to_string() } else { es_number(x) }`,
  `es_number` uses `format!("{:e}", x)` to get digits and exponent, then lays out per ECMAScript `Number::toString`
  (exponent form when exponent < -6 or >= 21, `e+21`/`e-7`). `op_bytes(row)`, `op_hash(row) -> [u8;32]` per spec.
- [ ] **Step 4:** `cargo test -p cave-oplog canon` -> all pass. Add the frozen known answers now (paste the values the first
  passing run printed through `assert_eq!(hex, "...")`, review them once by hand against `shasum -a 256` of the byte string
  built in the test, then never edit them).
- [ ] **Step 5:** wasm32 build line (CLAUDE.md), fmt/clippy, index, commit `feat(oplog): canonical op encoding and content hash`.

### Task A2: schema v2 and the sqlite-wasm probe (spec D6, section 7)

**Files:** create `crates/cave-oplog/src/schema_v2.rs`; modify `lib.rs`.

- [ ] **Step 1: test** `crates/cave-sqlite/tests/schema_v2.rs`: create an in-memory database with `SCHEMA_V2_SQL`; assert
  `PRAGMA application_id` = `1128481092`, `user_version` = 2; inserting a payload `{` fails (`json_valid`); `UPDATE
  cave_ops` aborts; `DELETE` aborts, but succeeds after `INSERT INTO meta VALUES('prune_token','1')` inside a transaction;
  a table created without `STRICT` is not present (`SELECT count(*) FROM sqlite_master WHERE sql NOT LIKE '%STRICT%' AND
  type='table' AND name NOT LIKE 'sqlite_%'` = 0); inserting kind `Move` fails the shape check, kind `move` succeeds.
- [ ] **Step 2:** `cargo test -p cave-sqlite --test schema_v2` -> FAIL.
- [ ] **Step 3:** write `SCHEMA_V2_SQL` exactly as in spec section 7 (pragmas set by `PRAGMAS_V2`; triggers last).
- [ ] **Step 4:** pass. Add `apps/web/tests/schemav2.check.ts` that runs the same assertions through sqlite-wasm in node
  (`import sqliteInit from '@sqlite.org/sqlite-wasm'`), reading the SQL from a generated JSON file written by a Rust test
  (`crates/cave-oplog/tests/data/schema_v2.sql`, committed, compared byte-for-byte to the const by a Rust test so the two
  cannot drift). Expected node output: `schemav2 ok`. Add `"test:schemav2"` to `apps/web/package.json` and to `npm test`.
- [ ] **Step 5:** checks, commit `feat(oplog): the hardened v2 schema`.

### Task A3: row model v2 and tolerant decoding (spec D4 items 2, 4)

**Files:** modify `crates/cave-oplog/src/row.rs`, `legacy.rs`, `error.rs`; create `upcast.rs`.

- [ ] **Step 1: tests:** (a) `decode` of a row with kind `move` returns `Decoded::Opaque`; an unknown field name returns
  Opaque; `pv = 9` returns Opaque; a known row returns `Decoded::Known(op)`. (b) `ops_from_json` on
  `[ {known op}, {"stamp":..., "action":{"Teleport":{}}} ]` returns one op and one opaque, not an error. (c) upcaster
  chain: register a test-only `upcast("Set","ShotDistance",1) -> v2` and check `decode_current` runs it and leaves the
  stored row untouched. (d) `OpRow` gains `pv: u32`, `txn: u64`, `recorded_at: Option<i64>`, `op_hash: [u8;32]`;
  `encode(op)` fills `pv = 1`, `txn = clock`, hash from A1.
- [ ] **Step 2:** run -> FAIL. **Step 3:** implement (`enum Decoded { Known(Op), Opaque(OpRow) }`; `decode` stays for
  callers that want an error). **Step 4:** pass. **Step 5:** checks, index, commit.

### Task A4: transactions in the model (spec D1)

**Files:** create `txn.rs`; modify `store.rs`, `memory.rs`, `log.rs`.

- [ ] **Step 1: tests:** `Txn { actor, txn, label, detail, scope, grp, undoes, ops: Vec<Op> }` from `Edit`s; a group of two
  scopes gives two txns with one `grp`; `record_merged` semantics (ops join the scope's previous txn, `n_ops` updated);
  `effective(chain)`: apply, undo, redo -> applied; apply, undo -> not applied; `plan_revert(doc_log, txn)`: sets back to
  prior values only where the target op still wins (build a case with a later edit by another actor: that op is reported
  skipped); incomplete txn (`n_ops` 3, rows 2) is held and listed, then applied when the third arrives (MemoryOpStore).
- [ ] **Step 2-5:** run (FAIL), implement, pass, checks, commit. `OpStore` gains `append_txn(&Txn, ctx: AppendCtx) -> Result<u64>`
  (one atomic unit) and `txns(after) -> Vec<TxnRow>`; `AppendCtx { recorded_at: Option<i64> }`; `append` (v1 signature) stays
  and wraps singleton txns.

### Task A5: verification, checkpoints, quarantine (spec D2)

**Files:** create `verify.rs`; modify store implementations.

- [ ] **Step 1: tests:** `set_hash` is order independent (shuffle 1,000 hashes, equal); a checkpoint is written every 1,024
  ops; `verify` on a good store passes; flip one payload byte directly in the database -> `verify` returns
  `Bad { n, expected, found }`; two rows with the same semantic key and different payload -> the second lands in
  `quarantine`, the document is unchanged, a warning is listed; after `prune`, `verify` still passes using
  `pruned_set_hash`.
- [ ] **Step 2-5:** run, implement (`set_hash` = 256-bit big-endian addition mod 2^256 over `op_hash`), pass, checks, commit.

### Task A6: unknown data survives (spec D4 items 1, 5, 6)

**Files:** modify `crates/cave-sqlite/src/lib.rs`, `crates/cave-oplog/src/lib.rs`; create `crates/cave-doc/tests/field_names.rs`
and `field-names.lock`.

- [ ] **Step 1: tests:** (a) build a v2 file, then with raw SQL add a table `future_notes`, a nullable column `cave_ops.x`,
  an op of kind `move` and an op with `pv = 9`; open with `CaveFile`, append a normal op, `to_file_bytes`, reopen: the table,
  the column, and both unknown rows are byte-identical (compare `SELECT *` before/after except the new row) and
  `warnings` lists "2 changes by a newer CaveCAD". (b) `meta.min_writer = 3` opens read-only: `append` returns
  `OplogError::ReadOnly(reason)`; `min_reader = 3` refuses with the same sentence style as `NewerFormat`. (c)
  `field_names.rs`: the sorted list of `Field` serialised names equals `field-names.lock` or is a superset (the test appends
  nothing itself; a failing message tells the author to add the new name to the lock file in the same commit); removing a
  name from the enum fails.
- [ ] **Step 2-5:** run (FAIL), implement (`OplogError::ReadOnly`, `LoadReport { warnings }`, `CaveFile::open` returns it),
  pass, checks, commit.

### Task A7: actors and recorded_at (spec D3)

- [ ] **Step 1: tests:** `AppendCtx{recorded_at: Some(t)}` stores `t`; replaying a file whose `recorded_at` values were
  shuffled/zeroed/nulled gives an equal document and equal `set_hash`; merging two stores keeps the earlier non-null value;
  `actors`: one row per session id with the supplied name/device, union on merge, later `seen_at` wins the name.
- [ ] **Step 2-5:** run, implement (`OpStore::put_actor`, `actors()`), pass, checks, commit.

### Task A8: the upgrade v1 to v2 (spec section 7)

**Files:** create `upgrade.rs`; modify `cave-sqlite` (`CaveFile::upgrade_from_v1`, `open` upgrades) .

- [ ] **Step 1: tests (the key ones of the release):**
  - for each v1 museum file (A0): `upgrade` -> `verify` passes, `digest_of` equals the v1 `.expected`, every v1 row has
    a v2 row with the same `(actor, clock, kind, target_id, field, payload)`, `txn = clock`, `pv = 1`, `recorded_at` NULL,
    hash equal to `op_hash(row)`;
  - upgrade of the v1 file with a pruned snapshot (build one with the v1 `prune`): digest equal;
  - an upgrade that fails verification (inject a wrong hash via a test hook) leaves the original bytes untouched and
    returns the reason;
  - the upgraded file saved and reopened is stable: upgrading twice is a no-op (`format_version` already 2).
- [ ] **Step 2: run** `cargo test -p cave-sqlite --test upgrade` -> FAIL.
- [ ] **Step 3: implement** per spec section 7 steps 3-5 (build a new database, create triggers last, verify, then swap).
  Backup of the v1 bytes is the caller's job (B6 for the browser, `cave-folder` rules on desktop); `upgrade` returns
  `(v2_bytes, UpgradeReport { ops, warnings })` and never writes anywhere itself.
- [ ] **Step 4-5:** pass; checks; commit.

### Task A9: bump to v2, write v2, museum v2, downgrade copy

- [ ] **Step 1: tests:** `FORMAT_VERSION == 2`; a new file has `format_version = 2`, `min_reader = 2`, `min_writer = 2`, the
  application id and user version; `cave-sqlite` writes museum `v2/*` (run `MUSEUM_ADD=v2 cargo test -p cave-oplog --test
  museum generate_v2 -- --ignored`; add "v2" to `VERSIONS`; `MANIFEST.sha256` updated); `museum.rs` also asserts `FORMAT_VERSION`
  has a folder; `downgrade_to_v1(file) -> (bytes, DowngradeReport { left_out })` round-trips a v2 file with no unknown ops
  to a v1-readable file whose document digest is unchanged, and counts unknown ops it had to leave out.
- [ ] **Step 2-5:** run, implement, pass, checks, commit `feat(oplog): format v2`.

### Task A10: engine produces transactions (spec D1 mapping)

**Files:** modify `crates/cave-doc/src/{document,history}.rs`, `crates/cave-wasm/src/lib.rs`.

- [ ] **Step 1: tests:** in `cave-wasm`: a `record_edit("map", edit)` outside a group yields one txn (scope `map`); inside
  `begin_edit_group`/`end_edit_group` with edits in `map` and `stations` yields two txns with one `grp`; two edits in
  `map` inside one group yield one txn with both edits' ops (`record_merged`); `undo("map")` yields a txn with
  `label = "undo"` and `undoes` set to the original; `redo` undoes the undo. `sync_outbox_txns()` returns them; the old
  `sync_outbox()` still returns bare ops (rooms unchanged).
- [ ] **Step 2-5:** implement (`History` steps remember their `(actor, txn)`; `Edit` gains an optional label set by the
  caller; the existing `record_edit(scope, &edit)` call sites pass a label key through a new `record_edit_labelled`, with
  a default of `""` so no call site is forced to change in this task), pass, checks, commit.

### Task A11: wasm doors

**Files:** modify `crates/cave-wasm/src/lib.rs`.

- [ ] **Step 1: tests (native, in `cave-wasm` tests):** `oplog_encode` returns rows with `pv`, `txn`, `op_hash` (hex); `oplog_decode`
  accepts both v1 and v2 rows and returns ops plus a warnings array; `oplog_upgrade(bytes)` returns v2 bytes for a v1
  file; `oplog_verify(rows_json)` names a bad row; `oplog_schema()` returns `SCHEMA_V2_SQL`; `oplog_downgrade`.
- [ ] **Step 2-5:** implement, pass, `wasm-pack build crates/cave-wasm --target web --out-dir ../../apps/web/src/wasm --out-name cave_wasm --dev`
  builds, checks, commit.

### Task A12: the web layer reads both, writes v2, upgrades on open

**Files:** modify `apps/web/src/lib/{cavedb,cavefile,cavedb-browser,shelf.svelte,engine,files}.ts`; create
`apps/web/tests/museum.check.ts`.

- [ ] **Step 1: tests:** `museum.check.ts` loads every museum file through `unpack` with the real engine wasm built to
  `--target nodejs` into `apps/web/tests/.wasm-node/` (gitignored; the npm script builds it first) and compares the
  digest with `.expected`; `cavefile.check.ts` gains: a v1 file opens and `unpack` reports `upgraded: true`; a v2 file
  from a newer `min_reader` is refused with the sentence; `min_writer` above ours opens read-only (`bundle.readOnly`).
- [ ] **Step 2-5:** implement. `writeCaveDb` uses `SCHEMA_V2_SQL` and inserts via a rows batch from `oplog_encode_v2`;
  `readCaveDb` detects v1/v2 by `meta` + `user_version`, upgrades v1 in memory by calling `oplog_upgrade`, and returns
  `{ops, meta, upgraded, warnings, readOnly}`. `shelf.svelte.ts` `openKept`: on `upgraded` it first stores the original
  bytes at `id@v1` (B6) and shows the one-time message "This cave was updated to the new file format. Your original is
  kept." The browser verification is manual with the preview (screenshot + console clean) and recorded in the PR.
- [ ] **Step 6:** `npm test`, `svelte-check`, production `vite build` (needs `VITE_PASS_PUBLIC_KEY=test`), commit.

### Task A13: docs and release checks

- [ ] CLAUDE.md "The cave file" paragraph updated (txns, hashes, museum rule: "a format change adds a museum folder and a
  `field-names.lock` entry in the same commit"); v1 spec gets a pointer to this spec; full check list from CLAUDE.md;
  open the PR listing what was and was not tested (desktop Tauri build not run unless done).

---

## Part B: browser storage (no format change; can ship first)

All in `apps/web/src/lib/storage-guard.ts` unless noted; tests are node checks with a fake `navigator`/IndexedDB
(`fake-indexeddb` as a devDependency) in `apps/web/tests/storageguard.check.ts`.

### Task B1: persistence request and quota estimate
- [ ] Test: `ensurePersistent()` calls `navigator.storage.persist()` once per session and returns `{persisted, quota, usage}`;
  `roomLeft(bytes)` is false when `usage + bytes > 0.8*quota`; both degrade to "unknown" when the API is missing.
  Implement, show persisted state and a warning in the shelf footer (`CaveShelf.svelte`). Commit.

### Task B2: quota errors by name
- [ ] Test: a `put` that throws `DOMException('...', 'QuotaExceededError')` sets `shelf.problem` to the no-room sentence, stops
  autosave (`autosaveSoon` is a no-op while `shelf.full`), keeps the cave in memory, focuses Save; a later successful `put`
  clears it. Other errors keep today's message. Implement in `shelf.svelte.ts` `storeOpenCave`. Commit.

### Task B3: single writer lock
- [ ] Test (fake `navigator.locks`): opening a cave in a second "tab" while the first holds `cavecad-cave-<id>` opens it
  read-only with the reason; releasing the first lets the second proceed; a missing Locks API falls back to a
  `BroadcastChannel` heartbeat. Implement `acquireCave(id)`; wire into `openKept`/`storeOpenCave` (read-only uses the
  existing `readOnly` store). Commit. (Needs no format change.)

### Task B4: merge on save
- [ ] Test: tab A and tab B each add a different op to the same stored cave, both save; the stored file contains both
  (by op identity: the semantic key for v1 files, `op_hash` for v2). Implement in `storeOpenCave`: read the stored copy,
  union ops through the engine (`oplog_merge_ops`), then write. Commit.

### Task B5: two generations
- [ ] Test: after two saves the store holds `id` and `id@prev`; a corrupted `id` (verification fails: truncated container)
  opens `id@prev` and logs "Opened the previous copy"; both written in one IndexedDB transaction. Implement. Commit.

### Task B6: pre-upgrade copy and "Back up everything"
- [ ] Test: upgrading a v1 record keeps the original at `id@v1` until `removeOldCopy(id)`; `backupAll()` returns a zip with
  one `<name>.cavecad` per shelf cave (read back through `unpack`, digests equal). Implement `shelf.svelte.ts` +
  a menu item in `CaveShelf.svelte`; reuse `zip.ts`. Commit.

### Task B7: stale tab
- [ ] Test: when `/build-info.json` reports a newer build than the page's, `staleBuild` is set; autosave from a stale
  build asks to reload first (message text). Implement the poll (every 5 minutes and on focus). Commit.

---

## Part C: testing SOPs (start now, against v1)

### Task C1: property-based convergence
**Files:** `crates/cave-oplog/tests/props.rs`; `Cargo.toml` dev-dependency `proptest = "1"` (check it builds offline-free;
if refused, write a seeded generator in `tests/common/gen.rs` instead and say so in the PR).
- [ ] Test: strategy generates 1-200 ops over 8 ids, 6 fields, 4 actors with random clocks; properties: (a) shuffled order, (b)
  random duplicates, (c) two stores exchanging random batches in random order until both have everything, all give an
  equal `Document`; (d) `load_document` of the log equals `Document::apply` of the raw ops. 10,000 cases:
  `PROPTEST_CASES=10000 cargo test -p cave-oplog --test props` -> `test result: ok`. Before A4, this runs on v1; after
  A4/A5 it also asserts equal `set_hash`. Commit.

### Task C2: corrupted-row fuzzer
**Files:** `crates/cave-oplog/tests/fuzz.rs`.
- [ ] Test: starting from each museum file, apply 2,000 random mutations (flip a byte in a random column or in the
  container, truncate, duplicate a semantic key with another payload, insert an unknown kind/field/pv, cut the stream) and
  assert: no panic, no hang (each case under 2 s), the outcome is `Ok(warnings)`, `Err(reason)` with a sentence, or a
  quarantine entry; any file that opens still replays. Seeded, reproducible (`FUZZ_SEED`). Commit. Extended in A5/A6 for
  hashes, quarantine and unknown data.

### Task C3: differential test
**Files:** `crates/cave-oplog/tests/differential.rs`.
- [ ] Test: for every museum cave and 500 proptest cases: JSON path (`ops_from_json` -> `apply`) vs SQL path (`save_document` ->
  `load_document`) vs upgrade path (v1 file -> upgrade -> load): equal `Document` and equal sorted `snapshot()` digests.
  Commit.

---

## Part D: follow-ons (each gets its own plan; v2 blocks none)

- D1 **Conflict rules + property tests** (spec 5.1). Files: `docs` + `crates/cave-oplog/tests/rules.rs`. First follow-on.
- D2 **Persistent undo** (5.5): rebuild `History` from `txns`; test: reopen then Undo reverses the last action.
- D3 **Milestones** (5.3): table, Lamport-cut replay, diff, who-last-set, restore as a txn; UI later.
- D4 **Sync by buckets** (5.2): `frontier`, `buckets`, protocol messages, property test with lossy delivery.
- D5 **Projections** (5.4): `proj_*` tagged with `built_from`.
- D6 **Pinned scene hashes** (5.7): per generator version, in the museum.
- D7 **Rooms wire carries txns** (5.6): `sync_outbox_txns` in `room.svelte.ts`; server unchanged.

## Self-review of this plan

- Every spec "decide now" item (D1-D6) maps to tasks: D1 A4+A10, D2 A1+A5, D3 A7, D4 A3+A6, D5 A0+A9+A12, D6 A2+A9.
- Order check: A0 needs no v2 code; C1-C3 run on v1 so regressions are caught; A8 needs A1-A5; A9 (the version bump)
  comes after upgrade and carry-through exist; A12 needs A11. The release never has a half-v2 main.
- Risks and unknowns not hidden: `proptest` may not be fetchable (fallback stated); the node-target wasm build for
  `museum.check.ts` is the least certain tooling step (if it fails, run the museum only natively and say so); the Tauri
  desktop app is not built by these tasks and is checked manually before release.
- Open questions Q1-Q6 are in the spec; A7 (names), A8/A12 (upgrade copy lifetime) and B3/B4 (ordering of releases)
  carry proposed defaults so work is not blocked.
