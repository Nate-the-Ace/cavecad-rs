# Op-log cave file, format v2

Date: 2026-12-01. Status: design for the owner's review, docs only; nothing here is built.
Builds on: `docs/superpowers/specs/2026-11-29-free-tier-and-oplog-design.md` (section "Plan 3 decisions"), which describes
v1 (PR #56, merged and deployed). Owner's direction (2026-12-01): the SQL op log is "the future of CaveCAD"; the idea
list below is approved. Package rule stays: assets are references, never bytes in the file. A note per object (the
universal Note) stays one more `set` op.

## 0. Summary

v1 stores operations as rows (`actor, clock, kind, field, target_id, payload`) in SQLite, deflated inside a small
container. It is correct but thin: an operation has no idea which user action it belonged to, who made it, or how to
prove it is intact; and the file cannot safely carry data a newer app wrote.

v2 adds, in one release because each is hard to add once files exist in the wild (section 3):

| # | Change | Why now |
|---|--------|---------|
| D1 | Transactions: `txn` id + label + scope per user action | undo, revert and history browsing need the unit; ops already written have none |
| D2 | Content hash per op + checkpoint set-hashes | dedupe by identity, corruption detection, sync; a hash of old rows can be added later, but the encoding must be fixed before two apps disagree |
| D3 | `recorded_at` (display only) and an `actors` table | "who and when" cannot be recovered after the fact |
| D4 | Carry unknown data; permanent field names; versioned payloads and upcasters | a file written by a newer app must survive an older one |
| D5 | A museum of golden files, one per format version | proves every file ever written still loads |
| D6 | Hardened file: `application_id`, `user_version`, `STRICT`, `json_valid`, append-only triggers | cheap now, a migration later |

Everything else (section 5, "soon") is specified so that nothing in v2 blocks it, and ships independently. Browser
storage (section 4) is the biggest open risk and is separate from the format: it can ship before v2.

**Compatibility contract** (the rule every decision below obeys):

1. Every v1 file converts to v2 losslessly (section 7), and the same ops replay to the same document (checked by the
   museum, D5).
2. An older app that opens a newer file must never damage it. v1 apps refuse any file whose
   `meta.format_version` is above 1 (they check it before touching a row), so v2 files carry `format_version = 2`.
   From v2 on, files also carry `min_reader` and `min_writer` so later additive changes can be opened read-only or
   read-write by older apps (D4).
3. The conversion keeps the v1 bytes until the person confirms (section 7), and a v2 app can write a v1 copy for a
   device not yet updated (`Save a copy for older versions`), for one release cycle.

## 0a. Owner decisions and what was built (2026-12-01, added when v2 was implemented)

The owner answered the open questions: **Q1** every person has their own backend UUID (a signed-in member's is their account id;
a guest gets one on the device and keeps it), and names travel in the file; **Q2** all existing data was testing and may be
removed; **Q3** yes, a failed integrity check warns and the person decides; **Q4** v2 ships first (the browser safety fixes in
section 4 follow as their own release); **Q5** signed-in name or "Guest", and a guest's typed name is **kept with the guest's UUID** and linked to the
account once the guest is invited (`users.guest_name`, `users.member_id`, never overwritten); **Q6** no old generator version
needs to stay reproducible, because every map made so far is test data (5.7 starts pinning from v2).

Consequences, all implemented in this release:
- **No v1 upgrade, downgrade copy, `id@v1` copy or v1 museum.** A v1 file is refused with "made by an earlier test version of
  CaveCAD and cannot be opened" (and its shelf record can be removed). Sections 7 "Upgrade" and the plan's A8 are not built; the
  museum starts at `v2`.
- **One stamp is one op.** The semantic key is `(actor, clock)`, not `(actor, clock, kind, target_id, field)` as drafted:
  property tests showed that a create and a remove under one stamp both passed the finer key and made the cave depend on arrival
  order. The engine ticks once per action, so a stamp names one op; all four sample caves satisfy it (tested). A second op under a
  held stamp is a repeat (same hash) or a clash (quarantine).
- **`op_hash` has no unique index.** The stamp key already decides repeat versus clash, and a second index on 32 random bytes cost
  about 40% of the file. Hash lookup for sync comes from the bucket tables (5.2), later.
- **Size.** Pitfall Cave is about 135 KB at rest with hashes and transactions (v1: 78 KB; the old JSON ops: 207 KB). The hashes
  (32 random bytes per op) do not compress; this is the price of D2.
- **The browser keeps the whole file as an image.** The engine journals every op applied to the open cave (`Document::journal`),
  attaches each to its transaction (one undo step per panel, with its edit group and the transaction it undoes) and hands the app
  the file's tables as JSON (`file_image`); the web app only moves that image in and out of SQL (`cavedb.ts`). Native `cave-sqlite`
  implements the same `OpStore`. The shelf stores the container bytes; opening reads them back (`sync_load_image`).
- **Not yet built from this spec:** labels beyond `undo`/`redo` (the UI does not name actions yet), "Check file" UI,
  guest-name entry UI (`setGuestName` exists), and all of "soon" and "later". Browser storage stage B1 (section 4) is the next release.

## 1. Where v1 stands (facts read from the code, 2026-12-01)

- `crates/cave-oplog` (wasm32-safe core): `OpRow {actor, clock, kind, field, target_id, payload}`, `OpStore` trait,
  `MemoryOpStore`, replay (`load_document`), snapshot cache (`update_snapshot`, opt-in `prune`), `container` (16-byte
  header + deflated database), `assets`. `FORMAT_VERSION = 1`.
- `crates/cave-sqlite` (native): `CaveFile` implements `OpStore`; schema is `SCHEMA_SQL` (non-STRICT tables, `kind`
  CHECK limited to `create|remove|set`, `UNIQUE(cave_id, actor, clock, kind, target_id, field)`, `n` is a plain
  integer key, `cave_id` repeated on every row).
- Web: `apps/web/src/lib/cavedb.ts` (SQLite via sqlite-wasm 3.54.1, rows made by the engine through `oplog_*`),
  `cavefile.ts` (pack/unpack), `shelf.svelte.ts` keeps each cave as the container bytes in IndexedDB and rewrites the
  whole file about 1.2 s after each edit burst.
- Engine: `Document::edit(actions)` stamps each action with `clock.tick()`; the per-panel undo history lives in
  `cave-wasm` (`HISTORY` keyed by scope string, `record_edit(scope, &edit)`, `begin_edit_group`/`end_edit_group` merge
  the edits of one gesture per scope). An undo is an ordinary edit (new ops). `sync_outbox()` returns only ops.
- The actor id is random per opened cave (`random_actor()` in `cave-wasm`), not per person or device.
- A field's value is a last-writer-wins register ordered by `(counter, actor)`; `Path` and `Map` values are replaced whole.

What this means for v2: `n` is only the order rows reached this copy (never an identity); the actor id says nothing
about who; an op has no group; there is no integrity check, and a newer op kind could not be added without losing it.

## 2. Principles

1. The op log is the single source of truth; everything else is a rebuildable cache (v1 rule, unchanged).
2. Append-only in normal operation. Deleting rows is a separate, explicit, logged act (`prune`).
3. Wall-clock time never orders anything (CLAUDE.md). `recorded_at` is display metadata, excluded from identity.
4. Names and meanings are permanent. Nothing is renamed or removed; it is deprecated and kept readable.
5. One op = one user-meaningful change; one txn = one user action.
6. The core stays wasm32-safe: no file, clock, thread or entropy access; everything environmental enters through a trait.
7. Hashing and canonical encoding live only in `cave-oplog` (Rust), so native and wasm cannot disagree. SQLite's own
   functions are not used for them (sqlite-wasm has no `sha3`/`sha256`, checked below).

## 3. Decide now: the v2 core

### D1. Transactions

**Decision.** Every local edit becomes a *transaction*: an atomic, labelled group of ops made by one actor.

- Identity: `(actor, txn)` where `txn` is the `clock` of the transaction's first op. No extra counter, unique by
  construction (an actor never reuses a clock), stable under replay and sync.
- Each op row carries `txn`. A `txns` row (`actor, txn, label, detail, scope, grp, undoes_actor, undoes_txn, n_ops,
  recorded_at`) describes it:
  - `label`: a stable machine key (`draw-line`, `set-station-name`, `undo`, `revert`), localised by the UI. Never free text.
  - `detail`: optional short human text for display ("Wall 12"); display only.
  - `scope`: the engine's undo scope that made it (`map`, `profile`, `section`, `stations`, `notebook`, `scans`,
    `settings`, plus the per-view strings `record_edit` receives). Persisted so per-panel history can be rebuilt.
  - `grp`: the first clock of the *edit group* (`begin_edit_group`...`end_edit_group`) the txn belongs to, or null.
  - `undoes_actor`/`undoes_txn`: set when this txn is an undo, redo or revert of another; the pair identifies it.
  - `n_ops`: how many ops the txn has, so a reader knows when it is complete.

**Mapping to the engine's undo scopes.** One History step in one scope is exactly one txn (`record` -> new txn;
`record_merged` -> the merged edit's ops join the previous txn of that scope, whose `n_ops` is rewritten in the same SQL
transaction while it is still the open group). A group that touches several scopes (a gesture that draws on the map and
edits stations) is several txns sharing one `grp`. Consequences, and why this is the right cut:

- Undo stays per panel and per actor (CLAUDE.md rule): `undo(scope)` reverts that scope's step, emitting a new txn with
  `label = undo` and `undoes = the step's txn`. Redo emits a txn that `undoes` the undo. The effective state of a txn
  is "applied" unless an odd-length chain of undoes ends at it; a reader computes this from `undoes`, never stores it.
- "Revert this action" in history browsing works on a *group* (all txns with the same `grp`, across scopes) or on one
  txn, and is an ordinary new txn (`label = revert`, `undoes = the target`). Its ops are computed from the log: for each
  `set` in the target, set the field to the value it had before the target **if the target's op is still the winning
  one** for that field; otherwise skip that op and report it (a later edit by someone else must not be silently
  overwritten). A `create` reverts to `remove`, a `remove` to `create`. The report is part of the UI result, not stored.
- Because undo is "emit new ops", nothing is ever deleted and every copy converges (existing v1 behaviour, now named).
- The in-memory `History` keeps working as today; persisting `scope` + `undoes` is what later allows rebuilding undo
  stacks after a reload (soon, section 5.5). v2 only has to *record* them.

**Atomic apply.** A txn is written in one SQL transaction (`BEGIN IMMEDIATE`...`COMMIT`) with its `txns` row and all
its ops, or not at all. On load and on receiving ops from elsewhere, a txn is applied to the document only when the
number of op rows present equals `n_ops`; an incomplete txn (a torn sync) is stored but held, listed in the load
warnings, and applied when the rest arrives. Because the register rule makes ops commutative, this is about not showing a
half-drawn wall, not about correctness of the final state.

**Ops without a txn** (v1 rows, ops from rooms that do not yet send one): each becomes a singleton txn
`(actor, clock)` with `label = ''`, `scope = ''`, `n_ops = 1`. The room wire format gains an optional `txn` block later;
absence is always legal. This is how every v1 file converts (section 7).

**txn is not part of an op's identity** (D2): the same op reaching a copy as a singleton and as part of a real txn is
still one op. The loader keeps the richer txn.

### D2. Content-addressed ops and checkpoints

**Decision.** Each op row has `op_hash BLOB(32)` (not uniquely indexed, see 0a): SHA-256 of the *canonical encoding* below. The hash identifies the
op everywhere (sync, dedupe, "do I already have this"). A second unique key, the semantic key
`(actor, clock, kind, target_id, field)`, stays: it makes two different payloads under one stamp impossible to apply
(an equivocation, a bug or tampering). On such a collision the second op is **not applied** and goes to a `quarantine`
table with the reason; the load warns. (v1 silently ignored it. Self-review finding 5.)

**Canonical encoding** (must be byte-identical natively and in wasm, across Rust and serde versions). It is defined over
*data*, not over any library's text output, and implemented in `cave-oplog/src/canon.rs` with no dependency on serde's
formatting:

```
op_bytes = "CCOP1\n"
         + decimal(actor) + "\n"            // u64, no sign, no leading zeros ("0" for zero)
         + decimal(clock) + "\n"            // u64
         + kind + "\n"                       // ASCII, e.g. set
         + target_id + "\n"                  // the id's canonical text (32 lowercase hex), UTF-8
         + field + "\n"                      // UTF-8, empty for create/remove
         + decimal(pv) + "\n"                // payload version (D4)
         + canon_json(payload)               // below, no trailing newline
op_hash  = SHA-256(op_bytes)
```

`canon_json(x)` is RFC 8785 (JCS) restricted to what payloads use: parse the stored payload text into a generic JSON
tree first, then write it again as:

- object: `{` members sorted by the UTF-16 code-unit order of the key (identical to byte order for the ASCII keys used),
  `"key":value` separated by `,`, no whitespace; duplicate keys are a decode error;
- array: `[a,b]`, order kept;
- string: UTF-8, escapes only `"` `\\` and control characters below 0x20 (`\b \t \n \f \r` short forms, others `\u00xx`
  lowercase hex); everything else literal; no normalisation of Unicode (text is hashed as authored);
- number: integers with absolute value at most 2^53 as plain decimal (no `.0`, no exponent, `-0` becomes `0`); every
  other finite number as the shortest decimal that round-trips the f64, taken from Rust's `{:e}` formatter and laid out
  by the ECMAScript `Number::toString` rules (JCS 3.2.2.3). NaN and infinity cannot appear (`Value::is_valid` already
  rejects them);
- `true`, `false`, `null` lowercase.

Not in the hash, deliberately: `n` (local position), `txn` and its metadata (D1; regroupable, and the same op may arrive
with or without one), `recorded_at` (D3). `pv` *is* in the hash: it is part of how the stored payload must be read, and
because stored rows are never rewritten (D4) the same op has one `(pv, payload)` everywhere, so the hash is stable. An
upcast happens in memory on load and never changes a stored row or its hash (finding 2).

Test vectors (fixed, in the plan): the same op built from payload text with different whitespace, key order and float
spelling (`1.0`, `1`, `1e0`, `0.1+0.2` as written by serde and by hand) must hash equal; known-answer SHA-256 hashes of
five fixed ops are checked into the test and must never change.

**Checkpoints.** A `checkpoints` table holds `(up_to_n, op_count, set_hash, created_at)`. `set_hash` is the sum modulo
2^256 of the big-endian integers `op_hash` of every op with `n <= up_to_n` (an order-independent multiset hash). Two
copies holding the same ops have the same `set_hash` whatever order the ops arrived in, which is what makes it
useful for sync and for "is this copy intact". A checkpoint is written every 1,024 ops and on every explicit save/export,
and `meta.set_hash` / `meta.op_count` mirror the latest. Verification (`verify`): recompute each op's hash from its row
and the checkpoints from the hashes; any mismatch names the first bad `n`. Open verifies the last checkpoint segment
cheaply and the whole file in the background; "Check file" in the UI runs it all.

**What the hash is not.** It detects accidental damage (bit-rot, a bad write, a truncated sync) and lets copies agree on
identity. It does not authenticate: anyone can recompute it. Signed ops are "later" (section 6).

**After a prune** (D1/v1 `prune`): the snapshot row keeps `pruned_count` and `pruned_set_hash` (the sum of the removed
ops' hashes), so checkpoints stay verifiable: `set_hash(file) = pruned_set_hash + sum(remaining)`. (Finding 11.)

### D3. Non-semantic metadata: `recorded_at` and `actors`

- `cave_ops.recorded_at INTEGER` and `txns.recorded_at INTEGER`: milliseconds since 1970 when this copy first stored the
  row, nullable. **Never used for ordering, dedupe, conflict resolution or hashing.** A test shuffles `recorded_at`
  across a file and asserts the replayed document is unchanged. The core never reads a clock (CLAUDE.md): the app passes
  the time in with the append call (`AppendCtx { recorded_at: Option<i64> }`), exactly like `IdSource` supplies entropy.
  Because it is per copy, two copies of one op can differ in it; merging keeps the earlier non-null value.
- `actors(actor INTEGER PRIMARY KEY, name TEXT, device TEXT, first_seen INTEGER, seen_at INTEGER)`: who an actor id was.
  Actor ids are random per opened session today (finding 9), so one person has many actor ids; the app writes one
  `actors` row per session it uses, with the display name the account or the device gives ("Nathan", "Guest", the
  machine's label). `name`/`device` are free display text; `first_seen`/`seen_at` are display times. History says "Nathan,
  iPad, 10:42" by joining `txns.actor` to `actors`. Merging two copies unions the rows; for one actor the row with the
  later `seen_at` wins its name/device. The table is metadata, not log: it is never needed to replay the cave.
- Privacy note for the owner (question Q5): names travel with the file. CLAUDE.md says entrance location is not a sharing
  concern and nothing should be stripped; actor names are a different thing, so the export dialog should say the file
  records who edited and offer "do not include names" (writes `name = ''`, ids kept). No stripping is added by default.

### D4. Never lose unknown data

A newer app may add op kinds, fields, payload shapes, tables and columns. An older app must read what it understands,
show a warning, and **leave the rest byte-for-byte alone when it saves**.

1. **Rows are never rewritten.** The log is append-only (D6 enforces it), so an older app appending its own ops cannot
   alter rows it does not understand. The whole database is serialised on save, so unknown tables, columns and
   triggers survive. Loaders create tables with `IF NOT EXISTS` only and never `DROP`/`ALTER` a table of a version
   they did not create.
2. **Unknown ops are carried, not dropped.** `decode` returns `Decoded::Known(Op)` or `Decoded::Opaque(row)`. An unknown
   `kind`, an unknown `field`, an unknown entity `kind` inside a create payload, or a `pv` above what the upcasters know
   becomes Opaque: kept in the log, skipped by replay, counted in `load.warnings` ("12 changes by a newer CaveCAD are not
   shown; update to see them"). The SQL schema therefore has **no closed `CHECK` on `kind`** (v1 had one; v2 replaces it
   with a shape check `kind GLOB '[a-z]*'`, finding 4). Equivalent tolerance is needed in the legacy JSON path
   (`ops_from_json` parses `Vec<serde_json::Value>` and keeps the unreadable ones as Opaque) so rooms do not fail whole.
3. **Field names are permanent.** The `Field` enum's serialised names are a public format. A name is never renamed or
   removed: to retire one, mark it deprecated in the enum and keep reading it (a `FIELD_ALIASES` table maps an old name
   to its replacement for display; the stored op keeps the old name). Enforced by `crates/cave-doc/tests/field-names.lock`
   (the sorted list of every name ever shipped, added to on release, never edited): a test fails if any name disappears
   or its declared kind or value type changes.
4. **Versioned payloads and upcasters.** `cave_ops.pv` is the payload shape version, per `(kind, field)`; it starts at 1
   for every existing payload. When a payload shape changes (say `ScanTrimOutline` from text to a path), the new writer
   emits `pv = 2` and the loader registers `upcast(kind, field, 1) -> payload_v2`: pure, deterministic, tested against
   the museum. Chains run in order (1->2->3). The upcast result is used in memory; the stored row stays as written
   (principle: hash stability, finding 2). A reader that meets `pv` above its newest upcaster treats the op as Opaque.
5. **Level flags in `meta`.** `format_version` (v2: `2`) is the feature level of the newest thing written;
   `min_reader` is the oldest app version that can read the file at all (refuse below); `min_writer` is the oldest that
   may append (open read-only below, with the reason). An additive change (new field name, new pv, new nullable column,
   new table) does not raise either, so older v2 apps keep reading *and* writing, carrying the unknown. A breaking
   change raises `min_reader` and/or `min_writer`. v1 apps only know `format_version` and refuse above 1, which is what
   protects v2 files from v1.
6. **Additive-only schema rule.** New columns must be nullable or have a default (an older app's `INSERT` must still
   succeed); new tables are fine; nothing is dropped or retyped without bumping `min_reader`.
7. **Unknown assets/settings.** `meta` keys and `asset_checks` rows unknown to an older app are left alone the same way.

### D5. The museum

`crates/cave-oplog/tests/museum/` holds **one golden file per format version, per sample cave**, never modified:

```
museum/MANIFEST.sha256          sha256 of every file here (a test fails if any listed file changes or is missing)
museum/v1/PitfallCave.cavecad   (also Fingerprint, PlumblinePit, StairstepCave: the four sample caves)
museum/v1/PitfallCave.expected  expected document digest: sha256 of the sorted canonical snapshot ops
museum/v2/...                   added when v2 ships
```

- **v1 is generated now**, from the current main (the v1 writer), *before any v2 code changes* (first task of the plan),
  by a test run with `MUSEUM_ADD=v1` that refuses to overwrite an existing file.
- `museum.rs` test: for every file in every version folder: open with the current code -> upgrade if needed -> replay
  -> document digest equals `.expected`; save as the newest version -> reopen -> same digest; `verify` passes. It also
  checks the manifest hashes, so history cannot be rewritten by accident.
- Each format change adds a new folder in the same PR; CI/`cargo test` fails if a version folder is added without
  being listed in `MANIFEST.sha256`, and if `FORMAT_VERSION` was bumped without a new folder.
- The same files are fed through the web path in a node check (`tests/museum.check.ts`) using the real engine wasm, so
  browser and native upgrades are proven equal.
- Derived-scene digests per generator version (section 5.7) hang off the same files.

### D6. Hardening

| Measure | Value | sqlite-wasm 3.54.1 (probed 2026-12-01) |
|---|---|---|
| `PRAGMA application_id` | `0x43434144` ("CCAD", 1128481092) so tools and `file(1)` can identify the file | works |
| `PRAGMA user_version` | `2`, mirrors `meta.format_version`; a mismatch is a damaged file | works |
| `STRICT` tables | every table | works (3.37+) |
| `json_valid(payload)` | `CHECK (json_valid(payload))` on `cave_ops.payload` and `snapshot` | works, rejects bad text |
| Append-only triggers | `BEFORE UPDATE ON cave_ops` always aborts; `BEFORE DELETE` aborts unless `meta.prune_token` is set inside the prune transaction | works |
| `PRAGMA foreign_keys` | on; `cave_ops(actor, txn)` -> `txns` deferred | works |
| `journal_mode=WAL` + `synchronous=FULL` | native live file only (`cave-sqlite`); `synchronous=FULL` always | WAL needs shared memory: **not available** on an in-memory or serialised database, so the browser does not use it (section 4). `synchronous` is accepted but only matters on a real VFS |
| `PRAGMA integrity_check` | run by `verify`/"Check file" | works |
| hashing in SQL | none: hashes are computed in Rust | **no `sha3`/`sha256` function** in the wasm build |

Notes:
- The trigger is a guard against our own bugs and accidental edits with another tool, not against someone who drops the
  trigger (they can also recompute hashes; see D2).
- WAL leaves `-wal`/`-shm` sidecar files, which break "the cave is one file". So: the native app edits a live file in
  WAL mode, runs `wal_checkpoint(TRUNCATE)` and `journal_mode=DELETE` on close, and every at-rest `.cavecad` (the
  container) is a single file with no sidecar. Writing a `.cavecad` is "serialise, container-pack, write to a temp file,
  fsync, rename" on desktop (the desktop `files.rs` already does temp + rename; add fsync).
- `PRAGMA trusted_schema=OFF` and `PRAGMA ignore_check_constraints=OFF` are set explicitly on open.

### D7. Damage at rest: self-repair, earlier copies, the change journal (added 2026-12-07)

A cave file can be damaged where it lies: a failing disk, a write cut short, a browser's storage gone bad. Three nets, each
independent of the others, and one rule for all of them: **only what a hash proves is put back; nothing sound is lost,
nothing is invented.**

1. **The file mends itself** (`crates/cave-shield`, wired in `cave_oplog::container`). After the compressed container comes
   a trailer: the file cut into blocks (512 bytes up to 4 MiB, 4096 beyond), a CRC-32 per block, and for every group of up
   to 64 blocks, 8 recovery blocks (Reed-Solomon over GF(256), a Cauchy matrix). Neighbouring blocks are in different
   groups, so a burst is shared out. A group rebuilds up to 8 damaged blocks. Everything the trailer needs twice is kept
   far apart (layout 2, 2026-12-07): one CRC table and a footer straight after the data, then the recovery blocks (block j
   of every group, then block j+1 of every group), then the second CRC table and two more footers. One burst cannot take
   both copies of anything; when both tables have scattered damage, a block is vouched for by either. Measured on a
   2.6 MB file with random 0.2 to 20 KB garbage bursts, zeroed 4 KB sectors and 40 bit flips anywhere in the file: mended
   every time up to 2.4% of the file destroyed, 39 of 40 at 3.2%, 27 of 40 at 4.8%. Layout 1 (both tables and footers at
   the end, recovery blocks group by group; written for a few hours) is still read.

   Limits found by stress test (2026-12-07; random data of 80 KB, 3 MB and 20 MB, 30 to 200 trials each, never a wrong
   mend):

   | damage | always mended up to | fails by |
   |---|---|---|
   | one continuous run, anywhere | 10% of the file | 12 to 13% (the recovery blocks are an eighth of the data) |
   | 4 KB sectors zeroed at random, 3 MB file | 16 sectors (1.9%); 32 sectors 97 of 100 | 64 sectors (7%) |
   | 4 KB sectors zeroed at random, 20 MB file | 128 sectors (2.3%) | 256 sectors (4.5%), about half |
   | single flipped bits at random, 3 MB and 20 MB | 100 flips; 200 flips 93 to 97% | 400 flips |
   | single flipped bits at random, 80 KB | 10 flips | 50 flips |
   | mixed runs, sectors and flips, 3 MB | 2.2% of the file; 2.9% 99 of 100 | 5.6% (41 of 100), 8% |

   Scattered damage costs a whole block per hit and a group holds eight, so many small hits exhaust it long before
   one large run does, and a small file (few groups) has little to spend. A file cut short keeps what is left of its
   trailer when all of the data, the first table and the footer after it are there (the missing end counts as damaged).
   Bytes inserted or removed are not handled: every block shifts. Past these limits the earlier copies and the journal
   take over. The trailer is found from the end of the file and the container's bytes are unchanged, so the container version
   stays 1 and a reader from before it reads the file as ever (a raw deflate stream ends where it says). Cost: about a
   sixth more bytes. `unpack` mends as it reads; `heal` gives the whole file to write back, which the shelf does. A stored
   (uncompressed) container and a bare database get no trailer. Not covered: a file cut short (its footer is gone) and
   bytes inserted or removed.
2. **Earlier copies** (the shelf, `storage-guard.ts` `replacedCopy`). Beside the newest save: the copy from the last
   10-minute generation and the one before it, yesterday's, last week's and last month's. A save that replaces one that
   does not read whole, or whose changes do not check out, **never moves it down**: the good copies stay, and the damaged
   save is set aside (`hurt`) for Repair to read. A cave at rest is checked again every week, and that check also
   reads each earlier copy and writes back any that had to mend itself (damage at rest grows: found small, it is still
   rebuildable when the copy is needed).
3. **The change journal** (`lib/journal.ts`, store `journal`). At every save the changes it added are also written as a
   small image of their own (those rows, their edits, the cave's settings), in another record and another transaction; the
   newest 2000 changes are kept. It holds what was made after the newest good copy. Repair reads it as it reads a copy, and
   a cave that has to open from an earlier copy has the journal's changes merged in as it opens.

Repair's order is unchanged (another copy, the hash search, then the person); the journal and the long copies are more
places for "another copy". `crates/cave-sqlite/tests/fuzz.rs` (`repair_fuzz`) damages caves at random on both stores and
holds the rule above; `cave-shield` has its own random-damage test (what is rebuilt is what was written, or it says it
cannot).

## 3a. LiDAR from CaveCAD Capture (attachments, like images)

Owner (2026-12-01): LiDAR attaches to stations the way image attachments do, and Capture's details are to be worked out from
Capture itself. They were: a real shot was read off the owner's phone (a 17 MB `.cvcap`, taken 2026-11-22 over station label `A2`, with
the CURRENT, FORWARD and REAR glyph cards seen), and Capture's own contract was read (`apps/capture-ios/CAVECAD-CONTRACT.md`,
`crates/cave-capture` on the `lidar-capture` branch, which is not on main yet).

What a shot is, from the real file: magic `CVCAP\0`, a `u16` format, a `u32` header length, a JSON header (`header` with `shot_id`,
`cave_id`, `station_id`, `station_label`, `captured_at_ms`, `device`, `instrument_height_m`, `start_camera`, `taps`, `tracking`,
`gravity`, `compass {true_north, accuracy_deg}`, `cards [{id, word, point, corners, sightings, spread_m}]`, `passes`, `flags`; then
`vertex_count`, `triangle_count`, `keyframes`), then the mesh. The real shot has `station_id: ""` (it waits: the label was typed) and
three cards: glyph ids 2 CURRENT, 12 FORWARD, 26 REAR, each with a 3D point in the shot's own frame (the card centres were 2.0 m and
2.9 m apart, plausible survey legs).

**Design (built in `cave-lidar`; tests use the real header as a fixture, trimmed to the `header` object):**
- **A reference, not bytes.** The `.cvcap` is `lidar/<shot id>.cvcap` in the package (`cave-folder` already has `lidar/`); the cave
  file holds an entry (`Kind::LidarShot`, id from the shot id so every device writes one object), and `asset_checks` holds size and
  SHA-256. Missing or changed is a status (`check_asset`), exactly as for scans. The entry stores the header facts needed to resolve
  it (`LidarHeaderStation`, `LidarStationLabel`, `LidarCapturedAt`, `LidarDevice`, `LidarSha`, `LidarSize`).
- **Which station: Capture's rules, so the phone and CaveCAD agree.** A shot with a `station_id` is matched by that id **only**, never by
  its label. A waiting shot (empty `station_id`) is matched by its typed label ignoring case and spaces, and the **first station in
  survey order wins a tie**. That match is **derived every time** from the entry's header facts, not written, so a waiting shot is
  placed as soon as a station with its label exists (tested). (An earlier draft fell back to the label for an unknown id and left
  ties waiting; both contradicted Capture and were dropped.)
- **What is authored.** Only a person's choices: `LidarStation` (the station they put the shot on; wins over the header; clearing it
  lets the header decide again) and `LidarPose` (a hand-set `x y z rotation scale`). Re-attaching a shot (Capture re-uploads when it is
  placed) updates the file's identity and never undoes a person's choice.
- **Where the shot sits is derived, never stored** (source versus derived): from the compass (`from_compass`) or, better, from the
  station cards chained to neighbouring shots (`cave_capture::chain::chains`: at A3 the CURRENT card marks A3 and FORWARD marks A4; at
  A4 CURRENT marks A4 and REAR marks A3; two shared points fix the turn and the shift). CaveCAD must use the same result as the phone
  (the contract says so), so when `lidar-capture` reaches main `cave-lidar` calls that crate with the header read from the file; it
  is not reimplemented here.
- **In the log.** One attach is one transaction (`attach-lidar`); placing is `place-lidar`. No point data is ever in the file (a test
  checks every row stays small).

**Not built:** reading a `.cvcap` header from the file's bytes in the web app (the server and `cave_capture::peek_header` do), the
Scans-panel/shelf UI for LiDAR, fetching shots from the server into `lidar/`, and the chained placement (waits for `lidar-capture` on
main). **Question for the owner:** is `lidar-capture` meant to merge before this? Until it does, shots attach and resolve to stations
but are not drawn in place.

## 4. Browser storage (the biggest open risk)

### What v1 does today

- Each cave is one record in IndexedDB (`cavecad-shelf`, store `dxf`): the container bytes (about 77 KB for Pitfall Cave).
  `storeOpenCave` rebuilds the **whole** file (`pack`) and `put`s it about 1.2 s after each edit burst. An IndexedDB
  `put` is one atomic transaction, so a torn file cannot occur; the cost is O(file) per save.
- On failure it catches everything and sets `shelf.problem`: "This browser would not keep the cave (storage is full or
  blocked)". It does not distinguish `QuotaExceededError` from other errors and does not warn before it happens.
- Scans have their own handling (`local-pages.ts` words `QuotaExceededError` properly); caves do not.
- sqlite-wasm runs on a throwaway in-memory database per call (`new oo1.DB(':memory:')`), then exports bytes. Nothing
  persists inside SQLite.

### What is missing

1. **Persistence is not requested** (`navigator.storage.persist()`), so on Safari (7-day eviction of script-writable
   storage for sites not added to the home screen) and under storage pressure a browser may delete the shelf. There is no
   `navigator.storage.estimate()` use, so no early warning.
2. **No single-writer guard.** Two tabs (or a stale tab running the previous deploy) holding the same cave each autosave
   the whole file: last write wins and the other tab's edits are silently lost. This is the sharpest data-loss risk in v1
   (and a stale v1 tab can also overwrite a v2 record after the upgrade).
3. **No last-good copy.** If a write ever produced a bad file there is no previous generation to fall back to.
4. **No integrity check on open**, and no repair path.
5. **No one-click backup.** "Download a copy" exists per cave; there is no "back up everything".
6. **QuotaExceeded is not handled specially**: the person is not told what to do (free space, save a file) and the edit
   that failed stays only in memory.
7. **O(file) rewrite per save** will not scale to caves with hundreds of thousands of ops.

### Recommendation (staged, each stage ships alone)

**Stage B1 (cheap, before or with v2; no format change).**
- Request persistence once the person has a cave (`navigator.storage.persist()`), show the result in the shelf footer;
  read `estimate()` before each save and warn at 80% of quota.
- Web Locks: take `navigator.locks.request('cavecad-cave-' + id, {ifAvailable: true})` when a cave opens; if another
  tab holds it, open this one read-only with the reason ("open in another tab"). Announce on a `BroadcastChannel` so the
  other tab can say so too. A stale tab from before the deploy does not know the lock exists: mitigated by the build-id
  poll (`/build-info.json` already exists) showing "a newer CaveCAD is available, reload" and by merge-on-save below.
- **Merge on save.** Because ops commute, a save reads the stored copy first and appends any ops it does not have
  (by `op_hash`, section D2) before writing, instead of overwriting. Two tabs, or a tab and a synced-in room copy, cannot
  lose each other's edits. (For v1 files the same merge uses the semantic key.)
- Two generations: write the new bytes to key `id` and the previous bytes to `id@prev` in one IndexedDB transaction;
  open falls back to `@prev` when verification fails, and says so.
- Handle `QuotaExceededError` by name: stop autosave, keep the cave in memory, show "This browser has no room for more
  data. Save a copy of the cave now" with the Save button focused, retry when space is freed.
- "Back up everything": one zip with every shelf cave's file (reusing `zip.ts`), one click in the shelf menu; also offered
  before a format upgrade.

**Stage B2 (with v2).** Verify on open (last checkpoint segment), upgrade keeps `id@v1` until confirmed (section 7).

**Stage B3 (later, trigger: a cave whose save takes noticeably long, or a request for crash-proof live editing).**
Keep the database in OPFS through sqlite-wasm's `OpfsSAHPool` VFS in a dedicated worker, appending rows incrementally
(O(change) instead of O(file)) and exporting the container for backup. It needs no cross-origin isolation, but it needs
a worker boundary (the engine's wasm stays on the main thread) and WAL is unavailable there (use
`journal_mode=TRUNCATE`). Keep IndexedDB as the fallback where OPFS sync handles are missing (older iOS Safari, some
webviews) and as the format of record for "backup". Not recommended now: it is a large architecture change for a
problem nobody has yet, while B1 removes the real risks.

**Desktop (Tauri).** The folder file is the cave; the shelf copy is the fallback. Writes are already temp-and-rename;
add `fsync` of the file and its folder, take a lock file `.cavecad.lock` (pid, device) beside the cave while open,
and keep the existing backup folder rules (`cave-folder`: `backup/` with thinning) for the pre-upgrade v1 copy.

## 5. Soon (specified now, built as follow-on work; v2 blocks none of it)

### 5.1 Conflict rules, written down

Today's rule, now normative: every `(entity, field)` is a register; the op with the greatest `(clock, actor)` wins.
Added rules: (a) **one op = one user-meaningful change**: a stroke is created by one `create` plus one `set` of its
whole point list in one txn, never point-by-point; (b) big values (`Path`, `Map`, long text) are replaced whole, so a
concurrent edit of the same field by two people keeps one person's version whole (the loser's change is in the log and
can be re-applied, never half-merged); (c) fields that need per-key merging become entities (the reason a trim is an
object, `Kind::ScanTrim`), not larger maps; (d) `remove` then `create` of one id: the later stamp wins, fields keep their
own stamps; (e) an op naming an entity of another kind is rejected into `quarantine`. Property tests (section 8) pin this.

### 5.2 Sync without relying on `n`

`n` is local. Sync works on identity:
- **Fast path:** a `frontier(actor, max_clock, count)` table (rebuildable from the log). A peer says "I have, per actor,
  up to clock c with count k"; the sender sends ops with greater clock and checks counts.
- **Correctness path:** per-actor max clock cannot detect *gaps* (Lamport clocks of one actor are not contiguous, and a
  copy can hold ops 1..5 and 8). So reconciliation uses buckets: `buckets(actor, bucket = clock >> 10, count, set_hash)`
  (rebuildable). Peers compare bucket tables, then exchange the `op_hash`es of differing buckets, then ops. This needs no
  per-op sequence number and no change to op identity (finding 1).
- The wire carries txns whole (D1) so atomic apply holds.

### 5.3 Milestones

`milestones(id, label, author_actor, lamport_t, op_count, set_hash, generator, recorded_at)`. A milestone's *position* is
a **Lamport time cut**: all ops with `clock <= t`. Lamport clocks respect happens-before, so that set is causally closed
(a consistent state, unlike a cut by `n` or by per-actor vectors; finding 6). `op_count` and `set_hash` pin exactly which
ops were included, so a copy missing some says so. Publishing or exporting stamps `{lamport_t, set_hash, generator}`,
which makes "reproduce this map exactly" real: replay ops `<= t`, run generator version `g`. Built on it: time travel
(open the state at a milestone), diff between two milestones (ops in the difference of the two sets), per-field "who
last set this" (the winning op's actor, joined to `actors`), and **restore as a new txn** (an `actions_to_reach`-style
revert, as `Document::actions_to_reach` does today; never rewinds the log).

### 5.4 Rebuildable projections

`proj_stations`, `proj_notes`, `proj_search` (FTS5 if the wasm build has it; if not, a plain table) are caches filled by
replay and tagged `built_from = (op_count, set_hash, generator)`. A projection whose tag differs from the file's
checkpoint is stale and is rebuilt or ignored, never trusted. They are dropped on export and never read by sync.

### 5.5 Persistent undo

Rebuild each actor's per-scope undo stack from `txns` (`scope`, `undoes`) plus the log (prior values), so Undo works
after reopening. Needs only what D1 records.

### 5.6 Rooms wire

`sync_outbox` returns txns (`{ops, scope, label, detail, grp, undoes}`) instead of bare ops; the server keeps treating the
payload as opaque ciphertext. Receivers accept both shapes.

### 5.7 Pinned scene hashes

For each sample cave and each generator version, the museum stores `sha256(canonical derived scene)` (adjusted and not).
A test recomputes it: a rendering/adjustment change without a generator version bump fails. Bumping the version adds a
new pinned value; old maps built under the old version stay reproducible only while that generator is still shipped
(so deprecating a generator version is a decision, with a milestone check, not an accident).

## 6. Later (note only; each with the trigger that makes it worth doing)

| Idea | Trigger |
|---|---|
| Per-actor signed ops (ed25519 over `op_hash`) | files shared between people who must not be able to forge each other's edits (survey records, regulated or landowner-facing data) |
| Compressing old segments (zstd codec id 2 in the container; per-segment dictionaries) | caves above ~50 MB at rest, or when zstd is wanted for the browser and a wasm-safe decoder is accepted |
| Compact binary payloads (instead of JSON) | profiling shows payload parse dominating load for caves over ~200k ops, or file size matters more than inspectability |
| Real sequence merge for ordered lists (notebook rows, trip order) | two people reordering the same list and the whole-value replace losing intent becomes a reported problem |
| OPFS-backed live database (stage B3) | a save over 200 ms, or crash-proof live editing for large caves |
| Per-entity (not whole-file) sync and partial loading | a cave too large to hold in memory on a phone |

## 7. The v2 schema and the v1 upgrade

```sql
PRAGMA application_id = 1128481092;            -- 0x43434144 "CCAD"
PRAGMA user_version = 2;

CREATE TABLE IF NOT EXISTS meta (key TEXT PRIMARY KEY, value TEXT NOT NULL) STRICT;
-- keys: format_version=2, min_reader=2, min_writer=2, cave_id, name, generator, set_hash, op_count, prune_token (transient)

CREATE TABLE IF NOT EXISTS actors (
  actor INTEGER PRIMARY KEY, name TEXT NOT NULL DEFAULT '', device TEXT NOT NULL DEFAULT '',
  first_seen INTEGER, seen_at INTEGER) STRICT;

CREATE TABLE IF NOT EXISTS txns (
  actor INTEGER NOT NULL, txn INTEGER NOT NULL,
  label TEXT NOT NULL DEFAULT '', detail TEXT NOT NULL DEFAULT '', scope TEXT NOT NULL DEFAULT '',
  grp INTEGER, undoes_actor INTEGER, undoes_txn INTEGER,
  n_ops INTEGER NOT NULL DEFAULT 1, recorded_at INTEGER,
  PRIMARY KEY (actor, txn)) STRICT, WITHOUT ROWID;

CREATE TABLE IF NOT EXISTS cave_ops (
  n INTEGER PRIMARY KEY AUTOINCREMENT,         -- local arrival order, never reused, never an identity
  actor INTEGER NOT NULL, clock INTEGER NOT NULL, txn INTEGER NOT NULL,
  kind TEXT NOT NULL CHECK (kind GLOB '[a-z]*' AND length(kind) <= 24),
  field TEXT NOT NULL DEFAULT '', target_id TEXT NOT NULL,
  pv INTEGER NOT NULL DEFAULT 1,
  payload TEXT NOT NULL CHECK (json_valid(payload)),
  op_hash BLOB NOT NULL UNIQUE CHECK (length(op_hash) = 32),
  recorded_at INTEGER,
  UNIQUE (actor, clock, kind, target_id, field),
  FOREIGN KEY (actor, txn) REFERENCES txns (actor, txn) DEFERRABLE INITIALLY DEFERRED) STRICT;
CREATE INDEX IF NOT EXISTS cave_ops_target ON cave_ops (target_id, field);
CREATE INDEX IF NOT EXISTS cave_ops_txn ON cave_ops (actor, txn);

CREATE TABLE IF NOT EXISTS quarantine (n INTEGER PRIMARY KEY AUTOINCREMENT, reason TEXT NOT NULL, raw TEXT NOT NULL) STRICT;
CREATE TABLE IF NOT EXISTS checkpoints (up_to_n INTEGER PRIMARY KEY, op_count INTEGER NOT NULL, set_hash BLOB NOT NULL, created_at INTEGER) STRICT;
CREATE TABLE IF NOT EXISTS cave_snapshot (id INTEGER PRIMARY KEY CHECK (id = 1), up_to INTEGER NOT NULL,
  payload TEXT NOT NULL CHECK (json_valid(payload)), pruned_count INTEGER NOT NULL DEFAULT 0, pruned_set_hash BLOB) STRICT;
CREATE TABLE IF NOT EXISTS asset_checks (path TEXT PRIMARY KEY, size INTEGER NOT NULL, sha256 TEXT NOT NULL) STRICT;
-- soon: milestones, frontier, buckets, proj_*   (all additive, none read by older apps)

CREATE TRIGGER IF NOT EXISTS cave_ops_no_update BEFORE UPDATE ON cave_ops
  BEGIN SELECT RAISE(ABORT, 'cave_ops is append-only'); END;
CREATE TRIGGER IF NOT EXISTS cave_ops_no_delete BEFORE DELETE ON cave_ops
  WHEN (SELECT value FROM meta WHERE key = 'prune_token') IS NULL
  BEGIN SELECT RAISE(ABORT, 'cave_ops is append-only; use prune'); END;
```

Differences from v1, with reasons: no `cave_id` column (one cave per file; `meta.cave_id`; saves a repeated 36-byte string
per row); `n` is `AUTOINCREMENT` so a pruned `n` is never reused (v1's plain integer relied on `head` bookkeeping);
`kind` check is a shape, not a list (D4); `STRICT`/`json_valid`/triggers/FK (D6); `txn`, `pv`, `op_hash`,
`recorded_at`, `txns`, `actors`, `checkpoints`, `quarantine` (D1-D3). `asset_checks` is unchanged.

### Upgrade v1 -> v2 (in memory first, written only after it verifies)

1. Detect v1: `meta.format_version = '1'` and `PRAGMA user_version = 0`. Anything with `format_version > 2` or
   `min_reader > 2` is refused; `min_writer > 2` opens read-only (D4).
2. **Keep the original**: browser, copy the stored bytes to IndexedDB `id@v1` (and offer "Back up everything" first);
   desktop, write `backup/<name>-<date>-v1.cavecad` through the existing backup rules; native tool, `<file>.v1`.
3. Read all v1 rows (`ops_of`), decode with the v1 decoder (unknown kinds cannot exist in v1: its CHECK forbids them).
4. Build the v2 database: for each row compute `op_hash`, set `pv = 1`, `txn = clock` (singleton txn), insert a `txns`
   row `(actor, clock, '', '', '', null, null, null, 1, null)`, `recorded_at = NULL` (unknown, not invented), carry
   over the v1 snapshot as a cache only if its `up_to` rows still exist, and `asset_checks` rows unchanged; add one
   `actors` row per distinct actor with empty name; write checkpoints; set `meta` (`format_version = 2`, `min_reader = 2`,
   `min_writer = 2`, carrying `cave_id`, `name`, `generator`); create triggers last.
5. **Verify before replacing**: replay the v2 file, compare the document digest with the v1 replay (equal `Document` and
   equal sorted snapshot ops) and `verify` must pass. On any difference, abort, keep v1, report.
6. Replace the stored file atomically (one IndexedDB transaction / temp-and-rename); keep `id@v1` until the next
   release, then the person can delete it in the shelf ("Remove old copy").
7. Pruned v1 files (snapshot is the only record): the snapshot ops become rows with synthetic singleton txns and
   `pruned_count = 0`; the v1 prune had already lost the history, nothing more is lost.
8. Downgrade copy: `Save a copy for older versions` writes v1 rows from the v2 file (drops txns, hashes, actors,
   unknown kinds with a warning that lists how many were left out). Offered for one release cycle.

## 8. Testing (SOPs)

- **Museum** (D5): every golden file of every version loads, upgrades and replays to its `.expected` digest, natively and
  through the web engine.
- **Property-based convergence** (`proptest`, dev-dependency of `cave-oplog`, falls back to a seeded generator if the
  dependency is refused): generate random op sequences (creates, removes, sets over a small id and field space, several
  actors, interleaved clocks, txns of 1-5 ops). Apply them (a) in order, (b) shuffled, (c) with random duplicates, (d)
  split in two stores that exchange ops in random batches and orders (delayed delivery). All must give the same
  `Document` and the same checkpoint `set_hash`. 10,000 cases in CI, 1,000,000 nightly by hand.
- **Corrupted-row fuzzer** (extends the v1 garbage-row test): flip random bytes of random columns, truncate payloads, swap
  hashes, duplicate semantic keys with different payloads, insert unknown kinds/fields/`pv`, cut a container stream at
  random offsets. Required: never a panic or hang; `verify` names the bad rows; unknown data becomes Opaque; collisions
  go to `quarantine`; the surviving rows still replay.
- **Differential test**: for every sample cave and every random case, build the document by the old JSON path
  (`ops_from_json` -> `apply`) and by the SQL path (`save_document` -> `load_document`), and through v1 -> v2 upgrade; all
  documents and all `Document::snapshot()` digests must be equal.
- **Canonical encoding vectors** (D2): fixed known answers; plus a test that serde's own output reformatted (spaces, key
  order, `1.0` vs `1`) hashes the same.
- **Determinism of metadata**: shuffling `recorded_at`, `n`, `txn` grouping and actor names changes neither the document
  nor the `set_hash`.
- **Hardening probes**: update and delete of a row abort; prune works only inside its transaction; `PRAGMA application_id`,
  `user_version`, `integrity_check`; the schema loads in sqlite-wasm (node and the real browser).
- **Forward carry**: a file with a made-up newer kind/field/`pv`/column/table is opened, edited and saved by the current
  app; afterwards the unknown rows, columns and tables are byte-identical and the warning was shown.
- Existing checks as in CLAUDE.md (fmt per crate, clippy `-D warnings`, `cargo test`, wasm32 build, code index,
  `svelte-check`, `npm test`).

## 9. Self-review: gaps and contradictions found, and how they were resolved

1. **Per-actor max clock cannot detect missing ops** (Lamport clocks of one actor jump and are not contiguous), so a
   version vector alone would let sync lose ops silently. Resolved: bucket set-hash reconciliation is the correctness
   path; the vector is only a fast path (5.2). No per-op sequence number is needed.
2. **Hash vs payload upcasting**: hashing the upcast form would change hashes when a pv changes and create duplicates
   across versions. Resolved: hash the stored `(pv, payload)`; stored rows are never rewritten; upcast in memory.
3. **Hash vs txn/recorded_at**: if either were hashed, one op arriving with and without a txn (or at different times)
   would duplicate. Resolved: neither is in the hash (D2, D3).
4. **A closed `kind` CHECK would make forward carry impossible** (an older app's INSERT of a newer kind fails, or the
   row cannot exist in its schema). Resolved: shape check only, decode-level Opaque.
5. **Two unique keys**: the hash key and the semantic key can disagree (same stamp, different payload). Resolved:
   semantic collision with a different hash is quarantined, not silently ignored as in v1, and warned.
6. **Milestone position**: a cut by `n` or by per-actor vector is not causally consistent. Resolved: Lamport time cut,
   pinned by `set_hash`.
7. **v1 apps and v2 files**: protection depends on v1 checking `format_version` before reading. Verified in the v1 code
   (`CaveFile::adopt`/`check_version`, and `readCaveDb` in `cavedb.ts`). Stale browser tabs of v1 cannot be fixed, only
   mitigated (merge on save, build-id poll, `id@v1` copy).
8. **`recorded_at` and CLAUDE.md**: the core must not read a clock. Resolved: the app passes the time in; it is nullable;
   a test proves it influences nothing.
9. **Actor ids are per session, not per person**: `actors` needs one row per session, with the display name supplied by
   the app (account name or device label); a person is not an actor id.
10. **WAL is not available in the browser** and breaks "one file" natively. Resolved: WAL only for the native live
    file, checkpointed away before any at-rest write; `synchronous=FULL` everywhere.
11. **Prune vs checkpoints**: deleting rows would invalidate `set_hash`. Resolved: `pruned_count`/`pruned_set_hash` in
    the snapshot row.
12. **Undo scopes vs atomic txn**: a gesture can span scopes; per-panel undo must not undo another panel's work.
    Resolved: txn is per scope step; `grp` links the txns of one gesture for revert/browsing only.
13. **Trigger vs upgrade**: the append-only trigger would block the v1->v2 copy if installed early. Resolved: triggers are
    created last, after the copy verifies; upgrade writes a new database rather than altering the old one.
14. **Rooms wire** has no txn: ops from a room are singleton txns until the protocol carries one (5.6); documented, not
    blocking.
15. **Hash is not security**: stated so nobody relies on it against forgery; signing is "later".
16. **Contradiction check**: D4 ("never delete") vs D6 (triggers, prune): prune is the single, explicit, logged exception
    (`meta.prune_token` inside one transaction, `pruned_*` recorded). D2 (hash excludes txn) vs D1 (txn is atomic unit):
    atomicity is about *application*, identity is about the op; both hold.

## 10. Open questions for the owner

1. **Q1 Names in shared files (D3).** A shared `.cavecad` would say who edited. Default proposed: record names, and offer
   "do not include names" on export. Confirm, or default to off?
2. **Q2 How long do we keep the v1 downgrade copy and `id@v1`?** Proposed: one release cycle, then the shelf offers to remove it.
3. **Q3 Hash strictness on open.** Proposed: verify the newest checkpoint segment always and the whole file in the
   background; a failed check warns and opens read-only until the person chooses "Open anyway" or "Restore previous copy".
   Alternative: never block, only warn.
4. **Q4 Browser stage B1 first?** The single-writer and quota risks exist today independent of v2. Proposed: ship stage B1
   (persistence, lock, merge-on-save, backup, quota message) as its own release before v2.
5. **Q5 Actor display names.** Proposed source: the signed-in member's name, else "Guest", plus a device label the
   person can edit. Is that right for free (no-account) users?
6. **Q6 Generator-version policy (5.7).** How many old generator versions must stay reproducible? Proposed: all until a
   milestone check says no map in the museum depends on it.

## 11. Rollout

1. Museum v1 (generated from main, before any change) and the browser stage B1 (independent of the format).
2. **v2 core** (D1-D6) as one release: format, upgrade, loader carry-through, engine txns, web wiring, tests.
3. Soon items, each on its own (5.1 conflict rules + property tests first, then 5.5, 5.3, 5.2, 5.4, 5.7).
4. Later items only on their triggers.
