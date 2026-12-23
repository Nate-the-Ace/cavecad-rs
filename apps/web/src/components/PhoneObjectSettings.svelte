<script lang="ts">
  import { fly } from 'svelte/transition';
  import { cubicOut } from 'svelte/easing';
  // slides up from the bottom edge (and back down); no motion for people who ask for less
  const slide = { y: '100%', duration: typeof matchMedia === 'function' && matchMedia('(prefers-reduced-motion: reduce)').matches ? 0 : 240, easing: cubicOut };
  // The settings of the picked or selected object (a drawn line, symbol or text; a station, leg, splay) as a strip over
  // the bottom of the Sketch canvas: the same parts the ribbon's contextual tab shows on the desktop. It shows when
  // something is picked; Done puts it away (the object stays picked), and a long press on the object brings it back.
  import CommonProps from './CommonProps.svelte';
  import PanelUndo from './PanelUndo.svelte';
  import type { Scope } from '../lib/engine';
  import { loadSubjects } from '../lib/property-defs';
  import { cave, changed, selectedIds, setPick } from '../lib/cave.svelte';
  import { ArrowUpDown, Ellipsis, Play, Scissors, X } from '@lucide/svelte';
  import { applyStationSwap, stationSwaps, stationSwapTitle } from '../lib/station-swap';
  import { engine } from '../lib/engine';
  import { inspectorFor } from '../lib/inspectors';
  import { GROUPS } from '../lib/properties';
  import { clearSheetPick, sheetPickSubjects } from '../lib/sheet-pick.svelte';
  import PickWhat from './PickWhat.svelte';
  import MediaPlayer from './MediaPlayer.svelte';
  import PhotoView from './PhotoView.svelte';
  import CameraButton from './CameraButton.svelte';
  import NoteButton from './NoteButton.svelte';
  import { noteTitle } from '../lib/voice-files';
  import type { PhotoSubject, VoiceSubject } from '../lib/property-defs';
  import { showPanel } from '../lib/workspace.svelte';
  import { isStampKind } from '../lib/symbols';
  import { isFillKind } from '../lib/fills';
  import { phone } from '../lib/phone.svelte';
  import type { PickKind } from '../lib/cave.svelte';

  /** Which picked kinds this strip shows: the Survey screen's shows `trip` and `member`; the Sketch's (empty) everything else. */
  let { kinds = [] }: { kinds?: string[] } = $props();
  const SURVEY_KINDS = ['trip', 'member'];
  const shows = (k: string) => (kinds.length ? kinds.includes(k) : !SURVEY_KINDS.includes(k));

  const ids = $derived.by(() => {
    void cave.also;
    return selectedIds();
  });
  const infos = $derived.by(() => {
    void cave.version;
    return ids.map((id) => engine.lineInfo(id)).filter((i): i is NonNullable<ReturnType<typeof engine.lineInfo>> => !!i);
  });
  const pickKind = $derived(cave.pick.kind as Exclude<PickKind, ''> | '');
  // the survey things picked (stations, legs, splays) and the drawn objects selected can be several at once: a lone drawn
  // object is 'selection', a lone survey thing is 'pick', anything more is 'multi'
  const picks = $derived(cave.picks);
  const stationIds = $derived(picks.filter((p) => p.kind === 'station').map((p) => p.id));
  const shotIds = $derived(picks.filter((p) => p.kind === 'leg' || p.kind === 'splay').map((p) => p.id));
  const scanIds = $derived(picks.filter((p) => p.kind === 'scan').map((p) => p.id));
  const photoIds = $derived(picks.filter((p) => p.kind === 'photo').map((p) => p.id));
  const voiceIds = $derived(picks.filter((p) => p.kind === 'voice').map((p) => p.id));
  const measureIds = $derived(picks.filter((p) => p.kind === 'measure').map((p) => p.id));
  const frameIds = $derived(picks.filter((p) => p.kind === 'viewframe').map((p) => p.id));
  const gridIds = $derived(picks.filter((p) => p.kind === 'sectiongrid').map((p) => p.id));
  const sheetIds = $derived(picks.filter((p) => p.kind === 'sheet').map((p) => p.id));
  /** Lines show only on the Sketch's strip. */
  const lines = $derived(kinds.length ? [] : infos);
  const mode = $derived(cave.tool || picks.some((p) => !shows(p.kind)) ? '' : lines.length + picks.length === 0 ? '' : picks.length === 0 ? 'selection' : lines.length === 0 && picks.length === 1 ? 'pick' : 'multi');
  /** Everything in a mixed selection, as the property registry reads it (lib/property-defs.ts). */
  const subjects = $derived.by(() => {
    void cave.version;
    // lines, symbols and words picked on a sheet (the Sheets screen): their Look, as the desktop's "Picked on sheet" tab
    if (mode === 'pick' && pickKind === 'sheetlines') return sheetPickSubjects();
    return mode !== '' ? loadSubjects({ stations: stationIds, shots: shotIds, drawn: kinds.length ? [] : ids, scans: scanIds, photos: photoIds, voiceNotes: voiceIds, measures: measureIds, trips: picks.filter((p) => p.kind === 'trip').map((p) => p.id), members: picks.filter((p) => p.kind === 'member').map((p) => p.id), scanPages: picks.filter((p) => p.kind === 'scanpage').map((p) => p.id), frames: frameIds, grids: gridIds, sheets: sheetIds, halo: picks.some((p) => p.kind === 'halo') }) : [];
  });
  /** The picked photos, clips and voice notes: one gets its player (a clip with its picture) or View; several get a row each. */
  // one picked station on Sketch: Photo, Clip and Note for it (spec 2026-12-14-notebook-videos, "Taking things for a station")
  const takeAt = $derived.by(() => {
    if (mode !== 'pick' || pickKind !== 'station' || phone.tab !== 'sketch') return null;
    const s = subjects.find((x) => x.type === 'station');
    return s && s.type === 'station' ? { id: s.id, label: s.data.label } : null;
  });
  const mediaSubs = $derived(subjects.filter((s): s is PhotoSubject | VoiceSubject => s.type === 'photo' || s.type === 'voice'));
  const isClipS = (s: PhotoSubject | VoiceSubject): boolean => s.type === 'photo' && s.data.seconds !== null;
  const mediaName = (s: PhotoSubject | VoiceSubject): string => (s.type === 'voice' ? noteTitle(s.data) : `${s.data.seconds !== null ? 'Clip' : 'Photo'} at ${s.data.station_label || 'no station yet'}`);
  /** The full viewer opened from the strip (View, or a clip's play button when several are picked). */
  let viewer = $state<{ ids: string[]; start: string } | null>(null);
  /** The picked photos and clips, in pick order: the viewer swipes between them. */
  const viewIds = (): string[] => mediaSubs.filter((m) => m.type === 'photo').map((m) => m.id);
  const count = (n: number, one: string, many: string) => (n ? [`${n} ${n === 1 ? one : many}`] : []);
  const multiTitle = $derived([...count(stationIds.length, 'station', 'stations'), ...count(shotIds.length, 'leg or splay', 'legs and splays'), ...count(infos.length, 'drawn object', 'drawn objects'), ...count(scanIds.length, 'scan', 'scans'), ...count(photoIds.length, 'photo', 'photos'), ...count(voiceIds.length, 'voice note', 'voice notes'), ...count(measureIds.length, 'measurement', 'measurements'), ...count(frameIds.length, 'viewframe', 'viewframes'), ...count(gridIds.length, 'section grid', 'section grids'), ...count(sheetIds.length, 'sheet', 'sheets')].join(', '));
  const alike = $derived(infos.every((i) => i.kind === infos[0]?.kind));
  const kind = $derived(infos[0]?.kind ?? '');
  // what the thing is called: a symbol is a "Symbol" and which one it is, a line is a "Line" and which type, and so on
  const names = $derived.by(() => {
    void cave.version;
    const m = new Map<string, string>();
    try {
      for (const g of engine.drawToolGroups()) for (const t of g.tools) m.set(t.key, t.label);
      for (const sy of engine.symbols()) m.set(sy.key, sy.name);
    } catch {
      /* the engine is not ready: the type just goes unnamed */
    }
    return m;
  });
  const category = (k: string) => (isStampKind(k) ? 'Symbol' : k === 'callout' ? 'Callout' : k === 'text' ? 'Text' : isFillKind(k) ? 'Area' : 'Line');
  const plural = (k: string, n: number) => ({ Symbol: 'symbols', Callout: 'callouts', Text: 'texts', Area: 'areas', Line: 'lines' })[category(k)] ?? 'objects';
  const sameCategory = $derived(infos.every((i) => category(i.kind) === category(infos[0]?.kind ?? '')));
  // several things selected: "Multiple", and below it only what they can all be changed together by
  // a picked station, leg or splay is drawn from the property registry (CommonProps), as on the desktop ribbon;
  // other picked things (a scan, photo, voice note, halo ...) keep a tab of their own (lib/inspectors.ts)
  const REGISTRY_NAMES: Record<string, string> = { station: 'Station', leg: 'Leg', splay: 'Splay', photo: 'Photo', voice: 'Voice note', trip: 'Trip', member: 'Team member', scanpage: 'Scan page', scan: 'Scan', halo: 'Rock halo', viewframe: 'Viewframe', sectiongrid: 'Section grid', sheet: 'Sheet' };
  const registryPick = $derived(mode === 'pick' && pickKind in REGISTRY_NAMES);
  // one picked station, leg or splay: the strip shows only what is changed often; ⋯ opens every setting in a full sheet
  // (spec 2026-12-14-notebook-videos, "The slide-up of a picked station, leg or splay")
  const ESSENTIALS: Record<string, string[]> = {
    station: ['station.left', 'station.right', 'station.up', 'station.down', 'note'],
    leg: ['shot.distance', 'shot.azimuth', 'shot.inclination', 'note'],
    splay: ['shot.distance', 'shot.azimuth', 'shot.inclination', 'note'],
  };
  const essentials = $derived(registryPick && pickKind in ESSENTIALS ? ESSENTIALS[pickKind] : null);
  /** Every setting of the pick, full screen (the ellipsis button). */
  let full = $state(false);
  const title = $derived(
    mode === 'pick' && pickKind ? (REGISTRY_NAMES[pickKind] ?? inspectorFor(pickKind)?.title ?? '') : mode === 'multi' || infos.length > 1 ? 'Multiple' : category(kind),
  );
  /** The full sheet's title names the thing, as the slide-up's header does: "Station A1", "Leg A1 → A2", "Splay at A1". */
  const fullTitle = $derived.by(() => {
    const s = subjects[0];
    if (s?.type === 'station') return `${title} ${(s.data as { label: string }).label}`;
    if (s?.type === 'shot') {
      const d = s.data as { from: string; to: string; splay: boolean };
      return d.splay ? `${title} at ${d.from}` : `${title} ${d.from} → ${d.to}`;
    }
    return title;
  });
  /** Which kind of symbol, line or area it is (blank for a mixed selection or a kind with no name). */
  const subtitle = $derived(
    mode === 'multi' ? multiTitle : mode !== 'selection' ? '' : infos.length > 1 ? `${infos.length} ${sameCategory ? plural(kind, infos.length) : 'objects'}${alike ? `: ${names.get(kind) ?? ''}` : ''}` : (names.get(kind) ?? ''),
  );

  // a new thing picked shows its settings
  const key = $derived(mode === 'selection' ? `l:${ids.join(',')}` : mode === 'pick' ? `p:${cave.pick.kind}:${cave.pick.id}` : mode === 'multi' ? `m:${ids.join(',')}|${picks.map((p) => p.id).join(',')}` : '');
  // (only a different pick: while a drawing tool runs the strip hides and `key` is empty, and when the tool ends the
  // same selection comes back; that is not a new pick and must not slide the strip up)
  let last = '';
  $effect(() => {
    if (key && key !== last) phone.objectSettings = true;
    if (key) last = key;
    else if (!cave.tool) last = ''; // nothing picked (not just a tool running): picking it again is a new pick
  });

  // a picked station, leg, splay or scan keeps its Note in the registry like everything else: the inspector's own
  // hand-built note boxes are left out here, and the Note is drawn once, from CommonProps
  const NOTE_PARTS = new Set(['note', 'notes']);
  // the on-screen keyboard covers the bottom of the page: lift the strip by what it covers so a note being typed stays in view
  let lift = $state(0);
  $effect(() => {
    const vv = typeof window !== 'undefined' ? window.visualViewport : null;
    if (!vv) return;
    const measure = () => (lift = Math.max(0, Math.round(window.innerHeight - vv.height - vv.offsetTop)));
    measure();
    vv.addEventListener('resize', measure);
    vv.addEventListener('scroll', measure);
    return () => {
      vv.removeEventListener('resize', measure);
      vv.removeEventListener('scroll', measure);
    };
  });
  // after a Note is written, Undo and Redo for the histories it went to stay within reach, also once Done has put the strip away
  let saved = $state<{ scope: Scope; label: string }[]>([]);
  $effect(() => {
    void key;
    saved = [];
    full = false;
  });
  // Done puts the strip away; what is picked on a sheet is let go as well, as the desktop tab's Done does
  const done = () => {
    phone.objectSettings = false;
    if (pickKind === 'sheetlines') clearSheetPick();
  };
  const remove = () => {
    const doomed = selectedIds();
    cave.selected = '';
    for (const id of doomed) engine.deleteLine(id);
    cave.version += 1;
  };
  const own = $derived(pickKind && !registryPick ? inspectorFor(pickKind) : undefined);
  const Inspector = $derived(own?.component ?? null);
  /** A group of a tab of its own that is a group of the property registry: drawn by CommonProps, as everything else here. */
  const isRegistryGroup = (part: string) => (GROUPS as readonly string[]).includes(part);
  const ownHasInfo = $derived(!!own?.groups.some((g) => g.part === 'info'));
  /** Shows the picked station's cross section. */
  const section = () => (showPanel('section'), (cave.station = cave.pick.id), (full = false));
  // Station swap, as in the desktop line tab (lib/station-swap.ts): offered when a Map line is selected
  const mapLines = $derived(infos.some((i) => i.view === 'map'));
  const swaps = $derived.by(() => {
    void cave.version;
    return mapLines ? stationSwaps(ids, cave.adjusted) : [];
  });
  let swapMsg = $state('');
  $effect(() => {
    void key;
    swapMsg = '';
  });
  function stationSwap() {
    swapMsg = applyStationSwap(swaps, cave.adjusted);
    changed();
  }
</script>

{#if mode && phone.objectSettings}
  <div class="strip" role="group" aria-label="Object settings" style:bottom="{lift}px" style:max-height={lift ? `calc(100% - ${lift}px)` : null} transition:fly={slide}>
    <header>
      <strong>{title}</strong>
      {#if subtitle}<span class="what">{subtitle}</span>{/if}
      {#if registryPick}<span class="hinfo"><PickWhat {subjects} kindName={(k) => k} /></span>
      {:else if mode === 'pick' && Inspector && pickKind && ownHasInfo}<span class="hinfo"><Inspector part="info" kind={pickKind} /></span>{/if}
      <span class="acts">
        {#if mode === 'selection'}<button class="del" onclick={remove}>Delete</button>{/if}
        {#if essentials}<button class="more" aria-label="All settings" title="All settings" onclick={() => (full = true)}><Ellipsis size={18} /></button>{/if}
        <button class="done" onclick={done}>Done</button>
      </span>
    </header>
    {#if takeAt}
      <div class="take" role="group" aria-label="Take for {takeAt.label}">
        <CameraButton scope={phone.sketch} mode="photo" strip station={takeAt} label="Photo" />
        <CameraButton scope={phone.sketch} mode="clip" strip station={takeAt} label="Clip" />
        <NoteButton scope={phone.sketch} strip station={takeAt} />
      </div>
    {/if}
    <div class="body" class:pick={mode === 'pick'}>
      {#if (registryPick || mode === 'multi') && mediaSubs.length === 1}
        {@const m = mediaSubs[0]}
        <section class="media">
          {#if m.type === 'voice' || isClipS(m)}<MediaPlayer subject={m} picture={m.type === 'photo'} />{/if}
          {#if m.type === 'photo'}<button class="tool" onclick={() => (viewer = { ids: [m.id], start: m.id })}>View</button>{/if}
        </section>
      {:else if (registryPick || mode === 'multi') && mediaSubs.length > 1}
        <section class="media">
          {#each mediaSubs as m (m.id)}
            <div class="mrow">
              {#if m.type === 'voice'}<MediaPlayer subject={m} mini />
              {:else}<button class="tool one" aria-label={`Play ${mediaName(m)}`} onclick={() => (viewer = { ids: viewIds(), start: m.id })}><Play size={16} /></button>{/if}
              <span class="mname">{mediaName(m)}</span>
            </div>
          {/each}
        </section>
      {/if}
      {#if mode === 'selection'}
        <section><CommonProps subjects={subjects} onwrite={(s) => (saved = s)} /></section>
        {#if mapLines}
          <section class="swap">
            <button class="tool" disabled={!swaps.length} title={stationSwapTitle(!!swaps.length)} onclick={stationSwap}>
              <ArrowUpDown size={20} strokeWidth={1.6} />
              <span>Station swap</span>
            </button>
            {#if swapMsg}<span class="msg" role="status">{swapMsg}</span>{/if}
          </section>
        {/if}
      {:else if mode === 'multi'}
        <section>
          <CommonProps subjects={subjects} onwrite={(s) => (saved = s)} />
        </section>
      {:else if essentials}
        <section><CommonProps {subjects} only={essentials} inside undo={false} onwrite={(s) => (saved = s)} /></section>
      {:else if registryPick}
        {@render everything()}
      {:else if own && Inspector && pickKind}
        <!-- the header's Done stands for a tab's own Done; its registry groups come from CommonProps -->
        {#each own.groups.filter((g) => g.part !== 'info' && g.part !== 'done' && !NOTE_PARTS.has(g.part)) as g (g.part)}
          {#if isRegistryGroup(g.part)}
            {#if subjects.length}<section><CommonProps {subjects} group={g.part} onwrite={(s) => (saved = s)} /></section>{/if}
          {:else}<section><h4>{g.name}</h4><Inspector part={g.part} kind={pickKind} /></section>{/if}
        {/each}
      {/if}
    </div>
  </div>
{/if}

{#snippet everything()}
  <section><CommonProps {subjects} onwrite={(s) => (saved = s)} /></section>
  {#if pickKind === 'station'}
    <section class="swap">
      <button class="tool" title="Show this station's cross section" onclick={section}><Scissors size={20} strokeWidth={1.6} /><span>Section</span></button>
    </section>
  {/if}
{/snippet}

{#if full && essentials && mode === 'pick'}
  <!-- every setting of the picked station, leg or splay, as the slide-up drew them before: over the screen, under the top bar -->
  <div class="full" role="dialog" aria-label="{fullTitle} · all settings">
    <header>
      <strong>{fullTitle} · all settings</strong>
      <span class="acts"><button class="done" onclick={() => (full = false)}>Done</button></span>
    </header>
    <div class="body pick">{@render everything()}</div>
  </div>
{/if}

{#if mode && !phone.objectSettings && saved.length}
  <div class="saved" role="status" style:bottom="{lift}px" transition:fly={slide}>
    <span class="msg">Saved</span>
    {#each saved as u (u.scope)}<span class="u"><PanelUndo scope={u.scope} label={u.label} /></span>{/each}
    <button class="x" aria-label="Dismiss" onclick={() => (saved = [])}><X size={16} /></button>
  </div>
{/if}

{#if viewer}
  <!-- above the strip (z-index 31): the viewer is opened from it -->
  <div class="viewer"><PhotoView ids={viewer.ids} start={viewer.start} back="Back" onclose={() => (viewer = null)} /></div>
{/if}

<style>
  .strip { position: absolute; left: 0; right: 0; bottom: 0; max-height: 75%; display: flex; flex-direction: column; background: var(--panel); border-top: 1px solid var(--line); z-index: 31; touch-action: pan-y; }
  .take { display: grid; grid-template-columns: repeat(3, 1fr); gap: 8px; padding: 0 var(--p-pad) var(--p-gap); flex: none; }
  .take :global(.cam), .take :global(.note) { width: 100%; }
  .take :global(.cam > button), .take :global(.note > button) { width: 100%; min-height: 56px; border: 1px solid var(--line); border-radius: var(--p-radius, 8px); background: none; color: var(--text); font: inherit; }
  .take :global(.msg button) { width: auto; min-height: 0; }
  .take :global(.note > button.rec) { background: #d92d20; border-color: #d92d20; color: #fff; }
  .saved { position: absolute; left: 0; right: 0; bottom: 0; display: flex; align-items: center; gap: 8px; min-height: var(--p-row); padding: 0 var(--p-gap) 0 var(--p-pad); background: var(--panel); border-top: 1px solid var(--line); z-index: 31; font-size: var(--p-font); }
  .saved .msg { flex: 1; color: var(--muted); }
  .saved .u { display: inline-flex; gap: 4px; }
  .saved .u :global(button), .saved .x { min-width: var(--p-hit); min-height: var(--p-hit); border: 0; border-radius: var(--p-radius); background: var(--panel-2); color: var(--text); display: inline-grid; place-items: center; font: inherit; }
  /* the Sketch canvas hides its own Undo/Redo (the header has them); these two places show the per-scope ones, which the header cannot reach */
  div.strip :global(button[aria-label^='Undo']), div.strip :global(button[aria-label^='Redo']), div.full :global(button[aria-label^='Undo']), div.full :global(button[aria-label^='Redo']), div.saved :global(button[aria-label^='Undo']), div.saved :global(button[aria-label^='Redo']) { display: inline-grid; place-items: center; min-width: var(--p-hit); min-height: var(--p-hit); border: 0; border-radius: var(--p-radius); background: var(--panel-2); color: var(--text); }
  div.strip :global(button[aria-label^='Undo']:disabled), div.strip :global(button[aria-label^='Redo']:disabled), div.full :global(button[aria-label^='Undo']:disabled), div.full :global(button[aria-label^='Redo']:disabled) { opacity: 0.4; }
  .saved .u :global(button:disabled) { opacity: 0.4; }
  header { display: flex; align-items: center; justify-content: space-between; min-height: var(--p-row); padding: 0 var(--p-gap) 0 var(--p-pad); flex: none; font-size: var(--p-font); }
  /* the picked thing's name, elevation and legs sit on the title's line */
  .what { flex: 1 1 0; min-width: 0; margin: 0 var(--p-gap); color: var(--muted); font-size: var(--p-font); white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .hinfo { flex: 1 1 0; min-width: 0; margin: 0 var(--p-gap); overflow: hidden; }
  .hinfo :global(.col.info) { flex-direction: row; flex-wrap: nowrap; align-items: baseline; gap: 0 8px; height: auto; min-width: 0; white-space: nowrap; font-size: var(--p-font-small); }
  .hinfo :global(.col.info .row) { height: auto; gap: 6px; min-width: 0; }
  .hinfo :global(.col.info .row:first-child) { flex: 0 1 auto; max-width: 60%; overflow: hidden; }
  .hinfo :global(.col.info .row:first-child .label) { overflow: hidden; text-overflow: ellipsis; }
  .hinfo :global(.col.info .row:last-child) { flex: 1 1 0; overflow: hidden; text-overflow: ellipsis; }
  .hinfo :global(.label) { font-size: var(--p-font); }
  .acts { display: flex; gap: var(--p-gap); }
  button { min-height: var(--p-row); min-width: 64px; border: 0; border-radius: var(--p-radius); background: var(--panel-2); color: var(--text); font: inherit; touch-action: manipulation; }
  .done { background: var(--accent); color: #fff; font-weight: 600; }
  /* everything is meant to fit with no scrolling: the groups flow side by side and wrap, and the ribbon-sized buttons shrink to a touch row */
  .body { display: flex; flex-wrap: wrap; align-items: flex-start; gap: 0 var(--p-pad); padding: 0 var(--p-gap) var(--p-gap); font-size: var(--p-font-small); min-height: 0; overflow-y: auto; }
  section { padding: 2px 0 4px; min-width: 0; }
  .body :global(.col), .body :global(.notes), .body :global(.note) { min-width: 0; height: auto; }
  .body :global(.walls), .body :global(.grid) { height: auto; }
  .body :global(.btns) { height: auto; flex-wrap: wrap; }
  /* a picked station or shot: no group headings, and each group is one or two lines across the whole strip */
  .body section { flex: 1 1 100%; padding: 1px 0; }
  .body h4 { display: none; }
  .body.pick :global(.col.info) { flex-direction: row; flex-wrap: wrap; align-items: baseline; gap: 0 10px; }
  .body.pick :global(.col .row) { height: auto; }
  .body.pick :global(.walls) { grid-template-columns: 1fr 1fr; grid-template-rows: auto auto; gap: 2px 10px; width: 100%; }
  .body.pick :global(.notes) { flex-direction: row; align-items: center; gap: 6px; }
  .body.pick :global(.notes select) { flex: 0 1 38%; }
  .body.pick :global(.notes input) { flex: 1 1 0; }
  .body.pick :global(.note) { width: 100%; }
  /* the picked station's and shot's own Undo/Redo repeat the pair under the Note (same history): drawn once */
  .body.pick :global(div.undo) { display: none; }
  .body.pick :global(.btns) { flex-wrap: nowrap; width: 100%; gap: var(--p-gap); }
  .body.pick :global(.btns .tool) { flex: 1 1 0; justify-content: center; padding: 0 4px; }
  .body.pick :global(.btns .tool span) { font-size: var(--p-font-small); }
  /* the same for lines, symbols, text, the halo, viewframes and shots: every group runs across the strip and wraps, with no ribbon-sized rows */
  .body :global(.sel), .body :global(.types), .body :global(.curve), .body :global(.halo), .body :global(.sliders), .body :global(.row) { flex-wrap: wrap; height: auto; gap: 4px 8px; width: 100%; }
  .body :global(.style) { display: flex; flex-wrap: wrap; align-items: center; height: auto; gap: 4px 8px; width: 100%; }
  .body :global(.detail), .body :global(.style .detail) { flex-direction: row; align-items: center; height: auto; gap: 6px; }
  .body :global(.detail input) { width: 5.5em; }
  .body :global(.words) { flex: 1 1 140px; width: auto; min-width: 0; }
  .body :global(.kind) { max-width: 100%; }
  .body :global(.tip), .body :global(.many), .body :global(.msg) { max-width: none; white-space: normal; }
  .body :global(.grid) { grid-template-columns: 1fr 1fr; grid-template-rows: none; width: 100%; gap: 4px 10px; }
  .body :global(.grid > span:empty) { display: none; }
  .body :global(.sliders label), .body :global(.col label) { width: 100%; justify-content: space-between; }
  /* a checkbox and its words stay together at the left (shot flags, notes), not pushed to opposite ends */
  .body :global(.note label), .body :global(.notes label), .body :global(.row label), .body :global(label.check) { width: auto; justify-content: flex-start; gap: 6px; }
  .body :global(.sliders input[type='range']) { flex: 1 1 0; width: auto; min-width: 0; }
  .body :global(.val) { min-width: 0; }
  .body :global(.tool) { height: var(--p-hit); min-height: 0; min-width: 0; flex-direction: row; gap: 6px; padding: 0 10px; }
  .swap { display: flex; align-items: center; gap: 8px; }
  .swap .tool { display: inline-flex; align-items: center; }
  .swap .tool:disabled { opacity: 0.45; }
  .media { display: flex; flex-direction: column; gap: 6px; }
  .media :global(.mp) { height: auto; }
  .media :global(.track) { flex: 1; width: auto; }
  .mrow { display: flex; align-items: center; gap: var(--p-gap); min-height: var(--p-row); }
  .mrow .one { min-width: var(--p-hit); }
  .mname { flex: 1; min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .viewer { position: relative; z-index: 41; }
  .more { min-width: var(--p-row); font-size: 20px; line-height: 1; }
  /* the full sheet sits over the phone's sheets, below the phone's top bar and under the screen menu's veil (60) */
  .full { position: fixed; left: 0; right: 0; top: calc(46px + env(safe-area-inset-top)); bottom: 0; z-index: 55; display: flex; flex-direction: column; background: var(--panel); border-top: 1px solid var(--line); }
  .full header { border-bottom: 1px solid var(--line); }
  .full .body { flex: 1 1 auto; align-content: flex-start; overflow-y: auto; padding-bottom: calc(var(--p-gap) + env(safe-area-inset-bottom)); }
  h4 { margin: 0 0 2px; font-size: var(--p-font-small); font-weight: 600; color: var(--muted); }
</style>
