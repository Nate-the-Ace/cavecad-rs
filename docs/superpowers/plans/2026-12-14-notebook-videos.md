# Notebook Videos and Station Capture Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers-extended-cc:subagent-driven-development (recommended) or superpowers-extended-cc:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Give clips their own Videos view (phone Notebook and a desktop panel), keep Photos to stills, and let a person take a photo, clip or note for a picked station or choose the station after taking it.

**Architecture:** Engine-free helpers (`isStill`, `isClipInfo`, `stationChoices`) and the screen menu's Videos row come first with checks. The existing `PhotosPanel` gains a `kind` prop so one component serves Photos (stills) and Videos (clips); `VideosPanel` wraps it for the dock and the phone. `CameraButton`/`NoteButton` gain a station override and an ask-after mode; a new `StationAsk` sheet chooses the station.

**Tech Stack:** Svelte 5 runes, TypeScript, Node `--experimental-strip-types` checks, Tauri native recorder (unchanged).

**User decisions (already made):**
- Name "Videos"; list rows; Photos shows stills only; desktop gets a Videos panel "Like Photos".
- "i want to be able to initiate it from both locations" — Sketch bar keeps Photo/Note; a picked station's slide-up adds Photo, Clip, Note.
- Slide-up buttons on "Map, Profile, Section".
- Take photo: "Always ask" the station after the shot. Record clip: "After, like a photo".

Spec: `docs/superpowers/specs/2026-12-14-notebook-videos-design.md`. Mockup: `docs/prototypes/notebook-videos-mockup.html`.
Commands from `apps/web` unless said. Commit attribution line: `Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>`.
Stage files by name; never stage `apps/desktop/src-tauri/src/{ble,ble_android,bridge}.rs`.

---

### Task 1: Engine-free helpers and the menu's Videos row

**Goal:** `isStill`, `isClipInfo`, `stationChoices` in `lib/photo-files.ts`; `'videos'` as a Notebook view; a Videos row in the screen menu; all checked.

**Files:**
- Modify: `apps/web/src/lib/photo-files.ts` (after `isClip`, line ~48)
- Modify: `apps/web/src/lib/phone.svelte.ts` (`NotebookView`, `PANEL_TO_TAB`)
- Modify: `apps/web/src/lib/screen-menu.ts` (`MenuIcon`, `MenuInput.counts`, `NOTEBOOK`)
- Modify: `apps/web/tests/photos.check.ts` (append checks), `apps/web/tests/screenmenu.check.ts`

**Acceptance Criteria:**
- [ ] `npm run test:photos` and `npm run test:screenmenu` exit 0 with the new checks.
- [ ] Menu order is `…notebook,stations,photos,videos,notes,cavers…`; the Videos row's icon is `film` and its detail is `counts.videos`.

**Verify:** `npm run test:photos && npm run test:screenmenu` → exit 0.

**Steps:**

- [ ] **Step 1: Failing checks.** Append to `tests/photos.check.ts` (before its final failure exit; match the file's own `ok`/`check` helper name):

```ts
import { isStill, isClipInfo, stationChoices } from '../src/lib/photo-files.ts';
{
  const still = { seconds: null, path: 'images/a.jpg' };
  const clip = { seconds: 12.5, path: 'images/b.mov' };
  const odd = { seconds: 3, path: 'images/c.jpg' }; // a length on a picture file: not a clip
  check('a still is a still', isStill(still) && !isClipInfo(still));
  check('a clip is a clip', isClipInfo(clip) && !isStill(clip));
  check('a length on a picture is a still', isStill(odd) && !isClipInfo(odd));
  check('choices: standing, then neighbours', JSON.stringify(stationChoices('A4', { forward: 'A5', rear: 'A3' })) === JSON.stringify(['A4', 'A5', 'A3']));
  check('choices: no repeats, no blanks', JSON.stringify(stationChoices('A4', { forward: 'A4', rear: '' })) === JSON.stringify(['A4']));
  check('choices: nothing stood at', JSON.stringify(stationChoices('', { forward: '', rear: '' })) === '[]');
}
```

In `tests/screenmenu.check.ts`: add `videos: 4` to `base.counts`; change the order check's expected string to `'caves,survey,map,profile,section,notebook,stations,photos,videos,notes,cavers,settings:connection,settings:survey,settings:about'`; change `rows.filter((r) => r.group === 'Notebook').length === 5` to `=== 6`; add:

```ts
check('videos row: film icon, its count', rows.find((r) => r.id === 'videos')?.icon === 'film' && rows.find((r) => r.id === 'videos')?.detail === '4');
check('button: notebook videos', JSON.stringify(buttonText({ ...base, notebook: 'videos' })) === JSON.stringify({ screen: 'Notebook', view: 'Videos', icon: 'film' }));
```

Run both; expect failures (missing exports / wrong order).

- [ ] **Step 2: `photo-files.ts`** — after `isClip`:

```ts
/** A photo entry that is a clip: it has a length and a video file (the Videos view lists these). */
export const isClipInfo = (p: { seconds: number | null; path: string }): boolean => p.seconds !== null && isClip(p.path);
/** A photo entry that is a still picture (the Photos view lists these). */
export const isStill = (p: { seconds: number | null; path: string }): boolean => !isClipInfo(p);

/** The stations offered when a photo or clip asks where it was taken: the one stood at, then its neighbours, each once. */
export function stationChoices(standing: string, n: { forward: string; rear: string }): string[] {
  const out: string[] = [];
  for (const s of [standing, n.forward, n.rear]) if (s && !out.includes(s)) out.push(s);
  return out;
}
```

- [ ] **Step 3: `phone.svelte.ts`** — `export type NotebookView = 'notebook' | 'stations' | 'photos' | 'videos' | 'notes' | 'cavers';` and in `PANEL_TO_TAB` after `photos`: `videos: { tab: 'notebook', notebook: 'videos' },`.

- [ ] **Step 4: `screen-menu.ts`** — add `'film'` to `MenuIcon`; add `'videos'` to the `counts` key union; in `NOTEBOOK` after the photos entry: `{ id: 'videos', label: 'Videos', icon: 'film', count: 'videos' },`.

- [ ] **Step 5:** `npm run test:photos && npm run test:screenmenu` → exit 0. `npx svelte-check --threshold error` → 0 errors (ScreenMenu's `ICONS` record will need `film`: add `Film` from `@lucide/svelte` to its import and `film: Film` to `ICONS`).

- [ ] **Step 6: Commit** `apps/web/src/lib/photo-files.ts apps/web/src/lib/phone.svelte.ts apps/web/src/lib/screen-menu.ts apps/web/src/components/ScreenMenu.svelte apps/web/tests/photos.check.ts apps/web/tests/screenmenu.check.ts` — "feat(web): videos as a Notebook view in the model and menu; still/clip helpers".

---

### Task 2: The Videos view (phone and desktop)

**Goal:** `PhotosPanel` lists one kind (`stills` | `clips`); `VideosPanel` wraps it; the dock and the phone Notebook show Videos; counts and routing follow.

**Files:**
- Modify: `apps/web/src/panels/PhotosPanel.svelte`
- Create: `apps/web/src/panels/VideosPanel.svelte`
- Modify: `apps/web/src/lib/workspace.svelte.ts` (`PANELS`)
- Modify: `apps/web/src/components/PhoneNotebook.svelte` (`VIEWS`)
- Modify: `apps/web/src/components/ScreenMenu.svelte` (`readNow` counts)
- Modify: `apps/web/src/lib/media-play.svelte.ts` (`showClip`)
- Modify: `apps/web/src/components/Viewport3D.svelte` (~line 603 "Photos at" entry)

**Acceptance Criteria:**
- [ ] Phone Notebook › Videos lists only clips as rows grouped by station (poster with length, caption or "Not placed yet", date, facing, tags LiDAR / Estimated depth / Trimmed m:ss–m:ss); header "Videos · N clips · total"; a row opens the full viewer over the clips listed.
- [ ] Phone Notebook › Photos lists only stills.
- [ ] Desktop: a Videos panel exists (`PANELS.videos`, `openWithin: 'photos'`); with a station picked it shows that station's clips large with the player/overlays/measurements (today's clip path in PhotosPanel); nothing picked: the rows. Photos shows stills only.
- [ ] `showClip(id)` opens `videos` for a clip, `photos` for a still; `media.show` is handled by the panel whose kind matches.
- [ ] Menu counts: photos = stills, videos = clips.
- [ ] Viewport3D's station menu: "Photos at A4" only when it has stills, "Videos at A4" when it has clips (opens `videos`).
- [ ] `npx svelte-check --threshold error` 0 errors; `npm test` exit 0.

**Verify:** `npx svelte-check --threshold error 2>&1 | tail -1 && npm test >/dev/null && echo ok` → `0 ERRORS`, `ok`.

**Steps:**

- [ ] **Step 1: PhotosPanel kind.** Add `kind = 'stills'` to the props (`{ compact = false, lead, kind = 'stills' }: { compact?: boolean; lead?: Snippet; kind?: 'stills' | 'clips' }`). Import `isStill, isClipInfo` from `../lib/photo-files`. Add `const mine = (p: PhotoInfo) => (kind === 'clips' ? isClipInfo(p) : isStill(p));` and `const listed = $derived(photos.list.filter(mine));`. Replace every read of `photos.list` that builds what the panel shows (`here`, the grouped list via `groupPhotos(...)`, counts, the full-view `ids`) with `listed`. In the `media.show` effect (line ~61), act only when the shown item is `mine` (else leave `media.show` for the other panel). Header title: `{kind === 'clips' ? 'Videos' : 'Photos'}`; for clips show `N clips · m:ss total` (sum of `seconds`, `clipLength`). Hide "Add photos…" for clips (Task 3 adds Record clip). Drop-zone: for clips accept `video/*`, for stills `image/*`.

- [ ] **Step 2: rows for clips.** Where the panel draws the grouped "every photo" layout (phone, and desktop with nothing picked), when `kind === 'clips'` draw rows instead of tiles:

```svelte
<div class="vlist">
  {#each groups as g (g.station)}
    <p class="grp"><b>{g.label}</b> · {g.items.length} {g.items.length === 1 ? 'clip' : 'clips'}</p>
    {#each g.items as p (p.id)}
      <button class="vrow" onclick={() => open(p)}>
        <span class="thumb">{#if !missing(p)}<video src={photos.urls[p.id]} muted playsinline preload="metadata" {@attach posterFrame(p.poster_at)}></video>{/if}<span class="len">{clipLength(p.seconds ?? 0)}</span></span>
        <span class="meta"><b>{p.caption || (p.station ? 'Untitled clip' : 'Not placed yet')}</b>{photoMeta(p)}<br />
          {#if photos.depth[p.id]}<span class="tag lidar">{depthBadge(photos.depth[p.id]!)}</span>{/if}
          {#if p.span && (p.span[0] > 0 || p.span[1] < (p.seconds ?? 0))}<span class="tag trim">Trimmed {clipTimeText(p.span[0])}–{clipTimeText(p.span[1])}</span>{/if}
        </span>
      </button>
    {/each}
  {/each}
</div>
```

Use the panel's existing names for the group list, `open`, `missing`, `photoMeta`, `depthBadge` (check their exact signatures in the file and in `lib/depth-view.ts`; `depthBadge` may return the "LiDAR"/"Estimated" word — use it, or map measured→"LiDAR", estimated→"Estimated depth"). Import `clipTimeText` from `../lib/media-span`. Styles (sized for 44 pt rows):

```css
.vlist { display: flex; flex-direction: column; }
.grp { margin: 8px 4px 2px; font-size: 12px; color: var(--muted); }
.grp b { color: var(--text); }
.vrow { display: flex; gap: 10px; align-items: center; min-height: 64px; padding: 6px; border: 0; border-radius: 10px; background: none; color: var(--text); font: inherit; text-align: left; cursor: pointer; }
.vrow + .vrow { border-top: 1px solid var(--line); border-radius: 0; }
.thumb { position: relative; flex: none; width: 112px; aspect-ratio: 16 / 10; border-radius: 8px; overflow: hidden; background: #111; }
.thumb video { width: 100%; height: 100%; object-fit: cover; }
.len { position: absolute; right: 4px; bottom: 4px; padding: 1px 5px; border-radius: 4px; background: rgb(0 0 0 / 0.6); font-size: 11px; }
.meta { min-width: 0; font-size: 12px; color: var(--muted); }
.meta b { display: block; color: var(--text); font-size: 14px; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
.tag { display: inline-block; margin: 3px 4px 0 0; padding: 0 5px; border-radius: 4px; font-size: 10px; font-weight: 600; background: #8892a0; color: #111; }
.tag.lidar { background: #2fb36d; color: #062; }
.tag.trim { background: #f5c542; color: #111; }
```

- [ ] **Step 3: VideosPanel** — `apps/web/src/panels/VideosPanel.svelte`:

```svelte
<script lang="ts">
  // The Videos panel and the phone's Notebook › Videos (spec 2026-12-14-notebook-videos): the Photos panel listing
  // station clips only. A picked station's clips show large with the player; nothing picked, every clip as a row.
  import type { Snippet } from 'svelte';
  import PhotosPanel from './PhotosPanel.svelte';
  let { compact = false, lead }: { compact?: boolean; lead?: Snippet } = $props();
</script>

<PhotosPanel kind="clips" {compact} {lead} />
```

- [ ] **Step 4: Dock and phone.** In `lib/workspace.svelte.ts` import `VideosPanel` and add after `photos`: `videos: { title: 'Videos', component: VideosPanel, width: 420, openWithin: 'photos' },`. In `components/PhoneNotebook.svelte` add `import VideosPanel from '../panels/VideosPanel.svelte';` and `{ id: 'videos', title: 'Videos', panel: VideosPanel },` after photos in `VIEWS`.

- [ ] **Step 5: Counts.** In `ScreenMenu.svelte` `readNow`: `photos: safe(() => engine.photoList().filter(isStill).length), videos: safe(() => engine.photoList().filter(isClipInfo).length),` (import both from `../lib/photo-files`).

- [ ] **Step 6: Routing.** `lib/media-play.svelte.ts` `showClip(id)`: look the item up in `photos.list` (import `photos` from `./photos.svelte` and `isClipInfo` from `./photo-files`); `showPanel(p && isClipInfo(p) ? 'videos' : 'photos')`. Viewport3D line ~603: build the entries from the station's photos: a "Photos at X" entry if any `isStill`, a "Videos at X" entry (`showPanel('videos')`) if any `isClipInfo`.

- [ ] **Step 7:** svelte-check 0 errors, `npm test` exit 0. Commit the seven files: "feat(web): Videos, its own view on the phone and a desktop panel; Photos lists stills".

---

### Task 3: Taking things for a station

**Goal:** CameraButton/NoteButton take for a given station or ask the station after; Photos and Videos headers get Take photo / Record clip; a picked station's slide-up on Sketch gets Photo, Clip, Note.

**Files:**
- Modify: `apps/web/src/components/CameraButton.svelte`
- Modify: `apps/web/src/components/NoteButton.svelte`
- Create: `apps/web/src/components/StationAsk.svelte`
- Modify: `apps/web/src/panels/PhotosPanel.svelte` (header)
- Modify: `apps/web/src/components/PhoneObjectSettings.svelte`

**Acceptance Criteria:**
- [ ] `CameraButton` props `station?: { id: string; label: string }`, `mode?: 'both' | 'photo' | 'clip'`, `ask?: boolean`, `label?: string`; defaults keep today's behaviour exactly (Survey and Sketch bars unchanged).
- [ ] With `station`: saved at that station (`{ station: id, label: '', trip: cave.trip }`), the clip recorder's guidance uses `station.label` and its neighbours; the button is enabled without a standing station.
- [ ] With `ask`: after the shot/recording the file is held and `StationAsk` opens ("Which station is this at?" / "…clip at?") with nothing chosen; Keep is disabled until a chip or Other… choice; Keep saves there and opens the usual PhotoSheet; Cancel keeps it held with a "Choose station" retry on the button's message.
- [ ] `NoteButton` `station?` records at that station's label.
- [ ] Phone Notebook › Photos header: "Take photo" (`CameraButton mode="photo" ask scope="photos"`); Notebook › Videos header: "Record clip" (`mode="clip" ask`). Desktop panels show them too only when a camera exists (keep it simple: show on the phone only, `phone.on`).
- [ ] Phone slide-up for one picked station while `phone.tab === 'sketch'`: a row of Photo, Clip, Note buttons for that station, scope `phone.sketch`.
- [ ] svelte-check 0 errors; `npm test` exit 0.

**Verify:** `npx svelte-check --threshold error 2>&1 | tail -1 && npm test >/dev/null && echo ok`.

**Steps:**

- [ ] **Step 1: StationAsk** — `apps/web/src/components/StationAsk.svelte`:

```svelte
<script lang="ts">
  // "Which station is this at?" (spec 2026-12-14-notebook-videos, decisions 7 and 8): after a photo or clip taken from
  // Notebook › Photos or Videos. Nothing is chosen: the station stood at and its neighbours are offered, Other… picks
  // any station; Keep is greyed until one is chosen. Cancel keeps the picture held by its button.
  import { engine } from '../lib/engine';
  import { cave } from '../lib/cave.svelte';
  import { survey } from '../lib/survey.svelte';
  import { stationChoices } from '../lib/photo-files';

  let { what, onkeep, oncancel }: { what: 'photo' | 'clip'; onkeep: (station: { id: string; label: string }) => void; oncancel: () => void } = $props();
  const all = $derived((void cave.version, engine.scene(cave.adjusted).stations.map((s) => ({ id: s.id, label: s.label }))));
  const chips = $derived.by(() => {
    let n = { forward: '', rear: '' };
    try { n = engine.stationNeighbours(survey.standing); } catch { /* none */ }
    return stationChoices(survey.standing, n).map((l) => all.find((s) => s.label === l)).filter((s): s is { id: string; label: string } => !!s);
  });
  let chosen = $state<{ id: string; label: string } | null>(null);
  let other = $state(false);
  let find = $state('');
  const found = $derived(all.filter((s) => s.label.toLowerCase().includes(find.trim().toLowerCase())).slice(0, 40));
</script>

<div class="veil" role="presentation" onclick={oncancel}></div>
<div class="ask" role="dialog" aria-label="Which station">
  <div class="hd">
    <b>Which station is this {what === 'clip' ? 'clip ' : ''}at?</b>
    <span class="grow"></span>
    <button class="cancel" onclick={oncancel}>Cancel</button>
    <button class="keep" disabled={!chosen} onclick={() => chosen && onkeep(chosen)}>Keep</button>
  </div>
  <div class="chips">
    {#each chips as s (s.id)}
      <button class="chip" class:on={chosen?.id === s.id} onclick={() => ((chosen = s), (other = false))}>{s.label}{s.label === survey.standing ? ' (standing)' : ''}</button>
    {/each}
    <button class="chip" class:on={other} onclick={() => (other = !other)}>Other…</button>
  </div>
  {#if other}
    <input class="find" type="search" placeholder="Find a station" bind:value={find} aria-label="Find a station" />
    <div class="list">
      {#each found as s (s.id)}<button class="chip" class:on={chosen?.id === s.id} onclick={() => (chosen = s)}>{s.label}</button>{/each}
    </div>
  {/if}
</div>

<style>
  .veil { position: fixed; inset: 0; z-index: 70; background: rgb(0 0 0 / 0.45); }
  .ask { position: fixed; left: 0; right: 0; bottom: 0; z-index: 71; max-height: 70dvh; overflow-y: auto; padding: 8px 10px calc(14px + env(safe-area-inset-bottom)); background: var(--panel); border-top: 1px solid var(--line); border-radius: 16px 16px 0 0; }
  .hd { display: flex; align-items: center; gap: 8px; min-height: 44px; }
  .grow { flex: 1; }
  .cancel, .keep { min-height: 40px; padding: 0 14px; border-radius: 20px; font: inherit; }
  .cancel { border: 1px solid var(--line); background: none; color: var(--text); }
  .keep { border: 0; background: var(--accent); color: #fff; font-weight: 600; }
  .keep:disabled { opacity: 0.4; }
  .chips, .list { display: flex; flex-wrap: wrap; gap: 6px; margin-top: 8px; }
  .chip { min-height: 40px; padding: 0 14px; border: 1px solid var(--line); border-radius: 20px; background: none; color: var(--text); font: inherit; }
  .chip.on { background: var(--accent); border-color: var(--accent); color: #fff; }
  .find { width: 100%; margin-top: 8px; min-height: 40px; padding: 0 10px; border: 1px solid var(--line); border-radius: 8px; font-size: 16px; }
</style>
```

- [ ] **Step 2: CameraButton.** Props: `let { scope, strip = false, station, mode = 'both', ask = false, label }: { scope: Scope; strip?: boolean; station?: { id: string; label: string }; mode?: 'both' | 'photo' | 'clip'; ask?: boolean; label?: string } = $props();`. Derived `const at = $derived(station?.label ?? survey.standing);` and `const target = () => (station ? { station: station.id, label: '', trip: cave.trip } : standingTarget(survey, cave.trip));`.
  - `save(...)`: for a new photo use `target()` (with `by`) instead of `standingTarget(...)`.
  - `recordVideo`: neighbours and `current` from `at` (`engine.stationNeighbours(at)`, `current: at`); `forward` uses `survey.state.to` only when no `station` is given.
  - `press()`: `mode === 'photo'` → `open('', 'image/*')`; `mode === 'clip'` → `recorder ? void recordVideo('') : open('', 'video/*')`; `'both'` → today's code.
  - Button: `disabled={!ask && !at}`; aria-label/title name `at` (or "a station you choose after" when `ask`); text in strip mode is `label ?? 'Photo'`; icon `Video` when `mode === 'clip'`.
  - Ask mode: add `let held = $state<{ file: File; aim: Aim; raw: RawTrack | null; depth: Uint8Array | null } | null>(null);`. In `got()` and `recordVideo()`, when `ask && !retaking`/`photo === ''`, set `held = { file, aim, raw, depth }` instead of `save(...)`. Render `{#if held}<StationAsk what={held.file.type.startsWith('video') ? 'clip' : 'photo'} onkeep={(s) => keepAt(s)} oncancel={() => (message = 'Not kept yet: choose its station')} />{/if}` and a function `keepAt(s)` that calls `addPhotos([held.file], { station: s.id, label: '', trip: cave.trip, by }, scope, held.aim, held.raw, held.depth)` the same way `save` does (reuse: give `save` an optional `to` target param), clears `held`, opens the sheet. While `held` and the ask is closed, the message shows a "Choose station" button that reopens it (`asking = true`): keep a `let asking = $state(false)` set true when held is set and on that button; render StationAsk when `held && asking`; Cancel sets `asking = false` (the picture stays held).
- [ ] **Step 3: NoteButton.** Prop `station?: { id: string; label: string }`; `const at = $derived(station?.label ?? survey.standing);` used in `startNote({ label: at, ... })`, the aria-label and `disabled`.
- [ ] **Step 4: Notebook headers.** In `PhotosPanel.svelte`'s `.bar`, when `phone.on`: for `kind === 'stills'` `<CameraButton scope="photos" mode="photo" ask strip label="Take photo" />`; for `kind === 'clips'` `<CameraButton scope="photos" mode="clip" ask strip label="Record clip" />`.
- [ ] **Step 5: Slide-up row.** In `PhoneObjectSettings.svelte`, when the pick is exactly one station (`pickKind === 'station'` with one subject; use the file's own names) and `phone.tab === 'sketch'`, render under the header:

```svelte
<div class="take">
  <CameraButton scope={phone.sketch} mode="photo" strip station={{ id: st.id, label: st.label }} label="Photo" />
  <CameraButton scope={phone.sketch} mode="clip" strip station={{ id: st.id, label: st.label }} label="Clip" />
  <NoteButton scope={phone.sketch} strip station={{ id: st.id, label: st.label }} />
</div>
```

with `.take { display: grid; grid-template-columns: repeat(3, 1fr); gap: 8px; padding: 0 var(--p-pad) var(--p-gap); }` and `.take :global(.cam), .take :global(.cam > button), .take :global(button) { width: 100%; min-height: 56px; }`. `st` is the picked station's id and label (from the subject's data). Check `NoteButton` has a `strip` prop; if not, use it without.
- [ ] **Step 6:** svelte-check 0 errors, `npm test` exit 0. Commit the five files: "feat(web): take a photo, clip or note for a picked station, or choose the station after".

---

### Task 3b: Slide-up essentials and the ⋯ sheet (phone)

**Goal:** A picked station, leg or splay's phone slide-up shows only its essentials; ⋯ opens every setting in a full-screen sheet.

**Files:**
- Modify: `apps/web/src/components/PhoneObjectSettings.svelte`
- Modify: `apps/web/src/components/CommonProps.svelte` (an `only` filter and an inside-label look for number fields)

**Acceptance Criteria:**
- [ ] One station picked: the slide-up shows the header (title, meta, ⋯, Done), the Photo · Clip · Note row (Sketch screens, from Task 3), the four wall lengths in one row reading `L 3`, `R 4`, `U 7`, `D 1` (letter inside the box at the left, number right, no label row), and the Note. Nothing else.
- [ ] One leg or splay picked: header, then Tape, Az, Inc in one row (labels inside, left), and the Note. Nothing else.
- [ ] ⋯ opens a full-screen sheet (over the screen, under the top bar) with every registry setting for the pick as today's slide-up draws them, plus its undo/redo and actions; its Done closes it back to the slide-up.
- [ ] Several picked, or another kind: unchanged.
- [ ] Edits in the slide-up and the sheet are the same registry writes (one undo step each, the same scope as today).
- [ ] Desktop ribbon unchanged. svelte-check 0 errors; `npm test` exit 0.

**Verify:** `npx svelte-check --threshold error 2>&1 | tail -1 && npm test >/dev/null && echo ok`; by hand at 375 × 812.

**Steps:**
- [ ] **Step 1:** `CommonProps.svelte` gains `only?: string[]` (render only these property ids, in this order, ungrouped, in one row when they are all numbers) and `inside?: boolean` (a number/length/angle field shows its short label inside the box at the left: `L`, `R`, `U`, `D`; `Tape`, `Az`, `Inc`). Find the registry ids of the station's four wall lengths, the note, and a shot's tape/azimuth/inclination in `lib/property-defs.ts` and `lib/shot-props.ts` (read them; do not guess). Short labels come from a small map in the component (`{ left: 'L', ... }`) keyed by property id.
- [ ] **Step 2:** `PhoneObjectSettings.svelte`: when the pick is exactly one station, leg or splay, draw the essentials with `<CommonProps ... only={ESSENTIALS[kind]} inside />` and a ⋯ button in the header; `let full = $state(false)`; when `full`, draw a fixed full-screen sheet (top: under the phone top bar, `calc(46px + env(safe-area-inset-top))`, to the bottom, scrolling) holding today's full content (the existing body markup for that pick, unchanged) with a header "<title> · all settings" and Done (`full = false`). Reset `full` when the pick changes.
- [ ] **Step 3:** svelte-check, npm test; commit both files: "feat(web): a picked station, leg or splay shows its essentials; ⋯ opens every setting".

---

### Task 4: By hand and on the phone

**Goal:** Walk the spec's by-hand list in the simulator app and the desktop dev build; fix what does not match.

**Acceptance Criteria:**
- [ ] Simulator: Notebook › Videos lists Pitfall's clip as a row with length and LiDAR tag; Photos shows stills only; the menu's Photos/Videos counts match.
- [ ] Simulator: Sketch › Map, pick a station: Photo, Clip, Note appear in its slide-up.
- [ ] Simulator: Take photo / Record clip open the system chooser or recorder (no camera in the simulator: the chooser path); after a file is chosen the station sheet asks with Keep greyed.
- [ ] Desktop dev build: the Videos panel opens from View, shows rows with nothing picked.
- [ ] `npx svelte-check` 0 errors, `npm test` exit 0, `python3 tools/make_code_index.py --check` (repo root) exit 0.

**Verify:** the checks above plus the simulator screenshots.

**Steps:**
- [ ] Rebuild the simulator app (`cd apps/desktop && VITE_PASS_PUBLIC_KEY=local-test VITE_NO_UPDATE=1 npx tauri ios build --debug --target aarch64-sim`), launch, walk the list; fix and commit any mismatch.
