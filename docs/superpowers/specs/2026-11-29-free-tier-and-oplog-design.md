# Free tier, member unlocks, and the op-log cave file

Date: 2026-11-29. Status: design approved by Nathan in chat (product choices below), spec awaiting his review.

## Why

Sign-in is required today and only invited people get in. Since server caves (2026-10-26) a cave lives
only on the server, so there is no local mode. Nathan wants one app where:

- anyone can open cavecad.com and work, with caves stored on their own machine, no account;
- an invited person who signs in unlocks server storage, rooms, classrooms and multiuser editing.

Along the way Nathan chose a single native cave format: an operation log in SQL, with DXF as one more
imported/exported format.

## Product decisions (Nathan, 2026-11-29)

- **No sign-in for free use.** cavecad.com opens straight into the app. Sign-in is a button, not a gate.
- **One app, unlocked by invite** (approach A). No separate free site, no anonymous server accounts.
- **Per cave: local or server.** Members keep the local shelf and can Move a cave to the server and back.
  Rooms, classrooms and multiuser editing exist only for server caves.
- **Hosting is for members.** Free users may join a classroom by link as read-only watchers.
- **The cave is an op log in SQL.** DXF is a format like Therion and Compass: import for now, export always.
  Nothing else writes DXF.

## Current state (what exists)

- Every user signs in (TinyAuth/own sign-in, `apps/web/src/lib/account.svelte.ts`, `lib/gates.ts`).
- The server keeps a cave as numbered `history` rows and a forward-only `snapshots` row
  (`apps/server/src/db.ts`), as JSON text (`{c, ops}`, snapshot `{upTo, ops}`).
- `.cavecad` is a zip: `manifest.json`, `cave.json` (the ops from `engine.syncSnapshot()`), `scans/`.
- The browser shelf still keeps caves locally (IndexedDB, native JSON; `apps/web/src/lib/shelf.svelte.ts`); a signed-in member's caves also get a Private room on the server automatically. Scan pages are the exception: adding them uploads them to the server, so free users cannot add scans yet (open question below).
- The 30-day offline pass makes the app read-only past 30 days (`lib/readonly.ts`).

## Design

### 1. Modes and gates

- `account.phase` gains `anonymous`. It is the start state when there is no valid session; `signed-out`
  stays for a session that expired.
- `lib/gates.ts` drops the login gate for free use; the cave gate (pick or start a cave) stays.
- The account menu has two entries: **Sign in** (opens the existing sign-in; says nothing about what it
  unlocks) and **Request invite** (section 6). Not-invited and removed pages still apply to people who try
  to sign in without an invite; they say only that the address has no access, and offer Request invite.
- The server API stays closed to anonymous callers except the watcher path (section 4).

### 2. Cave storage: one interface, two backends

- Plan 1 (free mode) changes no storage: the existing shelf is the local backend; plan 2 adds the per-cave choice.
- A cave-storage interface (open, list, create, apply ops, snapshot, delete, move) with a **local** and a
  **server** backend. Each cave records where it lives.
- The shelf lists local and server caves together, marked by where each lives.
- **Move to server** copies first and removes the local copy only after the server confirms; it can be
  resumed if the network drops. **Move to local** is the reverse and is offered to owners.
- The local backend works offline and never locks. The 30-day offline-pass lock applies to server caves only.

### 3. The op-log file format

- The native store is SQLite, same schema in the browser (SQLite WASM on OPFS, IndexedDB where OPFS is
  unavailable) and on the server. Moving a cave is copying rows.
- Core table `cave_ops (cave_id, n, actor, clock, kind, target_id, payload)`: one row per operation, ids
  stable (`cave_id::Id`), clocks logical, never wall time. Plus a forward-only snapshot table.
- Derived projection tables (`stations`, `shots`, `trips`, `scans`) are rebuilt from the ops and never
  hold authored data: the source-vs-derived rule. They arrive in a later step; the op log comes first.
- `.cavecad` becomes a single SQLite database file holding the ops and the scan pages. A reader still
  accepts the old zip form and refuses a newer version with a reason.
- **Format importers** (DXF now; Therion, Compass, Survex, Walls later) read a file once and write an op
  log. DXF is also an export format (Project export). No other path writes DXF.
- Existing server caves convert from JSON blob entries to `cave_ops` rows by a one-way migration, with the
  daily backup taken first and a replay check that the converted cave equals the old one.

### 4. Watchers (free users joining a classroom)

- A member makes a classroom link for a cave they own. The token's hash is stored, as invites do today.
- The token grants read-only access to that one room: the room stream, that cave's scans, and presence. It
  cannot write ops, list caves or reach any other data.
- A watcher types a display name, gets no account, and shows in presence as `watcher`.
- Raise-hand and chat are separate message types and never touch cave ops.
- The link expires (default 12 hours) and can be revoked. The server caps watchers per room and
  rate-limits joins per IP.

### 5. What free users see: member features are invisible

Standing rule (Nathan, 2026-11-29): no paywall teasers. A free user must not see, or be able to tell from
the interface, that member features exist.

- **Not rendered, not greyed out.** Rooms, Classroom, Live group, Move to server, Admin, server-storage
  settings, member-only ribbon buttons, shelf badges and menu items are absent from the DOM, not disabled,
  hidden by CSS, or shown with a lock or "upgrade" label.
- **One gate, in code.** A single capability check (`can('server')`, `can('rooms')`, ...) in one module
  decides every member-only item; panels and ribbon entries register behind it. The check is true only for
  a signed-in member, so a new feature added later is hidden by default.
- **Everything else too:** Handbook pages, search results, command lists, tooltips, onboarding, empty
  states, error messages and the Cave Shelf's wording do not mention member features to free users.
  The Handbook filters member-only pages out of its index.
- **Saved layouts** that name a member-only panel drop it silently on a free session.
- **Only exceptions:** the **Request invite** page (section 6) is the one place that lists what members get;
  the watcher join page a classroom link opens shows only what a watcher can do; the "Sign in" entry says
  nothing about features.
- Hiding is for tidiness; the server still refuses every member call from a non-member.
- Scans live in the local store; they upload with the cave on Move to server.
- Phone and desktop apps get the same local mode; the phone's login gate goes away for free use.

### 6. Request invite

- Account menu > **Request invite** opens one page: a short list of what an invited account unlocks
  (server storage, rooms and multiuser editing, classrooms) and an email field with a Send button. Nothing
  else in the app describes these features.
- `POST /api/invite-requests {email, note?}`, open to anonymous callers. Same reply every time ("Thanks, if
  we can add you we'll email you"), so it reveals neither membership nor existing requests. Rate-limited
  per IP and per address, a request per address kept once, and a valid-email check.
- Requests are stored (`invite_requests`: email, note, created, state) and listed in the Admin tab, where
  an admin Approves (makes a normal invite and sends the usual invite email) or Dismisses.
- The page's feature list is a single data file in the app, so wording changes in one place.

## Plan 3 decisions (op-log file format, 2026-11-30)

Recorded while building plan 3. Owner's vision (2026-11-30): the cave file is a self-describing SQL database
that rebuilds the whole map from instructions, like the edit history; scans and symbols are references into a
package directory, not stored in the database.

### What the cave is

- **A cave is a package.** The SQLite file plus the folders beside it, which is the existing cave folder
  (`cave-folder`, `docs/specs/2026-10-26-new-cave-folder.md`): `<Cave name>/<Cave name>.cavecad`, `scans/`,
  `survey/`, `images/`, `lidar/`, `surface/`, `documents/`, `trips/`, `exports/`, `backup/`, and the hidden
  `.cavecad/` cache. No second layout. `cave-folder` already says "nothing in a subfolder is needed to open
  the cave": that stays true, a missing asset never stops the cave opening. For sharing as one file, the
  bundle is a zip of the package folder (what Project export already makes); no new bundle format. The
  old `.cavecad` zip stays readable (`sniff` tells it from SQLite).
- **The log is the single source of truth.** The file holds: the ordered ops (actor, logical clock), small
  settings (`meta`), a snapshot cache, and recorded size and hash of referenced files. Nothing derived is
  stored as truth (adjustment, shaped lines, fills, profile views, rendered imagery); it is regenerated
  deterministically (seeded randomness). Test: replay the ops alone into an empty document and compare the
  derived scene, adjusted and not, byte for byte, on Pitfall Cave, Fingerprint Cave, Plumbline Pit, Stairstep.
- **Parametric.** Authored things are parameters: stations, shots, strokes with widths, a symbol's name,
  position, rotation and scale, a scan's path and placement (alignment, look) and each trim outline, which is an object of its own (`Kind::ScanTrim`, id from trip + view + page, so it can be selected, annotated and moved on its own). No baked pictures.
  The current `cave-doc` model already does this (`Kind::Scan` with `ScanPath` + `TripScanAlign`/`TripScanTrim`,
  `Kind::Symbol` with `SymbolName/At/Rotation/Scale`); moving, scaling or rotating one is a `set` op on its id.

### Assets are references, not bytes

- **No image or symbol bytes in the database.** A scan or symbol is an entry (stable id + reference name +
  placement settings, all ops). The reference name of a scan is its path inside the package (`scans/p1.png`).
- **One file, several entries.** A scan page can hold several sketches. Each is its own entry (path with a piece mark, `page.png|#2`) with its own placement and its own trim object, all referring to the one file. The check, the recorded size and hash, and "missing" are about the file, so one missing page is reported once however many sketches use it.
- **Missing or changed is a condition, not corruption.** `check_asset` returns `Ok`, `Missing`, `Changed`,
  `BadReference` or `Unreadable`. The entry stays, the map draws a placeholder, the app can name the file.
  A changed file is still used (and flagged); the user can re-link.
- **Integrity hash and size: yes, as a check.** `asset_checks(path, size, sha256)` is recorded when a file is
  added and compared when it is read. It is a disposable cache, never the file's storage, and its absence
  means "nothing to compare".
- **Symbols are versioned and extensible** (`cave-symbols`). Every symbol has a `version` (the built-in data
  reads as 1; a changed drawing is a new version, never an edit in place). A reference is `key` or
  `key@version`. A package can carry its own libraries: JSON files in its `symbols/` folder
  (`{"name", "symbols": [...]}`, same shape as the built-in data, checked on load: `sym-` keys, no repeats,
  usable drawings), so custom additions and several versions of one key can live together. Lookup order: the
  package's libraries first, then the built-in set. A pinned version that is found wins; if only another
  version exists the result is `VersionMismatch`, never a silent substitution: the map shows a placeholder
  and offers to use the version found. An unpinned reference (every map made so far) takes the newest in the
  first place that has the key. New placements should be stamped `@version`; wiring that into the app's
  placing tools is app work that follows.
- **Generator stamp.** `meta.generator` holds the version of the app that last wrote the cave, so a later
  app can tell a map was built under older rules (`stamp_generator`). `format_version` (1) is separate: a
  newer file is refused with a reason.
- **Legacy import.** `import_legacy(cave.json)` writes the ops. The old zip's `scans/` and `surface/` files
  are not taken into the database: the caller writes them into the package folder and records them with
  `record_asset`. Unzipping stays in the web and desktop callers.

### The log

- **Two crates.** `cave-oplog` is the wasm32-safe core: row encoding, the `OpStore` trait, in-memory store,
  replay, snapshot cache, asset and symbol rules, `SCHEMA_SQL`. `cave-sqlite` is the native rusqlite store and
  file handling. SQLite is never linked into the wasm core. Package files are read through the existing
  `cave-store::Store` trait.
- **One extra column, `field`.** `cave_ops` is `(cave_id, n, actor, clock, kind, field, target_id, payload)`.
  `kind` is `create`, `remove` or `set`; `field` is the field name for a `set`. A unique key on
  (actor, clock, kind, target_id, field) with `INSERT OR IGNORE` makes appends idempotent.
- **A note per object is just an op.** The Note property adds a `Field`; its value is a `set` op on the
  object's stable id (found with `ops_for_target`). No schema change.
- **Integers.** `actor` and `clock` are u64 in the engine, stored as the same bits in a signed INTEGER.
- **Snapshot is a cache.** `update_snapshot` folds the log into `cave_snapshot` without touching the rows;
  `drop_snapshot` forgets it and the log rebuilds the cave. `prune` (opt-in) also deletes the folded rows; after
  that the snapshot is the record and cannot be dropped. Pruning loses replaced values and history.
- **Compression is native to the file** (`cave_oplog::container`). A `.cavecad` is a 16-byte header
  (magic `CAVECAD\0`, container version, codec, unpacked length) followed by the SQLite database, deflated (codec 1;
  codec 0 stores it as is). The core does it in pure Rust, so the browser (through `cave-wasm`), the desktop app and
  `cave-sqlite` write the same bytes. A bare SQLite database is still a valid cave file (what a native build keeps while
  it edits, and what earlier copies on a shelf are); readers refuse a newer container version, an unknown codec, a
  damaged stream or a wrong length with a reason, and check the declared size before allocating. Pitfall Cave: 640 KB
  as a bare database, 77 KB packed (the old JSON ops were 207 KB). Rows are not compressed one by one (payloads are
  small); the whole database is, which also removes SQLite's page overhead. zstd is a later codec id if wanted.
- **Browser and desktop (done 2026-11-30).** The web app (and so the Tauri desktop app, which runs it) writes and
  reads the file with sqlite-wasm (`@sqlite.org/sqlite-wasm`, pinned) on the same `SCHEMA_SQL`; the rows come from the
  Rust engine (`cave-wasm` `oplog_encode`/`oplog_decode`), so the browser writes exactly what `cave-sqlite` reads.
  The shelf keeps each cave as the file's bytes in IndexedDB (not OPFS: it needs no cross-origin isolation and
  works in every browser and in the Tauri webview; OPFS can be added later behind the same bytes). Save and the
  cave's folder write the SQLite file; sending a cave with scans writes the package as a zip (`<name>.cavecad` plus
  `scans/` and `surface/`). Open reads a SQLite file, a package zip, or an older zip with `cave.json`. Rooms still
  speak JSON ops; the server is untouched (step 5).

## Errors and edge cases

- Move to server interrupted: the local copy stays; the next attempt resumes.
- Signing in with local caves present: they stay local until moved; nothing is uploaded unasked.
- Invite later withdrawn: server caves become unavailable to that member, local caves are unaffected.
- A watcher link used after expiry or revocation: refused with a plain message, no cave data returned.
- Importer errors name the file, the line and the reason; a failed import writes nothing.

## Testing

- Op-log round trip (build, serialise, reload, compare) and convergence (order independence) on the
  four sample caves (Pitfall Cave and Plumbline Pit included).
- DXF import of the sample caves into the op log, compared with the cave they were exported from.
- Invite requests: anonymous POST works and always answers alike, limits hold, duplicates collapse, the Admin list shows pending ones, Approve creates a normal invite.
- Server: a watcher token can read only its own room and cannot write; revoked and expired tokens refused;
  per-room and per-IP limits hold. Migration test: old blob history converts and replays identically.
- Existing `tests/gates.check.ts`, `account.check.ts` and `roomclient.check.ts` updated for the anonymous
  phase; a new check for the local backend and for Move to server (interrupt and resume).
- Invisibility check: with an anonymous session, walk the registries (panels, ribbon, commands, settings,
  Handbook index, shelf menus) and assert no member-only entry is present; a test fails when a new feature
  is registered without the capability check.
- Checks before commit as in `CLAUDE.md`.

## Rollout order

1. Op-log schema and the local store that uses it (wasm32-safe core stays free of file access: storage
   comes in through a trait).
2. Free mode: remove the sign-in gate, restore the local shelf on the new store.
3. Member mode: per-cave Move to server and back; scans move with the cave.
4. Watch-only classroom link for free users.
5. Server migration to `cave_ops`, then projection tables and queries.

## Not in scope

- Automatic approval of invite requests (an admin always decides).
- Anonymous editing or anonymous guest editing of rooms.
- Billing or paid plans; "free" and "invited" are the only tiers.
- Importers other than DXF (the format-importer shape is defined; others come later).
- Co-editing for local caves (needs the server).

## Open questions

- **Free users and scans.** Adding scans uploads them to the server (`lib/cave-pages.svelte.ts`, `cannotAdd`), so free users can view but not add scan pages. They need a local scans store (browser storage, as before server caves) that uploads with the cave on Move to server. Not built; decide whether it belongs in plan 2.

- OPFS availability on iOS Safari and in the Tauri webview decides the IndexedDB fallback; confirm in step 1.
- Watcher and per-IP limits (suggested: 50 watchers per room, 20 joins per minute per IP) are starting
  values to tune.
