# Phone Screen Menu Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers-extended-cc:subagent-driven-development (recommended) or superpowers-extended-cc:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Replace the phone's four tab rows (screens, Sketch views, Notebook views, Settings sections) with one menu button that drops a menu of every screen and view.

**Architecture:** An engine-free model (`lib/screen-menu.ts`) turns the phone state into the menu's rows and the button's text; a component (`ScreenMenu.svelte`) draws them and calls the existing `showPhoneTab` / `phone.settings`. `PhoneShell`'s pill row becomes a top bar (menu button, cave name, avatar), and the Sketch, Notebook and Settings screens drop their own switches.

**Tech Stack:** Svelte 5 (runes), TypeScript, Node `--experimental-strip-types` checks, lucide icons.

**User decisions (already made):**
- "I REALLY like the compactness of number 5" — one menu for screens and their views (mockup `docs/prototypes/phone-screen-menu-mockup.html`).
- Top bar: menu button, cave name with unsaved dot (tap opens Caves), avatar.
- Link dot: "on the menu and the survey screen".
- The menu drops down from the button (Nathan: a menu anchored at the top sliding up from the bottom "does not make any sense").
- "the phone app is vertical only" — no landscape layout work.
- Settings: "B, every section" — each section is a row in the menu.
- Rows show cave name on Caves, instrument on Survey, station on Section, counts on Notebook views.
- No back chip, no swipe.
- Shot list renamed "Shots"; button reads "screen › view"; the cave name gives way, not the button text.
- Phone only.

Spec: `docs/superpowers/specs/2026-12-14-phone-screen-menu-design.md`.

## Files

| File | Job |
|---|---|
| Create `apps/web/src/lib/screen-menu.ts` | The menu model: rows, button text, where a row goes. Engine-free. |
| Create `apps/web/tests/screenmenu.check.ts` | Checks for the model. |
| Modify `apps/web/package.json` | `test:screenmenu` script, added to `test`. |
| Create `apps/web/src/components/ScreenMenu.svelte` | The button and the dropped menu. |
| Modify `apps/web/src/components/PhoneShell.svelte` | Pill row becomes the top bar. |
| Modify `apps/web/src/components/PhoneSketch.svelte` | Drop Map/Profile/Section switch. |
| Modify `apps/web/src/components/PhoneNotebook.svelte` | Drop the five view icons (`lead`). |
| Modify `apps/web/src/panels/NotebookPanel.svelte` | Phone header becomes one row. |
| Modify `apps/web/src/components/PhoneSettings.svelte` | Drop the section bar. |
| Modify `apps/web/src/lib/phone.svelte.ts`, `docs/DESIGN.md`, `apps/web/src/handbook/pages/survey.md`, `apps/web/src/handbook/pages/cavway-x1.md` | Words. |

Commands run from `apps/web` unless said. Toolchain note: `export PATH=/opt/homebrew/opt/rustup/bin:$PATH` before any cargo command.

---

### Task 1: The menu model

**Goal:** `lib/screen-menu.ts` gives the menu's rows, the button's text and where each row goes, with Node checks.

**Files:**
- Create: `apps/web/src/lib/screen-menu.ts`
- Create: `apps/web/tests/screenmenu.check.ts`
- Modify: `apps/web/package.json` (scripts)

**Acceptance Criteria:**
- [ ] `npm run test:screenmenu` prints only `ok` lines and exits 0.
- [ ] `npm test` includes `test:screenmenu` and exits 0.
- [ ] The file imports nothing from `engine`, Svelte or the DOM.

**Verify:** `npm run test:screenmenu` → every line starts `ok`, exit 0.

**Steps:**

- [ ] **Step 1: Write the failing check** — `apps/web/tests/screenmenu.check.ts`:

```ts
// The phone's one menu for screens and views (spec 2026-12-14-phone-screen-menu). Run: npm run test:screenmenu
import { menuRows, buttonText, goTo, type MenuInput } from '../src/lib/screen-menu.ts';

let failures = 0;
function check(what: string, ok: boolean) {
  if (!ok) failures += 1;
  console.log(`${ok ? 'ok  ' : 'FAIL'} ${what}`);
}

const base: MenuInput = {
  tab: 'notebook',
  sketch: 'map',
  notebook: 'notebook',
  settings: '',
  sections: [
    { id: 'connection', label: 'Connection' },
    { id: 'survey', label: 'Survey' },
    { id: 'about', label: 'About' },
  ],
  gated: false,
  caveName: 'Pitfall Cave',
  unsaved: true,
  linked: false,
  device: '',
  sectionStation: 'A7',
  counts: { shots: 14, stations: 71, photos: 12, notes: 0, cavers: 5 },
};

const rows = menuRows(base);
check('order', rows.map((r) => r.id).join(',') === 'caves,survey,map,profile,section,notebook,stations,photos,notes,cavers,settings:connection,settings:survey,settings:about');
check('groups', rows.filter((r) => r.group === 'Sketch').length === 3 && rows.filter((r) => r.group === 'Notebook').length === 5 && rows.filter((r) => r.group === 'Settings').length === 3);
check('caves and survey have no group', !rows[0].group && !rows[1].group);
check('the shot list is called Shots', rows.find((r) => r.id === 'notebook')?.label === 'Shots');
check('one current row: Shots', rows.filter((r) => r.current).map((r) => r.id).join() === 'notebook');
check('caves detail: name, unsaved dot', rows[0].detail === 'Pitfall Cave' && rows[0].dot === 'unsaved');
check('survey detail: no instrument, hollow dot', rows[1].detail === 'no instrument' && rows[1].dot === 'link');
const on = menuRows({ ...base, linked: true, device: 'DistoX2' });
check('survey detail: the device, green dot', on[1].detail === 'DistoX2' && on[1].dot === 'link-on');
check('section detail: station', rows.find((r) => r.id === 'section')?.detail === 'A7');
check('counts on notebook views', rows.find((r) => r.id === 'stations')?.detail === '71' && rows.find((r) => r.id === 'notebook')?.detail === '14');
check('a zero count is shown', rows.find((r) => r.id === 'notes')?.detail === '0');
const noCounts = menuRows({ ...base, counts: {}, sectionStation: '' });
check('a missing count is blank', noCounts.find((r) => r.id === 'photos')?.detail === undefined);
check('no station: section has no detail', noCounts.find((r) => r.id === 'section')?.detail === undefined);

const sk = menuRows({ ...base, tab: 'sketch', sketch: 'profile' });
check('sketch profile is current', sk.filter((r) => r.current).map((r) => r.id).join() === 'profile');
const st = menuRows({ ...base, tab: 'settings', settings: 'survey' });
check('a settings section is current', st.filter((r) => r.current).map((r) => r.id).join() === 'settings:survey');
const stale = menuRows({ ...base, tab: 'settings', settings: 'gone' });
check('an unknown section falls back to the first', stale.filter((r) => r.current).map((r) => r.id).join() === 'settings:connection');
const cv = menuRows({ ...base, tab: 'caves' });
check('caves is current', cv.filter((r) => r.current).map((r) => r.id).join() === 'caves');

const gated = menuRows({ ...base, gated: true });
check('gate: caves and settings open', gated.filter((r) => !r.locked).map((r) => r.id).join(',') === 'caves,settings:connection,settings:survey,settings:about');
check('gate: caves is current whatever was chosen', gated.filter((r) => r.current).map((r) => r.id).join() === 'caves');

check('button: caves', JSON.stringify(buttonText({ ...base, tab: 'caves' })) === JSON.stringify({ screen: 'Caves', icon: 'folder' }));
check('button: survey', JSON.stringify(buttonText({ ...base, tab: 'survey' })) === JSON.stringify({ screen: 'Survey', icon: 'target' }));
check('button: sketch map', JSON.stringify(buttonText({ ...base, tab: 'sketch', sketch: 'map' })) === JSON.stringify({ screen: 'Sketch', view: 'Map', icon: 'map' }));
check('button: notebook shots', JSON.stringify(buttonText(base)) === JSON.stringify({ screen: 'Notebook', view: 'Shots', icon: 'list' }));
check('button: settings about', JSON.stringify(buttonText({ ...base, tab: 'settings', settings: 'about' })) === JSON.stringify({ screen: 'Settings', view: 'About', icon: 'gear' }));
check('button: settings, nothing chosen: first section', buttonText({ ...base, tab: 'settings' }).view === 'Connection');
check('button: gated shows caves', buttonText({ ...base, gated: true }).screen === 'Caves');

check('go: a view row', JSON.stringify(goTo('profile')) === JSON.stringify({ show: 'profile' }));
check('go: a settings row', JSON.stringify(goTo('settings:about')) === JSON.stringify({ show: 'settings', section: 'about' }));
check('go: caves', JSON.stringify(goTo('caves')) === JSON.stringify({ show: 'caves' }));

if (failures) {
  console.log(`${failures} failed`);
  process.exit(1);
}
```

- [ ] **Step 2: Add the scripts** — in `apps/web/package.json`, add after the `"test:scanprops"` line:

```json
    "test:screenmenu": "node --experimental-strip-types tests/screenmenu.check.ts",
```

and append ` && npm run test:screenmenu` to the end of the `"test"` script's string (after `npm run test:scanprops`).

- [ ] **Step 3: Run it to see it fail**

Run: `npm run test:screenmenu`
Expected: FAIL, `Cannot find module '../src/lib/screen-menu.ts'`.

- [ ] **Step 4: Write the model** — `apps/web/src/lib/screen-menu.ts`:

```ts
// The phone's one menu for its screens and their views (spec docs/superpowers/specs/2026-12-14-phone-screen-menu-design.md).
// One button at the top left names where you are ("Sketch › Profile"); its menu lists Caves, Survey, the Sketch views,
// the Notebook views and every Settings section. Engine-free: the caller hands in what it knows (tests/screenmenu.check.ts).

import type { NotebookView, PhoneTab, SketchView } from './phone.svelte';

/** An icon the menu draws (ScreenMenu maps each to a lucide icon). */
export type MenuIcon = 'folder' | 'target' | 'map' | 'chart' | 'square' | 'list' | 'table' | 'images' | 'mic' | 'users' | 'gear';

/** Everything the menu needs to know. */
export interface MenuInput {
  tab: PhoneTab;
  sketch: SketchView;
  notebook: NotebookView;
  /** The Settings section chosen ('' for the first). */
  settings: string;
  /** The phone's settings sections, in order (`settingsSectionsFor('phone')`). */
  sections: { id: string; label: string }[];
  /** A gate is up (no cave open): only Caves and Settings work, and Caves shows. */
  gated: boolean;
  caveName: string;
  unsaved: boolean;
  /** An instrument is connected. */
  linked: boolean;
  /** The connected instrument's name ('' when none). */
  device: string;
  /** The label of the station the Section view is drawn at ('' when none). */
  sectionStation: string;
  /** Counts beside the Notebook views; a missing one is left blank. */
  counts: Partial<Record<'shots' | 'stations' | 'photos' | 'notes' | 'cavers', number>>;
}

/** One row of the menu. */
export interface MenuRow {
  /** A `showPhoneTab` id, or `settings:<section id>`. */
  id: string;
  label: string;
  icon: MenuIcon;
  group?: 'Sketch' | 'Notebook' | 'Settings';
  /** Words at the right of the row. */
  detail?: string;
  /** A dot after the detail: the unsaved dot, or the instrument link (hollow, or green when connected). */
  dot?: 'unsaved' | 'link' | 'link-on';
  current: boolean;
  locked: boolean;
}

const SKETCH: { id: SketchView; label: string; icon: MenuIcon }[] = [
  { id: 'map', label: 'Map', icon: 'map' },
  { id: 'profile', label: 'Profile', icon: 'chart' },
  { id: 'section', label: 'Section', icon: 'square' },
];
const NOTEBOOK: { id: NotebookView; label: string; icon: MenuIcon; count: keyof MenuInput['counts'] }[] = [
  { id: 'notebook', label: 'Shots', icon: 'list', count: 'shots' },
  { id: 'stations', label: 'Stations', icon: 'table', count: 'stations' },
  { id: 'photos', label: 'Photos', icon: 'images', count: 'photos' },
  { id: 'notes', label: 'Notes', icon: 'mic', count: 'notes' },
  { id: 'cavers', label: 'Cavers', icon: 'users', count: 'cavers' },
];

/** The Settings section showing: the chosen one, or the first when none is chosen or it is gone. */
function sectionShown(i: MenuInput): string {
  return i.sections.some((s) => s.id === i.settings) ? i.settings : (i.sections[0]?.id ?? '');
}

/** The id of the row for where the phone is. */
function hereId(i: MenuInput): string {
  if (i.gated) return 'caves';
  if (i.tab === 'sketch') return i.sketch;
  if (i.tab === 'notebook') return i.notebook;
  if (i.tab === 'settings') return `settings:${sectionShown(i)}`;
  return i.tab;
}

/** The menu's rows, top to bottom. */
export function menuRows(i: MenuInput): MenuRow[] {
  const here = hereId(i);
  const row = (r: Omit<MenuRow, 'current' | 'locked'>, open = !i.gated): MenuRow => ({ ...r, current: r.id === here, locked: !open });
  const count = (n: number | undefined) => (n === undefined ? undefined : String(n));
  return [
    row({ id: 'caves', label: 'Caves', icon: 'folder', detail: i.caveName || undefined, dot: i.unsaved ? 'unsaved' : undefined }, true),
    row({ id: 'survey', label: 'Survey', icon: 'target', detail: i.linked ? i.device || 'connected' : 'no instrument', dot: i.linked ? 'link-on' : 'link' }),
    ...SKETCH.map((v) => row({ id: v.id, label: v.label, icon: v.icon, group: 'Sketch', detail: v.id === 'section' ? i.sectionStation || undefined : undefined })),
    ...NOTEBOOK.map((v) => row({ id: v.id, label: v.label, icon: v.icon, group: 'Notebook', detail: count(i.counts[v.count]) })),
    ...i.sections.map((s) => row({ id: `settings:${s.id}`, label: s.label, icon: 'gear', group: 'Settings' }, true)),
  ];
}

/** What the menu button says: the screen, and the view inside it where it has views. */
export function buttonText(i: MenuInput): { screen: string; view?: string; icon: MenuIcon } {
  const tab = i.gated ? 'caves' : i.tab;
  if (tab === 'caves') return { screen: 'Caves', icon: 'folder' };
  if (tab === 'survey') return { screen: 'Survey', icon: 'target' };
  if (tab === 'sketch') {
    const v = SKETCH.find((x) => x.id === i.sketch) ?? SKETCH[0];
    return { screen: 'Sketch', view: v.label, icon: v.icon };
  }
  if (tab === 'notebook') {
    const v = NOTEBOOK.find((x) => x.id === i.notebook) ?? NOTEBOOK[0];
    return { screen: 'Notebook', view: v.label, icon: v.icon };
  }
  const s = i.sections.find((x) => x.id === sectionShown(i));
  return s ? { screen: 'Settings', view: s.label, icon: 'gear' } : { screen: 'Settings', icon: 'gear' };
}

/** Where a row goes: the id for `showPhoneTab`, and for a Settings row the section to show. */
export function goTo(id: string): { show: string; section?: string } {
  return id.startsWith('settings:') ? { show: 'settings', section: id.slice('settings:'.length) } : { show: id };
}
```

- [ ] **Step 5: Run it to see it pass**

Run: `npm run test:screenmenu`
Expected: every line `ok`, exit 0.

- [ ] **Step 6: Commit**

```bash
git add apps/web/src/lib/screen-menu.ts apps/web/tests/screenmenu.check.ts apps/web/package.json
git commit -m "feat(web): the phone screen menu's model (rows, button text, where a row goes)

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>"
```

---

### Task 2: The menu component

**Goal:** `ScreenMenu.svelte` draws the button and the menu that drops from it, reading live state and calling `showPhoneTab`.

**Files:**
- Create: `apps/web/src/components/ScreenMenu.svelte`

**Acceptance Criteria:**
- [ ] `npx svelte-check --threshold error` reports 0 errors.
- [ ] The component takes one prop, `gated: boolean`, and is not yet mounted anywhere (Task 3 mounts it).

**Verify:** `npx svelte-check --threshold error 2>&1 | tail -1` → `... 0 ERRORS ...`

**Steps:**

- [ ] **Step 1: Write the component** — `apps/web/src/components/ScreenMenu.svelte`:

```svelte
<script lang="ts">
  // The phone's one menu (spec 2026-12-14-phone-screen-menu): a blue pill at the top left names where you are
  // ("Sketch › Profile") and carries the instrument link dot; tapping it drops a menu from under the top bar, over the
  // screen, listing Caves, Survey, the Sketch views, the Notebook views and every Settings section. A tap outside or a
  // pick closes it. Rows come from lib/screen-menu.ts; counts are read when it opens, not on every change.
  import { BookOpen, ChartLine, ChevronDown, Folder, Images, List, Map as MapIcon, Mic, Settings as Gear, SquareSplitVertical, Table2, Target, Users } from '@lucide/svelte';
  import { menuRows, buttonText, goTo, type MenuIcon, type MenuInput } from '../lib/screen-menu';
  import { phone, showPhoneTab } from '../lib/phone.svelte';
  import { settingsSectionsFor } from '../lib/settings-sections';
  import { cave, unsaved } from '../lib/cave.svelte';
  import { survey } from '../lib/survey.svelte';
  import { engine } from '../lib/engine';

  let { gated }: { gated: boolean } = $props();

  const ICONS: Record<MenuIcon, typeof BookOpen> = { folder: Folder, target: Target, map: MapIcon, chart: ChartLine, square: SquareSplitVertical, list: List, table: Table2, images: Images, mic: Mic, users: Users, gear: Gear };
  const sections = settingsSectionsFor('phone').map((s) => ({ id: s.id, label: s.label }));

  let open = $state(false);
  let counts = $state<MenuInput['counts']>({});
  let sectionStation = $state('');

  /** Reads the counts and the section station; done when the menu opens, so the screens pay nothing for it. */
  function readNow() {
    if (gated || !cave.hasCave) {
      counts = {};
      sectionStation = '';
      return;
    }
    const safe = <T,>(f: () => T): T | undefined => {
      try {
        return f();
      } catch {
        return undefined; // a count the engine cannot give is left blank
      }
    };
    counts = {
      shots: safe(() => (cave.trip ? engine.notebookPage(cave.trip)?.totals.shots : undefined)),
      stations: safe(() => engine.shelfSummary()?.stations),
      photos: safe(() => engine.photoList().length),
      notes: safe(() => engine.noteList().length),
      cavers: safe(() => engine.caverList().length),
    };
    sectionStation = (cave.station && safe(() => engine.scene(cave.adjusted).stations.find((s) => s.id === cave.station)?.label)) || '';
  }

  const input = $derived<MenuInput>({
    tab: phone.tab,
    sketch: phone.sketch,
    notebook: phone.notebook,
    settings: phone.settings,
    sections,
    gated,
    caveName: cave.hasCave ? cave.name || 'Untitled cave' : '',
    unsaved: cave.hasCave && unsaved(),
    linked: survey.status === 'connected',
    device: survey.device ?? '',
    sectionStation,
    counts,
  });
  const rows = $derived(menuRows(input));
  const label = $derived(buttonText(input));
  const linked = $derived(survey.status === 'connected');

  function toggle() {
    if (!open) readNow();
    open = !open;
  }
  function pick(id: string, locked: boolean) {
    if (locked) return;
    const to = goTo(id);
    if (to.section !== undefined) phone.settings = to.section;
    showPhoneTab(to.show);
    open = false;
  }
</script>

<button class="mbtn" aria-haspopup="menu" aria-expanded={open} aria-label="{label.screen}{label.view ? `, ${label.view}` : ''}: go to another screen" onclick={toggle}>
  {#if ICONS[label.icon]}{@const I = ICONS[label.icon]}<I size={18} />{/if}
  <span class="t">{label.screen}{#if label.view}<span class="sep"> › </span>{label.view}{/if}</span>
  <span class="link" class:on={linked} title={linked ? survey.device || 'Connected' : 'No instrument'}></span>
  <span class="chev" class:up={open}><ChevronDown size={18} /></span>
</button>

{#if open}
  <div class="veil" role="presentation" onclick={() => (open = false)}></div>
  <div class="menu" role="menu" aria-label="Screens">
    {#each rows as r, i (r.id)}
      {#if r.group && rows[i - 1]?.group !== r.group}<h5>{r.group}</h5>{/if}
      {@const I = ICONS[r.icon]}
      <button role="menuitemradio" aria-checked={r.current} class:cur={r.current} class:sub={!!r.group} disabled={r.locked} onclick={() => pick(r.id, r.locked)}>
        <I size={18} />
        <span class="l">{r.label}</span>
        {#if r.detail !== undefined || r.dot}
          <span class="x">{r.detail ?? ''}{#if r.dot === 'unsaved'}<span class="unsaved"></span>{:else if r.dot}<span class="link" class:on={r.dot === 'link-on'}></span>{/if}</span>
        {/if}
      </button>
    {/each}
  </div>
{/if}

<style>
  .mbtn { flex: none; display: inline-flex; align-items: center; gap: 6px; height: 34px; padding: 0 8px 0 11px; border: 0; border-radius: 999px; background: var(--accent); color: #fff; font: inherit; font-weight: 600; white-space: nowrap; cursor: pointer; touch-action: manipulation; }
  .sep { opacity: 0.7; font-weight: 400; }
  .chev { display: inline-flex; transition: transform 0.15s; }
  .chev.up { transform: rotate(180deg); }
  .link { width: 8px; height: 8px; border-radius: 50%; border: 1.5px solid currentColor; opacity: 0.6; flex: none; box-sizing: border-box; }
  .link.on { background: var(--ok, #2fb36d); border-color: var(--ok, #2fb36d); opacity: 1; }
  .unsaved { width: 7px; height: 7px; border-radius: 50%; background: var(--warn); flex: none; }
  /* the menu drops from under the top bar (46px), full width, over the screen */
  .veil { position: fixed; inset: 46px 0 0 0; z-index: 60; background: rgb(0 0 0 / 0.45); }
  .menu { position: fixed; z-index: 61; top: 46px; left: 0; right: 0; max-height: calc(100dvh - 46px - 40px); overflow-y: auto; padding: 6px; background: var(--panel); border-bottom: 1px solid var(--line); border-radius: 0 0 16px 16px; box-shadow: 0 12px 30px rgb(0 0 0 / 0.45); animation: drop 0.16s ease-out; }
  @keyframes drop { from { transform: translateY(-12px); opacity: 0; } to { transform: none; opacity: 1; } }
  .menu h5 { margin: 8px 10px 2px; font-size: 11px; font-weight: 500; text-transform: uppercase; letter-spacing: 0.06em; color: var(--muted); }
  .menu button { width: 100%; min-height: var(--p-hit, 44px); padding: 0 10px; display: flex; align-items: center; gap: 10px; border: 0; border-radius: 8px; background: none; color: var(--text); font: inherit; text-align: left; cursor: pointer; touch-action: manipulation; }
  .menu button.sub { padding-left: 30px; }
  .menu button.cur { background: var(--accent-bg); }
  .menu button:disabled { opacity: 0.4; cursor: default; }
  .menu .l { flex: none; }
  .menu .x { margin-left: auto; min-width: 0; display: inline-flex; align-items: center; gap: 5px; overflow: hidden; white-space: nowrap; text-overflow: ellipsis; color: var(--muted); font-size: 12px; }
</style>
```

If `ChartLine` or `SquareSplitVertical` is not exported by the installed `@lucide/svelte` (svelte-check says so), use `ChartSpline` / `Square` instead.

- [ ] **Step 2: Type-check**

Run: `npx svelte-check --threshold error 2>&1 | tail -1`
Expected: `0 ERRORS`.

- [ ] **Step 3: Commit**

```bash
git add apps/web/src/components/ScreenMenu.svelte
git commit -m "feat(web): ScreenMenu, the phone's one menu button and the menu it drops

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>"
```

---

### Task 3: The top bar

**Goal:** `PhoneShell`'s row of five pills becomes one top bar: `ScreenMenu`, the cave name (opens Caves), the avatar.

**Files:**
- Modify: `apps/web/src/components/PhoneShell.svelte` (the `.tabs` markup at lines ~95–114, its comment at lines 1–6, the styles at ~148–170)

**Acceptance Criteria:**
- [ ] No `role="tablist"` remains in `PhoneShell.svelte`.
- [ ] At 375 × 812 with Pitfall Cave open, the top bar shows the button "Survey", "Pitfall Cave" with its unsaved dot when unsaved, and the avatar; tapping the cave name shows the Caves screen.
- [ ] With no cave open (gate), the button reads "Caves" and only Caves and the Settings rows are tappable.
- [ ] `npx svelte-check --threshold error` reports 0 errors.

**Verify:** `npx svelte-check --threshold error 2>&1 | tail -1` → `0 ERRORS`; then the by-hand items above in the dev server (`npm run dev`, browser at 375 × 812).

**Steps:**

- [ ] **Step 1: Replace the tab row** — in `PhoneShell.svelte` replace the whole `<div class="tabs" role="tablist" ...> ... </div>` block (it ends after `<div class="me"><UserMenu /></div>`) with:

```svelte
  <!-- one top bar: the menu of screens and views, the open cave (tap for Caves), you -->
  <div class="top">
    <ScreenMenu gated={!!gate} />
    <button class="cave" aria-label="Caves: {caveLabel}{dirty ? ', unsaved changes' : ''}" onclick={() => showPhoneTab('caves')}>
      <span class="cname">{caveLabel}</span>{#if dirty && cave.hasCave}<span class="unsaved" title="Unsaved changes"></span>{/if}
    </button>
    <!-- you: the same avatar and sync ring as the desktop's top-right icon, opening your account and feedback. Never
         locked by a gate, so a new user can always sign in to reach their caves on the server. -->
    <div class="me"><UserMenu /></div>
  </div>
```

- [ ] **Step 2: Script changes** — add `import ScreenMenu from './ScreenMenu.svelte';` with the other component imports. Remove `import { Settings as SettingsIcon } from '@lucide/svelte';`, the `LABELS` constant, `linked`, and the `row` state with its "keep the chosen pill in view" `$effect` (they served the pills). Change the import from `lib/phone.svelte` to `import { phone, showPhoneTab, type PhoneTab } from '../lib/phone.svelte';` (drop `PHONE_TABS`) and drop the `survey` import if nothing else uses it.

- [ ] **Step 3: Styles** — replace the rules for `.tabs`, `.tabs::-webkit-scrollbar`, `.tab`, `.tab:disabled`, `.pill`, `.tab.settings .pill`, `.tab[aria-selected='true'] .pill`, `.tab.caves`, `.tab.caves .pill`, `.cname`, `.link`, `.link.on` with:

```css
  /* one top bar: 44px hit areas; the menu button keeps its whole text and the cave name is what shortens */
  .top { display: flex; align-items: center; gap: 8px; flex: none; min-height: var(--p-hit); padding: env(safe-area-inset-top) 6px 0; background: var(--panel); border-bottom: 1px solid var(--line); }
  .cave { flex: 1; min-width: 0; display: flex; align-items: center; gap: 5px; min-height: var(--p-hit); padding: 0 4px; border: 0; background: none; color: var(--muted); font: inherit; font-weight: 500; cursor: pointer; touch-action: manipulation; }
  .cname { min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
```

Keep `.unsaved`, `.me` (drop its `margin-left: auto`; `.cave` now fills the gap) and everything from `.panes` down. Update the file's top comment to: "one top bar (the screen menu, the open cave's name, you) and one screen below it."

- [ ] **Step 4: Type-check and look** — `npx svelte-check --threshold error 2>&1 | tail -1` → `0 ERRORS`. Run `npm run dev`, open http://localhost:5173 at 375 × 812, check the acceptance items.

- [ ] **Step 5: Commit**

```bash
git add apps/web/src/components/PhoneShell.svelte
git commit -m "feat(web): the phone's top bar is the screen menu, the cave name and you

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>"
```

---

### Task 4: Screens drop their own switches

**Goal:** Sketch, Notebook and Settings lose their view/section switches; the Notebook's phone header becomes one row.

**Files:**
- Modify: `apps/web/src/components/PhoneSketch.svelte` (the `.seg` block in `.bar`, lines ~58–62; `.seg` styles lines ~86–89; top comment)
- Modify: `apps/web/src/components/PhoneNotebook.svelte` (the `lead` snippet, lines ~27–35, and `{lead}` on `<P>`)
- Modify: `apps/web/src/panels/NotebookPanel.svelte` (the compact `.chead` block, lines ~334–352)
- Modify: `apps/web/src/components/PhoneSettings.svelte` (the `.bar` block and its styles)

**Acceptance Criteria:**
- [ ] `grep -c 'role="tablist"' apps/web/src/components/PhoneSketch.svelte apps/web/src/components/PhoneNotebook.svelte apps/web/src/components/PhoneSettings.svelte` → each `0`.
- [ ] Sketch's bar shows Photo, Note, undo, redo; switching Map → Profile → Map from the menu keeps the Map's camera.
- [ ] The Notebook's phone header is one row (undo, redo, trip, New trip, More) and the summary line, and the trip shows its whole name at 375 pt ("1. ENTRANCE SERIES").
- [ ] Settings shows the section the menu picked, with no section buttons.
- [ ] The `:global(.seg)` rules in `PhoneNotebook.svelte` stay (other components use `class="seg"`).
- [ ] `npx svelte-check --threshold error` 0 errors; `npm test` exits 0.

**Verify:** `npx svelte-check --threshold error 2>&1 | tail -1 && npm test >/dev/null && echo tests-ok` → `0 ERRORS` and `tests-ok`.

**Steps:**

- [ ] **Step 1: Sketch** — in `PhoneSketch.svelte` delete:

```svelte
    <div class="seg" role="tablist" aria-label="View">
      {#each VIEWS as v (v.id)}
        <button role="tab" aria-selected={current.id === v.id} class:on={current.id === v.id} onclick={() => showPhoneTab(v.id)}>{v.title}</button>
      {/each}
    </div>
```

and the four `.seg` style rules. Keep `VIEWS` (it still mounts the panels and names the undo scope). Give `.undo` `margin-left: auto` so undo/redo sit at the right. Remove `showPhoneTab` from the import if unused. Comment: "behind the screen menu's Sketch rows, under ONE bar: [tools] [undo redo]".

- [ ] **Step 2: Notebook views** — in `PhoneNotebook.svelte` delete the `{#snippet lead()} ... {/snippet}` block and change `<P compact {lead} />` to `<P compact />`. Remove the now-unused icon imports and `showPhoneTab` from the imports. Keep the `:global(.seg)` style rules. Comment: "The menu at the top picks which one shows (phone.notebook)."

- [ ] **Step 3: Notebook header, one row** — in `NotebookPanel.svelte` replace the compact header:

```svelte
    <div class="chead">
      <div class="r1">
        {@render lead?.()}
        <button class="moreb" ...>More...</button>
      </div>
      <!-- the trip gets a row of its own ... -->
      <div class="r2">
        <PanelUndo scope="notebook" label="in the notebook" />
        <select value={cave.trip} aria-label="Trip" ...>...</select>
        <button class="sq" ...><Plus size={18} /></button>
      </div>
      {#if message} ... {/if}
    </div>
```

with:

```svelte
    <div class="chead">
      <div class="r2">
        {@render lead?.()}
        <PanelUndo scope="notebook" label="in the notebook" />
        <select value={cave.trip} aria-label="Trip" onchange={(e) => (cave.trip = e.currentTarget.value)}>
          {#each trips as t}<option value={t.id}>{tripLabel(t)}</option>{/each}
        </select>
        <button class="sq" title="Start a new trip (a new page)" aria-label="New trip" onclick={newTrip}><Plus size={18} /></button>
        <button class="moreb" aria-haspopup="dialog" disabled={!page} onclick={() => (sheet = { kind: 'more' })}>More{#if page && !page.date}<span class="dot" aria-label="no date"></span>{/if}</button>
      </div>
      {#if message}
        <span class="msg" role="alert">{message}</span>
      {:else if page}
        <span class="sum" role="status"><b>{formatLength(page.totals.length, units, 1)}</b> · {page.totals.shots} shots · {page.totals.splays} splays{#if page.totals.warnings}<span class="warn"> · {page.totals.warnings} to check</span>{/if}</span>
      {/if}
    </div>
```

and delete the now-unused `.r1 .moreb { margin-left: auto; }` rule. (`lead` stays an optional prop; nothing passes it now.) At 375 pt: 2 × 40 (undo/redo) + 40 (+) + ~60 (More) + gaps leaves ~180 pt for the trip — check the whole name shows; if not, drop the `+` button's border to `.sq.bare`-style.

- [ ] **Step 4: Settings** — in `PhoneSettings.svelte` delete the `<div class="bar" role="tablist" ...> ... </div>` block, the `cols` constant and the `.bar` / `.bar button` / `.bar button.on` styles; keep `current` / `shown` (the menu sets `phone.settings`). Update the comment: "The screen menu lists every section; this shows the one picked."

- [ ] **Step 5: Check** — `npx svelte-check --threshold error 2>&1 | tail -1` → `0 ERRORS`; `npm test >/dev/null && echo tests-ok`.

- [ ] **Step 6: Commit**

```bash
git add apps/web/src/components/PhoneSketch.svelte apps/web/src/components/PhoneNotebook.svelte apps/web/src/panels/NotebookPanel.svelte apps/web/src/components/PhoneSettings.svelte
git commit -m "feat(web): phone screens drop their own view switches; the menu picks the view

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>"
```

---

### Task 5: Words

**Goal:** Docs and comments describe the menu instead of tabs.

**Files:**
- Modify: `apps/web/src/lib/phone.svelte.ts` (top comment, lines 1–4)
- Modify: `docs/DESIGN.md` (the phone layout paragraph, line ~767)
- Modify: `apps/web/src/handbook/pages/survey.md`, `apps/web/src/handbook/pages/cavway-x1.md` (each "Survey tab" / "Sketch tab" / "Notebook tab" on the phone)

**Acceptance Criteria:**
- [ ] `grep -n "Survey tab\|Sketch tab\|Notebook tab" apps/web/src/handbook/pages/survey.md apps/web/src/handbook/pages/cavway-x1.md` prints nothing, unless a hit is about the desktop ribbon's Survey tab (leave those).
- [ ] `npm run test:handbook` exits 0.
- [ ] `python3 tools/make_code_index.py --check` (from the repo root) exits 0.

**Verify:** `npm run test:handbook && cd ../.. && python3 tools/make_code_index.py --check && echo ok` → `ok`.

**Steps:**

- [ ] **Step 1: `phone.svelte.ts` comment** — replace lines 1–4 with:

```ts
// The phone layout: on a screen the size of a phone, CaveCAD shows one screen at a time under one top bar: the screen
// menu (components/ScreenMenu.svelte, rows from lib/screen-menu.ts) lists Caves, Survey, the Sketch views (Map, Profile,
// Section), the Notebook views (Shots, Stations, Photos, Notes, Cavers) and every Settings section. Which screen (and
// which view inside it) is showing is kept on this device.
```

- [ ] **Step 2: `docs/DESIGN.md`** — in the paragraph starting "Replaces the phone layout's bottom row", replace the sentences from "On a phone (`phone.on`) CaveCAD shows one row of pill tabs" through "behind another." with: "On a phone (`phone.on`) CaveCAD shows one top bar: the **screen menu** (a blue pill reading *screen › view*, carrying the instrument link dot), the open cave's name with its unsaved dot (tap for Caves), and you. The menu drops from the pill and lists Caves, Survey, the Sketch views (Map, Profile, Section), the Notebook views (Shots, Stations, Photos, Notes, Cavers) and every Settings section, with counts and status beside them (spec `docs/superpowers/specs/2026-12-14-phone-screen-menu-design.md`). Sketch keeps one undo/redo pair for the view showing." Keep the rest of the paragraph.

- [ ] **Step 3: Handbook** — open each page; where it tells a phone user to open a tab ("the Survey tab", "the Sketch tab"), say "Survey in the menu at the top left" / "Sketch › Map in the menu". Leave desktop ribbon tabs alone.

- [ ] **Step 4: Index and handbook checks** — `npm run test:handbook`; from the repo root `python3 tools/make_code_index.py` then `--check`.

- [ ] **Step 5: Commit**

```bash
git add apps/web/src/lib/phone.svelte.ts docs/DESIGN.md apps/web/src/handbook/pages/survey.md apps/web/src/handbook/pages/cavway-x1.md docs/CODE-INDEX.md
git commit -m "docs: the phone's screen menu in DESIGN, the handbook and comments

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>"
```

---

### Task 6: By hand at phone size

**Goal:** Walk the menu at 375 × 812 on Pitfall Cave and Plumbline Pit and fix what does not match the spec.

**Files:**
- Modify: only files from Tasks 1–5, if a fix is needed.

**Acceptance Criteria:**
- [ ] Every menu row goes where it says; the button text and the highlighted row follow.
- [ ] "Settings › Connection" shows whole; the cave name beside it ends in "…".
- [ ] With `npm run harness` and the simulator connected, the dot on the button and the Survey row turn green and the Survey row names the device.
- [ ] Tapping outside the menu closes it; the menu never covers the top bar.
- [ ] With no cave open, the rows other than Caves and Settings are greyed and do nothing.
- [ ] Plumbline Pit: the Section row shows the picked station's label.
- [ ] Full checks pass: `npx svelte-check --threshold error` 0 errors, `npm test` exit 0, `python3 tools/make_code_index.py --check` exit 0.

**Verify:** `npx svelte-check --threshold error 2>&1 | tail -1 && npm test >/dev/null && echo tests-ok` → `0 ERRORS`, `tests-ok`; plus the by-hand list.

**Steps:**

- [ ] **Step 1:** `npm run dev`; open http://localhost:5173 at 375 × 812 (mobile emulation); open Pitfall Cave; go through each acceptance item.
- [ ] **Step 2:** For each mismatch, fix in the file that owns it and re-check.
- [ ] **Step 3:** Run the full checks.
- [ ] **Step 4: Commit any fixes**

```bash
git add <the files fixed>
git commit -m "fix(web): screen menu walk-through fixes

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>"
```
