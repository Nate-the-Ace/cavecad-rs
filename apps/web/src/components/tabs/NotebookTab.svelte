<script lang="ts">
  // The Notebook panel's contextual tab (spec 2026-12-23-panel-tabs): Trip (New, Delete, Backsights) and Go to (Scans).
  import { Plus, ScanLine, Trash2 } from '@lucide/svelte';
  import { cave } from '../../lib/cave.svelte';
  import { engine } from '../../lib/engine';
  import { showPanel } from '../../lib/workspace.svelte';
  import { backsightsOn, deleteTrip, newTrip, notebookView, tripHasBacksights } from '../../lib/notebook-view.svelte';

  let { part }: { part: 'trip' | 'goto' } = $props();
  const count = $derived.by(() => {
    void cave.version;
    try {
      return engine.notebookTrips().length;
    } catch {
      return 0; // the engine is not loaded yet
    }
  });
  /** An edit the engine refused: kept in the log and said in the Notebook panel's message line. */
  const said = (r: string) => {
    if (!r.startsWith('error')) return;
    const words = r.replace(/^error: /, '');
    engine.log('warn', 'notebook', words);
    notebookView.message = words;
  };
</script>

{#if part === 'trip'}
  <div class="col">
    <div class="row">
      <button class="btn" title="Start a new trip (a new page)" onclick={() => said(newTrip())}><Plus size={14} /> New trip</button>
      <button class="btn" title={count < 2 ? 'A cave needs at least one trip' : 'Delete this trip, its shots and what is drawn on them (Undo brings it back)'} disabled={count < 2 || !cave.trip} onclick={async () => said(await deleteTrip())}><Trash2 size={14} /> Delete</button>
    </div>
    <div class="row">
      <label class="row" title="Readings taken back from the far station; a trip that has any backsights shows them anyway"><input type="checkbox" checked={backsightsOn(cave.trip)} disabled={!cave.trip || tripHasBacksights(cave.trip)} onchange={(e) => (notebookView.backsightsSet[cave.trip] = e.currentTarget.checked)} /> Backsights</label>
    </div>
  </div>
{:else}
  <div class="col">
    <div class="row">
      <button class="btn" data-tour="notebook-scans" title="This trip's scanned pages" onclick={() => showPanel('scans')}><ScanLine size={14} /> Scans</button>
    </div>
  </div>
{/if}

<style>
  .col { display: flex; flex-direction: column; gap: 4px; justify-content: center; height: 100%; font-size: 12px; overflow: hidden; }
  .row { display: flex; align-items: center; gap: 6px; height: 22px; color: var(--text); white-space: nowrap; }
  label.row { gap: 4px; }
  .btn { display: inline-flex; align-items: center; gap: 5px; height: 22px; padding: 0 8px; background: none; border: 1px solid var(--line); border-radius: var(--radius); color: var(--text); font: inherit; cursor: pointer; }
  .btn:hover:not(:disabled) { background: var(--panel-2); }
  .btn:disabled { opacity: 0.4; cursor: default; }
</style>
