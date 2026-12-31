<script lang="ts">
  // The station table: one row per station, with what kind of place it is (lead, open end, junction,
  // control, loop, noted, flagged), the notes written at it, and the team's own status, note and who
  // has it, typed straight into the row. The rows are worked out from the survey every time; only the
  // team's mark is stored (so everyone editing the cave shares it). Double-click a row to go there.
  import { untrack, type Snippet } from 'svelte';
  import { Download } from '@lucide/svelte';
  import PanelUndo from '../components/PanelUndo.svelte';
  import PhoneObjectSettings from '../components/PhoneObjectSettings.svelte';
  import { phone } from '../lib/phone.svelte';
  import { cave, changed, focusStation, setPick } from '../lib/cave.svelte';
  import { engine, loadEngine } from '../lib/engine';
  import { showPanel } from '../lib/workspace.svelte';
  import { openContextMenu } from '../lib/context-menu.svelte';
  import { stationItems } from '../lib/context-items';
  import { deliverExport } from '../lib/deliver-file';
  import { KINDS, STATUSES, checklistCsv, checklistName, effectiveStatus, filterRows, kindCounts, sharedLabels, type StationRow } from '../lib/station-table';
  import { formatLength } from '../lib/units';

  // `compact` is the phone layout (PhoneNotebook only): a fixed two-row header and one bounded list of read-only rows;
  // tapping one picks the station and its slide-up (PhoneObjectSettings) edits Status, Who and Team note.
  // `lead` is an optional snippet at the left of the first header row (the phone's screen menu replaced the view switch
  // that used it; nothing passes it now). Desktop never passes either.
  // The phone's CSV export is in Settings > Cave (all stations); the dock keeps its download of the rows shown (the share
  // sheet on an iPad, where a download does nothing in the app).
  let { compact = false, lead }: { compact?: boolean; lead?: Snippet } = $props();

  let rows = $state<StationRow[]>([]);
  /** Labels two stations share (two teams' A8 after a sync): marked so one can be renamed. */
  const shared = $derived(sharedLabels(rows));
  let ready = $state(false);
  let kinds = $state<string[]>([]);
  let text = $state('');
  let status = $state('');
  let message = $state('');
  loadEngine().then(() => (ready = true));

  $effect(() => {
    void cave.version;
    void cave.adjusted;
    void ready;
    untrack(() => {
      if (ready) rows = engine.stationRows(cave.adjusted);
    });
  });

  const shown = $derived(filterRows(rows, { kinds, text, status }));
  const counts = $derived(kindCounts(rows));

  /** Phone: one kind at a time from a list (the desktop's chips can combine kinds). */
  const kindPick = $derived(kinds.length === 1 ? kinds[0] : '');
  const toggle = (k: string) => (kinds = kinds.includes(k) ? kinds.filter((x) => x !== k) : [...kinds, k]);

  /** Saves one row's mark (only what changed is written). */
  function mark(row: StationRow, patch: Partial<Pick<StationRow, 'status' | 'team' | 'who'>>) {
    const next = { status: row.status, team: row.team, who: row.who, ...patch };
    const r = engine.setStationMark(row.id, next.status, next.team, next.who);
    message = r === 'ok' ? '' : r.replace(/^error: /, '');
    changed();
  }

  function pick(row: StationRow) {
    if (!row.id) return;
    setPick('station', row.id);
    cave.station = row.id;
    if (compact) phone.objectSettings = true; // the phone's rows are read-only: the station's slide-up edits them
  }

  function go(row: StationRow) {
    if (!row.id) return;
    cave.station = row.id;
    focusStation(row.id);
    showPanel('section');
  }

  const download = () => void deliverExport(checklistName(cave.fileName), checklistCsv(shown, cave.units), 'text/csv');

  function onKey(e: KeyboardEvent) {
    const t = e.target as HTMLElement;
    if (t.tagName === 'INPUT' || t.tagName === 'SELECT') return; // typing: leave the keys to the field
    if ((e.metaKey || e.ctrlKey) && e.key.toLowerCase() === 'z') {
      e.preventDefault();
      if (e.shiftKey ? engine.redo('stations') : engine.undo('stations')) changed();
    }
  }
</script>

<!-- svelte-ignore a11y_no_noninteractive_element_interactions: the panel takes Ctrl/Cmd+Z for its own undo -->
<div class="panel" class:compact role="region" aria-label="Station table" tabindex="-1" onkeydown={onKey}>
  {#if compact}
    <div class="chead">
      <div class="r1">
        {@render lead?.()}
        <input type="search" placeholder="Search" bind:value={text} aria-label="Search stations and notes" />
      </div>
      <div class="r2">
        <PanelUndo scope="stations" label="in the station table" />
        <select value={kindPick} aria-label="Kind of station" onchange={(e) => (kinds = e.currentTarget.value ? [e.currentTarget.value] : [])}>
          <option value="">All kinds</option>
          {#each KINDS as k}<option value={k.key}>{k.label} ({counts[k.key] ?? 0})</option>{/each}
        </select>
        <select bind:value={status} aria-label="Status">
          <option value="">Any status</option>
          {#each STATUSES as s}<option value={s}>{s}</option>{/each}
        </select>
        <span class="count">{shown.length}/{rows.length}</span>
      </div>
      {#if message}<span class="msg" role="status">{message}</span>{/if}
    </div>
    <div class="clist">
      {#each shown as r (r.id || r.station)}
        {@const st = effectiveStatus(r)}
        {@const said = [r.who, r.team].filter((x) => x.trim()).join(' · ')}
        <button class="srow" class:sel={cave.pick.kind === 'station' && cave.pick.id === r.id} aria-label="Station {r.station}" onclick={() => pick(r)} ondblclick={() => go(r)}>
          <span class="l1">
            <b class="stn">{r.station}</b>{#if shared.has(r.station)}<span class="badge shared">shared name</span>{/if}
            {#if st}<span class="chip st-{st.replace(/ /g, '-')}">{st}</span>{/if}
            <span class="said">{said}</span>
            <span class="num">{r.z === null ? '' : formatLength(r.z, cave.units, 1)}</span>
          </span>
          {#if r.note_text}<span class="nt">{r.note_text}</span>{/if}
        </button>
      {:else}
        <p class="none">{rows.length ? 'No station matches' : 'No cave open'}</p>
      {/each}
    </div>
    <PhoneObjectSettings kinds={['station']} />
  {:else}
  <div class="bar strip">
    <PanelUndo scope="stations" label="in the station table" />
    <div class="chips" role="group" aria-label="Kinds of station">
      {#each KINDS as k}
        <button class="chip" class:on={kinds.includes(k.key)} aria-pressed={kinds.includes(k.key)} title={k.hint} onclick={() => toggle(k.key)}>
          {k.label} <span class="n">{counts[k.key] ?? 0}</span>
        </button>
      {/each}
    </div>
    <input type="search" placeholder="Search stations and notes" bind:value={text} aria-label="Search stations and notes" />
    <select bind:value={status} aria-label="Status">
      <option value="">Any status</option>
      {#each STATUSES as s}<option value={s}>{s}</option>{/each}
    </select>
    <span class="count">{shown.length} of {rows.length}</span>
    <button class="icon" title="Download the stations shown as a checklist (CSV): elevations only, never positions" aria-label="Download checklist" onclick={download} disabled={shown.length === 0}><Download size={15} /></button>
    {#if message}<span class="msg" role="status">{message}</span>{/if}
  </div>
  <div class="scroll">
    <table>
      <thead>
        <tr><th>Station</th><th>Kinds</th><th>Trips</th><th>Elevation</th><th>Status</th><th>Note in survey</th><th>Team notes</th><th>Assigned</th></tr>
      </thead>
      <tbody>
        {#each shown as r (r.id || r.station)}
          <tr onclick={() => pick(r)} ondblclick={() => go(r)} oncontextmenu={(e) => { if (!r.id) return; e.preventDefault(); pick(r); openContextMenu(e.clientX, e.clientY, stationItems(r.id, r.station)); }} class:sel={cave.pick.kind === 'station' && cave.pick.id === r.id} title="Double-click to go to this station">
            <td class="st">{r.station}{#if shared.has(r.station)} <span class="badge shared" title="Another station has this name too. Rename one of them.">shared name</span>{/if}</td>
            <td class="kinds">
              {#each r.kinds as k}<span class="badge {k}">{KINDS.find((x) => x.key === k)?.label ?? k}</span>{/each}
            </td>
            <td class="num">{r.trips.map((t) => t + 1).join(', ')}</td>
            <td class="num">{r.z === null ? '' : formatLength(r.z, cave.units, 1)}</td>
            <td>
              <select value={r.status} aria-label="Status of {r.station}" onchange={(e) => mark(r, { status: e.currentTarget.value })}>
                <option value="">{effectiveStatus(r) === 'open' && !r.status ? 'open (a lead)' : ''}</option>
                {#each STATUSES as s}<option value={s}>{s}</option>{/each}
              </select>
              {#if r.suggest && !r.status}<button class="hint" title="A later trip surveyed on from this lead. Mark it pushed?" onclick={() => mark(r, { status: 'pushed' })}>pushed?</button>{/if}
            </td>
            <td class="note" title={r.note_text}>{r.note_text}</td>
            <td><input value={r.team} aria-label="Team note for {r.station}" maxlength="200" onchange={(e) => mark(r, { team: e.currentTarget.value })} /></td>
            <td><input value={r.who} aria-label="Who has {r.station}" maxlength="200" onchange={(e) => mark(r, { who: e.currentTarget.value })} /></td>
          </tr>
        {:else}
          <tr><td colspan="8" class="none">{rows.length ? 'No station matches' : 'No cave open'}</td></tr>
        {/each}
      </tbody>
    </table>
  </div>
  {/if}
</div>

<style>
  .panel { display: flex; flex-direction: column; height: 100%; background: var(--panel); color: var(--text); font-size: var(--fs, 13px); outline: none; }
  .bar { display: flex; flex-wrap: wrap; align-items: center; gap: 8px; padding: 6px 10px; border-bottom: 1px solid var(--line); }
  .chips { display: flex; flex-wrap: wrap; gap: 4px; }
  .chip { padding: 2px 8px; border-radius: var(--sq, 999px); border: 1px solid var(--line); background: none; color: var(--text); cursor: pointer; font-size: var(--small, 12px); }
  .chip.on { background: var(--accent-bg); border-color: var(--accent); }
  .chip .n { color: var(--muted); font-size: var(--small, 11px); }
  input, select { font: inherit; font-size: var(--small, 12px); padding: 3px 6px; border: 1px solid var(--line); border-radius: var(--radius); background: var(--panel-2); color: var(--text); }
  input[type='search'] { width: 190px; }
  .count { color: var(--muted); font-size: var(--small, 12px); }
  .icon { display: inline-grid; place-items: center; padding: 4px 6px; border: 1px solid var(--line); border-radius: var(--radius); background: none; color: var(--text); cursor: pointer; }
  .icon:disabled { opacity: 0.4; cursor: default; }
  .msg { color: var(--danger); font-size: var(--small, 12px); }
  .scroll { overflow: auto; flex: 1; }
  table { border-collapse: collapse; width: 100%; }
  th { position: sticky; top: 0; background: var(--panel-2); text-align: left; padding: 4px 8px; font-weight: 600; font-size: var(--small, 12px); border-bottom: 1px solid var(--line); white-space: nowrap; }
  td { padding: 3px 8px; border-bottom: 1px solid var(--line); vertical-align: middle; }
  tr:hover td { background: var(--panel-2); }
  tr.sel td { background: var(--accent-bg); box-shadow: inset 0 1px 0 var(--accent), inset 0 -1px 0 var(--accent); }
  tr.sel td:first-child { box-shadow: inset 3px 0 0 var(--accent), inset 0 1px 0 var(--accent), inset 0 -1px 0 var(--accent); }
  .st { font-weight: 600; white-space: nowrap; }
  .num { white-space: nowrap; color: var(--muted); }
  .note { max-width: 260px; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; color: var(--muted); }
  td input { width: 160px; }
  .kinds { white-space: nowrap; }
  .badge { display: inline-block; margin-right: 3px; padding: 0 6px; border-radius: 4px; font-size: 11px; background: var(--panel-2); border: 1px solid var(--line); }
  .badge.lead { border-color: var(--warn); color: var(--warn); }
  .badge.openEnd { border-color: var(--accent); color: var(--accent); }
  .badge.flagged { border-color: var(--danger); color: var(--danger); }
  .badge.shared { border-color: var(--warn, #f0a020); color: var(--warn, #f0a020); font-weight: 600; }
  .hint { margin-left: 4px; font-size: var(--small, 11px); padding: 0 5px; border: 1px dashed var(--warn); border-radius: var(--sq, 4px); background: none; color: var(--warn); cursor: pointer; }
  .none { color: var(--muted); padding: 14px; }

  /* Phone layout: only when PhoneNotebook passes `compact`. */
  .panel.compact { position: relative; overflow: hidden; font-size: 14px; }
  .compact input, .compact select { font-size: 16px; height: 40px; box-sizing: border-box; padding: 0 6px; }
  .compact button { touch-action: manipulation; }
  .chead { display: flex; flex-direction: column; gap: 2px; padding: var(--p-gap, 4px) var(--p-pad, 6px); border-bottom: 1px solid var(--line); flex: none; }
  .r1, .r2 { display: flex; align-items: center; gap: var(--p-gap, 4px); }
  .r1 input { flex: 1; min-width: 0; width: auto; }
  .r2 select { flex: 1; min-width: 0; }
  .r2 :global(button) { flex: none; width: 40px; height: 40px; padding: 0; display: inline-flex; align-items: center; justify-content: center; border: 1px solid var(--line); border-radius: var(--p-radius, 8px); background: var(--panel-2); color: var(--text); }
  .r2 :global(button:disabled) { opacity: 0.4; }
  .compact .count { font-size: var(--fs, 13px); }
  .clist { flex: 1; min-height: 0; overflow-y: auto; overflow-x: hidden; overscroll-behavior: contain; touch-action: pan-y; -webkit-overflow-scrolling: touch; }
  .srow { display: flex; flex-direction: column; justify-content: center; gap: 2px; width: 100%; min-height: 44px; padding: var(--p-gap, 4px) var(--p-pad, 6px); border: 0; border-bottom: 1px solid var(--line); background: none; color: var(--text); font: inherit; text-align: left; cursor: pointer; }
  .srow.sel { background: var(--accent-bg); }
  .l1 { display: flex; align-items: center; gap: 6px; min-width: 0; }
  .l1 .stn { flex: none; }
  .l1 .said { flex: 1; min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; color: var(--muted); }
  .l1 .num { flex: none; }
  .chip { flex: none; padding: 0 7px; border-radius: var(--sq, 999px); font-size: var(--small, 12px); border: 1px solid var(--line); color: var(--muted); }
  .chip.st-open { border-color: var(--warn); color: var(--warn); }
  .chip.st-assigned { border-color: var(--accent); color: var(--accent); }
  .nt { color: var(--muted); font-size: var(--fs, 13px); overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .compact .none { padding: var(--p-pad, 6px); }
</style>
