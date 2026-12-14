# Ribbon on the Registry Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers-extended-cc:subagent-driven-development (recommended) or superpowers-extended-cc:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** The desktop ribbon draws every picked station, leg, splay and drawn object (one or many, in any mix) from the property registry, in one layout: What, the registry groups, Actions, Command.

**Architecture:** Three new ribbon components replace the hand-drawn tabs: `RegistryGroup` (one registry group, every control kind, button looks, live slider preview), `PickWhat` (what is picked) and `PickActions` (the actions that apply). Which groups, actions and title a pick gets is decided by an engine-free module (`lib/ribbon-groups.ts`) so it can be tested in Node. `Ribbon.svelte` builds one `pickGroups` list from the subjects; `SelectionTools` and `PicksTab` are deleted. `StationTab`/`ShotTab` stay for the phone.

**Tech Stack:** Svelte 5 (runes), TypeScript, Node `--experimental-strip-types` check scripts, the cave engine through `lib/engine.ts`.

**Spec:** `docs/superpowers/specs/2026-12-13-ribbon-registry-design.md`. **Mockup:** `docs/prototypes/ribbon-registry-mockup.html`.

**User decisions (already made):**
- "A, one layout": one tab for one or many picked things (What, registry groups, Actions, Command).
- Station notes: "Keep the list" (which-shot list beside Note when one station with 2+ notes is picked).
- Switches: "Buttons" (B / I / U, L C R, Benchmark keep a button look).
- Sliders: "Keep live redraw" (preview while dragging, one undo step on release, several lines too).
- Line actions: "Actions group, right" (before Command).
- Branch: stay on the checked-out branch (`feat/clip-lidar`); do not create or switch branches.

**Ground rules for every task** (from `CLAUDE.md`):
- Work in `apps/web`. Before each commit run `npx svelte-check` (0 errors) and the task's check script.
- Ribbon content fits `--ribbon-body` (two short rows); the ribbon never changes height.
- Lengths only through `LengthField` / `formatLength`; never a bare number input for a distance.
- Every edit is one undo step (`engine.editGroup`) in its panel's history.

---

## File map

| File | Status | Job |
|---|---|---|
| `apps/web/src/lib/properties.ts` | modify | `Prop` gains `look`, `face`, `preview`; `pressState()` |
| `apps/web/src/lib/note-prop.ts` | modify | `stationNoteChoices()` |
| `apps/web/src/lib/property-defs.ts` | modify | button looks; linetype list includes the caver's patterns; area kind includes My fill; `draw.fill`; density/angle for My fill; `preview` on style sliders |
| `apps/web/src/lib/ribbon-groups.ts` | create | engine-free: `PickFacts`, `actionsFor`, `tabTitle`, `whatName` |
| `apps/web/src/lib/pick-facts.ts` | create | subjects → `PickFacts` (browser-only helpers) |
| `apps/web/src/lib/live-style.ts` | create | engine-free `pickStyle()` |
| `apps/web/src/lib/line-style.svelte.ts` | modify | `liveStyle` becomes a map; `setLive`, `clearLive` |
| `apps/web/src/components/RegistryGroup.svelte` | create | one registry group, all controls |
| `apps/web/src/components/PickWhat.svelte` | create | the What group |
| `apps/web/src/components/PickActions.svelte` | create | the Actions group |
| `apps/web/src/components/Ribbon.svelte` | modify | one `pickGroups` from subjects |
| `apps/web/src/components/PhotoTab.svelte`, `VoiceNoteTab.svelte`, `MeasureTab.svelte` | modify | `PicksTab` → `RegistryGroup` |
| `apps/web/src/components/SelectionTools.svelte`, `PicksTab.svelte` | delete | replaced |
| `apps/web/src/panels/ProfilePanel.svelte`, `SectionPanel.svelte`, `components/Viewport3D.svelte` | modify | redraw on `liveStyle.v` |
| `apps/web/tests/ribbon-groups.check.ts` | create | tests |
| `apps/web/package.json` | modify | `test:ribbongroups` script, in `test` |
| `CLAUDE.md`, `lib/station-swap.ts` (comment) | modify | docs |

---

### Task 1: Engine-free pick logic and its tests

**Goal:** `lib/ribbon-groups.ts`, `pressState()` and `stationNoteChoices()` exist and are proven by `tests/ribbon-groups.check.ts`.

**Files:**
- Create: `apps/web/src/lib/ribbon-groups.ts`
- Modify: `apps/web/src/lib/properties.ts` (the `Prop` interface, end of file)
- Modify: `apps/web/src/lib/note-prop.ts` (end of file)
- Create: `apps/web/tests/ribbon-groups.check.ts`
- Modify: `apps/web/package.json` (scripts)

**Acceptance Criteria:**
- [ ] `npm run test:ribbongroups` prints `ribbon groups: ok` and exits 0.
- [ ] `npm run test:properties` still passes.
- [ ] `npm test` runs `test:ribbongroups` (it is in the `test` chain).

**Verify:** `cd apps/web && npm run test:ribbongroups && npm run test:properties` → `ribbon groups: ok`, no `FAIL:` lines.

**Steps:**

- [ ] **Step 1: Write the failing test** `apps/web/tests/ribbon-groups.check.ts`:

```ts
// What a picked selection's ribbon tab holds (spec 2026-12-13-ribbon-registry): its title, the What group's name, and
// which actions apply. Engine-free, so it runs in Node.
import { actionsFor, tabTitle, whatName, type DrawnFacts, type PickFacts } from '../src/lib/ribbon-groups.ts';
import { pressState } from '../src/lib/properties.ts';
import { stationNoteChoices } from '../src/lib/note-prop.ts';

let bad = false;
const ok = (c: boolean, m: string) => {
  if (!c) {
    bad = true;
    console.error('FAIL:', m);
  }
};
const none: PickFacts = { stations: 0, legs: 0, splays: 0, drawn: [], others: 0 };
const line = (o: Partial<DrawnFacts> = {}): DrawnFacts => ({ kind: 'wall', label: 'Wall', symbol: false, fill: false, customFill: false, leader: false, map: true, pattern: true, ...o });
const leader = line({ kind: 'callout', label: 'Leader', symbol: true, leader: true, pattern: false });
const area = line({ kind: 'fill-sand', label: 'Sand', fill: true });

// titles
ok(tabTitle({ ...none, stations: 1 }) === 'Station', 'one station: Station');
ok(tabTitle({ ...none, legs: 1 }) === 'Survey leg', 'one leg: Survey leg');
ok(tabTitle({ ...none, splays: 1 }) === 'Splay', 'one splay: Splay');
ok(tabTitle({ ...none, drawn: [line()] }) === 'Edit Wall', 'one wall: Edit Wall');
ok(tabTitle({ ...none, drawn: [line(), line()] }) === 'Edit Wall (2)', 'two walls: Edit Wall (2)');
ok(tabTitle({ ...none, drawn: [line(), area] }) === 'Selection (2)', 'a wall and an area: Selection (2)');
ok(tabTitle({ ...none, stations: 2 }) === 'Selection (2)', 'two stations: Selection (2)');
ok(tabTitle({ ...none, stations: 1, drawn: [line()] }) === 'Selection (2)', 'a station and a line: Selection (2)');

// the What group's name
ok(whatName({ ...none, stations: 1 }) === 'Station', 'What: one station');
ok(whatName({ ...none, legs: 1 }) === 'Survey leg', 'What: one leg');
ok(whatName({ ...none, drawn: [line()] }) === 'Wall', 'What: one wall says its kind');
ok(whatName({ ...none, stations: 3 }) === 'Selection', 'What: several');

// actions
const ids = (f: PickFacts) => actionsFor(f).join(',');
ok(ids({ ...none, stations: 1 }) === 'section,undo-stations,done', 'one station: Section, Undo, Done');
ok(ids({ ...none, stations: 2 }) === 'undo-stations,done', 'two stations: no Section');
ok(ids({ ...none, legs: 1 }) === 'undo-stations,done', 'one leg: Undo, Done');
ok(ids({ ...none, drawn: [line()] }) === 'refit,station-swap,edit-pattern,reset-style,done', 'one map wall');
ok(ids({ ...none, drawn: [line({ map: false })] }) === 'refit,edit-pattern,reset-style,done', 'a profile wall: no Station swap');
ok(ids({ ...none, drawn: [line(), line()] }) === 'station-swap,join,reset-style,done', 'two walls: Join, no refit or pattern');
ok(ids({ ...none, drawn: [line(), area] }) === 'station-swap,reset-style,done', 'a wall and an area: no Join');
ok(ids({ ...none, drawn: [leader] }) === 'station-swap,reset-style,add-arrow,remove-arrow,done', 'one leader: arrows');
ok(ids({ ...none, drawn: [line({ customFill: true, fill: true, pattern: true })] }) === 'refit,station-swap,edit-pattern,done', 'My fill: no Reset style');
ok(ids({ ...none, stations: 1, drawn: [line()] }) === 'undo-stations,station-swap,reset-style,done', 'a station and a wall');

// a switch drawn as a button
ok(pressState({ value: true, various: false }) === 'on', 'on');
ok(pressState({ value: false, various: false }) === 'off', 'off');
ok(pressState({ value: null, various: false }) === 'off', 'unset is off');
ok(pressState({ value: null, various: true }) === 'mixed', 'various is mixed');

// the which-shot list beside a station's Note
const st = (notes: { source: string; on?: string; text: string }[]) => ({ type: 'station', data: { notes } });
ok(stationNoteChoices([st([{ source: 'a', on: 'shot A1 -> A2', text: 'x' }])]).length === 0, 'one note: no list');
ok(stationNoteChoices([st([{ source: 'a', on: 'shot A1 -> A2', text: 'x' }, { source: 'b', on: 'shot A3 -> A2', text: '' }])]).map((c) => c.on).join('|') === 'shot A1 -> A2|shot A3 -> A2', 'two notes: both listed, in order');
ok(stationNoteChoices([st([{ source: 'a', text: 'x' }, { source: 'b', text: '' }]), st([])]).length === 0, 'two stations: no list');
ok(stationNoteChoices([{ type: 'shot', data: { note: 'x' } }]).length === 0, 'a shot: no list');

if (bad) process.exit(1);
console.log('ribbon groups: ok');
```

- [ ] **Step 2: Add the script and run it to see it fail.** In `apps/web/package.json` add next to `"test:properties"`:

```json
    "test:ribbongroups": "node --experimental-strip-types tests/ribbon-groups.check.ts",
```

and append ` && npm run test:ribbongroups` to the end of the `"test"` chain (after `npm run test:clipwalls`).

Run: `cd apps/web && npm run test:ribbongroups`
Expected: FAIL (cannot find module `../src/lib/ribbon-groups.ts`).

- [ ] **Step 3: Create `apps/web/src/lib/ribbon-groups.ts`:**

```ts
// What the desktop ribbon's tab for picked things holds (spec 2026-12-13-ribbon-registry): every picked station, leg,
// splay and drawn object, one or many in any mix, gets one layout: a What group, the registry groups they share, an
// Actions group, and Command when lines are among them. This file decides the title, the What group's name and which
// actions apply, from plain facts about the pick. It needs no engine, so `tests/ribbon-groups.check.ts` can run it.

/** One picked drawn object, as far as the tab cares. */
export interface DrawnFacts {
  /** Its draw kind (`wall`, `callout`, `fill-custom` ...). */
  kind: string;
  /** What a person calls that kind (`Wall`, `Leader`). */
  label: string;
  /** A symbol, a text or a leader (anything stamped, with no line pattern of its own). */
  symbol: boolean;
  /** An area. */
  fill: boolean;
  /** An area filled with one of the caver's own fills. */
  customFill: boolean;
  /** A leader (callout). */
  leader: boolean;
  /** Drawn on the Map (Station swap works only there). */
  map: boolean;
  /** Edit pattern… / Make a pattern… has something to open for it. */
  pattern: boolean;
}

/** What is picked: counts of survey things and the drawn objects, and anything else (photos, voice notes ...). */
export interface PickFacts {
  stations: number;
  legs: number;
  splays: number;
  drawn: DrawnFacts[];
  others: number;
}

/** An action the Actions group can show. */
export type ActionId = 'section' | 'undo-stations' | 'refit' | 'station-swap' | 'join' | 'edit-pattern' | 'reset-style' | 'add-arrow' | 'remove-arrow' | 'done';

const total = (f: PickFacts): number => f.stations + f.legs + f.splays + f.drawn.length + f.others;

/** The contextual tab's name: the kind for one thing (`Station`, `Edit Wall`), `Edit Wall (2)` for several alike lines, else `Selection (n)`. */
export function tabTitle(f: PickFacts): string {
  const n = total(f);
  if (n === 1) {
    if (f.stations) return 'Station';
    if (f.legs) return 'Survey leg';
    if (f.splays) return 'Splay';
    if (f.drawn.length) return `Edit ${f.drawn[0].label}`;
  }
  if (n > 1 && f.drawn.length === n && f.drawn.every((d) => d.kind === f.drawn[0].kind)) return `Edit ${f.drawn[0].label} (${n})`;
  return `Selection (${n})`;
}

/** The first group's name: the kind for one thing, `Selection` for several. */
export function whatName(f: PickFacts): string {
  if (total(f) !== 1) return 'Selection';
  if (f.stations) return 'Station';
  if (f.legs) return 'Survey leg';
  if (f.splays) return 'Splay';
  return f.drawn[0]?.label ?? 'Selection';
}

/** The actions that apply to the pick, in the order the Actions group shows them. */
export function actionsFor(f: PickFacts): ActionId[] {
  const one = total(f) === 1;
  const d = f.drawn;
  const out: ActionId[] = [];
  if (one && f.stations === 1) out.push('section');
  if (f.stations + f.legs + f.splays > 0) out.push('undo-stations');
  if (one && d.length === 1 && !d[0].symbol) out.push('refit');
  if (d.some((x) => x.map)) out.push('station-swap');
  if (d.length > 1 && d.every((x) => !x.symbol && !x.fill)) out.push('join');
  if (one && d.length === 1 && !d[0].symbol && d[0].pattern) out.push('edit-pattern');
  if (d.some((x) => !x.customFill)) out.push('reset-style');
  if (one && d.length === 1 && d[0].leader) out.push('add-arrow', 'remove-arrow');
  out.push('done');
  return out;
}
```

- [ ] **Step 4: Add `look`, `face`, `preview` and `pressState` to `apps/web/src/lib/properties.ts`.** In `interface Prop`, after `options?: () => [string, string][];` add:

```ts
  /** How the desktop ribbon draws it: `button` (a toggle as a button, pressed when on), `segmented` (a select as a
   * row of small buttons, one per choice). Plain controls when unset. */
  look?: 'button' | 'segmented';
  /** A button's face: an icon the ribbon knows (`landmark`, `flip`) drawn big with the label, or a few letters (`B`) drawn small. */
  face?: string;
  /** While a slider is dragged, the drawn line's style text with `v` applied (the views redraw it at once), or null. */
  preview?(s: S, v: Value): string | null;
```

At the end of the file add:

```ts
/** How a switch drawn as a button shows: pressed, not pressed, or half-pressed when the picked things differ. */
export function pressState(sv: { value: Value; various: boolean }): 'on' | 'off' | 'mixed' {
  return sv.various ? 'mixed' : sv.value === true ? 'on' : 'off';
}
```

- [ ] **Step 5: Add `stationNoteChoices` to `apps/web/src/lib/note-prop.ts`.** Change the `station` line in `interface NoteData` to carry `on` (the StationDetail already has it):

```ts
  station?: { id: string; notes: { source: string; on?: string; text: string }[]; team_note: string };
```

and append at the end of the file:

```ts
/** The notes of ONE picked station written on two or more shots, for the ribbon's which-shot list beside the Note
 * (spec 2026-12-13, decision 2). Empty for anything else: then the Note edits each one's first note. */
export function stationNoteChoices(subjects: { type: string; data: unknown }[]): { source: string; on: string; text: string }[] {
  if (subjects.length !== 1 || subjects[0].type !== 'station') return [];
  const notes = (subjects[0].data as { notes?: { source: string; on?: string; text: string }[] }).notes ?? [];
  return notes.length > 1 ? notes.map((n) => ({ source: n.source, on: n.on ?? '', text: n.text })) : [];
}
```

- [ ] **Step 6: Run the tests.**

Run: `cd apps/web && npm run test:ribbongroups && npm run test:properties && npx svelte-check`
Expected: `ribbon groups: ok`; properties passes; svelte-check 0 errors.

- [ ] **Step 7: Commit**

```bash
git add apps/web/src/lib/ribbon-groups.ts apps/web/src/lib/properties.ts apps/web/src/lib/note-prop.ts apps/web/tests/ribbon-groups.check.ts apps/web/package.json
git commit -m "feat(web): ribbon-groups decides a pick's title, What group and actions; Prop looks and station note choices"
```

---

### Task 2: Registry gains button looks, the caver's patterns and My fill

**Goal:** Every setting the hand-drawn tabs had is in the registry with the look decided: B/I/U and Benchmark as buttons, alignment as segmented, the caver's line patterns in Linetype, My fill and which fill for areas, density/angle for My fill, `preview` on style sliders.

**Files:**
- Modify: `apps/web/src/lib/property-defs.ts` (`styleSelect`/`styleRange`/`styleFlag` helpers near line 142, `DRAWN_PROPERTIES` near line 177, `station.benchmark` near line 333)

**Acceptance Criteria:**
- [ ] `text.bold`, `text.italic`, `text.underline` have `look: 'button'` and faces `B`, `I`, `U`; `text.align` has `look: 'segmented'`; `station.benchmark` has `look: 'button'`, `face: 'landmark'`; `draw.flip` has `face: 'flip'`.
- [ ] `draw.linetype` options list `LINETYPE_LABELS` then every `engine.patternLibrary().lines` entry as `[PATTERN_PREFIX + name, name]`.
- [ ] `draw.area` applies to every area including `fill-custom` and lists `['fill-custom', 'My fill']` last; new `draw.fill` (group Line, select) applies only to `fill-custom` and lists `engine.patternLibrary().fills`.
- [ ] `draw.density` and `draw.angle` apply to `fill-custom` areas too.
- [ ] Every `styleRange` prop has `preview` returning the style text with the new value.
- [ ] `npx svelte-check` 0 errors; `npm run test:properties` passes.

**Verify:** `cd apps/web && npx svelte-check && npm run test:properties` → 0 errors, no `FAIL:`.

**Steps:**

- [ ] **Step 1: Give `styleRange` a preview.** Replace the `styleRange` helper with:

```ts
const styleRange = (id: string, label: string, group: Prop['group'], field: 'scale' | 'density' | 'size' | 'angle', min: number, max: number, step: number, applies: (s: Subject) => boolean, format: (v: number) => string = times): Prop => ({
  id,
  label,
  group,
  control: 'range',
  min,
  max,
  step,
  format,
  applies,
  read: (s) => styleOf(s)[field],
  write: (s, v) => setStyle(s, { [field]: Number(v) }),
  // the views draw the line with this while the slider is dragged (lib/line-style.svelte.ts `setLive`)
  preview: (s, v) => styleText({ ...styleOf(s), [field]: Number(v) }),
});
```

- [ ] **Step 2: Add the area and fill helpers** above `export const DRAWN_PROPERTIES`:

```ts
/** Any area, including one filled with the caver's own fill. */
const isAnyArea = (s: Subject): boolean => isDrawn(s) && isFillKind(kindOf(s));
/** The caver's saved patterns (line patterns or fills) as choices, after the built-in ones. */
const patternChoices = (kind: 'lines' | 'fills'): [string, string][] => {
  try {
    return engine.patternLibrary()[kind].map((p) => [PATTERN_PREFIX + p.name, p.name] as [string, string]);
  } catch {
    return [];
  }
};
```

Add `PATTERN_PREFIX` to the existing import from `./line-style.svelte` if it is not imported yet.

- [ ] **Step 3: Edit `DRAWN_PROPERTIES`.**

Replace the `draw.area` entry's `options` and `applies` so My fill is a choice and the prop applies to every area:

```ts
    options: () => [...typeOptions(true)(), ['fill-custom', 'My fill']],
    applies: isAnyArea,
```

Replace the linetype line with:

```ts
  { ...styleSelect('draw.linetype', 'Linetype', 'Line', 'lt', LINETYPE_LABELS, hasPattern), options: () => [...LINETYPE_LABELS, ...patternChoices('lines')] },
  {
    id: 'draw.fill',
    label: 'Fill',
    group: 'Line',
    control: 'select',
    options: () => patternChoices('fills'),
    applies: (s) => isDrawn(s) && kindOf(s) === 'fill-custom',
    read: (s) => styleOf(s).lt,
    write: (s, v) => setStyle(s, { lt: String(v ?? '') }),
  },
```

Change the density and angle lines to apply to every area:

```ts
  styleRange('draw.density', 'Hatch density', 'Line', 'density', 0.25, 4, 0.05, isAnyArea),
  styleRange('draw.angle', 'Pattern angle', 'Line', 'angle', -90, 90, 1, isAnyArea, (v) => `${v.toFixed(0)}°`),
```

Add `face: 'flip',` to the `draw.flip` entry.

Replace the four text-format lines with:

```ts
  { ...styleFlag('text.bold', 'Bold', 'Text format', 'b', hasWords), look: 'button', face: 'B' },
  { ...styleFlag('text.italic', 'Italic', 'Text format', 'i', hasWords), look: 'button', face: 'I' },
  { ...styleFlag('text.underline', 'Underline', 'Text format', 'u', hasWords), look: 'button', face: 'U' },
  { ...styleSelect('text.align', 'Align', 'Text format', 'align', ALIGN_LABELS, hasWords), look: 'segmented' },
```

- [ ] **Step 4: Benchmark as a button.** In the `station.benchmark` entry add after `control: 'toggle',`:

```ts
    look: 'button',
    face: 'landmark',
```

- [ ] **Step 5: Check.**

Run: `cd apps/web && npx svelte-check && npm run test:properties`
Expected: 0 errors; properties passes.

- [ ] **Step 6: Commit**

```bash
git add apps/web/src/lib/property-defs.ts
git commit -m "feat(web): registry: button looks, the caver's patterns as a linetype, My fill and its fill, slider previews"
```

---

### Task 3: RegistryGroup draws any registry group

**Goal:** `RegistryGroup.svelte` draws one registry group for any subjects with every control kind (length+open, angle, text, note, select, segmented, range, toggle, button, press, color) and the station note list; Photo, Voice note and Measure tabs use it; `PicksTab.svelte` is deleted.

**Files:**
- Create: `apps/web/src/components/RegistryGroup.svelte`
- Modify: `apps/web/src/components/PhotoTab.svelte:5,25`, `VoiceNoteTab.svelte:5,26`, `MeasureTab.svelte:4,19`
- Modify: `apps/web/src/components/Ribbon.svelte` (the `PicksTab` import and its two uses in `pickGroups`)
- Delete: `apps/web/src/components/PicksTab.svelte`

**Acceptance Criteria:**
- [ ] With two stations picked in the dev build, the Note group shows a note field (not an empty cell) and typing a note and pressing Enter writes it to both stations as one undo step.
- [ ] One photo picked: its tab still shows Station and Caption (drawn by `RegistryGroup` now).
- [ ] `grep -r PicksTab apps/web/src` finds nothing.
- [ ] `npx svelte-check` 0 errors.

**Verify:** `cd apps/web && npx svelte-check && ! grep -rq PicksTab src && echo clean` → 0 errors, `clean`.

**Steps:**

- [ ] **Step 1: Create `apps/web/src/components/RegistryGroup.svelte`:**

```svelte
<script lang="ts">
  // One ribbon group of registry settings (lib/property-defs.ts) for any picked things, one or many in any mix (spec
  // 2026-12-13-ribbon-registry). Each setting shows the value they hold alike or VARIOUS, and a change is written to all
  // of them as one undo step. Laid out in two short rows to fit the fixed ribbon; switches with a `look` are buttons.
  // When ONE station with notes on several shots is picked, its Note is a which-shot list and that note.
  import { untrack, type Component } from 'svelte';
  import { FlipHorizontal2, Landmark } from '@lucide/svelte';
  import LengthField from './LengthField.svelte';
  import { changed } from '../lib/cave.svelte';
  import { engine } from '../lib/engine';
  import { pressState, sharedValue, writeAll, type Prop, type Value } from '../lib/properties';
  import { sharedProps, type AnySubject } from '../lib/property-defs';
  import { stationNoteChoices } from '../lib/note-prop';

  let { part, subjects }: { part: string; subjects: AnySubject[]; kind?: string } = $props();

  const ICONS: Record<string, Component<any>> = { landmark: Landmark, flip: FlipHorizontal2 };
  /** A button with an icon is drawn big (a ribbon tool button); letters are drawn small. */
  const big = (p: Prop) => !!p.face && p.face in ICONS && (p.look === 'button' || p.control === 'press');
  const letters = (p: Prop) => p.look === 'button' && !!p.face && !(p.face in ICONS);

  const list = $derived(sharedProps(subjects).filter((p) => p.group === part));
  const noteChoices = $derived(part === 'Note' ? stationNoteChoices(subjects) : []);
  type Cell = { p: Prop; open?: Prop } | { letters: Prop[] };
  const cells = $derived.by<Cell[]>(() => {
    const out: Cell[] = [];
    for (const p of list) {
      if (big(p)) continue;
      if (p.id.endsWith('_open') && list.some((q) => q.id === p.id.slice(0, -5))) continue;
      if (noteChoices.length && p.id === 'note') continue;
      const last = out[out.length - 1];
      if (letters(p)) {
        if (last && 'letters' in last) last.letters.push(p);
        else out.push({ letters: [p] });
        continue;
      }
      out.push({ p, open: list.find((q) => q.id === `${p.id}_open`) });
    }
    return out;
  });
  const bigs = $derived(list.filter(big));

  let message = $state('');
  let drag = $state<Record<string, number>>({});
  let noteAt = $state(0);
  $effect(() => {
    void subjects;
    untrack(() => (noteAt = 0));
  });

  function report(r: string) {
    message = r === 'ok' ? '' : r.replace(/^error: /, '');
    changed();
  }
  function write(p: Prop, v: Value) {
    report(engine.editGroup(() => writeAll(subjects, p, v)));
  }
  // length fields hold what is typed and are written when it differs from what the picked things hold
  // (filled before the first render: a length field handed `undefined` has nothing to show)
  const lensNow = (): Record<string, number | null> => Object.fromEntries(list.filter((p) => p.control === 'length').map((p) => [p.id, sharedValue(subjects, p).value as number | null]));
  let lens = $state<Record<string, number | null>>(untrack(lensNow));
  $effect(() => {
    const lengths = list.filter((p) => p.control === 'length');
    const subs = subjects;
    untrack(() => (lens = Object.fromEntries(lengths.map((p) => [p.id, sharedValue(subs, p).value as number | null]))));
  });
  function setLength(p: Prop, v: number | null) {
    lens[p.id] = v;
    if (v === null) return;
    const sv = sharedValue(subjects, p);
    if (sv.various || sv.value !== v) write(p, v);
  }
  const angleText = (p: Prop): string => {
    const sv = sharedValue(subjects, p);
    return sv.various || sv.value === null ? '' : String(Math.round((sv.value as number) * 100) / 100);
  };
  function angle(p: Prop, text: string) {
    const t = text.trim().replace('°', '');
    if (t === '') return write(p, null);
    const n = Number(t);
    if (Number.isFinite(n)) write(p, n);
  }
  function stationNote(text: string) {
    const c = noteChoices[noteAt];
    if (!c || text.trim() === c.text) return;
    report(engine.setStationNote(c.source, text));
  }
</script>

<div class="reg">
  {#if noteChoices.length || cells.length}
    <div class="grid" style="--cols:{Math.max(1, Math.ceil((cells.length + (noteChoices.length ? 2 : 0)) / 2))}">
      {#if noteChoices.length}
        <span class="cell">
          <select bind:value={noteAt} aria-label="Which note" title="The notes written at this station, one for each shot that arrives">
            {#each noteChoices as n, i (n.source)}<option value={i}>{n.on}{n.text ? '' : ' (empty)'}</option>{/each}
          </select>
        </span>
        <span class="cell"><input class="txt" type="text" maxlength="200" value={noteChoices[noteAt]?.text ?? ''} placeholder="Note" aria-label="Note" onchange={(e) => stationNote(e.currentTarget.value)} onkeydown={(e) => e.key === 'Enter' && stationNote(e.currentTarget.value)} /></span>
      {/if}
      {#each cells as cell, ci (ci)}
        <span class="cell">
          {#if 'letters' in cell}
            <span class="seg" role="group">
              {#each cell.letters as p (p.id)}
                {@const st = pressState(sharedValue(subjects, p))}
                <button class:pressed={st === 'on'} class:mixed={st === 'mixed'} aria-pressed={st === 'mixed' ? 'mixed' : st === 'on'} title={st === 'mixed' ? `${p.label}: various` : p.label} onclick={() => write(p, st !== 'on')}>{p.face}</button>
              {/each}
            </span>
          {:else}
            {@const p = cell.p}
            {@const sv = sharedValue(subjects, p)}
            {#if p.control === 'toggle'}
              <label class="chk"><input type="checkbox" checked={sv.value === true} indeterminate={sv.various} onchange={(e) => write(p, e.currentTarget.checked)} />{p.label}</label>
            {:else if p.control === 'length'}
              <LengthField id={`reg-${p.id}`} label={p.label} min={p.min} placeholder={sv.various ? 'VARIOUS' : ''} bind:value={() => lens[p.id] ?? null, (v) => setLength(p, v)} />
              {#if cell.open}
                {@const op = cell.open}
                {@const ov = sharedValue(subjects, op)}
                <label class="chk" title="Open: looked, no wall"><input type="checkbox" checked={ov.value === true} indeterminate={ov.various} onchange={(e) => write(op, e.currentTarget.checked)} />open</label>
              {/if}
            {:else if p.control === 'angle'}
              <label class="num"><span>{p.label}</span><input type="text" inputmode="decimal" value={angleText(p)} placeholder={sv.various ? 'VARIOUS' : ''} aria-label={p.label} onchange={(e) => angle(p, e.currentTarget.value)} />°</label>
            {:else if p.control === 'text' || p.control === 'note'}
              <label class="num"><span>{p.label}</span><input class="txt" type="text" maxlength="200" value={sv.various ? '' : String(sv.value ?? '')} placeholder={sv.various ? 'VARIOUS' : p.label} aria-label={p.label} onchange={(e) => write(p, e.currentTarget.value)} onkeydown={(e) => e.key === 'Enter' && e.currentTarget.blur()} /></label>
            {:else if p.control === 'select' && p.look === 'segmented'}
              <span class="seg" role="group" aria-label={p.label}>
                {#each p.options?.() ?? [] as [v, label] (v)}
                  {@const on = !sv.various && sv.value === v}
                  <button class:pressed={on} aria-pressed={on} title={label} onclick={() => write(p, v)}>{label[0]}</button>
                {/each}
              </span>
            {:else if p.control === 'select'}
              <label class="num"><span>{p.label}</span>
                <select aria-label={p.label} value={sv.various ? '' : String(sv.value ?? '')} onchange={(e) => write(p, e.currentTarget.value)}>
                  {#if sv.various}<option value="" disabled>VARIOUS</option>{/if}
                  {#each p.options?.() ?? [] as [v, label] (v)}<option value={v}>{label}</option>{/each}
                </select>
              </label>
            {:else if p.control === 'range'}
              {@const shown = drag[p.id] ?? (sv.various ? null : (sv.value as number))}
              <label class="num"><span>{p.label} <b>{shown === null ? 'VARIOUS' : (p.format?.(shown) ?? String(shown))}</b></span>
                <input type="range" min={p.min ?? 0} max={p.max ?? 1} step={p.step ?? 0.05} value={shown ?? p.min ?? 0} aria-label={p.label}
                  oninput={(e) => (drag = { ...drag, [p.id]: +e.currentTarget.value })}
                  onchange={(e) => {
                    const v = +e.currentTarget.value;
                    const { [p.id]: _, ...rest } = drag;
                    drag = rest;
                    write(p, v);
                  }} />
              </label>
            {:else if p.control === 'color'}
              <label class="num"><span>{p.label}</span>
                <input type="color" aria-label={p.label} value={sv.various || !sv.value ? '#e8e6e1' : String(sv.value)} onchange={(e) => write(p, e.currentTarget.value)} />
                <button class="small" disabled={!sv.various && !sv.value} onclick={() => write(p, '')}>Auto</button>
              </label>
            {:else if p.control === 'press'}
              <button class="small" aria-pressed={sv.value === true} onclick={() => write(p, sv.various ? true : sv.value !== true)}>{p.label}</button>
            {/if}
          {/if}
        </span>
      {/each}
    </div>
  {/if}
  {#each bigs as p (p.id)}
    {@const st = pressState(sharedValue(subjects, p))}
    {@const Icon = ICONS[p.face!]}
    <button class="tool" class:pressed={st === 'on'} class:mixed={st === 'mixed'} aria-pressed={st === 'mixed' ? 'mixed' : st === 'on'} title={st === 'mixed' ? `${p.label}: various` : p.label} onclick={() => write(p, p.control === 'press' && st === 'mixed' ? true : st !== 'on')}><Icon size={22} strokeWidth={1.6} /><span>{p.label}</span></button>
  {/each}
  {#if message}<span class="msg" role="alert">{message}</span>{/if}
</div>

<style>
  .reg { display: flex; align-items: center; gap: 8px; height: 100%; font-size: 12px; }
  .grid { display: grid; grid-template-rows: repeat(2, auto); grid-template-columns: repeat(var(--cols), auto); grid-auto-flow: column; align-content: center; gap: 4px 12px; height: 100%; }
  .cell { display: inline-flex; align-items: center; gap: 6px; white-space: nowrap; }
  .chk { display: inline-flex; align-items: center; gap: 4px; }
  .num { display: inline-flex; align-items: center; gap: 6px; }
  .num b { color: var(--text); font-weight: 600; }
  .num input { width: 4.6em; padding: 3px 6px; text-align: right; border: 1px solid var(--line); border-radius: 6px; background: var(--panel); color: var(--text); font: inherit; }
  input.txt { width: 16em; text-align: left; padding: 3px 6px; border: 1px solid var(--line); border-radius: 6px; background: var(--panel); color: var(--text); font: inherit; }
  .num input[type='range'] { width: 110px; padding: 0; }
  .num input[type='color'] { width: 34px; height: 22px; padding: 0; }
  select { font: inherit; padding: 2px 4px; border: 1px solid var(--line); border-radius: 6px; background: var(--panel); color: var(--text); max-width: 16em; }
  .seg { display: inline-flex; border: 1px solid var(--line); border-radius: 6px; overflow: hidden; }
  .seg button { min-width: 24px; height: 22px; padding: 0 6px; border: 0; border-right: 1px solid var(--line); background: var(--panel); color: var(--text); font: inherit; font-weight: 600; cursor: pointer; }
  .seg button:last-child { border-right: 0; }
  .seg button.pressed { background: var(--accent-bg); color: var(--accent); }
  .seg button.mixed { background: linear-gradient(135deg, var(--accent-bg) 50%, var(--panel) 50%); }
  .small { font: inherit; font-size: 12px; padding: 2px 8px; border: 1px solid var(--line); border-radius: 6px; background: var(--panel-2); color: var(--text); cursor: pointer; }
  .small[aria-pressed='true'] { background: var(--accent-bg); border-color: var(--accent); color: var(--accent); }
  .small:disabled { opacity: 0.5; }
  .tool { display: flex; flex-direction: column; align-items: center; gap: 4px; min-width: 58px; box-sizing: border-box; height: calc(var(--ribbon-body) - 1px); justify-content: center; overflow: hidden; padding: 4px 8px; background: none; border: 0; border-radius: var(--radius); cursor: pointer; font-size: 12px; color: var(--text); }
  .tool:hover { background: var(--panel-2); }
  .tool.pressed { background: var(--accent-bg); outline: 1px solid var(--accent); }
  .tool.mixed { outline: 1px dashed var(--accent); }
  .msg { color: var(--danger); font-size: 11px; }
</style>
```

- [ ] **Step 2: Switch the three inspector tabs.** In each of `PhotoTab.svelte`, `VoiceNoteTab.svelte`, `MeasureTab.svelte` replace

```svelte
  import PicksTab from './PicksTab.svelte';
```
with
```svelte
  import RegistryGroup from './RegistryGroup.svelte';
```
and `<PicksTab part={part} {subjects} />` with `<RegistryGroup part={part} {subjects} />`.

- [ ] **Step 3: Switch `Ribbon.svelte` for now.** Replace `import PicksTab from './PicksTab.svelte';` with `import RegistryGroup from './RegistryGroup.svelte';`. In `pickGroups`, the `part: 'what'` group keeps a What line until Task 5: change it to

```ts
    { name: 'Selection', items: [], custom: RegistryGroup, props: { part: 'Selection', subjects: pickSubjects } },
```

(an empty group for one commit; Task 5 replaces it with `PickWhat`), and the registry groups line to use `custom: RegistryGroup`.

- [ ] **Step 4: Delete `PicksTab.svelte` and check.**

```bash
git rm apps/web/src/components/PicksTab.svelte
cd apps/web && npx svelte-check && ! grep -rq PicksTab src && echo clean
```
Expected: 0 errors, `clean`.

- [ ] **Step 5: See it in the dev build.** Start the `web` preview (`npm run dev` in `apps/web`), open Pitfall Cave, Shift-click two stations on the Map: the Note group has a note field; type `test note`, Enter; Map's Stations undo (`Undo survey edits`) takes it off both in one step. Pick one photo (Notebook > Photos): Station and Caption still show.

- [ ] **Step 6: Commit**

```bash
git add -A apps/web/src/components
git commit -m "feat(web): RegistryGroup draws any registry group (note, colour, press, button looks, note list); replaces PicksTab"
```

---

### Task 4: PickWhat and PickActions

**Goal:** `PickWhat.svelte` (what is picked) and `PickActions.svelte` (the actions that apply) exist, with `lib/pick-facts.ts` turning subjects into `PickFacts`.

**Files:**
- Create: `apps/web/src/lib/pick-facts.ts`
- Create: `apps/web/src/components/PickWhat.svelte`
- Create: `apps/web/src/components/PickActions.svelte`

**Acceptance Criteria:**
- [ ] `npx svelte-check` 0 errors with the three new files.
- [ ] Each action's code is the code `SelectionTools`/`StationTab`/`ShotTab` run today (Join via `applyJoin`, Station swap via `applyStationSwap`, Curve detail via `requestRefit`, Edit pattern via `openPatternFor`, arrows via `cave.arrowOp`, Section via `showPanel('section')`).

**Verify:** `cd apps/web && npx svelte-check` → 0 errors.

**Steps:**

- [ ] **Step 1: Create `apps/web/src/lib/pick-facts.ts`:**

```ts
// The facts `lib/ribbon-groups.ts` decides from, read off a pick's subjects (lib/property-defs.ts). Browser-side: it
// asks the symbol, fill and pattern registries, which the Node tests cannot load.
import type { AnySubject, DrawnInfo } from './property-defs';
import type { ShotDetail } from './engine';
import type { PickFacts } from './ribbon-groups';
import { isStampKind } from './symbols';
import { isFillKind } from './fills';
import { patternFor } from './pattern-focus.svelte';

/** What is picked, for the tab's title, What group and actions. `kindName` names a draw kind (`wall` → `Wall`). */
export function factsOf(subjects: AnySubject[], kindName: (kind: string) => string): PickFacts {
  const f: PickFacts = { stations: 0, legs: 0, splays: 0, drawn: [], others: 0 };
  for (const s of subjects) {
    if (s.type === 'station') f.stations += 1;
    else if (s.type === 'shot') {
      if ((s.data as ShotDetail).splay) f.splays += 1;
      else f.legs += 1;
    } else if (s.type === 'drawn') {
      const i = s.data as DrawnInfo;
      f.drawn.push({ kind: i.kind, label: kindName(i.kind), symbol: isStampKind(i.kind), fill: isFillKind(i.kind), customFill: i.kind === 'fill-custom', leader: i.kind === 'callout', map: i.view === 'map', pattern: !!patternFor(s.id) });
    } else f.others += 1;
  }
  return f;
}
```

If `patternFor`'s parameter is not a line id, read `lib/pattern-focus.svelte.ts` and pass what `SelectionTools` passes (`patternFor(cave.selected)` there: the selected line's id).

- [ ] **Step 2: Create `apps/web/src/components/PickWhat.svelte`:**

```svelte
<script lang="ts">
  // The first group of a picked selection's tab (spec 2026-12-13-ribbon-registry): what is picked. One station: its
  // label, elevation, legs and kind of place; one leg or splay: where it runs and its trip; one drawn object: its kind;
  // several: how many of each. A plan position is never shown (elevation only).
  import { cave } from '../lib/cave.svelte';
  import { formatLength } from '../lib/units';
  import { copyOp } from '../lib/view-clip.svelte';
  import type { AnySubject, DrawnInfo } from '../lib/property-defs';
  import type { ShotDetail, StationDetail } from '../lib/engine';

  let { subjects, kindName }: { subjects: AnySubject[]; kindName: (kind: string) => string; part?: string } = $props();

  const KIND: Record<string, string> = { lead: 'Lead', openEnd: 'Open end', junction: 'Junction', control: 'Control', loop: 'Loop', noted: 'Noted', flagged: 'Flagged' };
  const one = $derived(subjects.length === 1 ? subjects[0] : null);
  const counts = $derived.by(() => {
    const n = { station: 0, shot: 0, drawn: 0, other: 0 };
    for (const s of subjects) n[s.type === 'station' || s.type === 'shot' || s.type === 'drawn' ? s.type : 'other'] += 1;
    return n;
  });
  const plural = (n: number, w: string) => `${n} ${w}${n === 1 ? '' : 's'}`;
  const what = $derived([counts.station && plural(counts.station, 'station'), counts.shot && plural(counts.shot, 'shot'), counts.drawn && `${counts.drawn} drawn`, counts.other && `${counts.other} other`].filter(Boolean).join(' · '));
</script>

<div class="col">
  {#if one?.type === 'station'}
    {@const d = one.data as StationDetail}
    <div class="row"><strong class="label">{d.label}</strong>{#if d.benchmark}<span class="tag">Benchmark</span>{/if}<span class="muted">{d.z === null ? '' : formatLength(d.z, cave.units) + ' elevation'}</span></div>
    <div class="row muted" title={d.flags.join('; ')}>{d.degree} {d.degree === 1 ? 'leg' : 'legs'} · {d.kinds.map((k) => KIND[k] ?? k).join(', ') || 'Plain station'}</div>
  {:else if one?.type === 'shot'}
    {@const d = one.data as ShotDetail}
    <div class="row"><strong class="label">{d.splay ? `${d.from} splay` : `${d.from} → ${d.to}`}</strong></div>
    <div class="row muted" title={d.problem}>{d.trip_name || `Trip ${d.trip + 1}`}{d.problem ? ` · ${d.problem}` : ''}</div>
  {:else if one?.type === 'drawn'}
    <div class="row"><strong class="label">{kindName((one.data as DrawnInfo).kind)}</strong></div>
    <div class="row muted">Drag a point to reshape it</div>
  {:else}
    <div class="row">{what}</div>
    <div class="row muted">Click adds · Shift-click removes · Esc clears</div>
  {/if}
  {#if copyOp.on}<div class="row tip" role="status">{copyOp.base ? 'Click to drop copies' : 'Pick a base point'}</div>{/if}
</div>

<style>
  .col { display: flex; flex-direction: column; gap: 4px; justify-content: center; height: 100%; font-size: 12px; min-width: 160px; overflow: hidden; }
  .row { display: flex; align-items: center; gap: 8px; height: 20px; white-space: nowrap; }
  .label { font-size: 15px; color: var(--text-strong); }
  .muted { color: var(--muted); }
  .tag { padding: 0 6px; border-radius: 9px; background: var(--accent-bg); color: var(--accent); }
  .tip { color: var(--accent); }
</style>
```

- [ ] **Step 3: Create `apps/web/src/components/PickActions.svelte`:**

```svelte
<script lang="ts">
  // The Actions group of a picked selection's tab (spec 2026-12-13-ribbon-registry, decision 5): only what applies to
  // the pick (lib/ribbon-groups.ts `actionsFor`). Each runs the same code the old hand-drawn tabs ran.
  import { Check, Merge, ArrowUpDown, Scissors } from '@lucide/svelte';
  import PanelUndo from './PanelUndo.svelte';
  import { cave, changed, clearPick, option, requestRefit, selectIds } from '../lib/cave.svelte';
  import { engine } from '../lib/engine';
  import { showPanel } from '../lib/workspace.svelte';
  import { openPatternFor, patternFor } from '../lib/pattern-focus.svelte';
  import { applyStationSwap, stationSwaps, stationSwapTitle } from '../lib/station-swap';
  import { applyJoin, planJoin } from '../lib/join-apply';
  import { joinTitle } from '../lib/join';
  import { actionsFor, type PickFacts } from '../lib/ribbon-groups';
  import type { AnySubject } from '../lib/property-defs';

  let { subjects, facts }: { subjects: AnySubject[]; facts: PickFacts; part?: string } = $props();

  const acts = $derived(new Set(actionsFor(facts)));
  const lineIds = $derived(subjects.filter((s) => s.type === 'drawn').map((s) => s.id));
  const station = $derived(subjects.find((s) => s.type === 'station')?.id ?? '');
  const swaps = $derived.by(() => {
    void cave.version;
    return acts.has('station-swap') ? stationSwaps(lineIds, cave.adjusted) : [];
  });
  const joins = $derived.by(() => {
    void cave.version;
    return acts.has('join') ? planJoin(lineIds).flatMap((p) => p.result.made) : [];
  });
  const target = $derived(acts.has('edit-pattern') ? patternFor(lineIds[0]) : null);
  const area = $derived(facts.drawn[0]?.fill ?? false);
  let message = $state('');
  const run = (r: string) => {
    message = r === 'ok' ? '' : r.replace(/^error: /, '');
    changed();
  };
  function resetStyle() {
    let r = 'ok';
    for (const id of lineIds) {
      const out = engine.setLineStyle(id, '');
      if (out !== 'ok') r = out;
    }
    run(r);
  }
  /** Asks for the next press in a view to add or remove an arrow of this leader (pressing the same button again cancels). */
  const arm = (op: 'add' | 'remove') => {
    const id = lineIds[0];
    cave.arrowOp = cave.arrowOp.id === id && cave.arrowOp.op === op ? { id: '', op: '' } : { id, op };
  };
  // a different leader, or none: nothing is waiting for a press
  $effect(() => {
    if (cave.arrowOp.id && !lineIds.includes(cave.arrowOp.id)) cave.arrowOp = { id: '', op: '' };
  });
  function done() {
    selectIds([]);
    clearPick();
  }
</script>

<div class="acts">
  {#if acts.has('section')}
    <button class="tool" title="Show this station's cross section" onclick={() => (showPanel('section'), (cave.station = station))}><Scissors size={22} strokeWidth={1.6} /><span>Section</span></button>
  {/if}
  {#if acts.has('undo-stations')}<div class="undo"><PanelUndo scope="stations" label="survey edits" /></div>{/if}
  {#if acts.has('refit')}
    <label class="detail" title="Fit the line again with more or fewer points. Fewer points are easier to edit; more follow the curve closely.">
      <span>Curve detail</span>
      <input type="range" min="1" max="10" step="1" value={option('detail', 5)} onchange={(e) => requestRefit(lineIds[0], Number(e.currentTarget.value))} aria-label="Curve detail" />
    </label>
  {/if}
  {#if acts.has('station-swap')}
    <button class="tool" disabled={!swaps.length} title={stationSwapTitle(!!swaps.length)} onclick={() => run(applyStationSwap(swaps, cave.adjusted))}><ArrowUpDown size={22} strokeWidth={1.6} /><span>Station swap</span></button>
  {/if}
  {#if acts.has('join')}
    <button class="tool" data-join disabled={!joins.length} title={joinTitle(lineIds.length, joins)} onclick={() => (message = applyJoin(lineIds))}><Merge size={22} strokeWidth={1.6} /><span>Join</span></button>
  {/if}
  <div class="col">
    {#if acts.has('edit-pattern') && target}
      <button class="small" onclick={() => openPatternFor(lineIds[0])} title="Open the Patterns panel on it, to change it in detail">{area ? (target.own ? 'Edit fill…' : 'Make a fill pattern…') : target.own ? 'Edit pattern…' : 'Make a pattern…'}</button>
    {/if}
    {#if acts.has('reset-style')}<button class="small" onclick={resetStyle} title="Back to what each one's type gives it">Reset style</button>{/if}
    {#if acts.has('add-arrow')}
      <button class="small" class:on={cave.arrowOp.id === lineIds[0] && cave.arrowOp.op === 'add'} title="Then press where the new arrow should touch (in any view)" onclick={() => arm('add')}>Add arrow</button>
      <button class="small" class:on={cave.arrowOp.id === lineIds[0] && cave.arrowOp.op === 'remove'} title="Then press the arrow to take off (a leader keeps at least one)" onclick={() => arm('remove')}>Remove arrow</button>
    {/if}
  </div>
  {#if !facts.drawn.length}<button class="tool" onclick={done}><Check size={22} strokeWidth={1.6} /><span>Done</span></button>{/if}
  {#if message}<span class="msg" role="status">{message}</span>{/if}
</div>

<style>
  .acts { display: flex; align-items: center; gap: 4px; height: 100%; font-size: 12px; }
  .col { display: flex; flex-direction: column; gap: 2px; }
  .col:empty { display: none; }
  .undo { display: flex; flex-direction: column; gap: 2px; }
  .undo :global(button) { padding: 2px 6px; }
  .detail { display: flex; flex-direction: column; gap: 2px; white-space: nowrap; }
  .detail input { width: 110px; margin: 0; }
  .tool { display: flex; flex-direction: column; align-items: center; gap: 4px; min-width: 58px; box-sizing: border-box; height: calc(var(--ribbon-body) - 1px); justify-content: center; overflow: hidden; padding: 4px 8px; background: none; border: 0; border-radius: var(--radius); cursor: pointer; font-size: 12px; color: var(--text); }
  .tool:hover:not(:disabled) { background: var(--panel-2); }
  .tool:disabled { opacity: 0.45; cursor: default; }
  .small { font: inherit; font-size: 12px; padding: 2px 8px; border: 1px solid var(--line); border-radius: 6px; background: var(--panel-2); color: var(--text); cursor: pointer; white-space: nowrap; }
  .small.on { background: var(--accent-bg); border-color: var(--accent); color: var(--accent); }
  .msg { color: var(--muted); font-size: 11px; max-width: 160px; white-space: normal; }
</style>
```

Done for drawn objects stays in the Command group (it already has Done); survey-only picks get Done here.

- [ ] **Step 4: Check.** Run: `cd apps/web && npx svelte-check` → 0 errors. Fix import names against the real modules if svelte-check reports one (`SelectionTools.svelte` imports these same helpers: copy its import lines).

- [ ] **Step 5: Commit**

```bash
git add apps/web/src/lib/pick-facts.ts apps/web/src/components/PickWhat.svelte apps/web/src/components/PickActions.svelte
git commit -m "feat(web): PickWhat and PickActions groups for a picked selection's ribbon tab"
```

---

### Task 5: Ribbon builds one tab for every pick; SelectionTools goes

**Goal:** `Ribbon.svelte` draws stations, legs, splays and drawn objects (one or many, any mix) as What + registry groups + Actions + Command; `SelectionTools.svelte` is deleted.

**Files:**
- Modify: `apps/web/src/components/Ribbon.svelte` (imports; lines ~186–264: `lineIds`, `pickCount`, `severalPicks`, `pickSubjects`, `mode`, `contextName`, `selectionGroups`, `pickGroups`, `shownGroups`)
- Delete: `apps/web/src/components/SelectionTools.svelte`
- Modify: `apps/web/src/lib/station-swap.ts:2` (comment names `SelectionTools`)

**Acceptance Criteria:**
- [ ] One station picked: tab `Station`, groups `Station`, `Note`, `Dimensions`, `Mark`, `Actions` (Section, Undo/Redo, Done).
- [ ] One leg: tab `Survey leg`, groups `Survey leg`, `Note`, `Measured`, `Flags`, `Actions`.
- [ ] One wall: tab `Edit Wall`, groups `Wall`, `Note`, `Line`, `Actions`, `Command`.
- [ ] One leader: tab `Edit Leader`, groups include `Text format` (B I U buttons, L C R segmented, colour), `Leader`, `Actions` with Add/Remove arrow.
- [ ] A station + a wall: tab `Selection (2)`, groups `Selection`, `Note`, `Actions`, `Command`.
- [ ] One photo / one scan / a halo: unchanged (their own inspector tab).
- [ ] `grep -r SelectionTools apps/web/src` finds nothing; `npx svelte-check` 0 errors; `npm test` passes.

**Verify:** `cd apps/web && npx svelte-check && npm test && ! grep -rq SelectionTools src && echo clean` → 0 errors, tests pass, `clean`.

**Steps:**

- [ ] **Step 1: Imports.** In `Ribbon.svelte` remove `import SelectionTools from './SelectionTools.svelte';` and add:

```ts
  import PickWhat from './PickWhat.svelte';
  import PickActions from './PickActions.svelte';
  import { factsOf } from '../lib/pick-facts';
  import { tabTitle, whatName } from '../lib/ribbon-groups';
```

(`RegistryGroup`, `byGroup`, `sharedProps`, `loadSubjects`, `INSPECTORS` are already imported.)

- [ ] **Step 2: Replace the pick block.** Replace from `const lineIds = $derived(cave.selected ? selectedIds() : []);` through the `const mode = ...` line with:

```ts
  // Picked things (stations, legs, splays, drawn lines, and several photos, voice notes or scans with them, in any mix)
  // share one tab drawn from the property registry: What, one group per registry group they share, Actions, and Command
  // when lines are among them (spec 2026-12-13-ribbon-registry). One photo, voice note, measurement, scan (or only
  // scans), halo, viewframe or section grid keeps its own inspector tab.
  const lineIds = $derived(cave.selected && !cave.tool ? selectedIds() : []);
  const pickCount = $derived(cave.picks.length + lineIds.length);
  const BY_REGISTRY = new Set(['station', 'leg', 'splay']);
  const ownInspector = $derived(!lineIds.length && cave.picks.length > 0 && ((cave.picks.length === 1 && !BY_REGISTRY.has(cave.picks[0].kind)) || cave.picks.every((p) => p.kind === 'scan')));
  const bySubjects = $derived(!cave.tool && pickCount > 0 && !ownInspector);
  const pickSubjects = $derived.by(() => {
    void cave.version; // read again after a change
    if (!bySubjects) return [];
    const of = (...k: string[]) => cave.picks.filter((p) => k.includes(p.kind)).map((p) => p.id);
    return loadSubjects({ stations: of('station'), shots: of('leg', 'splay'), drawn: lineIds, scans: of('scan'), photos: of('photo'), voiceNotes: of('voice'), measures: of('measure') });
  });
  const kindName = (k: string): string => toolLabels[k] ?? symbolDef(k)?.name ?? fillLabel(k) ?? k;
  const facts = $derived(factsOf(pickSubjects, kindName));
  const mode = $derived(cave.tool ? 'command' : bySubjects || cave.pick.kind ? 'pick' : clipWalls.station ? 'walls' : '');
```

- [ ] **Step 3: Title.** In `contextName`, replace the `mode === 'pick' ? (...)` and `mode === 'selection' ? (...)` parts with:

```ts
mode === 'pick' ? (bySubjects ? tabTitle(facts) : INSPECTORS[cave.pick.kind as Exclude<PickKind, ''>].title) :
```

- [ ] **Step 4: Groups.** Delete `selectionGroups` (the whole `$derived.by` with its comment). Replace `pickGroups` with:

```ts
  // what a picked thing's tab holds: the registry for stations, shots and lines; its own inspector otherwise
  const pickGroups = $derived<Group[]>(
    bySubjects
      ? [
          { name: whatName(facts), items: [], custom: PickWhat, props: { subjects: pickSubjects, kindName } },
          ...byGroup(sharedProps(pickSubjects)).map((g) => ({ name: g.group, items: [], custom: RegistryGroup, props: { part: g.group, subjects: pickSubjects } })),
          { name: 'Actions', items: [], custom: PickActions, props: { subjects: pickSubjects, facts } },
          ...(facts.drawn.length ? [commandGroup] : []),
        ]
      : cave.pick.kind
        ? INSPECTORS[cave.pick.kind as Exclude<PickKind, ''>].groups.map((g) => ({ name: g.name, items: [], custom: INSPECTORS[cave.pick.kind as Exclude<PickKind, ''>].component, props: { part: g.part, kind: cave.pick.kind } }))
        : [],
  );
```

In `shownGroups` remove the `mode === 'selection' ? selectionGroups :` branch.

- [ ] **Step 5: Leftovers.** Run `npx svelte-check`. Remove now-unused names it reports in `Ribbon.svelte` (`severalPicks`, `several`, `alike` if unused; keep `selections`/`selection` while the effects that drop vanished lines and end Copy still use them). Search for `'selection'` mode string elsewhere in `Ribbon.svelte` (`grep -n "'selection'" src/components/Ribbon.svelte`) and change each to `'pick'` where it meant "lines selected".

- [ ] **Step 6: Delete SelectionTools and fix the comment.**

```bash
git rm apps/web/src/components/SelectionTools.svelte
```

In `apps/web/src/lib/station-swap.ts` line 2 change `(SelectionTools)` to `(PickActions)`.

- [ ] **Step 7: Check.** Run: `cd apps/web && npx svelte-check && npm test && ! grep -rq SelectionTools src && echo clean` → 0 errors, all pass, `clean`.

- [ ] **Step 8: See each case in the dev build** (Pitfall Cave): pick B23.1; pick the B23 → B23.1 leg; draw a wall and select it; place a leader and select it; Shift-click a station and the wall; pick a photo. Each shows the groups in the Acceptance Criteria. Then Plumbline Pit: pick a pitch leg, check Measured shows no invented azimuth (blank, not 0).

- [ ] **Step 9: Commit**

```bash
git add -A apps/web/src
git commit -m "feat(web): the ribbon draws every picked station, shot and line from the registry in one layout; SelectionTools removed"
```

---

### Task 6: Live slider preview for one or several lines

**Goal:** Dragging a registry slider (linetype scale, hatch density, pattern angle, text size) redraws every picked line in every view while dragging, and saves once, as one undo step, on release.

**Files:**
- Create: `apps/web/src/lib/live-style.ts`
- Modify: `apps/web/src/lib/line-style.svelte.ts:8-13`
- Modify: `apps/web/src/panels/ProfilePanel.svelte:246-247`, `apps/web/src/panels/SectionPanel.svelte:241-242`, `apps/web/src/components/Viewport3D.svelte:375-376`
- Modify: `apps/web/src/components/RegistryGroup.svelte` (the range control)
- Modify: `apps/web/tests/ribbon-groups.check.ts`

**Acceptance Criteria:**
- [ ] `npm run test:ribbongroups` passes with the new `pickStyle` cases.
- [ ] In the dev build, two walls selected: dragging Linetype scale changes both walls' dashes in the Map while the mouse is down; on release one `Undo` puts both back.
- [ ] `grep -rn "liveStyle.id\|liveStyle.style" apps/web/src` finds nothing.

**Verify:** `cd apps/web && npm run test:ribbongroups && npx svelte-check && ! grep -rqn "liveStyle.id\|liveStyle.style" src && echo clean` → `ribbon groups: ok`, 0 errors, `clean`.

**Steps:**

- [ ] **Step 1: Failing test.** Append to `tests/ribbon-groups.check.ts`, before `if (bad)`:

```ts
// a line being dragged is drawn with its live style; every other line with what it has
import { pickStyle } from '../src/lib/live-style.ts';
ok(pickStyle({ a: 'lt=dash' }, 'a', 'lt=solid') === 'lt=dash', 'a dragged line uses its live style');
ok(pickStyle({ a: 'lt=dash' }, 'b', 'lt=solid') === 'lt=solid', 'another line keeps its own');
ok(pickStyle({ a: '' }, 'a', 'lt=solid') === '', 'a live empty style (reset) wins too');
ok(pickStyle({}, undefined, undefined) === '', 'nothing stored: empty');
```

Move this `import` to the top of the file with the others. Run `npm run test:ribbongroups` → FAIL (module not found).

- [ ] **Step 2: Create `apps/web/src/lib/live-style.ts`:**

```ts
// The style a line is drawn with while a slider is dragged for it (spec 2026-12-13-ribbon-registry, decision 4):
// the live one when there is one for that line, else what it has. Engine-free, so it is tested in Node.

/** Live styles by line id. */
export type LiveStyles = Record<string, string>;

/** The style to draw line `id` with: its live style while one is set, else `stored`. */
export function pickStyle(live: LiveStyles, id: string | undefined, stored: string | undefined): string {
  return id !== undefined && Object.prototype.hasOwnProperty.call(live, id) ? live[id] : (stored ?? '');
}
```

- [ ] **Step 3: Make `liveStyle` a map.** In `apps/web/src/lib/line-style.svelte.ts` replace lines 8–13 (`export const liveStyle ...` through the end of `styleFor`) with:

```ts
/** Lines being restyled by a dragged slider, by id, with `v` counting changes (the views redraw when it moves). */
export const liveStyle = $state<{ v: number; by: LiveStyles }>({ v: 0, by: {} });

/** Draws line `id` with `style` until it is cleared. */
export function setLive(id: string, style: string) {
  liveStyle.by = { ...liveStyle.by, [id]: style };
  liveStyle.v += 1;
}

/** Stops drawing these lines (all of them when none are named) with a live style. */
export function clearLive(ids?: string[]) {
  if (!ids) liveStyle.by = {};
  else {
    const next = { ...liveStyle.by };
    for (const id of ids) delete next[id];
    liveStyle.by = next;
  }
  liveStyle.v += 1;
}

/** The style to draw a line with: the one being dragged for it, or what is stored. */
export function styleFor(id: string | undefined, stored: string | undefined): string {
  return pickStyle(liveStyle.by, id, stored);
}
```

and add at the top of the file: `import { pickStyle, type LiveStyles } from './live-style';`

- [ ] **Step 4: Views redraw on `v`.** In `ProfilePanel.svelte` (246–247), `SectionPanel.svelte` (241–242) and `Viewport3D.svelte` (375–376) replace the two lines

```ts
    void liveStyle.style;
    void liveStyle.id;
```
with
```ts
    void liveStyle.v;
```

Then `grep -rn "liveStyle" apps/web/src` and change any other reader of `.id`/`.style` the same way.

- [ ] **Step 5: RegistryGroup previews.** In `RegistryGroup.svelte` add to the imports `import { clearLive, setLive } from '../lib/line-style.svelte';`, add this function in the script:

```ts
  /** While a slider is dragged: each picked line is drawn with the new value at once (nothing is saved yet). */
  function preview(p: Prop, v: number) {
    drag = { ...drag, [p.id]: v };
    if (!p.preview) return;
    for (const s of subjects) {
      const style = p.preview(s, v);
      if (style !== null) setLive(s.id, style);
    }
  }
```

and change the range input's handlers to:

```svelte
                  oninput={(e) => preview(p, +e.currentTarget.value)}
                  onchange={(e) => {
                    const v = +e.currentTarget.value;
                    const { [p.id]: _, ...rest } = drag;
                    drag = rest;
                    write(p, v);
                    clearLive(subjects.map((s) => s.id));
                  }} />
```

- [ ] **Step 6: Check.** Run: `cd apps/web && npm run test:ribbongroups && npx svelte-check && ! grep -rqn "liveStyle.id\|liveStyle.style" src && echo clean` → `ribbon groups: ok`, 0 errors, `clean`.

- [ ] **Step 7: See it.** Dev build, Pitfall Cave: draw two walls, select both, drag Linetype scale slowly: both walls' dashes change while dragging in the Map and the Profile; release; one Map Undo restores both. Repeat with one area's Pattern angle.

- [ ] **Step 8: Commit**

```bash
git add apps/web/src/lib/live-style.ts apps/web/src/lib/line-style.svelte.ts apps/web/src/panels/ProfilePanel.svelte apps/web/src/panels/SectionPanel.svelte apps/web/src/components/Viewport3D.svelte apps/web/src/components/RegistryGroup.svelte apps/web/tests/ribbon-groups.check.ts
git commit -m "feat(web): registry sliders redraw every picked line while dragging and save once on release"
```

---

### Task 7: Docs, full checks, and the whole walk-through

**Goal:** CLAUDE.md and the handbook say what is now true; every check passes; every case in the spec's test list is seen working in the dev build on Pitfall Cave and Plumbline Pit.

**Files:**
- Modify: `CLAUDE.md` (the "Every setting of every object is in the property registry" section)
- Modify: any `apps/web/src/handbook/pages/*.md` that describes the Station, Survey leg or Edit line tab layout (find with the grep in Step 2)
- Modify: `docs/CODE-INDEX.md` only if the index script changes it

**Acceptance Criteria:**
- [ ] CLAUDE.md no longer lists "the caver's own saved patterns as a linetype" as a gap, no longer says `SelectionTools`/`StationTab`/`ShotTab` draw the desktop panels, and says the phone's `PhoneObjectSettings` still draws StationTab/ShotTab parts (a follow-up).
- [ ] `npx svelte-check` 0 errors; `npm test` passes; `python3 tools/make_code_index.py --check` passes.
- [ ] Each item of the spec's "By hand" list was seen working; any failure is fixed or written in the report with the case that fails.

**Verify:** `cd apps/web && npx svelte-check && npm test && cd ../.. && python3 tools/make_code_index.py --check` → 0 errors, all pass, index up to date.

**Steps:**

- [ ] **Step 1: CLAUDE.md.** In the property-registry section replace the last two sentences (from "Known gaps to close:" to the end of the paragraph) with:

```markdown
Known gaps to close: the leader Add/Remove arrow actions stay actions (single-object, not settings). The desktop ribbon draws every picked station, leg, splay and drawn object from the registry in one layout (`components/PickWhat.svelte`, `RegistryGroup.svelte`, `PickActions.svelte`; which groups and actions apply is `lib/ribbon-groups.ts`, spec `docs/superpowers/specs/2026-12-13-ribbon-registry-design.md`): never build a kind's own ribbon panel again. A setting that wants a button rather than a tick box or list says so in the registry (`look`, `face`). The phone's `PhoneObjectSettings` still draws the walls, reading and mark parts of `StationTab`/`ShotTab`; move it onto `CommonProps` and then delete those two.
```

- [ ] **Step 2: Handbook.** Run:

```bash
grep -rln "Edit Wall\|Passage (LRUD)\|Note and flags\|Line style\|Selection (" apps/web/src/handbook/pages
```

For each page found, rewrite the sentences that name the old groups to the new ones (Station / Note / Dimensions / Mark / Actions; Survey leg / Note / Measured / Flags / Actions; a line's kind / Note / Line / Actions / Command). Then run `npm run test:handbook` in `apps/web`.

- [ ] **Step 3: All checks.**

```bash
cd apps/web && npx svelte-check && npm test
cd ../.. && python3 tools/make_code_index.py --check || python3 tools/make_code_index.py
```

Expected: 0 errors; all tests pass; the index is current (commit it if the script rewrote it).

- [ ] **Step 4: Walk-through in the dev build** (Pitfall Cave, then Plumbline Pit and Stairstep), ticking each:
  - one station, then two: LRUD, open boxes, Benchmark button (pressed, half-pressed with one benchmark of two), note list on a station with two notes, Note on two stations;
  - one leg, then two: Tape, azimuth, inclination, back readings, Not on map, Void shot, Hold fixed; a Plumbline Pit pitch leg shows no invented bearing;
  - a wall: Type, Linetype (the caver's own line pattern is in the list), scale, Closed, Flip side on a shaped line, Curve detail, Station swap, Edit pattern…;
  - an area with My fill: Type shows My fill, Fill lists the caver's fills, density and angle;
  - a text: B / I / U buttons, L C R, colour and Auto, size;
  - a leader: Arrowhead, Leader line, Note frame, outline/backing/halo, Add arrow and Remove arrow;
  - a station + a wall: Selection (2), Note only, Actions, Command;
  - each edit undoes in its own panel only (Stations for survey, the line's view for drawn);
  - a narrow window (900 px): groups fold, the ribbon's height does not change (`--ribbon-h`).

- [ ] **Step 5: Commit**

```bash
git add CLAUDE.md apps/web/src/handbook docs/CODE-INDEX.md
git commit -m "docs: the desktop ribbon is drawn from the property registry"
```
