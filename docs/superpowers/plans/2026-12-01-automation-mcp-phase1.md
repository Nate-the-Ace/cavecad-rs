# Automation MCP, phase 1 Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers-extended-cc:subagent-driven-development (recommended) or superpowers-extended-cc:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** A page-side action registry plus a dynamic MCP server, with the phase-1 actions (state, shelf, cave file, undo/redo, settings, first-run) callable by name with typed JSON input and output, on dev test builds.

**Architecture:** `lib/automation/registry.ts` (pure) holds `Action`s, validates input against a small JSON-Schema subset, runs them one at a time and shapes results as `{ok,value}` or `{ok:false,error}`. `actions-*.ts` files register actions that only call the app's own functions. `debug-bridge.ts` exposes `window.__cavecadBridge.actions`; `tools/cavecad-app-mcp/server.mjs` turns the action list into MCP tools dynamically. Spec: `docs/superpowers/specs/2026-12-01-automation-mcp-design.md`.

**Tech Stack:** Svelte 5 / TypeScript (web, `node --experimental-strip-types` tests), Node 18+ (MCP server, no dependencies), Tauri debug bridge (already built, PR #66).

**User decisions (already made):** typed tools on the engine (a page-side registry, not hand-written tools); dev test builds only for now; phase 1 = framework + shelf/cave file/undo/state/settings/first-run, later phases get their own specs.

**Deviation from the spec (decided while planning):** the spec said file dialogs get a "path form". The page cannot read or write arbitrary paths, so instead **the MCP server moves the file**: an import action takes `file: {name, encoding, data}` (the server fills it from a `loadFrom` path), an export action returns `file: {name, encoding, data}` (the server writes it to a `saveTo` path). Same effect, no new Rust commands. Task 10 updates the spec text.

**Prerequisite:** PR #66 (debug bridge eval fixes) is merged; branch this work from `main` after that. Native task tools were unavailable when this plan was written, so tracking is by the checkboxes below.

**Run from `apps/web` unless a path says otherwise.** Toolchain: `export PATH=/opt/homebrew/opt/rustup/bin:$PATH` (only needed for the Rust/desktop checks in Task 10).

---

## File structure

| File | Responsibility |
|---|---|
| `apps/web/src/lib/automation/registry.ts` (new) | Pure: `Action` type, schema validator, queue, `createRegistry` |
| `apps/web/src/lib/automation/inventory.ts` (new) | Pure data: every user-facing function and its automation status |
| `apps/web/src/lib/automation/actions-state.ts` (new) | `state.describe`, `app.gate` family (read side) |
| `apps/web/src/lib/automation/actions-shelf.ts` (new) | `shelf.*` |
| `apps/web/src/lib/automation/actions-cave.ts` (new) | `cave.*` |
| `apps/web/src/lib/automation/actions-misc.ts` (new) | `history.*`, `settings.*`, `app.acceptPolicy/startTour/skipTour` |
| `apps/web/src/lib/automation/index.ts` (new) | Builds the registry, registers all actions, the first-run guard, exports `actions` |
| `apps/web/src/lib/files.ts` (modify) | Export `openBytes`, `importPicked`, `exportData` (extracted, behaviour unchanged) |
| `apps/web/src/lib/debug-bridge.ts` (modify) | Expose `actions` on `window.__cavecadBridge` |
| `apps/web/tests/automation.check.ts` (new) | Registry + inventory tests, `npm run test:automation` |
| `tools/cavecad-app-mcp/server.mjs` (modify) | Dynamic `tools/list`, `cavecad_do`, `cavecad_actions`, file transfer |
| `tools/cavecad-app-mcp/test.mjs` (new) | Integration test against a running dev build (by hand) |

---

### Task 1: The registry (pure) with tests

**Goal:** `createRegistry()` validates input, queues runs, and shapes results, fully tested without a browser.

**Files:**
- Create: `apps/web/src/lib/automation/registry.ts`
- Create: `apps/web/tests/automation.check.ts`
- Modify: `apps/web/package.json` (script `test:automation`, added to `test`)

**Acceptance Criteria:**
- [ ] An unknown id, a missing required field, a wrong type, an unknown field and a value outside `enum` each give `{ok:false}` with a plain sentence.
- [ ] A thrown error gives its first line only (no stack); a return of `undefined` becomes `null`.
- [ ] Two overlapping `run` calls execute in call order, never interleaved.
- [ ] A `blocked` hook can refuse any action except ones marked `duringFirstRun`.
- [ ] `list()` returns id, title, description, input schema, `mutates`, `phase`, `transfer` and no functions.

**Verify:** `npm run test:automation` → `automation: all passed`

**Steps:**

- [ ] **Step 1: Write the failing test** `apps/web/tests/automation.check.ts`

```ts
// The automation registry (lib/automation/registry.ts). Run: npm run test:automation
import { createRegistry, validate, type Action } from '../src/lib/automation/registry.ts';

let failures = 0;
function check(what: string, ok: boolean) {
  if (!ok) failures += 1;
  console.log(`${ok ? 'ok  ' : 'FAIL'} ${what}`);
}

const echo: Action = {
  id: 'test.echo', title: 'Echo', description: 'Gives back its input.', phase: 1, mutates: false,
  input: { type: 'object', properties: { text: { type: 'string' }, n: { type: 'integer', minimum: 0 }, mode: { type: 'string', enum: ['a', 'b'] } }, required: ['text'], additionalProperties: false },
  run: (i: { text: string }) => i.text,
};
const boom: Action = { id: 'test.boom', title: 'Boom', description: 'Throws.', phase: 1, mutates: true, input: { type: 'object' }, run: () => { throw new Error('first line\nsecond line'); } };
const nothing: Action = { id: 'test.nothing', title: 'Nothing', description: 'Returns undefined.', phase: 1, mutates: false, input: { type: 'object' }, run: () => undefined };
const gate: Action = { id: 'test.gate', title: 'Gate', description: 'Allowed while a gate is up.', phase: 1, mutates: false, duringFirstRun: true, input: { type: 'object' }, run: () => 'ok' };

const reg = createRegistry({ blocked: (a) => (blocking && !a.duringFirstRun ? 'The privacy gate is up.' : null) });
let blocking = false;
for (const a of [echo, boom, nothing, gate]) reg.register(a);

check('validate: ok input', validate({ text: 'x' }, echo.input) === null);
check('validate: missing required', /text/.test(validate({}, echo.input) ?? ''));
check('validate: wrong type', /text/.test(validate({ text: 3 }, echo.input) ?? ''));
check('validate: unknown field', /extra/.test(validate({ text: 'x', extra: 1 }, echo.input) ?? ''));
check('validate: enum', /mode/.test(validate({ text: 'x', mode: 'c' }, echo.input) ?? ''));
check('validate: integer, not fraction', /n/.test(validate({ text: 'x', n: 1.5 }, echo.input) ?? ''));
check('validate: minimum', /n/.test(validate({ text: 'x', n: -1 }, echo.input) ?? ''));
check('validate: input must be an object', validate('x', echo.input) !== null);

const a = await reg.run('test.echo', { text: 'hi' });
check('run: ok value', a.ok === true && a.value === 'hi');
const b = await reg.run('test.nope', {});
check('run: unknown id', b.ok === false && /No such action/.test(b.error));
const c = await reg.run('test.echo', {});
check('run: invalid input names the field', c.ok === false && /text/.test(c.error));
const d = await reg.run('test.boom', {});
check('run: thrown error is its first line', d.ok === false && d.error === 'first line');
const e = await reg.run('test.nothing', {});
check('run: undefined becomes null', e.ok === true && e.value === null);

blocking = true;
const f = await reg.run('test.echo', { text: 'x' });
check('blocked: refused with the sentence', f.ok === false && f.error === 'The privacy gate is up.');
const g = await reg.run('test.gate', {});
check('blocked: duringFirstRun action still runs', g.ok === true);
blocking = false;

// order: a slow first call must finish before a fast second one starts
const order: string[] = [];
reg.register({ id: 'test.slow', title: 'Slow', description: 'Waits.', phase: 1, mutates: false, input: { type: 'object' }, run: async () => { await new Promise((r) => setTimeout(r, 40)); order.push('slow'); } });
reg.register({ id: 'test.fast', title: 'Fast', description: 'Instant.', phase: 1, mutates: false, input: { type: 'object' }, run: () => { order.push('fast'); } });
await Promise.all([reg.run('test.slow', {}), reg.run('test.fast', {})]);
check('queue: calls run in order, not interleaved', order.join(',') === 'slow,fast');

const list = reg.list();
check('list: no functions leak', list.every((x) => !('run' in x)) && JSON.stringify(list).length > 10);
check('list: has the fields a tool needs', list.every((x) => x.id && x.title && x.description && x.input && typeof x.mutates === 'boolean' && typeof x.phase === 'number'));
check('register: duplicate id is refused', (() => { try { reg.register(echo); return false; } catch { return true; } })());

console.log(failures ? `${failures} failed` : 'automation: all passed');
process.exit(failures ? 1 : 0);
```

- [ ] **Step 2: Run it, see it fail**

Run: `node --experimental-strip-types tests/automation.check.ts`
Expected: FAIL with `Cannot find module '../src/lib/automation/registry.ts'`

- [ ] **Step 3: Write `apps/web/src/lib/automation/registry.ts`**

```ts
// The automation registry: named, typed actions that do what the app's own functions do, so a script or an agent
// (through the MCP server, tools/cavecad-app-mcp) can use every function without pressing buttons. Pure: no DOM,
// no stores, so it is tested under node. Actions are registered by actions-*.ts; see
// docs/superpowers/specs/2026-12-01-automation-mcp-design.md.

/** The part of JSON Schema the actions use. */
export interface PropSchema {
  type: 'string' | 'number' | 'integer' | 'boolean' | 'object' | 'array';
  description?: string;
  enum?: (string | number)[];
  minimum?: number;
  maximum?: number;
  items?: PropSchema;
  properties?: Record<string, PropSchema>;
}
export interface Schema {
  type: 'object';
  properties?: Record<string, PropSchema>;
  required?: string[];
  additionalProperties?: false;
}

/** One thing the app can do. `run` calls the app's own function and does nothing more. */
export interface Action {
  /** Dotted, domain first: `shelf.open`. The MCP tool is `cavecad_shelf_open`. */
  id: string;
  title: string;
  description: string;
  input: Schema;
  /** False for an action that only reads. */
  mutates: boolean;
  /** Which phase of the automation roadmap built it. */
  phase: number;
  /** Allowed while the privacy gate, the landing or the tour is up (the `app.*` and `state.*` ones). */
  duringFirstRun?: boolean;
  /** `in`: the input carries `file` (the MCP server fills it from a `loadFrom` path); `out`: the value carries `file` (the server writes it to `saveTo`). */
  transfer?: 'in' | 'out';
  run: (input: any) => unknown | Promise<unknown>;
}

export type Result = { ok: true; value: unknown } | { ok: false; error: string };
export type ActionInfo = Omit<Action, 'run'>;

const TYPES: Record<string, (v: unknown) => boolean> = {
  string: (v) => typeof v === 'string',
  number: (v) => typeof v === 'number' && Number.isFinite(v),
  integer: (v) => typeof v === 'number' && Number.isInteger(v),
  boolean: (v) => typeof v === 'boolean',
  object: (v) => typeof v === 'object' && v !== null && !Array.isArray(v),
  array: (v) => Array.isArray(v),
};

function checkValue(name: string, v: unknown, s: PropSchema): string | null {
  if (!TYPES[s.type](v)) return `"${name}" must be ${s.type === 'integer' ? 'a whole number' : `a ${s.type}`}.`;
  if (s.enum && !s.enum.includes(v as string | number)) return `"${name}" must be one of: ${s.enum.join(', ')}.`;
  if (typeof v === 'number') {
    if (s.minimum !== undefined && v < s.minimum) return `"${name}" must be at least ${s.minimum}.`;
    if (s.maximum !== undefined && v > s.maximum) return `"${name}" must be at most ${s.maximum}.`;
  }
  return null;
}

/** A sentence saying what is wrong with `input`, or null when it fits the schema. */
export function validate(input: unknown, schema: Schema): string | null {
  if (!TYPES.object(input)) return 'The input must be an object.';
  const o = input as Record<string, unknown>;
  for (const key of schema.required ?? []) if (o[key] === undefined) return `"${key}" is required.`;
  for (const [key, v] of Object.entries(o)) {
    const s = schema.properties?.[key];
    if (!s) {
      if (schema.additionalProperties === false) return `"${key}" is not an input of this action.`;
      continue;
    }
    const bad = checkValue(key, v, s);
    if (bad) return bad;
  }
  return null;
}

export interface RegistryOptions {
  /** A sentence when this action may not run right now (a gate is up), else null. */
  blocked?: (a: Action) => string | null;
}

export function createRegistry(opts: RegistryOptions = {}) {
  const actions = new Map<string, Action>();
  let tail: Promise<unknown> = Promise.resolve();

  async function exec(id: string, input: unknown): Promise<Result> {
    const a = actions.get(id);
    if (!a) return { ok: false, error: `No such action: ${id}.` };
    const bad = validate(input ?? {}, a.input);
    if (bad) return { ok: false, error: bad };
    const stop = opts.blocked?.(a);
    if (stop) return { ok: false, error: stop };
    try {
      const value = await a.run(input ?? {});
      return { ok: true, value: value === undefined ? null : value };
    } catch (e) {
      const text = e instanceof Error ? e.message : String(e);
      return { ok: false, error: text.split('\n')[0] };
    }
  }

  return {
    register(a: Action) {
      if (actions.has(a.id)) throw new Error(`Action ${a.id} is registered twice.`);
      actions.set(a.id, a);
    },
    /** What can be called: everything but the function. */
    list(): ActionInfo[] {
      return [...actions.values()].map(({ run: _run, ...info }) => info);
    },
    /** Runs one action. Calls are queued, so a script never interleaves two edits. */
    run(id: string, input: unknown = {}): Promise<Result> {
      const p = tail.then(() => exec(id, input));
      tail = p.then(() => undefined, () => undefined);
      return p;
    },
  };
}
```

- [ ] **Step 4: Add the script**: in `apps/web/package.json` add `"test:automation": "node --experimental-strip-types tests/automation.check.ts",` next to `test:tour`, and append ` && npm run test:automation` to the `test` script.

- [ ] **Step 5: Run and see it pass**

Run: `npm run test:automation`
Expected: every line `ok`, last line `automation: all passed`

- [ ] **Step 6: Commit**

```bash
git add apps/web/src/lib/automation/registry.ts apps/web/tests/automation.check.ts apps/web/package.json
git commit -m "feat(automation): action registry with schema validation, queue and first-run guard hook"
```

---

### Task 2: The inventory and its coverage test

**Goal:** One list of every user-facing function, tested against the ribbon's source and against the registered action ids.

**Files:**
- Create: `apps/web/src/lib/automation/inventory.ts`
- Modify: `apps/web/tests/automation.check.ts`

**Acceptance Criteria:**
- [ ] Every `label: '...'` in `Ribbon.svelte` appears in the inventory (by label).
- [ ] Every entry with `phase <= BUILT_PHASE` has either an `action` that appears as `id: '...'` in an `actions-*.ts` file, or a `uiOnly` reason.
- [ ] Every `id: '...'` in `actions-*.ts` appears in the inventory.
- [ ] Adding a ribbon button without an inventory entry makes the test fail.

**Verify:** `npm run test:automation` → `automation: all passed`

**Steps:**

- [ ] **Step 1: Write `apps/web/src/lib/automation/inventory.ts`**

```ts
// Every user-facing function of the app and what its automation story is. A node test (tests/automation.check.ts)
// fails when a ribbon button is missing here, so a new feature cannot ship without deciding. `action` is the id in
// an actions-*.ts file; `uiOnly` says why a person has to do it; `phase` is the roadmap phase that builds it
// (docs/superpowers/specs/2026-12-01-automation-mcp-design.md).

export interface InventoryEntry {
  label: string;
  where: string;
  phase: number;
  action?: string;
  uiOnly?: string;
}

/** The newest phase whose actions exist. Raise it when a phase lands; entries up to it must be covered. */
export const BUILT_PHASE = 1;

export const INVENTORY: InventoryEntry[] = [
  // ribbon: File group
  { label: 'Caves', where: 'ribbon Home > File', phase: 1, action: 'shelf.show' },
  { label: 'New', where: 'ribbon Home > File', phase: 1, action: 'cave.new' },
  { label: 'Open', where: 'ribbon Home > File', phase: 1, action: 'cave.openFile' },
  { label: 'Save a copy', where: 'ribbon Home > File', phase: 1, action: 'cave.export' },
  { label: 'Folder', where: 'ribbon Home > File', phase: 1, uiOnly: 'chooses a folder in a system dialog; a cave made with cave.new keeps itself on the shelf' },
  // ribbon: other groups, built in later phases
  { label: 'Surface Data', where: 'ribbon Home', phase: 5 },
  { label: 'Pick entrance', where: 'ribbon Home', phase: 5 },
  { label: 'Imperial', where: 'ribbon View', phase: 1, action: 'settings.set' },
  { label: 'Metric', where: 'ribbon View', phase: 1, action: 'settings.set' },
  { label: 'Settings', where: 'ribbon View', phase: 5 },
  { label: 'Depth shading', where: 'ribbon View', phase: 5 },
  { label: 'Lock view', where: 'ribbon View', phase: 5 },
  { label: 'Reset', where: 'ribbon View', phase: 5 },
  { label: 'In-Cave Survey', where: 'ribbon Survey', phase: 2 },
  { label: 'Scans', where: 'ribbon', phase: 5 },
  { label: 'Symbols', where: 'ribbon', phase: 3 },
  { label: 'Boulder brush', where: 'ribbon Draw', phase: 3 },
  { label: 'Rubble brush', where: 'ribbon Draw', phase: 3 },
  { label: 'Rock halo', where: 'ribbon Draw', phase: 3 },
  { label: 'Ink style', where: 'ribbon Draw', phase: 3 },
  { label: 'Done', where: 'ribbon, a running command', phase: 3 },
  { label: 'Copy', where: 'ribbon, a selection', phase: 4 },
  { label: 'Delete', where: 'ribbon, a selection', phase: 4 },
  { label: 'Chat', where: 'ribbon', phase: 6 },
  { label: 'Rooms', where: 'ribbon', phase: 6 },
  // not ribbon buttons, but functions the phase covers
  { label: 'Shelf: open a cave', where: 'Cave Shelf', phase: 1, action: 'shelf.open' },
  { label: 'Shelf: open a sample', where: 'Cave Shelf', phase: 1, action: 'shelf.openSample' },
  { label: 'Shelf: list caves', where: 'Cave Shelf', phase: 1, action: 'shelf.list' },
  { label: 'Shelf: put away', where: 'Cave Shelf', phase: 1, action: 'shelf.close' },
  { label: 'Import survey data', where: 'ribbon Home > Import', phase: 1, action: 'cave.import' },
  { label: 'Export', where: 'ribbon Home > Export', phase: 1, action: 'cave.export' },
  { label: 'Close the cave', where: 'Cave Shelf > Start empty', phase: 1, action: 'cave.close' },
  { label: 'Keep the cave', where: 'autosave and Folder', phase: 1, action: 'cave.save' },
  { label: 'Undo', where: 'every panel toolbar', phase: 1, action: 'history.undo' },
  { label: 'Redo', where: 'every panel toolbar', phase: 1, action: 'history.redo' },
  { label: 'What is on screen', where: 'the whole window', phase: 1, action: 'state.describe' },
  { label: 'Privacy gate and landing', where: 'first run', phase: 1, action: 'app.gate' },
  { label: 'Accept the policy', where: 'Privacy gate', phase: 1, action: 'app.acceptPolicy' },
  { label: 'Replay tutorial', where: 'user menu', phase: 1, action: 'app.startTour' },
  { label: 'Skip tutorial', where: 'tutorial popup', phase: 1, action: 'app.skipTour' },
  { label: 'Units and theme', where: 'View tab', phase: 1, action: 'settings.get' },
  { label: 'Sign in', where: 'user menu', phase: 6, uiOnly: 'needs the person: a password or a Google prompt' },
];
```

- [ ] **Step 2: Add the coverage checks** to `apps/web/tests/automation.check.ts`, above the final `console.log`:

```ts
import { readFileSync, readdirSync } from 'node:fs';
import { BUILT_PHASE, INVENTORY } from '../src/lib/automation/inventory.ts';

const dir = new URL('../src/lib/automation/', import.meta.url);
const actionFiles = readdirSync(dir).filter((f) => /^actions-.*\.ts$/.test(f));
const registered = new Set<string>();
for (const f of actionFiles) for (const m of readFileSync(new URL(f, dir), 'utf8').matchAll(/^\s*id: '([a-zA-Z]+\.[a-zA-Z]+)'/gm)) registered.add(m[1]);

const ribbon = readFileSync(new URL('../src/components/Ribbon.svelte', import.meta.url), 'utf8');
const ribbonLabels = [...new Set([...ribbon.matchAll(/label: '([^']+)'/g)].map((m) => m[1]))];
const known = new Set(INVENTORY.map((e) => e.label));
const missing = ribbonLabels.filter((l) => !known.has(l));
check(`inventory covers every ribbon label (${ribbonLabels.length})${missing.length ? ': missing ' + missing.join(', ') : ''}`, missing.length === 0);
const unbuilt = INVENTORY.filter((e) => e.phase <= BUILT_PHASE && !e.uiOnly && !(e.action && registered.has(e.action)));
check(`entries up to phase ${BUILT_PHASE} have a registered action or a uiOnly reason${unbuilt.length ? ': ' + unbuilt.map((e) => e.label).join(', ') : ''}`, unbuilt.length === 0);
const inInventory = new Set(INVENTORY.map((e) => e.action).filter(Boolean));
const orphan = [...registered].filter((id) => !inInventory.has(id));
check(`every registered action is in the inventory${orphan.length ? ': ' + orphan.join(', ') : ''}`, orphan.length === 0);
check('inventory labels are unique', known.size === INVENTORY.length);
```

- [ ] **Step 3: Run**

Run: `npm run test:automation`
Expected: the registry checks pass; the three inventory checks FAIL listing the phase-1 ids not yet registered (no `actions-*.ts` yet). This is correct: Tasks 5–7 make them pass. Do not weaken the test.

- [ ] **Step 4: Commit**

```bash
git add apps/web/src/lib/automation/inventory.ts apps/web/tests/automation.check.ts
git commit -m "feat(automation): inventory of every user-facing function, with coverage test"
```

---

### Task 3: The first-run guard, the index and the bridge hook

**Goal:** `lib/automation/index.ts` builds the registry (refusing mutating actions while the gate, landing or tour is up) and `debug-bridge.ts` exposes it.

**Files:**
- Create: `apps/web/src/lib/automation/index.ts`
- Modify: `apps/web/src/lib/debug-bridge.ts`

**Acceptance Criteria:**
- [ ] `window.__cavecadBridge.actions.list()` and `.run(id, input)` exist on a dev build.
- [ ] `blocked` names what is up (privacy gate, landing, tutorial) and lets `duringFirstRun` actions through.
- [ ] `svelte-check` reports 0 errors.

**Verify:** `npx svelte-check 2>&1 | tail -1` → `... 0 ERRORS ...`

**Steps:**

- [ ] **Step 1: Write `apps/web/src/lib/automation/index.ts`**

```ts
// Builds the automation registry the debug bridge hands to the MCP server. Actions register themselves in actions-*.ts.
import { createRegistry, type Action } from './registry';
import { consent } from '../consent.svelte';
import { landing } from '../landing.svelte';
import { tour } from '../tour.svelte';
import { stateActions } from './actions-state';
import { shelfActions } from './actions-shelf';
import { caveActions } from './actions-cave';
import { miscActions } from './actions-misc';

/** What is covering the app, as a sentence, or null when nothing is. */
export function coverUp(): string | null {
  if (consent.needed) return 'The privacy gate is up: a person has to agree to it, or use app.acceptPolicy in a test.';
  if (landing.show) return 'The first-visit landing card is up. Finish it first (app.gate says how).';
  if (tour.active) return 'The tutorial is running. Skip it first (app.skipTour).';
  return null;
}

const blocked = (a: Action): string | null => (a.duringFirstRun ? null : coverUp());

export const registry = createRegistry({ blocked });
for (const a of [...stateActions, ...shelfActions, ...caveActions, ...miscActions]) registry.register(a);

/** What the debug bridge exposes as `window.__cavecadBridge.actions`. */
export const actions = {
  list: () => registry.list(),
  run: (id: string, input?: unknown) => registry.run(id, input),
};
```

- [ ] **Step 2: Create the four action files as empty arrays so this compiles** (filled in Tasks 5–7). For each of `actions-state.ts`, `actions-shelf.ts`, `actions-cave.ts`, `actions-misc.ts`:

```ts
import type { Action } from './registry';
export const stateActions: Action[] = []; // rename per file: shelfActions, caveActions, miscActions
```

- [ ] **Step 3: Expose it in `debug-bridge.ts`.** In `startDebugBridge`, after the `window.__cavecadBridge = {...}` assignment, add:

```ts
  // the typed actions (lib/automation): loaded on demand so a stable build never carries them
  void import('./automation').then((m) => {
    (window as unknown as { __cavecadBridge: { actions?: unknown } }).__cavecadBridge.actions = m.actions;
    keep('info', ['automation actions ready']);
  });
```

- [ ] **Step 4: Check**

Run: `npx svelte-check 2>&1 | tail -1`
Expected: `COMPLETED ... 0 ERRORS`

- [ ] **Step 5: Commit**

```bash
git add apps/web/src/lib/automation apps/web/src/lib/debug-bridge.ts
git commit -m "feat(automation): registry index with first-run guard; bridge exposes actions"
```

---

### Task 4: Make the file functions callable without dialogs

**Goal:** `files.ts` exports `openBytes`, `importPicked` and `exportData`; the existing dialog paths call them, with behaviour unchanged.

**Files:**
- Modify: `apps/web/src/lib/files.ts` (`openCave` ~244, `importSurvey` ~379, `exportDxf` ~367, `exportSurvey` ~507, `exportProject` ~519)

**Acceptance Criteria:**
- [ ] `openBytes(name, bytes)` opens a file's bytes as the cave through the same code as `openCave`, without a dialog or a confirm.
- [ ] `importPicked(files)` is the body of `importSurvey` after the file picking and confirm, and `importSurvey` calls it.
- [ ] `exportData(format)` returns `{ name, mime, bytes }` or `{ error }` for `dxf`, `cavecad`, `project` or a survey format id, and `exportDxf`/`exportSurvey`/`exportProject` keep their messages.
- [ ] `svelte-check` 0 errors; `npm test` still passes.

**Verify:** `npx svelte-check 2>&1 | tail -1 && npm test 2>&1 | tail -2` → 0 errors, tests pass

**Steps:**

- [ ] **Step 1: `openBytes`.** Directly under `openCave` add:

```ts
/** Opens a cave file's bytes as the cave (automation, and anything that already has the bytes). No dialog and no question: the caller checks for unsaved work. */
export async function openBytes(name: string, bytes: Uint8Array): Promise<{ ok: boolean; message: string }> {
  return openPicked({ bytes, name, handle: null }, null);
}
```

- [ ] **Step 2: `importPicked`.** In `importSurvey`, cut everything after `if (!confirmDiscard()) return null;` into a new exported function. View the function first (`sed -n 379,445p src/lib/files.ts`) and move its body unchanged:

```ts
/** Imports already-read survey files as the cave (the part of Import after the picking and the question). */
export async function importPicked(picked: { name: string; bytes: Uint8Array }[]): Promise<{ ok: boolean; message: string }> {
  // ...the moved body: from `const archive = picked.find(...)` to its last `return`, unchanged
}
```

and `importSurvey` becomes:

```ts
export async function importSurvey(): Promise<{ ok: boolean; message: string } | null> {
  const picked = await chooseSurveyFiles();
  if (!picked?.length) return null;
  if (!confirmDiscard()) return null;
  return importPicked(picked);
}
```

- [ ] **Step 3: `exportData`.** Add above `exportDxf`:

```ts
/** What an export would write, without writing it: the file's name, type and bytes, or why there is none. */
export async function exportData(format: string): Promise<{ name: string; mime: string; bytes: Uint8Array } | { error: string }> {
  if (!cave.hasCave) return { error: 'Nothing to export: no cave is open.' };
  const base = safeName(stem(cave.fileName));
  if (format === 'cavecad') return { name: `${base}${EXT}`, mime: 'application/zip', bytes: await caveBytes(option('saveScans', true), option('saveSurface', true)) };
  if (format === 'dxf') {
    const text = engine.saveDxf(cave.adjusted);
    return text ? { name: `${base}.dxf`, mime: 'application/dxf', bytes: new TextEncoder().encode(text) } : { error: 'Nothing to export: no cave is open.' };
  }
  if (format === 'project') {
    const entries = [
      { name: `${base}/${base}${EXT}`, data: await caveBytes(false, option('saveSurface', true)) },
      { name: `${base}/${base}.dxf`, data: new TextEncoder().encode(engine.saveDxf(cave.adjusted)) },
    ];
    for (const path of scans.paths) {
      const f = fileOf(path);
      if (f) entries.push({ name: `${base}/scans/${path}`, data: new Uint8Array(await f.arrayBuffer()) });
    }
    return { name: `${base}-project.zip`, mime: 'application/zip', bytes: zip(entries) };
  }
  const r = engine.exportSurvey(format);
  if (!r.ok) return { error: r.message };
  return { name: `${base}.${r.extension}`, mime: 'text/plain', bytes: new TextEncoder().encode(r.text) };
}
```

Leave the dialog-based `exportDxf`, `exportSurvey` and `exportProject` as they are (they also say what they wrote); `exportData` is a second reader of the same engine calls, not a rewrite, so the dialog paths cannot regress.

- [ ] **Step 4: Check**

Run: `npx svelte-check 2>&1 | tail -1 && npm test 2>&1 | tail -3`
Expected: 0 errors; all tests pass.

- [ ] **Step 5: Commit**

```bash
git add apps/web/src/lib/files.ts
git commit -m "refactor(web): files.ts exposes openBytes, importPicked and exportData for automation; dialogs unchanged"
```

---

### Task 5: State and shelf actions

**Goal:** `state.describe`, `app.gate`, `shelf.list`, `shelf.open`, `shelf.openSample`, `shelf.show`, `shelf.close` registered and working.

**Files:**
- Modify: `apps/web/src/lib/automation/actions-state.ts`, `actions-shelf.ts`

**Acceptance Criteria:**
- [ ] `state.describe` and `app.gate` work while the gate is up (`duringFirstRun`).
- [ ] `shelf.list` returns `{ caves: [{id,name,favorite,updated,trips,lengthMetres,folder}], samples: [{id,title}], currentId, open }`.
- [ ] `shelf.open { id }` with unsaved work in the open cave fails with a sentence unless `discard: true`; it returns the cave's summary on success.
- [ ] A shelf id that does not exist says so.

**Verify:** the integration run in Task 9 (needs a dev build); here `npx svelte-check` 0 errors and `npm run test:automation` shows the inventory for these ids passing.

**Steps:**

- [ ] **Step 1: `actions-state.ts`**

```ts
import type { Action } from './registry';
import { cave, unsaved } from '../cave.svelte';
import { engine } from '../engine';
import { shelf } from '../shelf.svelte';
import { consent } from '../consent.svelte';
import { landing } from '../landing.svelte';
import { tour } from '../tour.svelte';

const gateState = () => ({
  privacyGate: consent.needed,
  landing: landing.show,
  tutorial: tour.active ? { step: tour.i + 1, of: tour.steps.length, id: tour.steps[tour.i]?.id ?? '', ended: tour.ended } : null,
});

export const stateActions: Action[] = [
  {
    id: 'state.describe', title: 'What is on screen', phase: 1, mutates: false, duringFirstRun: true,
    description: 'The open cave (name, units, counts, whether it has unsaved changes), what is up over the app (privacy gate, landing, tutorial, shelf) and the display units.',
    input: { type: 'object', additionalProperties: false },
    run: () => ({
      cave: cave.hasCave ? { name: cave.name, fileName: cave.fileName, unsaved: unsaved(), summary: engine.shelfSummary(), roomId: engine.roomId(), shelfId: shelf.currentId, sample: shelf.sample } : null,
      units: cave.units,
      shelfOpen: shelf.open,
      ...gateState(),
    }),
  },
  {
    id: 'app.gate', title: 'First-run state', phase: 1, mutates: false, duringFirstRun: true,
    description: 'Whether the privacy gate, the first-visit landing or the tutorial is up, and the tutorial step.',
    input: { type: 'object', additionalProperties: false },
    run: () => gateState(),
  },
];
```

- [ ] **Step 2: `actions-shelf.ts`**

```ts
import type { Action } from './registry';
import { cave, unsaved } from '../cave.svelte';
import { engine } from '../engine';
import { shelf } from '../shelf.svelte';
import { DEMOS } from '../demos';
import { openKept, openSample } from '../caves';

/** A sentence when opening something would throw away unsaved work and the caller did not say it may. */
function guard(discard: boolean | undefined): void {
  if (!discard && cave.hasCave && unsaved()) throw new Error('The open cave has unsaved changes. Pass discard: true to replace it anyway.');
}

const summary = () => engine.shelfSummary();

export const shelfActions: Action[] = [
  {
    id: 'shelf.list', title: 'List caves', phase: 1, mutates: false,
    description: 'The caves kept on this device (id, name, favourite, last saved, trips, length in metres, folder) and the Sample caves.',
    input: { type: 'object', additionalProperties: false },
    run: () => ({
      caves: shelf.records.map((r) => ({ id: r.id, name: r.name, favorite: r.favorite, updated: r.updated, trips: r.summary?.trips.length ?? null, lengthMetres: r.summary?.length_m ?? null, folder: r.home?.label ?? null })),
      samples: DEMOS.map((d) => ({ id: d.id, title: d.title })),
      currentId: shelf.currentId,
      sample: shelf.sample,
      open: shelf.open,
    }),
  },
  {
    id: 'shelf.open', title: 'Open a kept cave', phase: 1, mutates: true,
    description: 'Opens a cave from the shelf by its id (from shelf.list) and puts the shelf away. Fails when the open cave has unsaved changes unless discard is true.',
    input: { type: 'object', properties: { id: { type: 'string' }, discard: { type: 'boolean' } }, required: ['id'], additionalProperties: false },
    run: async (i: { id: string; discard?: boolean }) => {
      guard(i.discard);
      const problem = await openKept(i.id);
      if (problem) throw new Error(problem);
      shelf.open = false;
      return { summary: summary() };
    },
  },
  {
    id: 'shelf.openSample', title: 'Open a sample cave', phase: 1, mutates: true,
    description: 'Opens a Sample cave (pitfall, fingerprint, plumbline, stairstep) and puts the shelf away. The first change makes it the person\'s own copy.',
    input: { type: 'object', properties: { id: { type: 'string', enum: DEMOS.map((d) => d.id) }, discard: { type: 'boolean' } }, required: ['id'], additionalProperties: false },
    run: async (i: { id: string; discard?: boolean }) => {
      guard(i.discard);
      const problem = await openSample(i.id);
      if (problem) throw new Error(problem);
      shelf.open = false;
      return { summary: summary() };
    },
  },
  {
    id: 'shelf.show', title: 'Show the shelf', phase: 1, mutates: true,
    description: 'Brings the Cave Shelf up.', input: { type: 'object', additionalProperties: false },
    run: () => { shelf.open = true; return { open: true }; },
  },
  {
    id: 'shelf.close', title: 'Put the shelf away', phase: 1, mutates: true,
    description: 'Puts the Cave Shelf away without opening a cave.', input: { type: 'object', additionalProperties: false },
    run: () => { shelf.open = false; return { open: false }; },
  },
];
```

- [ ] **Step 3: Check and commit**

Run: `npx svelte-check 2>&1 | tail -1`
Expected: 0 errors. (The inventory test still lists the cave/misc ids as missing until Tasks 6–7.)

```bash
git add apps/web/src/lib/automation
git commit -m "feat(automation): state and shelf actions"
```

---

### Task 6: Cave actions

**Goal:** `cave.new`, `cave.save`, `cave.openFile`, `cave.import`, `cave.export`, `cave.close`.

**Files:**
- Modify: `apps/web/src/lib/automation/actions-cave.ts`

**Acceptance Criteria:**
- [ ] `cave.new { name, unit }` makes an empty cave and returns its summary; refuses with unsaved work unless `discard`.
- [ ] `cave.save` keeps the open cave on the shelf (and in its folder when it has one) and says what it did.
- [ ] `cave.openFile` and `cave.import` take `file: {name, encoding, data}` (`transfer: 'in'`), `cave.export` returns `file` (`transfer: 'out'`) for `cavecad`, `dxf`, `project` and each survey format.
- [ ] `cave.close` puts the cave away.
- [ ] Every action needing a cave says "No cave is open." when there is none.

**Verify:** `npx svelte-check` 0 errors; `npm run test:automation` inventory checks for `cave.*` pass.

**Steps:**

- [ ] **Step 1: `actions-cave.ts`**

```ts
import type { Action } from './registry';
import { cave, unsaved } from '../cave.svelte';
import { engine } from '../engine';
import { shelf, storeOpenCave } from '../shelf.svelte';
import { closeOpenCave } from '../caves';
import { startCave, openBytes, importPicked, exportData } from '../files';

/** A file moved by the MCP server: the bytes as base64 (or text as utf8). */
const FILE = { type: 'object', description: 'A file: { name, encoding: "base64" | "utf8", data }. Give loadFrom (a path on this computer) to the MCP tool instead and it fills this in.', properties: {} } as const;
const toBytes = (f: { name: string; encoding: string; data: string }): Uint8Array =>
  f.encoding === 'utf8' ? new TextEncoder().encode(f.data) : Uint8Array.from(atob(f.data), (c) => c.charCodeAt(0));
const toBase64 = (b: Uint8Array): string => {
  let s = '';
  for (let i = 0; i < b.length; i += 0x8000) s += String.fromCharCode(...b.subarray(i, i + 0x8000));
  return btoa(s);
};
const needCave = () => { if (!cave.hasCave) throw new Error('No cave is open.'); };
const guard = (discard?: boolean) => { if (!discard && cave.hasCave && unsaved()) throw new Error('The open cave has unsaved changes. Pass discard: true to replace it anyway.'); };
const fileOf = (f: { name?: string; encoding?: string; data?: string } | undefined) => {
  if (!f?.name || !f.data || (f.encoding !== 'base64' && f.encoding !== 'utf8')) throw new Error('"file" must be { name, encoding: "base64" | "utf8", data }.');
  return f as { name: string; encoding: string; data: string };
};
const said = (r: { ok: boolean; message: string } | null): { message: string } => {
  if (!r) throw new Error('Cancelled.');
  if (!r.ok) throw new Error(r.message);
  return { message: r.message };
};

export const caveActions: Action[] = [
  {
    id: 'cave.new', title: 'New cave', phase: 1, mutates: true,
    description: 'Starts a new empty cave with one empty trip, replacing the open one (kept on the shelf at once). Fails with unsaved work unless discard is true.',
    input: { type: 'object', properties: { name: { type: 'string' }, unit: { type: 'string', enum: ['ft', 'm'] }, discard: { type: 'boolean' } }, required: ['name', 'unit'], additionalProperties: false },
    run: (i: { name: string; unit: 'ft' | 'm'; discard?: boolean }) => {
      guard(i.discard);
      const r = startCave(i.name, i.unit, null, true);
      return { ...said(r), summary: engine.shelfSummary() };
    },
  },
  {
    id: 'cave.save', title: 'Keep the cave', phase: 1, mutates: true,
    description: 'Keeps the open cave on the shelf now (and writes its folder, if it has one). The app also does this by itself after every edit; this is for a script that wants to be sure before it moves on.',
    input: { type: 'object', additionalProperties: false },
    run: async () => {
      needCave();
      if (!(await storeOpenCave())) throw new Error(shelf.problem || 'The cave could not be kept.');
      return { shelfId: shelf.currentId, unsaved: unsaved() };
    },
  },
  {
    id: 'cave.openFile', title: 'Open a cave file', phase: 1, mutates: true, transfer: 'in',
    description: 'Opens a CaveCAD file (or a zip holding one, or a TopoDroid zip) given as file. With the MCP tool, give loadFrom: a path on this computer. Fails with unsaved work unless discard is true.',
    input: { type: 'object', properties: { file: FILE, discard: { type: 'boolean' } }, required: ['file'], additionalProperties: false },
    run: async (i: { file: { name: string; encoding: string; data: string }; discard?: boolean }) => {
      guard(i.discard);
      const f = fileOf(i.file);
      return { ...said(await openBytes(f.name, toBytes(f))), summary: engine.shelfSummary() };
    },
  },
  {
    id: 'cave.import', title: 'Import survey data', phase: 1, mutates: true, transfer: 'in',
    description: 'Imports a survey data file (Compass, Walls, Survex, Therion, CSV, a TopoDroid zip) as the cave. With the MCP tool, give loadFrom. Fails with unsaved work unless discard is true.',
    input: { type: 'object', properties: { file: FILE, discard: { type: 'boolean' } }, required: ['file'], additionalProperties: false },
    run: async (i: { file: { name: string; encoding: string; data: string }; discard?: boolean }) => {
      guard(i.discard);
      const f = fileOf(i.file);
      return { ...said(await importPicked([{ name: f.name, bytes: toBytes(f) }])), summary: engine.shelfSummary() };
    },
  },
  {
    id: 'cave.export', title: 'Export the cave', phase: 1, mutates: false, transfer: 'out',
    description: 'Gives the open cave as a file: cavecad (the cave file), dxf, project (zip with scans) or a survey format id (see cave.export with format "list"). With the MCP tool, give saveTo: a path to write it to.',
    input: { type: 'object', properties: { format: { type: 'string' } }, required: ['format'], additionalProperties: false },
    run: async (i: { format: string }) => {
      if (i.format === 'list') return { formats: ['cavecad', 'dxf', 'project', ...engine.surveyFormats().map((f) => f.id)] };
      needCave();
      const r = await exportData(i.format);
      if ('error' in r) throw new Error(r.error);
      const text = r.mime === 'text/plain' || r.mime === 'application/dxf';
      return { file: { name: r.name, mime: r.mime, encoding: text ? 'utf8' : 'base64', data: text ? new TextDecoder().decode(r.bytes) : toBase64(r.bytes), bytes: r.bytes.length } };
    },
  },
  {
    id: 'cave.close', title: 'Close the cave', phase: 1, mutates: true,
    description: 'Puts the open cave away (its changes are kept on the shelf first).',
    input: { type: 'object', additionalProperties: false },
    run: async () => { needCave(); await closeOpenCave(); return { closed: true }; },
  },
];
```

- [ ] **Step 2: Check and commit**

Run: `npx svelte-check 2>&1 | tail -1`
Expected: 0 errors.

```bash
git add apps/web/src/lib/automation/actions-cave.ts
git commit -m "feat(automation): cave actions (new, save, open, import, export, close)"
```

---

### Task 7: History, settings and first-run actions

**Goal:** `history.undo`, `history.redo` (scope required), `settings.get`, `settings.set`, `app.acceptPolicy`, `app.startTour`, `app.skipTour`.

**Files:**
- Modify: `apps/web/src/lib/automation/actions-misc.ts`

**Acceptance Criteria:**
- [ ] `history.undo { scope }` requires one of the seven scopes and says whether anything changed; there is no call without a scope.
- [ ] `settings.set { units?, theme? }` changes the same stores the View tab does; `settings.get` reads them.
- [ ] `app.acceptPolicy`, `app.startTour`, `app.skipTour` work while a gate is up (`duringFirstRun`), and `app.acceptPolicy` says in its description that it records a real acceptance.
- [ ] The inventory test now passes completely.

**Verify:** `npm run test:automation` → `automation: all passed`

**Steps:**

- [ ] **Step 1: `actions-misc.ts`**

```ts
import type { Action } from './registry';
import { cave, setUnits, changed } from '../cave.svelte';
import { engine, type Scope } from '../engine';
import { acceptPolicy, consent } from '../consent.svelte';
import { startTour, skipNow, tour } from '../tour.svelte';
import { finishLanding, landing } from '../landing.svelte';
import { choose, currentChoice, type Mode } from '../theme';

const SCOPES = ['profile', 'section', 'map', 'stations', 'notebook', 'scans', 'settings'] as const;
const scopeInput = { type: 'object', properties: { scope: { type: 'string', enum: [...SCOPES] } }, required: ['scope'], additionalProperties: false } as const;

export const miscActions: Action[] = [
  {
    id: 'history.undo', title: 'Undo', phase: 1, mutates: true,
    description: 'Undoes the last edit in one panel\'s own history. The scope is required: no panel undoes another panel\'s work. Says whether anything changed.',
    input: scopeInput,
    run: (i: { scope: Scope }) => { const changedSomething = engine.undo(i.scope); changed(); return { changed: changedSomething }; },
  },
  {
    id: 'history.redo', title: 'Redo', phase: 1, mutates: true,
    description: 'Redoes the last undone edit in one panel\'s own history. The scope is required.',
    input: scopeInput,
    run: (i: { scope: Scope }) => { const changedSomething = engine.redo(i.scope); changed(); return { changed: changedSomething }; },
  },
  {
    id: 'settings.get', title: 'Read settings', phase: 1, mutates: false,
    description: 'The display units (metric or imperial) and the theme (mode: dark, light or auto; preset id).',
    input: { type: 'object', additionalProperties: false },
    run: () => ({ units: cave.units, theme: currentChoice() }),
  },
  {
    id: 'settings.set', title: 'Change settings', phase: 1, mutates: true,
    description: 'Sets the display units and/or the theme mode, as the View tab does. Lengths in actions stay metres whatever the display units are.',
    input: { type: 'object', properties: { units: { type: 'string', enum: ['metric', 'imperial'] }, themeMode: { type: 'string', enum: ['dark', 'light', 'auto'] } }, additionalProperties: false },
    run: (i: { units?: 'metric' | 'imperial'; themeMode?: Mode }) => {
      if (i.units) setUnits(i.units);
      if (i.themeMode) choose({ ...currentChoice(), mode: i.themeMode });
      return { units: cave.units, theme: currentChoice() };
    },
  },
  {
    id: 'app.acceptPolicy', title: 'Accept the privacy policy', phase: 1, mutates: true, duringFirstRun: true,
    description: 'Records acceptance of the current privacy policy, exactly as the gate\'s button does (a real stored acceptance). For testing the first run: a test that calls it should remove the cavecad.policy key afterwards.',
    input: { type: 'object', additionalProperties: false },
    run: () => { acceptPolicy(); return { needed: consent.needed }; },
  },
  {
    id: 'app.startTour', title: 'Start the tutorial', phase: 1, mutates: true, duringFirstRun: true,
    description: 'Finishes the landing card if it is up, then starts the tutorial at step 1 (as Replay tutorial does).',
    input: { type: 'object', additionalProperties: false },
    run: () => { if (landing.show) finishLanding(); startTour(); return { active: tour.active, steps: tour.steps.length }; },
  },
  {
    id: 'app.skipTour', title: 'Skip the tutorial', phase: 1, mutates: true, duringFirstRun: true,
    description: 'Ends the tutorial now (no confirmation) and records it as seen.',
    input: { type: 'object', additionalProperties: false },
    run: () => { skipNow(); return { active: tour.active }; },
  },
];
```

- [ ] **Step 2: Fix any import that does not exist.** `setUnits`, `changed` (cave.svelte), `choose`, `currentChoice`, `Mode` (theme.ts), `finishLanding`, `landing`, `skipNow`, `startTour`, `tour`, `acceptPolicy`, `consent` all exist; if `svelte-check` says a name is wrong, read the file and use the real export. Do not add new exports to make a name fit.

- [ ] **Step 3: Run everything**

Run: `npx svelte-check 2>&1 | tail -1 && npm run test:automation`
Expected: 0 errors; `automation: all passed` (all inventory checks now pass).

- [ ] **Step 4: Commit**

```bash
git add apps/web/src/lib/automation/actions-misc.ts
git commit -m "feat(automation): history, settings and first-run actions"
```

---

### Task 8: The MCP server: dynamic tools and file transfer

**Goal:** `tools/list` returns the static UI tools plus one tool per action, `cavecad_do` and `cavecad_actions` exist, and `loadFrom`/`saveTo` move files.

**Files:**
- Modify: `tools/cavecad-app-mcp/server.mjs`

**Acceptance Criteria:**
- [ ] With a dev build running, `tools/list` includes `cavecad_shelf_open` with the action's schema, and the static tools.
- [ ] With no app, `tools/list` still answers (static tools only) and never throws.
- [ ] Calling an action returns its `value` as JSON text, or an `isError` result with the action's sentence.
- [ ] `loadFrom` is turned into `file` before the call; `saveTo` writes `file` to disk and the result shows the path, not the data.
- [ ] A call to a tool whose action does not exist says so.

**Verify:** the integration run in Task 9.

**Steps:**

- [ ] **Step 1: Add helpers** after the `text` helper in `server.mjs`:

```js
import { readFileSync as readFile, writeFileSync } from 'node:fs'; // add `writeFileSync` to the existing node:fs import instead if you prefer
import { basename } from 'node:path';

let actionCache = null;
const toolName = (id) => 'cavecad_' + id.replace(/\./g, '_');

/** The page's actions (cached; pass fresh to re-read). Empty when no test build is answering. */
async function pageActions(fresh = false) {
  if (actionCache && !fresh) return actionCache;
  try {
    const list = await evalIn(`return window.__cavecadBridge.actions.list()`);
    actionCache = Array.isArray(list) ? list : [];
  } catch {
    actionCache = null;
    return [];
  }
  return actionCache;
}

const actionTool = (a) => {
  const properties = { ...(a.input.properties ?? {}) };
  if (a.transfer === 'in') { delete properties.file; properties.loadFrom = { type: 'string', description: 'A path on this computer; the file is read and sent for you.' }; }
  if (a.transfer === 'out') properties.saveTo = { type: 'string', description: 'A path on this computer to write the file to; without it the data comes back inline.' };
  const required = (a.input.required ?? []).filter((r) => !(a.transfer === 'in' && r === 'file'));
  if (a.transfer === 'in') required.push('loadFrom');
  return {
    name: toolName(a.id),
    description: `${a.description}${a.mutates ? '' : ' (read only)'} [phase ${a.phase}]`,
    inputSchema: { type: 'object', properties, ...(required.length ? { required } : {}), additionalProperties: false },
  };
};

/** Runs an action in the page; throws the action's sentence on failure. */
async function runAction(a, args) {
  const input = { ...args };
  let saveTo;
  if (a.transfer === 'in' && input.loadFrom) {
    const path = input.loadFrom;
    delete input.loadFrom;
    const bytes = readFile(path);
    input.file = { name: basename(path), encoding: 'base64', data: bytes.toString('base64') };
  }
  if (a.transfer === 'out') { saveTo = input.saveTo; delete input.saveTo; }
  const r = await evalIn(`return window.__cavecadBridge.actions.run(${q(a.id)}, ${JSON.stringify(input)})`, 60000);
  if (!r.ok) throw new Error(r.error);
  let value = r.value;
  if (saveTo && value?.file?.data !== undefined) {
    writeFileSync(saveTo, Buffer.from(value.file.data, value.file.encoding === 'utf8' ? 'utf8' : 'base64'));
    value = { ...value, file: { name: value.file.name, bytes: value.file.bytes, savedTo: saveTo } };
  }
  return value;
}
```

- [ ] **Step 2: Add the two generic tools** to the `TOOLS` array:

```js
  {
    name: 'cavecad_actions',
    description: 'Lists every action the running app offers (id, what it does, input schema, whether it changes anything, which roadmap phase built it).',
    inputSchema: { type: 'object', properties: {} },
    run: async () => text(await pageActions(true)),
  },
  {
    name: 'cavecad_do',
    description: 'Runs an action by id with an input object, for clients that do not refresh their tool list. Same as the action\'s own tool.',
    inputSchema: { type: 'object', properties: { id: { type: 'string' }, input: { type: 'object' } }, required: ['id'] },
    run: async ({ id, input = {} }) => {
      const a = (await pageActions()).find((x) => x.id === id) ?? (await pageActions(true)).find((x) => x.id === id);
      if (!a) throw new Error(`No such action: ${id}.`);
      return text((await runAction(a, input)) ?? 'null');
    },
  },
```

- [ ] **Step 3: Make `tools/list` and `tools/call` dynamic.** Replace the `tools/list` case and extend `tools/call` (view lines ~160-183 first). `tools/list` becomes:

```js
    case 'tools/list': {
      const acts = await pageActions(true);
      return send({ jsonrpc: '2.0', id: m.id, result: { tools: [...TOOLS.map(({ run, ...t }) => t), ...acts.map(actionTool)] } });
    }
```

and in `tools/call`, before the "unknown tool" error, add:

```js
      if (!tool) {
        const acts = await pageActions();
        const a = acts.find((x) => toolName(x.id) === name) ?? (await pageActions(true)).find((x) => toolName(x.id) === name);
        if (a) {
          try {
            return send({ jsonrpc: '2.0', id: m.id, result: text((await runAction(a, args)) ?? 'null') });
          } catch (e) {
            return send({ jsonrpc: '2.0', id: m.id, result: { ...text(e.message), isError: true } });
          }
        }
      }
```

Keep the existing unknown-tool error after it. (Match the surrounding variable names: view the case first and use its names for `name`, `args` and the existing error shape.)

- [ ] **Step 4: Quick check without an app**

Run: `cd ../.. && printf '%s\n' '{"jsonrpc":"2.0","id":1,"method":"initialize","params":{}}' '{"jsonrpc":"2.0","id":2,"method":"tools/list","params":{}}' | CAVECAD_BRIDGE_FILE=/nonexistent node tools/cavecad-app-mcp/server.mjs | tail -1 | head -c 300`
Expected: a tools list containing `cavecad_app_status` and `cavecad_do`, no crash.

- [ ] **Step 5: Commit**

```bash
git add tools/cavecad-app-mcp/server.mjs
git commit -m "feat(mcp): dynamic action tools, cavecad_do, cavecad_actions, loadFrom/saveTo file transfer"
```

---

### Task 9: Integration test against a dev build, and fix what it finds

**Goal:** Every phase-1 action is exercised for success, bad input and undo, on a real dev build.

**Files:**
- Create: `tools/cavecad-app-mcp/test.mjs`

**Acceptance Criteria:**
- [ ] The script reports PASS/FAIL per action and exits non-zero on any failure.
- [ ] It restores what it changed (policy/landed/tour keys and the saved name are as found).
- [ ] All pass on a dev build that includes this branch.

**Verify:** `node tools/cavecad-app-mcp/test.mjs` (dev build running) → `N passed, 0 failed`

**Steps:**

- [ ] **Step 1: Write `tools/cavecad-app-mcp/test.mjs`**: it is the stdio harness used on 2026-12-01 (spawn `server.mjs`, JSON-RPC `initialize` then `tools/call`) with these cases, each `{tool, args, expect}`:

```js
// node tools/cavecad-app-mcp/test.mjs   (a dev test build must be running; it changes the app and puts it back)
import { spawn } from 'node:child_process';
import { createInterface } from 'node:readline';
import { writeFileSync, readFileSync, mkdtempSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';

const srv = spawn('node', [new URL('./server.mjs', import.meta.url).pathname], { stdio: ['pipe', 'pipe', 'inherit'] });
const pend = new Map(); let id = 0;
createInterface({ input: srv.stdout }).on('line', (l) => { const m = JSON.parse(l); pend.get(m.id)?.(m); pend.delete(m.id); });
const rpc = (method, params) => new Promise((res) => { const i = ++id; pend.set(i, res); srv.stdin.write(JSON.stringify({ jsonrpc: '2.0', id: i, method, params }) + '\n'); });
let pass = 0, fail = 0;
const call = async (name, args = {}) => { const r = await rpc('tools/call', { name, arguments: args }); const t = r.result?.content?.[0]?.text ?? JSON.stringify(r.error); let v; try { v = JSON.parse(t); } catch { v = t; } return { err: !!r.result?.isError || !!r.error, v, t }; };
const t = async (label, name, args, ok) => { const r = await call(name, args); const good = ok(r); good ? pass++ : fail++; console.log(`${good ? 'PASS' : 'FAIL'} ${label}\n     -> ${r.t.slice(0, 160).replace(/\n/g, ' ')}`); return r; };

await rpc('initialize', { protocolVersion: '2024-11-05', capabilities: {}, clientInfo: { name: 't', version: '0' } });
const list = await rpc('tools/list', {});
const names = list.result.tools.map((x) => x.name);
const need = ['shelf_list', 'shelf_open', 'shelf_openSample', 'shelf_show', 'shelf_close', 'cave_new', 'cave_save', 'cave_openFile', 'cave_import', 'cave_export', 'cave_close', 'history_undo', 'history_redo', 'state_describe', 'settings_get', 'settings_set', 'app_gate', 'app_acceptPolicy', 'app_startTour', 'app_skipTour'].map((n) => 'cavecad_' + n);
const miss = need.filter((n) => !names.includes(n));
(miss.length ? fail++ : pass++, console.log(`${miss.length ? 'FAIL' : 'PASS'} tools/list has every phase-1 action${miss.length ? ': missing ' + miss.join(', ') : ''}`));

// remember what to put back
const before = (await call('cavecad_eval_dummy')).t; // unknown tool: must say so, not crash
await t('unknown tool says so', 'cavecad_nope', {}, (r) => r.err);
const keys = await call('cavecad_app_eval', { code: `return {p: localStorage.getItem('cavecad.policy'), l: localStorage.getItem('cavecad.landed'), t: localStorage.getItem('cavecad.tour'), n: localStorage.getItem('cavecad.name'), u: localStorage.getItem('cavecad.units')}` });
const saved = keys.v;

// first run: guard
await call('cavecad_app_eval', { code: `localStorage.removeItem('cavecad.policy'); location.reload(); return 1` });
await new Promise((r) => setTimeout(r, 6000));
await t('state_describe works behind the gate', 'cavecad_state_describe', {}, (r) => !r.err && r.v.privacyGate === true);
await t('a mutating action is refused behind the gate', 'cavecad_shelf_show', {}, (r) => r.err && /privacy gate/i.test(r.t));
await t('app_acceptPolicy works behind the gate', 'cavecad_app_acceptPolicy', {}, (r) => !r.err && r.v.needed === false);
await call('cavecad_app_eval', { code: `localStorage.setItem('cavecad.landed','1'); localStorage.setItem('cavecad.tour','1'); location.reload(); return 1` });
await new Promise((r) => setTimeout(r, 6000));

// shelf
const shelf = await t('shelf_list', 'cavecad_shelf_list', {}, (r) => !r.err && Array.isArray(r.v.caves) && r.v.samples.length >= 4);
await t('shelf_openSample bad id', 'cavecad_shelf_openSample', { id: 'nope' }, (r) => r.err && /one of/.test(r.t));
await t('shelf_openSample pitfall', 'cavecad_shelf_openSample', { id: 'pitfall', discard: true }, (r) => !r.err && r.v.summary.stations === 71);
await t('state_describe after open', 'cavecad_state_describe', {}, (r) => !r.err && /Pitfall/.test(r.v.cave.name) && r.v.shelfOpen === false);
await t('shelf_open unknown id', 'cavecad_shelf_open', { id: 'does-not-exist', discard: true }, (r) => r.err);
await t('shelf_show', 'cavecad_shelf_show', {}, (r) => !r.err && r.v.open === true);
await t('shelf_close', 'cavecad_shelf_close', {}, (r) => !r.err && r.v.open === false);

// cave: export, new, save, undo guard, import/open round trip, close
const dir = mkdtempSync(join(tmpdir(), 'cc-auto-'));
await t('cave_export list', 'cavecad_cave_export', { format: 'list' }, (r) => !r.err && r.v.formats.includes('dxf'));
await t('cave_export dxf inline', 'cavecad_cave_export', { format: 'dxf' }, (r) => !r.err && r.v.file.data.length > 100);
const out = join(dir, 'pitfall.cavecad');
await t('cave_export cavecad saveTo', 'cavecad_cave_export', { format: 'cavecad', saveTo: out }, (r) => !r.err && r.v.file.savedTo === out && readFileSync(out).length > 1000);
await t('cave_export bad format', 'cavecad_cave_export', { format: 'nope' }, (r) => r.err);
await t('cave_new', 'cavecad_cave_new', { name: 'Automation Test Cave', unit: 'm', discard: true }, (r) => !r.err && r.v.summary.name === 'Automation Test Cave');
await t('cave_new bad unit', 'cavecad_cave_new', { name: 'x', unit: 'yd' }, (r) => r.err);
await t('cave_save', 'cavecad_cave_save', {}, (r) => !r.err);
await t('cave_openFile loadFrom round trip', 'cavecad_cave_openFile', { loadFrom: out, discard: true }, (r) => !r.err && r.v.summary?.stations === 71);
await t('history_undo needs a scope', 'cavecad_history_undo', {}, (r) => r.err && /scope/.test(r.t));
await t('history_undo map', 'cavecad_history_undo', { scope: 'map' }, (r) => !r.err && typeof r.v.changed === 'boolean');
await t('history_redo notebook', 'cavecad_history_redo', { scope: 'notebook' }, (r) => !r.err && typeof r.v.changed === 'boolean');
await t('cave_close', 'cavecad_cave_close', {}, (r) => !r.err);
await t('cave_save with no cave', 'cavecad_cave_save', {}, (r) => r.err && /No cave/.test(r.t));
await t('cave_export with no cave', 'cavecad_cave_export', { format: 'dxf' }, (r) => r.err && /No cave/.test(r.t));

// settings
await t('settings_set imperial', 'cavecad_settings_set', { units: 'imperial' }, (r) => !r.err && r.v.units === 'imperial');
await t('settings_get', 'cavecad_settings_get', {}, (r) => !r.err && r.v.units === 'imperial');
await t('settings_set bad value', 'cavecad_settings_set', { units: 'furlongs' }, (r) => r.err);
await t('settings_set unknown field', 'cavecad_settings_set', { colour: 'red' }, (r) => r.err);

// tour
await t('app_startTour', 'cavecad_app_startTour', {}, (r) => !r.err && r.v.active === true);
await t('app_gate shows the tour', 'cavecad_app_gate', {}, (r) => !r.err && r.v.tutorial?.step === 1);
await t('a mutating action is refused during the tour', 'cavecad_shelf_close', {}, (r) => r.err && /tutorial/i.test(r.t));
await t('app_skipTour', 'cavecad_app_skipTour', {}, (r) => !r.err && r.v.active === false);

// put everything back
await call('cavecad_settings_set', { units: saved.u === 'imperial' ? 'imperial' : 'metric' });
await call('cavecad_app_eval', { code: `const s=${JSON.stringify(saved)}; for (const [k,v] of [['cavecad.policy',s.p],['cavecad.landed',s.l],['cavecad.tour',s.t],['cavecad.name',s.n]]) v===null?localStorage.removeItem(k):localStorage.setItem(k,v); return 1` });
console.log(`\n${pass} passed, ${fail} failed`);
srv.kill(); process.exit(fail ? 1 : 0);
```

(Remove the stray `before` line if it is unused; it is only there to show an unknown tool does not crash.)

- [ ] **Step 2: Build a dev build and run it.** From the repo root: `gh workflow run desktop.yml --ref <this branch> -f channel=dev`, wait for success, download the dmg from the draft `desktop-dev` release (`gh release download desktop-dev --pattern 'CaveCAD_*_universal.dmg'` — the newest version), install it somewhere other than `/Applications` (the stable app uses the same data folder and single-instance lock: quit the stable app first), launch it, then:

Run: `node tools/cavecad-app-mcp/test.mjs`
Expected: `N passed, 0 failed`.

- [ ] **Step 3: Fix what fails.** Each FAIL is either a wrong assumption in an action (fix the action) or in the test (fix the test); never loosen an assertion to pass. Re-run until clean. A failure that points at an app bug (not an automation bug) goes in the PR description, not silently worked around.

- [ ] **Step 4: Commit**

```bash
git add tools/cavecad-app-mcp/test.mjs apps/web
git commit -m "test(mcp): integration test for every phase-1 action against a dev build"
```

---

### Task 10: Docs, index and the PR

**Goal:** The README, the code index and the spec describe what was built; the PR is open.

**Files:**
- Modify: `tools/cavecad-app-mcp/README.md`, `docs/superpowers/specs/2026-12-01-automation-mcp-design.md`, `docs/CODE-INDEX.md` (regenerated), `CLAUDE.md` (one line)

**Acceptance Criteria:**
- [ ] README lists the dynamic tools, `cavecad_do`, `cavecad_actions`, `loadFrom`/`saveTo`, and how to run `test.mjs`.
- [ ] The spec's "Dialogs have a path form" rule and the phase-1 table say "the MCP server moves the file (loadFrom/saveTo)" and `cave.export` is a read action.
- [ ] `python3 tools/make_code_index.py --check` passes; `cargo` checks are unchanged (no Rust in this plan).
- [ ] CLAUDE.md has one rule: every new user-facing function gets an inventory entry (and, from phase N on, an action).

**Verify:** `python3 tools/make_code_index.py --check && cd apps/web && npx svelte-check 2>&1 | tail -1 && npm test 2>&1 | tail -2` → index current, 0 errors, tests pass

**Steps:**

- [ ] **Step 1: README.** Replace the "Tools:" paragraph in `tools/cavecad-app-mcp/README.md` with: the nine UI tools; "Typed action tools: one per action the app registers (`cavecad_<domain>_<verb>`), read from the running app, so a new action needs no change here; `cavecad_actions` lists them with phases; `cavecad_do { id, input }` runs one by id; actions that take or give a file accept `loadFrom` / `saveTo` paths on this computer"; and "Run `node tools/cavecad-app-mcp/test.mjs` against a running dev build to exercise every action."
- [ ] **Step 2: Spec.** In the spec, change the "Dialogs have a path form" rule to: "**Files move through the MCP server.** An action that would open a file dialog for a person takes (import, open) or returns (export) a `file: {name, encoding, data}`; the MCP server fills it from a `loadFrom` path or writes it to a `saveTo` path. The dialog is unchanged for people." Update the table rows for `cave.openFile`, `cave.import`, `cave.export` to match, and `cave.export` to a read action (it writes nothing).
- [ ] **Step 3: CLAUDE.md.** Under the property-registry rule add: "## Every user-facing function is in the automation inventory (standing rule, 2026-12-01)\nA new ribbon button, panel function or command gets an entry in `apps/web/src/lib/automation/inventory.ts` in the same change (`npm run test:automation` fails otherwise): an `action` once its phase is built, or a `uiOnly` reason. Actions call the app's own functions and contain no logic of their own. Spec: `docs/superpowers/specs/2026-12-01-automation-mcp-design.md`."
- [ ] **Step 4: Index and checks.** Run `python3 tools/make_code_index.py`, then the Verify command above.
- [ ] **Step 5: Commit, push, PR**

```bash
git add -A tools/cavecad-app-mcp docs CLAUDE.md apps/web
git commit -m "docs: automation MCP phase 1 (README, spec, standing rule, code index)"
git push -u origin HEAD
gh pr create --base main --title "feat: automation MCP phase 1 (action registry, shelf, cave file, settings, first run)" --body "Phase 1 of docs/superpowers/specs/2026-12-01-automation-mcp-design.md. Dev test builds only. Integration test: node tools/cavecad-app-mcp/test.mjs against a dev build (result in the PR comments)."
```

---

## Self-review

- **Spec coverage:** registry and validation (T1), inventory and coverage rule (T2), first-run guard and bridge hook (T3), file functions without dialogs (T4), every phase-1 action in the spec's table: `state.describe`, `app.gate` + accept/start/skip (T5, T7), `shelf.list/open/openSample/close/show` (T5), `cave.new/save/openFile/import/export/close` (T6), `history.undo/redo` (T7), `settings.get/set` (T7); dynamic MCP, `cavecad_do`, `cavecad_actions` (T8); stdio integration test with success, bad-input and undo cases (T9); docs and standing rule (T10). Queueing and "retry once while the page reloads": queueing is in T1; the retry is in `pageActions` returning `[]` and the next call re-reading (a page mid-reload gives the static tools only, and `cavecad_do` re-reads on a miss). The spec's "two calls at once" and "needs a cave" edge cases are tested in T1 and T9.
- **Spec deviations, all recorded:** file transfer by the MCP server instead of path forms (header and T10); `cave.save` keeps on the shelf and in the folder, and does not open a Save As dialog (description in T6); `cave.export` is a read action. `history.undo` needs a cave edit to change anything, so T9 only asserts the result shape; a stronger undo-reverses-an-edit test arrives with phase 3, the first phase with edit actions.
- **Placeholders:** none; the one "move the body unchanged" instruction (T4 step 2) points at existing code the engineer must read first, and the server edit (T8 step 3) says to match the surrounding variable names. Both are extractions of code that exists, not new design.
- **Type consistency:** `Action`, `ActionInfo`, `Result`, `createRegistry`, `validate` (T1) are used unchanged in T3, T5-T7; `stateActions/shelfActions/caveActions/miscActions` are the names declared in T3 and exported in T5-T7; action ids in the inventory (T2) equal the ids in T5-T7 and the tool names in T9 (`shelf.openSample` → `cavecad_shelf_openSample`, since the server only replaces dots).
