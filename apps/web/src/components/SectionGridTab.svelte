<script lang="ts">
  // The Section grid tab: which sections, the one scale they share, the paper, what each cell shows, Regenerate and Done.
  import { RefreshCw, Check } from '@lucide/svelte';
  import { cave } from '../lib/cave.svelte';
  import { engine } from '../lib/engine';
  import { orderedScales } from '../lib/sheet.svelte';
  import { doneGrid, grid, gridParams, regrid, startPicking } from '../lib/section-grid.svelte';

  let { part }: { part: string; kind?: string } = $props();
  const p = $derived.by(() => {
    void cave.version;
    return grid.group ? gridParams(grid.group) : null;
  });
  const opts = $derived.by(() => {
    try {
      return engine.sheetOptions();
    } catch {
      return null;
    }
  });
  const scales = $derived(opts ? orderedScales(opts.scales, cave.units, p?.feet_per_inch ?? 0) : []);
  const trips = $derived.by(() => {
    void cave.version;
    try {
      return engine.notebookTrips();
    } catch {
      return [];
    }
  });
  const sheets = $derived.by(() => {
    void cave.version;
    return grid.group ? engine.sheetsList().filter((s) => s.auto?.group === grid.group) : [];
  });
  const cells = $derived(sheets.reduce((n, s) => n + s.frames.filter((f) => f.shows.startsWith('section:')).length, 0));
  /** The scale best fit chose, as the scale list names it. */
  const fitLabel = $derived.by(() => {
    const f = sheets[0]?.frames.find((q) => q.shows.startsWith('section:'));
    return f ? (opts?.scales.find((s) => Math.abs(s.feet_per_inch - f.feet_per_inch) < 1e-6)?.label ?? '') : '';
  });
  const set = (change: Parameters<typeof regrid>[1]) => {
    if (grid.group) regrid(grid.group, change);
  };
  const extra = (k: string) => !(p?.hidden ?? []).includes(k);
  const toggleExtra = (k: string, on: boolean) => set((q) => void (q.hidden = on ? q.hidden.filter((h) => h !== k) : [...q.hidden, k]));
</script>

{#if !p}
  <div class="row muted">No section grid picked.</div>
{:else if part === 'sections'}
  <div class="col">
    <div class="row">
      <button class="pick" class:on={p.mode === 'all'} title="Every station with a section sketch" onclick={() => { grid.picking = false; set((q) => void (q.mode = 'all')); }}>All sketched</button>
      <button class="pick" class:on={p.mode === 'pick'} title="Tick stations in the Sheet panel, or click them on the map" onclick={() => { grid.picking = true; set((q) => startPicking(q, grid.group)); }}>Pick ({p.mode === 'pick' ? p.stations.length : cells})</button>
    </div>
    <div class="row">
      <button class="pick" class:on={p.mode === 'trip'} title="The stations of one trip" onclick={() => { grid.picking = false; set((q) => { q.mode = 'trip'; if (!q.trip && trips[0]) q.trip = trips[0].id; }); }}>By trip</button>
      <select value={p.trip} disabled={p.mode !== 'trip'} onchange={(e) => set((q) => void (q.trip = e.currentTarget.value))} aria-label="Trip">
        {#each trips as t (t.id)}<option value={t.id}>{t.name || t.date || t.id}</option>{/each}
      </select>
    </div>
  </div>
{:else if part === 'scale'}
  <div class="col">
    <select value={p.feet_per_inch} onchange={(e) => set((q) => void (q.feet_per_inch = Number(e.currentTarget.value)))} aria-label="Scale">
      <option value={0}>Best fit{fitLabel ? `: ${fitLabel}` : ''}</option>
      {#each scales as s}<option value={s.feet_per_inch}>{s.label}</option>{/each}
    </select>
    <span class="muted">Same scale every cell</span>
  </div>
{:else if part === 'paper'}
  <div class="col">
    <select value={p.paper} onchange={(e) => set((q) => void (q.paper = e.currentTarget.value))} aria-label="Paper">
      {#each opts?.papers ?? [] as pp}<option value={pp.name}>{pp.name}</option>{/each}
    </select>
    <span class="muted">{cells} cells · {sheets.length} sheet{sheets.length === 1 ? '' : 's'}</span>
  </div>
{:else if part === 'cell'}
  <div class="grid2">
    <label><input type="checkbox" checked={extra('label')} onchange={(e) => toggleExtra('label', e.currentTarget.checked)} /> Label</label>
    <label><input type="checkbox" checked={extra('lrud')} onchange={(e) => toggleExtra('lrud', e.currentTarget.checked)} /> LRUD ticks</label>
    <label><input type="checkbox" checked={extra('mark')} onchange={(e) => toggleExtra('mark', e.currentTarget.checked)} /> Station mark</label>
    <label><input type="checkbox" checked={extra('border')} onchange={(e) => toggleExtra('border', e.currentTarget.checked)} /> Border</label>
  </div>
{:else if part === 'grid'}
  <div class="row tools">
    <button class="tool" title="Lay the grid out again (sheets you changed by hand are kept)" onclick={() => set(() => {})}><RefreshCw size={22} strokeWidth={1.6} /><span>Regenerate</span></button>
    <button class="tool" title="Done (Esc)" onclick={doneGrid}><Check size={22} strokeWidth={1.6} /><span>Done</span></button>
  </div>
{/if}

<style>
  .row { display: flex; align-items: center; gap: 4px; height: 22px; font-size: 12px; white-space: nowrap; }
  .row.tools { height: 100%; }
  .col { display: flex; flex-direction: column; justify-content: center; gap: 4px; height: 100%; font-size: 12px; min-width: 150px; overflow: hidden; }
  .grid2 { display: grid; grid-template-columns: auto auto; gap: 4px 10px; align-content: center; height: 100%; font-size: 12px; white-space: nowrap; }
  .grid2 label { display: flex; align-items: center; gap: 4px; height: 22px; }
  .muted { color: var(--muted); font-size: 11px; }
  select { height: 22px; box-sizing: border-box; padding: 0 6px; background: var(--panel-2); color: var(--text); border: 1px solid var(--line); border-radius: var(--radius); font: inherit; min-width: 0; }
  .pick { height: 22px; padding: 0 8px; font: inherit; font-size: 12px; color: var(--text); background: var(--panel-2); border: 1px solid var(--line); border-radius: var(--radius); cursor: pointer; }
  .pick.on { border-color: var(--accent); background: color-mix(in srgb, var(--accent) 22%, var(--panel-2)); }
  .tool { display: flex; flex-direction: column; align-items: center; gap: 4px; min-width: 58px; box-sizing: border-box; height: calc(var(--ribbon-body) - 1px); justify-content: center; overflow: hidden; padding: 4px 8px; background: none; border: 0; border-radius: var(--radius); cursor: pointer; font-size: 12px; color: var(--text); }
  .tool:hover { background: var(--panel-2); }
</style>
