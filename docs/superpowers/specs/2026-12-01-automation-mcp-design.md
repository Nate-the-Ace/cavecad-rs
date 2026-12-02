# Automation MCP: typed actions for every function of the app — design

Date: 2026-12-01. Status: approved in conversation, awaiting written-spec review.

## Goal

Everything a person can do in CaveCAD can be done by a script or an agent through the MCP server, by
calling named, typed **actions** on the engine and the app's stores, not by pressing buttons by label. The
end state is automation (batch jobs, agents, tests). This spec fixes the architecture for all of it and
defines **phase 1**. Later phases are listed, each to get its own spec and plan.

## Decisions (Nathan, 2026-12-01)

- **Typed tools on the engine.** An action per app function, returning JSON. The existing UI-puppeteering
  tools (`cavecad_app_click`, `_type`, `_key`, `_find`, `_text`) stay as a fallback and for testing the UI itself.
- **Dev test builds only for now.** Nothing ships to stable. The actions ride the existing debug bridge
  (`apps/desktop/src-tauri/src/bridge.rs`, cargo feature `debug-bridge`, 127.0.0.1 only, per-start key file).
  Whether and how to ship it to stable builds (an opt-in setting) is decided later, in its own spec.
- **Approach: a page-side action registry.** Not a hand-written tool per function in the MCP server (drifts
  from the app), and not generated from the ~218 wasm exports (low-level, no stable ids or undo scopes).

## Architecture

Three parts, each with one job.

1. **`apps/web/src/lib/automation/registry.ts`** (pure, no DOM; tested under `node --experimental-strip-types`).
   The type `Action = { id, title, description, input (JSON Schema), run(input) => Promise<unknown>, phase, mutates }`,
   `register`, `list` (id, title, description, input schema, `mutates`) and `run(id, input)`. `run` validates the
   input against the schema first and turns anything thrown into `{ ok: false, error: '<plain sentence>' }`.
   Results are `{ ok: true, value }`.
2. **`apps/web/src/lib/automation/actions-<domain>.ts`** (one file per domain, e.g. `actions-cave.ts`). Each
   registers its actions by calling the app's own functions (`openKept`, `startCave`, `saveCave`,
   `engine.undo`, ...). Actions contain no logic of their own beyond argument handling and result shaping, so
   the app and the automation can never disagree about what a function does.
3. **The bridge page hook and the MCP server.** `debug-bridge.ts` adds `window.__cavecadBridge.actions =
   { list, run }`. `tools/cavecad-app-mcp/server.mjs` calls `list` when it starts a `tools/list` and exposes
   each action as a tool named `cavecad_<id with dots as underscores>` (e.g. `cavecad_shelf_open`), with the
   action's schema as the tool's `inputSchema`. It also exposes `cavecad_do { id, input }` for clients that
   cache the tool list, and `cavecad_actions` (the list, with phases). **A new app function needs one registry
   entry and no MCP code change.** The Rust bridge needs no change: actions go through `eval`.

## Rules every action follows

- **Stable ids.** An authored object is addressed by its `cave_id::Id` (as a string), never by list position
  or station label. Lists return ids so later calls can use them.
- **Edits are normal operations.** An action that changes the cave goes through the same engine edit path a
  tool uses, with the right undo scope (`Scope` in `lib/engine.ts`), so it shows in history and is undone by
  that scope's Undo. Never call undo or redo without a scope.
- **Lengths in metres** in and out (the stored unit); no unit parsing in actions. Angles in degrees.
- **Dialogs have a path form.** A function that opens a native file or folder dialog for a person gets, for
  automation, an input that takes a path instead (desktop only; the dialog is unchanged for people).
  Anything that still needs a person (a sign-in, a permission prompt) is marked `uiOnly` in the inventory.
- **Errors are sentences** in the app's own words (`{ ok: false, error }`), never stack traces. A failed
  action changes nothing.
- **Read actions are free of side effects**; every other action has `mutates: true`.
- **Deterministic:** randomness is seeded, no wall-clock in results beyond what the app already stores.

## The inventory (what "all functions" means)

`apps/web/src/lib/automation/inventory.ts` lists every user-facing function of the app, each as
`{ label, where, action | uiOnly: reason, phase }`. It is seeded from the ribbon (every tab, group and button
in `Ribbon.svelte`), the dock panels, the shelf and the user menu. A node test (`automation.check.ts`) fails
when:

- a ribbon button label in `Ribbon.svelte` is not in the inventory;
- an inventory entry names an `action` that is not registered (for phases already built);
- a registered action is not in the inventory;
- an action has no description or an invalid schema.

So a new feature cannot ship without deciding its automation story, the same way the property registry works.

## Phase 1 (this spec's build)

The framework plus the data-less core: **shelf, cave file, undo/redo, state.**

| Action | What it does | Calls |
|---|---|---|
| `state.describe` | Open cave name and id, units, counts (stations, legs, trips, drawings), unsaved flag, active panel and ribbon tab, whether the shelf, the privacy gate, the landing or the tour is up | `engine.shelfSummary`, stores |
| `shelf.list` | Caves on the shelf (ids, names, trips, length, folder, favourite) and the Samples | `shelf.records`, `shelf.samples` |
| `shelf.open` | Opens a kept cave by id; closes the shelf | `openKept` |
| `shelf.openSample` | Opens a Sample by id | `openSample` |
| `shelf.close` / `shelf.show` | Puts the shelf away / brings it up | `shelf.open` |
| `cave.new` | New empty cave: name, unit (`ft`/`m`), optional folder path | `startCave` |
| `cave.save` | Saves; `{ as?: path }` for Save a copy | `saveCave` |
| `cave.openFile` | Opens a `.cavecad` file by path (desktop) | `openFromHome` |
| `cave.import` | Imports a survey file or folder by path | `importSurvey`, `importSurveyFolder` |
| `cave.export` | Exports DXF, survey formats or a project zip to a path | `exportDxf`, `exportSurvey`, `exportProject` |
| `cave.close` | Closes the open cave | `closeOpenCave` |
| `history.undo` / `history.redo` | `{ scope }` required; says whether anything changed | `engine.undo/redo` |
| `app.gate` | Reads the privacy gate / landing / tour state; `app.acceptPolicy` and `app.startTour` / `app.skipTour` for tests of the first run. Accepting records the real stored version, so a test must clean up after itself | `consent`, `tour` stores |
| `settings.get` / `settings.set` | Units (metric/imperial), theme; reads and writes the same stores the View tab does | stores |

Also in phase 1: the MCP server's dynamic `tools/list`, `cavecad_do`, `cavecad_actions`, and the fixes in PR #66
(eval syntax errors, error messages, screenshot hint) are a prerequisite.

## Later phases (each its own spec, plan and PR)

2. **Survey data:** trips, shots, stations, instruments, the live survey session.
3. **Drawing:** lines, walls, areas, symbols, text, leaders on Map, Profile and Cross Section, with snapping;
   gestures become coordinate-taking actions, never synthesised mouse events.
4. **Selection and properties:** select by id and by query; read and write any property in the registry
   (`property-defs.ts`) in bulk, exactly as the Selection tab does.
5. **Sheets, scans, notebook, symbols, export and the rest of settings.**
6. **Sketchpad, devices and capture, rooms and sync, sign-in** (the last needs a person: stays `uiOnly`).

## Errors and edge cases

- App not running a test build: the MCP says so (unchanged).
- The page is mid-reload (Vite or the wasm rebuild): `list` and `run` retry once after the page reports ready.
- Two calls at once: actions run one at a time in a queue, in call order, so a script never interleaves edits.
- An action that needs a cave when none is open fails with "No cave is open."
- A privacy gate or tour in the way: every mutating action fails with a clear sentence naming what is up,
  unless it is one of the `app.*` actions. (An agent must not be able to accept the policy by accident.)

## Testing

- `automation.check.ts`: registry (validation, error shaping, queueing) and the inventory rules above.
- `tools/cavecad-app-mcp/test.mjs`: starts the server over stdio against a running dev build (like the
  harness used on 2026-12-01) and, for each phase-1 action: a success case, a bad-input case, and for
  mutating ones that `history.undo` reverses it. Needs a dev build, so it is run by hand and in the dev-build
  check, not in CI.
- The existing node tests, `cargo test`, `svelte-check`, `python3 tools/make_code_index.py --check`.

## Out of scope

Shipping the bridge in stable builds; the web app and phone apps; remote (non-localhost) access; any
generic CAD command line (the project rule stands: actions are the app's own functions, not a drawing
language); changing what any function does.
