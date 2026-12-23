<script lang="ts">
  // The Profile panel's contextual tab (spec 2026-12-23-panel-tabs): Run and Show.
  import { Maximize } from '@lucide/svelte';
  import { cave, option, setOption, setShowSections } from '../../lib/cave.svelte';
  import { engine } from '../../lib/engine';
  import { formatLength } from '../../lib/units';
  import { panelCommands } from '../../lib/panel-commands.svelte';

  let { part }: { part: 'run' | 'show' } = $props();
  // the same list the panel reads (it keeps cave.run on one of them)
  const runs = $derived.by(() => {
    if (part !== 'run') return [];
    void cave.version;
    try {
      return engine.profileRuns(cave.adjusted);
    } catch {
      return []; // the engine is not loaded yet
    }
  });
</script>

{#if part === 'run'}
  <div class="col">
    <div class="row">
      <select bind:value={cave.run} aria-label="Run">
        {#each runs as r}<option value={r.key}>{r.key} · {r.stations} stations · {formatLength(r.length, cave.units)}{r.tie ? ` · from ${r.tie}` : ''}</option>{/each}
      </select>
    </div>
    <div class="row">
      <button class="btn" title="Fit band (or double middle-click)" onclick={() => panelCommands('profile').fit?.()}><Maximize size={14} /> Fit band</button>
    </div>
  </div>
{:else}
  <div class="grid">
    <label class="row" title="Cross sections drawn at stations, next to their stations"><input type="checkbox" checked={cave.showSections.profile} onchange={(e) => setShowSections('profile', e.currentTarget.checked)} /> Sections</label>
    <label class="row" title="The scanned profile pages aligned under this Profile (only here)"><input type="checkbox" checked={option('showScansProfile', true)} onchange={(e) => setOption('showScansProfile', e.currentTarget.checked)} /> Scans</label>
    <label class="row" title="Floor and ceiling guides from clips"><input type="checkbox" checked={option('wallsProfile', true)} onchange={(e) => setOption('wallsProfile', e.currentTarget.checked)} /> Wall guides</label>
  </div>
{/if}

<style>
  .col { display: flex; flex-direction: column; gap: 4px; justify-content: center; height: 100%; min-width: 230px; font-size: 12px; overflow: hidden; }
  .grid { display: grid; grid-template-rows: 22px 22px; grid-auto-flow: column; column-gap: 12px; row-gap: 4px; align-content: center; height: 100%; font-size: 12px; }
  .row { display: flex; align-items: center; gap: 6px; height: 22px; color: var(--text); white-space: nowrap; }
  label.row { gap: 4px; }
  select { flex: 1; min-width: 0; height: 22px; box-sizing: border-box; padding: 0 6px; background: var(--panel-2); color: var(--text); border: 1px solid var(--line); border-radius: var(--radius); font: inherit; }
  .btn { display: inline-flex; align-items: center; gap: 5px; height: 22px; padding: 0 8px; background: none; border: 1px solid var(--line); border-radius: var(--radius); color: var(--text); font: inherit; cursor: pointer; }
  .btn:hover { background: var(--panel-2); }
</style>
