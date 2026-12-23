# Active Panel Tabs Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers-extended-cc:subagent-driven-development (recommended) or superpowers-extended-cc:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Every main panel brings a contextual ribbon tab with its settings while it is the active panel; the permanent Sheets tab goes and nothing opens the Sheet panel by itself.

**Architecture:** A pure bookkeeping module (`lib/panel-tabs.ts`) decides which contextual tabs are listed and which one is in front; the workspace tracks the active dockview panel; the Ribbon draws the active panel's `tab` groups (each panel's moved controls live in a small `components/tabs/<Panel>Tab.svelte` that reads and writes the same options and stores the panel used). Spec: `docs/superpowers/specs/2026-12-23-panel-tabs-design.md`. Mockup: `docs/prototypes/layer-manager-mockup.html` sections 1b–1d.

**Tech Stack:** Svelte 5 (runes), TypeScript, dockview-core, lucide icons; checks are `node --experimental-strip-types tests/*.check.ts`.

**User decisions (already made):**
- "it need to behave more like the other panels and not have a dedicated tab that forces it open" — no permanent Sheets tab; nothing opens the Sheet panel by itself.
- "a contextual tab for the 'active' panel … i like the idea" — any panel may bring one.
- "Come to the front" — clicking into a panel brings its tab to the front; leaving goes back to the tab you were on.
- "Layers needs a tab" / "Now too" — Map, Profile, Cross Section, Notebook, Scans, Sheet (and Layers, in the layers plan) get tabs now.
- "Looks right" — the contents of each tab as in mockup 1d.

**Scope note:** the Map's per-kind and per-trip checkboxes stay in the Map's own menu in this plan; the layers plan removes them (they become layers), so moving them now would be done twice. (Spec line updated in Task 9.)

**Before committing anything in `apps/web`:** `npx svelte-check --threshold error` (0 errors) and `npm test`. Never `cargo fmt` the whole workspace.

---

### Task 1: Panel tab bookkeeping (pure logic) with checks

**Goal:** `lib/panel-tabs.ts` lists the contextual tabs and decides which tab is in front, with a check script.

**Files:**
- Create: `apps/web/src/lib/panel-tabs.ts`
- Create: `apps/web/tests/panel-tabs.check.ts`
- Modify: `apps/web/package.json` (scripts: `test:paneltabs`, appended to `test`)

**Acceptance Criteria:**
- [ ] `contextTabs` lists command, pick, panel in that order, each only when present.
- [ ] `onPanelActive` brings the panel tab to the front unless a command is running, and remembers the fixed tab to go back to.
- [ ] `onPanelLeave` returns to the remembered fixed tab when the panel tab was in front, else keeps the current tab.
- [ ] `npm run test:paneltabs` prints `panel tabs ok`.

**Verify:** `cd apps/web && npm run test:paneltabs` → `panel tabs ok`

**Steps:**

- [ ] **Step 1: Write the failing check** (`apps/web/tests/panel-tabs.check.ts`)

```ts
// Run: npm run test:paneltabs
import assert from 'node:assert/strict';
import { contextTabs, onPanelActive, onPanelLeave, PANEL_PREFIX, type TabState } from '../src/lib/panel-tabs.ts';

// listing: command, pick, panel, each only when present
assert.deepEqual(contextTabs({ command: '', pick: '', panel: null }), []);
assert.deepEqual(contextTabs({ command: 'Wall', pick: '', panel: { id: 'map', title: 'Map' } }).map((t) => t.label), ['Wall', 'Map']);
assert.deepEqual(contextTabs({ command: '', pick: 'Picked: wall', panel: { id: 'sheet', title: 'Sheet' } }).map((t) => t.id), ['\u0000command', `${PANEL_PREFIX}sheet`]);

// clicking into a panel brings its tab to the front and remembers the fixed tab
let s: TabState = { active: 'Draw', before: 'Draw' };
s = onPanelActive(s, 'sheet', { commandRunning: false, hasTab: true });
assert.equal(s.active, `${PANEL_PREFIX}sheet`);
assert.equal(s.before, 'Draw');
// into another panel: its tab comes to the front, the remembered fixed tab stays
s = onPanelActive(s, 'map', { commandRunning: false, hasTab: true });
assert.equal(s.active, `${PANEL_PREFIX}map`);
assert.equal(s.before, 'Draw');
// a panel without a tab: back to the fixed tab
s = onPanelActive(s, 'console', { commandRunning: false, hasTab: false });
assert.equal(s.active, 'Draw');
// a running command keeps the front
s = { active: '\u0000command', before: 'Home' };
s = onPanelActive(s, 'map', { commandRunning: true, hasTab: true });
assert.equal(s.active, '\u0000command');
// leaving (panel closed) while its tab is in front: back to the fixed tab
s = { active: `${PANEL_PREFIX}sheet`, before: 'View' };
assert.equal(onPanelLeave(s, 'sheet').active, 'View');
// leaving while a fixed tab is in front: stays
assert.equal(onPanelLeave({ active: 'Home', before: 'Home' }, 'sheet').active, 'Home');
console.log('panel tabs ok');
```

- [ ] **Step 2: Run it to see it fail**

Run: `cd apps/web && node --experimental-strip-types tests/panel-tabs.check.ts`
Expected: FAIL (`Cannot find module '../src/lib/panel-tabs.ts'`)

- [ ] **Step 3: Write `apps/web/src/lib/panel-tabs.ts`**

```ts
// Which contextual ribbon tabs are listed and which tab is in front (spec 2026-12-23-panel-tabs-design).
// Contextual tabs sit right of the fixed tabs: the running command, the pick, the active panel's own tab.

/** The command and pick tab's id in the ribbon (one tab shows either, as today). */
export const CONTEXT_ID = '\u0000command';
/** A panel tab's id is this plus the panel id. */
export const PANEL_PREFIX = '\u0000panel:';

export interface ContextTab {
  id: string;
  label: string;
}

/** The contextual tabs to list, in order. `command` and `pick` are names ('' when none); `panel` is the active panel
 *  when it has a tab. */
export function contextTabs(o: { command: string; pick: string; panel: { id: string; title: string } | null }): ContextTab[] {
  const out: ContextTab[] = [];
  if (o.command) out.push({ id: CONTEXT_ID, label: o.command });
  else if (o.pick) out.push({ id: CONTEXT_ID, label: o.pick });
  if (o.panel) out.push({ id: PANEL_PREFIX + o.panel.id, label: o.panel.title });
  return out;
}

/** The ribbon's tab in front and the fixed tab to go back to. */
export interface TabState {
  active: string;
  before: string;
}

const fixed = (id: string) => !id.startsWith('\u0000');

/** A panel became active: its tab comes to the front unless a command is running. */
export function onPanelActive(s: TabState, panel: string, o: { commandRunning: boolean; hasTab: boolean }): TabState {
  const before = fixed(s.active) ? s.active : s.before;
  if (o.commandRunning) return { active: s.active, before };
  if (!o.hasTab) return { active: s.active.startsWith(PANEL_PREFIX) ? before : s.active, before };
  return { active: PANEL_PREFIX + panel, before };
}

/** The panel stopped being active (closed, or no panel is active): its tab, if in front, gives way to the fixed tab. */
export function onPanelLeave(s: TabState, panel: string): TabState {
  return s.active === PANEL_PREFIX + panel ? { active: s.before, before: s.before } : s;
}
```

- [ ] **Step 4: Add the script and run it**

In `apps/web/package.json` add `"test:paneltabs": "node --experimental-strip-types tests/panel-tabs.check.ts",` next to the other `test:*` scripts and append ` && npm run test:paneltabs` to the end of `"test"`.

Run: `cd apps/web && npm run test:paneltabs`
Expected: `panel tabs ok`

- [ ] **Step 5: Commit**

```bash
git add apps/web/src/lib/panel-tabs.ts apps/web/tests/panel-tabs.check.ts apps/web/package.json
git commit -m "feat(web): bookkeeping for the active panel's ribbon tab"
```

---

### Task 2: The workspace knows the active panel; panels can declare a tab

**Goal:** `panelState.active` follows dockview's active panel; `PanelDef.tab` holds a panel's ribbon groups; the active panel's dockview tab shows an accent line.

**Files:**
- Modify: `apps/web/src/lib/workspace.svelte.ts` (`PanelDef` ~line 40, `panelState` ~77, `refreshOpen` ~80, `initWorkspace` ~245-300)
- Modify: `apps/web/src/app.css` (accent line)

**Acceptance Criteria:**
- [ ] `PanelDef` has `tab?: () => Group[]` (a function, so groups are built after the components load).
- [ ] `panelState.active` is the active panel id ('' when none) and updates on `onDidActivePanelChange`, on layout change and when the active panel closes.
- [ ] Clicking inside a panel's content makes it the active panel (verify dockview does this; if not, a `pointerdown` listener on the dock element sets it with `api.getPanel(id)?.api.setActive()`).
- [ ] The active panel's dockview tab has `box-shadow: inset 0 -2px 0 var(--accent)`.

**Verify:** `cd apps/web && npx svelte-check --threshold error` → 0 errors; in the browser (`npm run dev`), clicking into Map then Profile moves the accent line, and `window.__dock.activePanel.id` matches.

**Steps:**

- [ ] **Step 1: Extend `PanelDef` and `panelState`**

```ts
import type { Group } from '../components/Ribbon.svelte';

interface PanelDef {
  title: string;
  component: Component;
  height?: number;
  width?: number;
  openWithin?: string;
  /** The ribbon groups of this panel's contextual tab, shown while it is the active panel (spec 2026-12-23-panel-tabs). */
  tab?: () => Group[];
}

/** Which panels are open, which can be seen, and which one is active (the one last clicked into, or ''). */
export const panelState = $state<{ open: Record<string, boolean>; visible: Record<string, boolean>; active: string }>({ open: {}, visible: {}, active: '' });
```

- [ ] **Step 2: Keep `active` current in `refreshOpen`**

```ts
function refreshOpen() {
  for (const id of Object.keys(PANELS)) {
    const panel = api?.getPanel(id);
    panelState.open[id] = panel !== undefined;
    panelState.visible[id] = !!panel?.api.isVisible;
  }
  const a = api?.activePanel?.id ?? '';
  panelState.active = a in PANELS ? a : '';
}
```

`onDidActivePanelChange` and `onDidLayoutChange` already call `refreshOpen` (lines ~279 and ~292), so nothing else is needed there. Check in the browser that clicking into a panel's content changes `window.__dock.activePanel`; if it does not, add in `initWorkspace` after the subscriptions:

```ts
const onDown = (e: PointerEvent) => {
  const content = (e.target as HTMLElement).closest('.dv-content-container');
  const id = [...a.panels].find((p) => p.view.content.element.contains(content))?.id;
  if (id && a.activePanel?.id !== id) a.getPanel(id)?.api.setActive();
};
el.addEventListener('pointerdown', onDown, true);
```

and remove it in the returned cleanup (`el.removeEventListener('pointerdown', onDown, true)`).

- [ ] **Step 3: Accent line in `apps/web/src/app.css`**

```css
/* the active panel (its contextual ribbon tab is the one listed): spec 2026-12-23-panel-tabs */
.dv-groupview.dv-active-group > .dv-tabs-and-actions-container .dv-tab.dv-active-tab { box-shadow: inset 0 -2px 0 var(--accent); }
```

Check the class names in the browser's inspector (dockview-core 4.x uses `dv-active-group` and `dv-active-tab`); adjust the selector to what is there.

- [ ] **Step 4: Check and commit**

Run: `cd apps/web && npx svelte-check --threshold error` → `0 ERRORS`

```bash
git add apps/web/src/lib/workspace.svelte.ts apps/web/src/app.css
git commit -m "feat(web): the workspace tracks the active panel; panels may declare a ribbon tab"
```

---

### Task 3: The Ribbon lists and draws the active panel's tab

**Goal:** The Ribbon shows the active panel's tab after the command/pick tab, brings it to the front on click-in and goes back on leave.

**Files:**
- Modify: `apps/web/src/components/Ribbon.svelte` (tab state ~181-190, contextual effect ~292-313, nav ~463-470)

**Acceptance Criteria:**
- [ ] With a panel that has `tab` active, a tab named after the panel is listed right of the command/pick tab, accent-styled like `.ctx`.
- [ ] Clicking into such a panel brings its tab to the front; clicking into a panel without a tab, or closing it, returns to the fixed tab you were on.
- [ ] A starting command still comes to the front; when it ends, the ribbon goes back to the panel tab if that panel is still active, else the fixed tab.
- [ ] The ribbon height never changes (groups use the existing `.bar` path, inside `--ribbon-body`).

**Verify:** `cd apps/web && npx svelte-check --threshold error` → 0 errors; by hand after Task 4 (Sheet is the first panel with a tab).

**Steps:**

- [ ] **Step 1: Import the bookkeeping and the panel registry**

```ts
import { PANELS, panelState, resetLayout, showPanel, surveyLayout, workLayout } from '../lib/workspace.svelte';
import { CONTEXT_ID, PANEL_PREFIX, contextTabs, onPanelActive, onPanelLeave } from '../lib/panel-tabs';
```

Replace `const CONTEXT = '\u0000command';` with `const CONTEXT = CONTEXT_ID;`.

- [ ] **Step 2: Derive the panel tab and react to the active panel**

```ts
const panelTab = $derived.by(() => {
  const id = panelState.active;
  const def = id ? PANELS[id] : undefined;
  return def?.tab ? { id, title: def.title, groups: def.tab() } : null;
});
const listed = $derived(contextTabs({ command: mode && mode !== 'pick' ? contextName : '', pick: mode === 'pick' ? contextName : '', panel: panelTab ? { id: panelTab.id, title: panelTab.title } : null }));
let lastPanel = '';
$effect(() => {
  const id = panelState.active;
  untrack(() => {
    if (id === lastPanel) return;
    const was = lastPanel;
    lastPanel = id;
    let s = { active, before };
    if (was) s = onPanelLeave(s, was);
    if (id) s = onPanelActive(s, id, { commandRunning: mode === 'command' || mode === 'walls', hasTab: !!PANELS[id]?.tab });
    active = s.active;
    before = s.before;
  });
});
```

(`mode === 'walls'` keeps Walls from clips in front as a command does.)

- [ ] **Step 3: Coming back after a command**

In the existing effect (~line 297) replace the final branch

```ts
} else if (active === CONTEXT) {
  active = before;
}
```

with

```ts
} else if (active === CONTEXT) {
  active = panelTab ? PANEL_PREFIX + panelTab.id : before;
}
```

and make every place that sets `before = active` only do so when `!active.startsWith('\u0000')`.

- [ ] **Step 4: Groups shown**

```ts
const shownGroups = $derived(
  active === CONTEXT ? (mode === 'pick' ? pickGroups : mode === 'walls' ? wallsGroups : commandGroups)
  : active.startsWith(PANEL_PREFIX) ? (panelTab && PANEL_PREFIX + panelTab.id === active ? panelTab.groups : (tabs[before] ?? []))
  : (tabs[active] ?? []),
);
```

- [ ] **Step 5: Draw the tab buttons**

Replace the `{#if mode} … {/if}` block in `<nav class="tabs">` with:

```svelte
{#each listed as t, i (t.id)}
  <button class="ctx" class:first={i === 0} data-tour={t.id === CONTEXT ? 'tab-context' : `tab-panel-${t.id.slice(PANEL_PREFIX.length)}`} class:on={active === t.id} onclick={() => (active = t.id)}>{t.label}</button>
{/each}
```

and in the fixed tabs' `onclick` set `before = t` as well as `active = t`. CSS: `.tabs button.ctx { margin-left: 0 }` and `.tabs button.ctx.first { margin-left: 10px }` (keep the existing colour and inset line).

- [ ] **Step 6: Check and commit**

Run: `cd apps/web && npx svelte-check --threshold error` → `0 ERRORS`; `npm run test:paneltabs` → `panel tabs ok`

```bash
git add apps/web/src/components/Ribbon.svelte
git commit -m "feat(web): the ribbon lists the active panel's tab and brings it to the front"
```

---

### Task 4: Sheet panel: no Sheets tab, settings in its panel tab, essentials in its toolbar

**Goal:** The Sheets fixed tab is gone, the Sheet panel's tab holds its settings, its toolbar holds Paper, Scale, Print and Save PDF, and nothing opens the panel on its own.

**Files:**
- Modify: `apps/web/src/components/Ribbon.svelte` (remove the `Sheets:` entry ~line 134-146)
- Modify: `apps/web/src/lib/workspace.svelte.ts` (`sheet` entry gets `tab`)
- Create: `apps/web/src/components/tabs/sheet-tab.ts` (the groups)
- Modify: `apps/web/src/components/SheetGroup.svelte` (no `showPanel` in `onMount`; `inline` prop for the panel bar)
- Modify: `apps/web/src/panels/SheetPanel.svelte` (bar ~679: add `<SheetGroup part="paper" inline />` and `<SheetGroup part="save" inline />`)
- Modify: any `data-tour="tab-Sheets"` / tour steps naming the Sheets tab (`grep -rn "tab-Sheets\|Sheets tab" apps/web/src`)

**Acceptance Criteria:**
- [ ] Ribbon fixed tabs are Home, Draw, (Survey when shown), View.
- [ ] Opening the app, clicking any fixed tab, or reloading never opens the Sheet panel.
- [ ] Clicking into the Sheet panel shows a "Sheet" tab in front with Title block, Show, Style, Passage, Overlaps, Page, Ink, Kind, Section grid (Kind leaves with the layers plan).
- [ ] The Sheet panel's toolbar has the sheet list, New sheet, Fit, Add viewframe, Paper, Way up, Scale, Print, Save PDF and its Undo.
- [ ] `npx svelte-check` 0 errors, `npm test` passes.

**Verify:** `cd apps/web && npx svelte-check --threshold error && npm test` → 0 errors, all pass; browser check as in the criteria.

**Steps:**

- [ ] **Step 1: `apps/web/src/components/tabs/sheet-tab.ts`**

```ts
// The Sheet panel's contextual tab (spec 2026-12-23-panel-tabs): its settings; Paper, Scale, Print and Save are in the panel's bar.
import type { Group } from '../Ribbon.svelte';
import SheetGroup from '../SheetGroup.svelte';
import MapStyleGroup from '../MapStyleGroup.svelte';

export const sheetTab = (): Group[] => [
  { name: 'Title block', items: [], custom: SheetGroup, props: { part: 'title' } },
  { name: 'Show', items: [], custom: SheetGroup, props: { part: 'pieces' } },
  { name: 'Style', items: [], custom: MapStyleGroup, props: { part: 'style' } },
  { name: 'Kind', items: [], custom: MapStyleGroup, props: { part: 'kind' } },
  { name: 'Passage', items: [], custom: MapStyleGroup, props: { part: 'passage' } },
  { name: 'Overlaps', items: [], custom: MapStyleGroup, props: { part: 'overlaps' } },
  { name: 'Page', items: [], custom: MapStyleGroup, props: { part: 'page' } },
  { name: 'Ink', items: [], custom: MapStyleGroup, props: { part: 'ink' } },
  { name: 'Section grid', items: [], custom: SheetGroup, props: { part: 'sections' } },
];
```

In `workspace.svelte.ts`: `import { sheetTab } from '../components/tabs/sheet-tab';` and `sheet: { title: 'Sheet', component: SheetPanel, width: 520, tab: sheetTab },`.

- [ ] **Step 2: Remove the `Sheets:` entry from the Ribbon's `own` tabs** (and the now unused imports if svelte-check flags them).

- [ ] **Step 3: `SheetGroup.svelte`**: replace the `onMount` body with `loadEngine().then(() => (opts = engine.sheetOptions()));` (no `showPanel`), keep `showPanel('sheet')` inside `newGrid` (the person asked for a grid). Add `inline = false` to the props (`let { part, inline = false }: { part: …; inline?: boolean } = $props();`) and, for `part === 'paper'` and `part === 'save'`, use `class="row"` instead of `class="col"` on the outer element when `inline`, so they lay out in one line in a panel bar.

- [ ] **Step 4: `SheetPanel.svelte` bar** (~line 679): after the Add viewframe button add `<SheetGroup part="paper" inline />` and `<SheetGroup part="save" inline />` (import `SheetGroup`). Keep the bar one line; if it is too wide at 520 px, the save part shows its icons only (`title` keeps the words).

- [ ] **Step 5: Tours and handbook**: `grep -rn "tab-Sheets\|Sheets tab" apps/web/src apps/web/public 2>/dev/null` and point each at `tab-panel-sheet` / "the Sheet panel's tab".

- [ ] **Step 6: Check in the browser** (`npm run dev`, Pitfall Cave): reload with the Sheet panel closed — it stays closed; open it from View > Panels, click into it — the Sheet tab comes to the front; click the Map — the ribbon goes back.

- [ ] **Step 7: Check and commit**

Run: `cd apps/web && npx svelte-check --threshold error && npm test`

```bash
git add apps/web/src/components/tabs/sheet-tab.ts apps/web/src/components/Ribbon.svelte apps/web/src/lib/workspace.svelte.ts apps/web/src/components/SheetGroup.svelte apps/web/src/panels/SheetPanel.svelte
git commit -m "feat(web): the Sheet panel's settings are its contextual tab; no Sheets tab forcing it open"
```

---

### Task 5: Profile and Cross Section tabs

**Goal:** Profile's tab holds Run (run list, Fit band) and Show (Sections, Scans, Wall guides); Cross Section's holds Station (Previous, list, Next) and Show (Scans, Wall guides); their bars keep the list, Undo and Fit.

**Files:**
- Create: `apps/web/src/components/tabs/ProfileTab.svelte`, `apps/web/src/components/tabs/SectionTab.svelte`, `apps/web/src/components/tabs/view-tabs.ts`
- Create: `apps/web/src/lib/panel-commands.ts` (fit / step handlers a panel registers so its tab can call them)
- Modify: `apps/web/src/panels/ProfilePanel.svelte` (bar ~1033-1042: remove the Sections and Scans checkboxes; register `fit`)
- Modify: `apps/web/src/panels/SectionPanel.svelte` (bar ~939-948: remove the Scans checkbox; register `fit`, `step`)
- Modify: `apps/web/src/lib/workspace.svelte.ts` (`profile`, `section` get `tab`)

**Acceptance Criteria:**
- [ ] Profile bar: run list, Undo, Fit. Profile tab: Run group (run list, Fit band), Show group (Sections, Scans, Wall guides `wallsProfile`).
- [ ] Section bar: Previous, station list, Next, Undo, Fit. Section tab: Station group (Previous, list, Next), Show group (Scans, Wall guides `wallsSection`).
- [ ] Toggling in the tab changes the panel at once (same `setShowSections('profile', …)`, `setOption('showScansProfile' | 'showScansSection' | 'wallsProfile' | 'wallsSection', …)` calls the panels used).

**Verify:** `cd apps/web && npx svelte-check --threshold error && npm test`; browser: each switch in the tab changes its panel.

**Steps:**

- [ ] **Step 1: `apps/web/src/lib/panel-commands.ts`**

```ts
// Actions a panel offers its contextual tab (fit, previous / next): the panel registers them while it is open.
type Commands = { fit?: () => void; step?: (by: number) => void };
const registry: Record<string, Commands> = {};
/** Registers a panel's actions; returns the function that removes them (call it in onDestroy / effect cleanup). */
export function offerCommands(panel: string, c: Commands): () => void {
  registry[panel] = c;
  return () => {
    if (registry[panel] === c) delete registry[panel];
  };
}
/** A panel's registered actions ({} when it has none or is closed). */
export const panelCommands = (panel: string): Commands => registry[panel] ?? {};
```

In `ProfilePanel.svelte` add `$effect(() => offerCommands('profile', { fit }));`; in `SectionPanel.svelte` `$effect(() => offerCommands('section', { fit, step }));` (the effect's return value is the cleanup).

- [ ] **Step 2: `ProfileTab.svelte`** (one component, `part` = `'run' | 'show'`, laid out like `SheetGroup`'s `.col`/`.row` inside `--ribbon-body`)

```svelte
<script lang="ts">
  // The Profile panel's contextual tab (spec 2026-12-23-panel-tabs): Run and Show.
  import { Maximize } from '@lucide/svelte';
  import { cave, option, setOption, setShowSections } from '../../lib/cave.svelte';
  import { engine } from '../../lib/engine';
  import { formatLength } from '../../lib/units';
  import { panelCommands } from '../../lib/panel-commands';
  let { part }: { part: 'run' | 'show' } = $props();
  const runs = $derived.by(() => (void cave.version, engine.profileRuns(true)));
</script>

{#if part === 'run'}
  <div class="col">
    <select bind:value={cave.run} aria-label="Run">
      {#each runs as r}<option value={r.key}>{r.key} · {r.stations} stations · {formatLength(r.length, cave.units)}</option>{/each}
    </select>
    <button class="row" title="Fit band" onclick={() => panelCommands('profile').fit?.()}><Maximize size={15} /> Fit band</button>
  </div>
{:else}
  <div class="col">
    <label title="Cross sections drawn at stations, next to their stations"><input type="checkbox" checked={cave.showSections.profile} onchange={(e) => setShowSections('profile', e.currentTarget.checked)} /> Sections</label>
    <label title="The scanned profile pages aligned under this Profile (only here)"><input type="checkbox" checked={option('showScansProfile', true)} onchange={(e) => setOption('showScansProfile', e.currentTarget.checked)} /> Scans</label>
    <label title="Floor and ceiling guides from clips"><input type="checkbox" checked={option('wallsProfile', true)} onchange={(e) => setOption('wallsProfile', e.currentTarget.checked)} /> Wall guides</label>
  </div>
{/if}

<style>
  .col { display: flex; flex-direction: column; justify-content: center; gap: 4px; height: var(--ribbon-body); font-size: 12px; }
  .row { display: inline-flex; gap: 5px; align-items: center; }
  label { display: inline-flex; gap: 4px; align-items: center; }
</style>
```

Check `engine.profileRuns`'s real signature and the run label the panel uses (`ProfilePanel.svelte:1034-1036`), and copy that exact `<option>` text. If the Profile panel needs a redraw after `setShowSections` (it called `schedule()`), make the panel react with an `$effect` on `cave.showSections.profile` instead of the click handler.

- [ ] **Step 3: `SectionTab.svelte`**: same pattern, `part` = `'station' | 'show'`: Station = Previous button (`panelCommands('section').step?.(-1)`), the station `<select bind:value={cave.station}>` with the panel's option text (`SectionPanel.svelte:941-943`; the list comes from the same engine call the panel uses), Next (`step?.(1)`); Show = Scans (`showScansSection`) and Wall guides (`wallsSection`).

- [ ] **Step 4: `view-tabs.ts`** exporting `profileTab` and `sectionTab` (`() => Group[]`, groups `Run`/`Show` and `Station`/`Show` with `custom` = the components above and `props: { part }`), and wire `tab:` on the `profile` and `section` panel entries.

- [ ] **Step 5: Remove the moved checkboxes from the two bars.** The Walls-from-clips command tab keeps its own Views group (Plan, Profile, Section guides) unchanged; the panel tabs are a second place for the same switches.

- [ ] **Step 6: Check and commit**

```bash
git add apps/web/src/components/tabs apps/web/src/lib/panel-commands.ts apps/web/src/panels/ProfilePanel.svelte apps/web/src/panels/SectionPanel.svelte apps/web/src/lib/workspace.svelte.ts
git commit -m "feat(web): Profile and Cross Section contextual tabs"
```

---

### Task 6: Map tab (and the View tab's per-panel groups move)

**Goal:** The Map's tab holds Show, Passage, 3D colour, Look, Clips, Surface and View; the View tab keeps Units, Panels, Drawing scale, Layout, Saved layouts.

**Files:**
- Create: `apps/web/src/components/tabs/MapTab.svelte`, `apps/web/src/components/tabs/map-tab.ts`
- Modify: `apps/web/src/components/Viewport3D.svelte` (menu ~1035-1100: remove the moved items; the per-kind, per-trip and survey checkboxes stay; register `fit`, `home`)
- Modify: `apps/web/src/components/Ribbon.svelte` (View tab: remove Map display, Passage, 3D colour groups)
- Modify: `apps/web/src/lib/workspace.svelte.ts` (`map` gets `tab`)

**Acceptance Criteria:**
- [ ] Map tab groups and contents: Show (Adjusted, Walls, Passage, Plan sketches, Profile sketches, Sections, Fill gaps, Measured tube, Wall guides `wallsPlan`), Passage (Void, Survey tube), 3D colour (Surface, Source, Trip, Depth), Look (Ink style, Depth shading, Rock halo, Halo settings, Thaw all), Clips (Clip depth points), Surface (Photo, Contours, Terrain, Pick entrance — Surface only when the cave has surface data, as the menu does), View (Lock view, Projection, Cube size).
- [ ] Each control writes the same option / state the Map menu or View tab wrote, and the Map changes at once.
- [ ] The Map's menu keeps Undo, Locate entrance, Snap, the Survey list (with Photos, Notes), Types, Symbols, Trips, Show everything; the cube menu keeps Home view and Fit.
- [ ] View tab groups: Units, Panels, Drawing scale, Layout, Saved layouts.
- [ ] All groups fit `--ribbon-body` (Show has 9 switches: two short columns of switches, or folded by the existing fold path).

**Verify:** `cd apps/web && npx svelte-check --threshold error && npm test`; browser: every Map tab control changes the Map.

**Steps:**

- [ ] **Step 1: Find what each moved control calls.** In `Viewport3D.svelte` lines ~1046-1078 and ~1120-1133 and `Ribbon.svelte` View groups (~150-178), note each control's read and write (`cave.adjusted` + `refresh()`, `setOption('showWalls')`, `setShowSections('planSketches' | 'profileSketches' | 'map')`, `option/setOption('fillGaps' | 'measuredTube' | 'passage3d' | 'color3d' | 'showClipPoints' | 'surfacePhoto' | 'surfaceContours' | 'surfaceTerrain' | 'mapLock' | 'cubeSize' | 'handInk' | …)`, projection via the view). Any that need the Map's own `refresh()` or `view` go through `offerCommands('map', { refresh, setProjection, projection: () => projection })` (extend the `Commands` type in `lib/panel-commands.ts` with these optional members), or better, the Map reacts to the state in an `$effect` (prefer this for `cave.adjusted`).

- [ ] **Step 2: `MapTab.svelte`** with `part` = `'show' | 'passage' | 'colour' | 'look' | 'clips' | 'surface' | 'view'`, each a `.col` of checkboxes / radios / buttons using exactly those reads and writes. Ink style, Depth shading, Rock halo, Halo settings and Thaw all are today's View > Map display items: move their `Item` objects from `Ribbon.svelte` into `map-tab.ts` as `items` (not custom), unchanged.

- [ ] **Step 3: `map-tab.ts`** exporting `mapTab: () => Group[]` in the order Show, Passage, 3D colour, Look, Clips, Surface (only when `surface.tiff` is loaded, matching `surfaceShown` in the menu), View; wire `tab: mapTab` on `map`.

- [ ] **Step 4: Remove the moved items** from the Map menu and the View tab; keep everything listed as staying.

- [ ] **Step 5: Check and commit**

```bash
git add apps/web/src/components/tabs apps/web/src/components/Viewport3D.svelte apps/web/src/components/Ribbon.svelte apps/web/src/lib/workspace.svelte.ts apps/web/src/lib/panel-commands.ts
git commit -m "feat(web): the Map's contextual tab; the View tab keeps only what is not about one panel"
```

---

### Task 7: Notebook tab

**Goal:** The Notebook's tab holds Trip (New trip, Delete trip, Backsights), Trip settings (the registry's trip properties for the shown trip) and Go to (Scans); the panel keeps Undo, trip chips, the shot table, Add shot / Add splay and loop closures.

**Files:**
- Create: `apps/web/src/lib/notebook-view.svelte.ts` (the shown trip's Backsights choice, lifted from the panel)
- Create: `apps/web/src/components/tabs/NotebookTab.svelte`, `apps/web/src/components/tabs/notebook-tab.ts`
- Modify: `apps/web/src/panels/NotebookPanel.svelte` (`backsightsSet` ~260 moves to the store; remove the New trip `+`, Delete, Backsights checkbox, Trip settings summary button and More sheet from the bar, ~420-447 and 609-626; keep their functions where the tab calls them through the store)
- Modify: `apps/web/src/lib/workspace.svelte.ts` (`notebook` gets `tab`)

**Acceptance Criteria:**
- [ ] Trip group: New trip (same as the panel's `newTrip`), Delete trip (`deleteTripAsked(cave.trip)`), Backsights (disabled when the trip already has backsights, as now).
- [ ] Trip settings group: `RegistryGroup` with the registry's trip properties for `cave.trip` (`loadSubjects({ trips: [cave.trip] })`), so edits go through the registry (the `notebook` undo scope, as now).
- [ ] Go to: Scans (`showPanel('scans')`).
- [ ] The compact (narrow) Notebook layout keeps working (its More sheet goes: its settings are the Trip settings group).

**Verify:** `cd apps/web && npx svelte-check --threshold error && npm test` (incl. `test:notebook`, `test:notebookdisplay`, `test:tripprops`); browser: new trip, delete, backsights, trip name / date / declination from the tab.

**Steps:**

- [ ] **Step 1: `notebook-view.svelte.ts`**

```ts
// The Notebook's view state its contextual tab shares (spec 2026-12-23-panel-tabs).
/** Per trip: Backsights switched on by hand for a trip that has none yet. */
export const notebookView = $state<{ backsightsSet: Record<string, boolean> }>({ backsightsSet: {} });
```

Replace the panel's local `backsightsSet` with `notebookView.backsightsSet`.

- [ ] **Step 2: Move `newTrip` and `deleteTrip`** into `notebook-view.svelte.ts` as exported functions (they use `engine`, `cave`, `deleteTripAsked` and the panel's `run` message helper — pass a `tell(message)` callback or log through `engine.log('info', 'notebook', …)` as the panel does); the panel and the tab both call them.

- [ ] **Step 3: `NotebookTab.svelte`** (`part` = `'trip' | 'goto'`) and `notebook-tab.ts`:

```ts
import type { Group } from '../Ribbon.svelte';
import NotebookTab from './NotebookTab.svelte';
import RegistryGroup from '../RegistryGroup.svelte';
import { cave } from '../../lib/cave.svelte';
import { loadSubjects } from '../../lib/property-defs';

export const notebookTab = (): Group[] => [
  { name: 'Trip', items: [], custom: NotebookTab, props: { part: 'trip' } },
  ...(cave.trip ? [{ name: 'Trip settings', items: [], custom: RegistryGroup, props: { part: 'Trip', subjects: loadSubjects({ trips: [cave.trip] }) } }] : []),
  { name: 'Go to', items: [], custom: NotebookTab, props: { part: 'goto' } },
];
```

Check `RegistryGroup`'s props and the trip properties' group name in `lib/trip-props.ts` (use that group name for `part`); if the trip properties span several registry groups, add one `RegistryGroup` per group with `byGroup(sharedProps(subjects))` as the Ribbon's pick tab does.

- [ ] **Step 4: Remove the moved controls from the panel's bar and compact layout.**

- [ ] **Step 5: Check and commit**

```bash
git add apps/web/src/lib/notebook-view.svelte.ts apps/web/src/components/tabs apps/web/src/panels/NotebookPanel.svelte apps/web/src/lib/workspace.svelte.ts
git commit -m "feat(web): the Notebook's contextual tab"
```

---

### Task 8: Scans tab

**Goal:** The Scans tab holds Add, Tools, Place, List, Matches and Go to; the panel keeps Undo, Find a scan, the page tree and the folder line; Trim to outline and Align under map keep their bars as today until they become command tabs.

**Files:**
- Create: `apps/web/src/lib/scans-view.svelte.ts` (the panel state the moved controls read and write: place-in, station, sketch, hide-complete, the trim / align modes, the picked page)
- Create: `apps/web/src/components/tabs/ScansTab.svelte`, `apps/web/src/components/tabs/scans-tab.ts`
- Modify: `apps/web/src/panels/ScansPanel.svelte` (bar ~518-564 and ~659-660: move those controls; the panel reads the store)
- Modify: `apps/web/src/lib/workspace.svelte.ts` (`scans` gets `tab`)

**Acceptance Criteria:**
- [ ] Add: Add scans…, Reopen folder (same functions as the panel's Add menu).
- [ ] Tools: Trim to outline, Align under map (same toggles; their in-panel outline and align bars stay as they are).
- [ ] Place: Place in (Map / Profile / Section), Station, Sketch (same lists, disabled when no page is picked, as now).
- [ ] List: Hide complete, Keep with cave. Matches: Check matches, Keep matches (shown when the panel shows them now). Go to: Notebook.
- [ ] `test:scantree`, `test:scanprops`, `test:scanlocation` and the rest of `npm test` pass.

**Verify:** `cd apps/web && npx svelte-check --threshold error && npm test`; browser on Pitfall Cave with its scans: add, trim, align, place, hide complete from the tab.

**Steps:**

- [ ] **Step 1: Read `ScansPanel.svelte`** around the listed lines and list each moved control's state and handler. Lift each piece of state those controls share into `scans-view.svelte.ts` as one exported `$state` object (`export const scansView = $state({ placeIn: 'map', station: '', sketch: '', hideComplete: false, trimming: false, aligning: false, page: '' })` — use the panel's real names and defaults), and each handler into exported functions there (they may take the panel's helpers as arguments if they use DOM-bound pieces such as a file input: the Add scans file input stays in the panel and the store holds a `pickFiles` callback the panel registers, as `offerCommands` does).

- [ ] **Step 2: `ScansTab.svelte`** (`part` = `'add' | 'tools' | 'place' | 'list' | 'matches' | 'goto'`) drawing those controls from the store, and `scans-tab.ts` with the groups (Matches only when there are matches to check, as the panel shows now).

- [ ] **Step 3: Remove the moved controls from the panel**, keeping Undo, Find, the tree, the splitter, the folder line and the trim / align bars.

- [ ] **Step 4: Check and commit**

```bash
git add apps/web/src/lib/scans-view.svelte.ts apps/web/src/components/tabs apps/web/src/panels/ScansPanel.svelte apps/web/src/lib/workspace.svelte.ts
git commit -m "feat(web): the Scans panel's contextual tab"
```

---

### Task 9: Docs, handbook and the whole check

**Goal:** CLAUDE.md, docs/DESIGN.md, the handbook pages and the spec describe the active panel tabs; every check passes; the app is checked by hand.

**Files:**
- Modify: `CLAUDE.md` (a short "Active panel tabs" rule: a panel's settings go in its `tab` in `PANELS`; never a fixed ribbon tab for one panel; nothing opens a panel by itself)
- Modify: `docs/DESIGN.md` (standing considerations: the active panel tab)
- Modify: handbook pages that mention the Sheets tab or moved buttons (`grep -rln "Sheets tab\|View tab" apps/web/public/handbook 2>/dev/null`)
- Modify: `docs/superpowers/specs/2026-12-23-panel-tabs-design.md` (the scope note: per-kind / per-trip checkboxes stay in the Map menu until the layers plan)

**Acceptance Criteria:**
- [ ] `npx svelte-check --threshold error` 0 errors; `npm test` all pass; `npm run test:paneltabs` passes.
- [ ] Browser (Pitfall Cave and Plumbline Pit): every panel's tab appears and comes to the front on click-in and leaves on click-out; reloading never opens the Sheet panel; a running tool and a pick still come first and the ribbon returns to the panel tab after them; the ribbon height never changes; aliases for moved functions (Thaw all, Ink style) still run.

**Verify:** `cd apps/web && npx svelte-check --threshold error && npm test` → 0 errors, all scripts pass.

**Steps:**

- [ ] **Step 1: Write the docs changes** (CLAUDE.md rule text):

```markdown
## Active panel tabs (Nathan, 2026-12-23)

A panel's settings live in its contextual ribbon tab: `tab` on its entry in `PANELS` (`lib/workspace.svelte.ts`), groups
in `components/tabs/`. The tab shows while the panel is the active panel (last clicked into) and comes to the front then;
leaving goes back to the tab you were on (`lib/panel-tabs.ts`). Contextual tabs: command, pick, active panel. A panel
keeps only what you need with your hands in it (undo, what it shows, previous / next, fit, find). Never give one panel a
fixed ribbon tab, and never open a panel because a tab or group was shown. Spec `docs/superpowers/specs/2026-12-23-panel-tabs-design.md`.
```

- [ ] **Step 2: Run every check, then the browser pass** described in the criteria; fix anything found.

- [ ] **Step 3: Commit**

```bash
git add CLAUDE.md docs/DESIGN.md docs/superpowers/specs/2026-12-23-panel-tabs-design.md apps/web/public
git commit -m "docs: active panel tabs"
```
