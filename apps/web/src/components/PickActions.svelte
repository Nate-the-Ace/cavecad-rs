<script lang="ts">
  // The Actions group of a picked selection's tab (spec 2026-12-13-ribbon-registry, decision 5): only what applies to
  // the pick (lib/ribbon-groups.ts `actionsFor`). Each runs the same code the old hand-drawn tabs ran.
  import { Check, Merge, ArrowUpDown, Scissors, RefreshCw, Image as ImageIcon, Layers, BookOpen, ScanLine, Trash2, Users, UserMinus, Crosshair, Maximize2, ListChecks, SquarePlus } from '@lucide/svelte';
  import { moveToOtherLevel, otherLevelTitle } from '../lib/line-level';
  import PanelUndo from './PanelUndo.svelte';
  import { cave, changed, clearPick, option, requestRefit, selectIds } from '../lib/cave.svelte';
  import { engine } from '../lib/engine';
  import { showPanel } from '../lib/workspace.svelte';
  import { showClip } from '../lib/media-play.svelte';
  import { transcribeAgain, voice } from '../lib/voice.svelte';
  import { openPatternFor, patternFor } from '../lib/pattern-focus.svelte';
  import { applyStationSwap, stationSwaps, stationSwapTitle } from '../lib/station-swap';
  import { applyJoin, planJoin } from '../lib/join-apply';
  import { joinTitle } from '../lib/join';
  import { actionsFor, type PickFacts } from '../lib/ribbon-groups';
  import type { AnySubject, DrawnInfo } from '../lib/property-defs';
  import { deleteTripAsked } from '../lib/trip-actions';
  import { caverFocus } from '../lib/caver-focus.svelte';
  import { align, select, trimming } from '../lib/scans.svelte';
  import type { MemberSubject, ScanPageSubject } from '../lib/property-defs';
  import { addViewframe, pickFrame, vf } from '../lib/viewframe.svelte';
  import { doneGrid, grid, gridParams, shownStations } from '../lib/section-grid.svelte';
  import { splitFrame } from '../lib/sheet-props';

  let { subjects, facts }: { subjects: AnySubject[]; facts: PickFacts; part?: string } = $props();

  const acts = $derived(new Set(actionsFor(facts)));
  const lineIds = $derived(subjects.filter((s) => s.type === 'drawn').map((s) => s.id));
  const station = $derived(subjects.find((s) => s.type === 'station')?.id ?? '');
  const photoId = $derived(subjects.find((s) => s.type === 'photo')?.id ?? '');
  const voiceId = $derived(subjects.find((s) => s.type === 'voice')?.id ?? '');
  const frameIds = $derived(subjects.filter((s) => s.type === 'viewframe').map((s) => s.id));
  const gridIds = $derived(subjects.filter((s) => s.type === 'sectiongrid').map((s) => s.id));
  const sheetIds = $derived(subjects.filter((s) => s.type === 'sheet').map((s) => s.id));
  /** The picked frames by sheet. */
  const framesBySheet = $derived.by(() => {
    const m = new Map<string, string[]>();
    for (const id of frameIds) {
      const [sheet, frame] = splitFrame(id);
      m.set(sheet, [...(m.get(sheet) ?? []), frame]);
    }
    return m;
  });
  /** Delete never takes a sheet's last frame (decision 17). */
  const canDelete = $derived.by(() => {
    void cave.version;
    if (!acts.has('delete-frames')) return false;
    const all = engine.sheetsList();
    return [...framesBySheet].every(([sheet, ids]) => (all.find((d) => d.id === sheet)?.frames.length ?? 0) > ids.length);
  });
  /** Runs `each` over ids as one undo step; `ok` or the last error. */
  const allOf = (list: string[], each: (id: string) => string): string =>
    engine.editGroup(() => list.map(each).reduce((r, x) => (x === 'ok' ? r : x), 'ok'));
  function deleteFrames() {
    run(engine.editGroup(() => [...framesBySheet].map(([sheet, ids]) => engine.sheetRemoveFrames(sheet, ids)).reduce((r, x) => (x === 'ok' ? r : x), 'ok')));
    pickFrame('', '');
  }
  /** Pick stations: the grid's checklist and map clicks (its mode becomes Picked, starting from the stations shown). */
  function pickStations() {
    const g = gridIds[0];
    if (grid.picking) {
      grid.picking = false;
      return;
    }
    const p = gridParams(g);
    if (p && p.mode !== 'pick') {
      const r = engine.sheetGridSet(g, { mode: 'pick', stations: shownStations(g) });
      if (typeof r === 'string') return run(r);
    }
    grid.group = g;
    grid.picking = true;
    showPanel('sheet');
    changed();
  }
  function regenerate() {
    let kept = 0;
    const r = allOf(gridIds, (g) => {
      const out = engine.sheetGridSet(g, {});
      if (typeof out === 'string') return out;
      kept += out.kept.length;
      return 'ok';
    });
    run(r);
    if (r === 'ok' && kept) message = `${kept} sheet${kept === 1 ? '' : 's'} changed by hand kept as they are`;
  }
  function deleteGrids() {
    run(allOf(gridIds, (g) => engine.sheetRemoveGroup(g)));
    doneGrid();
    clearPick();
  }
  function addFrame() {
    const id = addViewframe(sheetIds[0]);
    if (id.startsWith('error')) return run(id);
    pickFrame(sheetIds[0], id);
    showPanel('sheet');
  }
  function deleteSheets() {
    run(allOf(sheetIds, (id) => engine.sheetRemove(id)));
    clearPick();
  }
  const tripIds = $derived(subjects.filter((s) => s.type === 'trip').map((s) => s.id));
  const members = $derived(subjects.filter((s): s is MemberSubject => s.type === 'member'));
  const page = $derived(subjects.find((s): s is ScanPageSubject => s.type === 'scanpage'));
  /** A trip's page or its scans, turned to that trip. */
  const openTrip = (trip: string, panel: 'notebook' | 'scans') => {
    cave.trip = trip;
    showPanel(panel);
  };
  function takeOff() {
    run(engine.editGroup(() => members.map((m) => engine.tripRemoveMember(m.data.trip, m.data.caver)).find((r) => r !== 'ok') ?? 'ok'));
    clearPick();
  }
  /** Align under map or Trim to outline on the picked page, in the Scans panel (its trips follow from its matches). */
  function openPage(mode: 'align' | 'trim') {
    const d = page?.data;
    if (!d) return;
    showPanel('scans');
    select(d.path);
    align.on = mode === 'align';
    trimming.on = mode === 'trim';
    trimming.draft = [];
  }
  const swaps = $derived.by(() => {
    void cave.version;
    return acts.has('station-swap') ? stationSwaps(lineIds, cave.adjusted) : [];
  });
  const levelTitle = $derived.by(() => {
    void cave.version;
    return acts.has('other-level') ? otherLevelTitle(lineIds[0]) : '';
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
    for (const s of subjects) {
      if (s.type !== 'drawn' || !(s.data as DrawnInfo).style) continue;
      const id = s.id;
      const out = engine.setLineStyle(id, '');
      if (out !== 'ok') r = out;
    }
    run(r);
  }
  const styled = $derived(subjects.some((s) => s.type === 'drawn' && (s.data as DrawnInfo).style));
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
  {#if acts.has('other-level')}
    <button class="tool" title={levelTitle} onclick={() => run(moveToOtherLevel(lineIds[0]))}><Layers size={22} strokeWidth={1.6} /><span>Other level</span></button>
  {/if}
  {#if acts.has('join')}
    <button class="tool" data-join disabled={!joins.length} title={joinTitle(lineIds.length, joins)} onclick={() => (message = applyJoin(lineIds))}><Merge size={22} strokeWidth={1.6} /><span>Join</span></button>
  {/if}
  <div class="col">
    {#if acts.has('edit-pattern') && target}
      <button class="small" onclick={() => openPatternFor(lineIds[0])} title="Open the Patterns panel on it, to change it in detail">{area ? (target.own ? 'Edit fill…' : 'Make a fill pattern…') : target.own ? 'Edit pattern…' : 'Make a pattern…'}</button>
    {/if}
    {#if acts.has('reset-style')}<button class="small" disabled={!styled} onclick={resetStyle} title="Back to what each one's type gives it">Reset style</button>{/if}
    {#if acts.has('add-arrow')}
      <button class="small" class:on={cave.arrowOp.id === lineIds[0] && cave.arrowOp.op === 'add'} title="Then press where the new arrow should touch (in any view)" onclick={() => arm('add')}>Add arrow</button>
      <button class="small" class:on={cave.arrowOp.id === lineIds[0] && cave.arrowOp.op === 'remove'} title="Then press the arrow to take off (a leader keeps at least one)" onclick={() => arm('remove')}>Remove arrow</button>
    {/if}
  </div>
  {#if acts.has('view')}
    <button class="tool" title="Show it large in the Photos panel (opens the panel)" onclick={() => showClip(photoId)}><ImageIcon size={22} strokeWidth={1.6} /><span>View</span></button>
  {/if}
  {#if acts.has('transcribe') && voice.speech}
    <button class="tool" disabled={voice.transcribing === voiceId} title="Make the text again in the note's language, on this device (one undo step in Notes)" onclick={async () => (message = await transcribeAgain(voiceId))}><RefreshCw size={22} strokeWidth={1.6} /><span>{voice.transcribing === voiceId ? 'Transcribing…' : 'Transcribe again'}</span></button>
  {/if}
  {#if acts.has('focus-inside')}
    <button class="tool" aria-pressed={vf.inside} title="Work inside the frame: drag pans its map, the wheel zooms it (or double-click inside the frame). Esc to come back out" onclick={() => (showPanel('sheet'), (vf.inside = !vf.inside))}><Maximize2 size={22} strokeWidth={1.6} /><span>{vf.inside ? 'Inside' : 'Focus inside'}</span></button>
  {/if}
  {#if acts.has('delete-frames')}
    <button class="tool" disabled={!canDelete} title={canDelete ? 'Delete the picked viewframes' : 'A sheet keeps at least one viewframe'} onclick={deleteFrames}><Trash2 size={22} strokeWidth={1.6} /><span>Delete</span></button>
  {/if}
  {#if acts.has('pick-stations')}
    <button class="tool" aria-pressed={grid.picking} title="Tick stations in the Sheet panel, or click them on the map" onclick={pickStations}><ListChecks size={22} strokeWidth={1.6} /><span>Pick stations</span></button>
  {/if}
  {#if acts.has('regenerate')}
    <button class="tool" title="Lay the grid out again (sheets you changed by hand are kept)" onclick={regenerate}><RefreshCw size={22} strokeWidth={1.6} /><span>Regenerate</span></button>
  {/if}
  {#if acts.has('delete-grid')}
    <button class="tool" title="Delete the grid: its sheets and its settings (one undo step)" onclick={deleteGrids}><Trash2 size={22} strokeWidth={1.6} /><span>Delete grid</span></button>
  {/if}
  {#if acts.has('add-viewframe')}
    <button class="tool" title="Add a viewframe: a window onto the map at twice the detail" onclick={addFrame}><SquarePlus size={22} strokeWidth={1.6} /><span>Add viewframe</span></button>
  {/if}
  {#if acts.has('delete-sheet')}
    <button class="tool" title="Delete the picked sheets (one undo step)" onclick={deleteSheets}><Trash2 size={22} strokeWidth={1.6} /><span>Delete sheet</span></button>
  {/if}
  {#if acts.has('undo-sheets')}<div class="undo"><PanelUndo scope="sheets" label="sheet edits" /></div>{/if}
  {#if acts.has('undo-settings')}<div class="undo"><PanelUndo scope="settings" label="settings" /></div>{/if}
  {#if acts.has('undo-layers')}<div class="undo"><PanelUndo scope="layers" label="layer edits" /></div>{/if}
  {#if acts.has('open-page')}
    <button class="tool" title="Turn the Notebook to this trip's page" onclick={() => openTrip(tripIds[0], 'notebook')}><BookOpen size={22} strokeWidth={1.6} /><span>Open page</span></button>
  {/if}
  {#if acts.has('trip-scans')}
    <button class="tool" title="Show the trip's scanned pages" onclick={() => openTrip(tripIds[0], 'scans')}><ScanLine size={22} strokeWidth={1.6} /><span>Scans</span></button>
  {/if}
  {#if acts.has('delete-trip')}
    <button class="tool" title="Delete this trip, its shots and what is drawn on them (Undo brings it back)" onclick={async () => run(await deleteTripAsked(tripIds[0]))}><Trash2 size={22} strokeWidth={1.6} /><span>Delete trip</span></button>
  {/if}
  {#if acts.has('cavers')}
    <button class="tool" title="Show this caver in the Cavers panel: their name, note and merging" onclick={() => ((caverFocus.id = members[0].data.caver), showPanel('cavers'))}><Users size={22} strokeWidth={1.6} /><span>Cavers</span></button>
  {/if}
  {#if acts.has('take-off')}
    <button class="tool" title="Take them off the trip (the caver stays in the cave)" onclick={takeOff}><UserMinus size={22} strokeWidth={1.6} /><span>Take off trip</span></button>
  {/if}
  {#if acts.has('undo-notebook')}<div class="undo"><PanelUndo scope="notebook" label="in the notebook" /></div>{/if}
  {#if acts.has('align')}
    <button class="tool" disabled={!(facts.pages === 1 && facts.pageLinked)} title={facts.pages === 1 && facts.pageLinked ? 'Match spots on this page to stations, in the Scans panel' : facts.pages === 1 ? 'Unhide this page first' : 'One page at a time'} onclick={() => openPage('align')}><Crosshair size={22} strokeWidth={1.6} /><span>Align under map</span></button>
  {/if}
  {#if acts.has('trim')}
    <button class="tool" disabled={!(facts.pages === 1 && facts.pageLinked)} title={facts.pages === 1 && facts.pageLinked ? 'Trace round the sketch, in the Scans panel' : facts.pages === 1 ? 'Unhide this page first' : 'One page at a time'} onclick={() => openPage('trim')}><Scissors size={22} strokeWidth={1.6} /><span>Trim to outline</span></button>
  {/if}
  {#if acts.has('undo-scans')}<div class="undo"><PanelUndo scope="scans" label="in the scans" /></div>{/if}
  {#if !facts.drawn.length}<button class="tool" onclick={done}><Check size={22} strokeWidth={1.6} /><span>Done</span></button>{/if}
  {#if message}<span class="msg" role="status">{message}</span>{/if}
</div>

<style>
  .acts { display: flex; align-items: center; gap: 4px; height: 100%; font-size: 12px; }
  .col { display: grid; grid-auto-flow: column; grid-template-rows: repeat(2, auto); gap: 2px 4px; align-content: center; }
  .col:empty { display: none; }
  .undo { display: flex; flex-direction: column; gap: 2px; }
  .undo :global(button) { padding: 2px 6px; }
  .detail { display: flex; flex-direction: column; gap: 2px; white-space: nowrap; }
  .detail input { width: 110px; margin: 0; }
  .tool { display: flex; flex-direction: column; align-items: center; gap: 4px; min-width: 58px; box-sizing: border-box; height: calc(var(--ribbon-body) - 1px); justify-content: center; overflow: hidden; padding: 4px 8px; background: none; border: 0; border-radius: var(--radius); cursor: pointer; font-size: 12px; color: var(--text); }
  .tool:hover:not(:disabled) { background: var(--panel-2); }
  .tool[aria-pressed='true'] { background: var(--accent-bg); outline: 1px solid var(--accent); }
  .tool:disabled { opacity: 0.45; cursor: default; }
  .small { font: inherit; font-size: 12px; padding: 2px 8px; border: 1px solid var(--line); border-radius: 6px; background: var(--panel-2); color: var(--text); cursor: pointer; white-space: nowrap; }
  .small:disabled { opacity: 0.45; cursor: default; }
  .small.on { background: var(--accent-bg); border-color: var(--accent); color: var(--accent); }
  .msg { color: var(--muted); font-size: 11px; max-width: 160px; white-space: normal; }
</style>
