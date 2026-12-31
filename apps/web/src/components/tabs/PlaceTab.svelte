<script lang="ts">
  // The Trim & Place panel's contextual tab: Pages, Sketch and List.
  import { Check, ChevronLeft, ChevronRight, RectangleVertical, ScanLine, Trash2 } from '@lucide/svelte';
  import { showPanel } from '../../lib/workspace.svelte';
  import { pageOn, picked, place, placePages, removeSketch, setProp, step, togglePageDone, watching, wholePage } from '../../lib/place.svelte';

  let { part }: { part: 'pages' | 'sketch' | 'list' } = $props();
  const pages = $derived(placePages());
  const at = $derived(pages.indexOf(pageOn()));
  const k = $derived(picked());
</script>

<div class="col">
  {#if part === 'pages'}
    <div class="row">
      <button class="btn" disabled={at <= 0} onclick={() => step(-1)}><ChevronLeft size={14} /> Previous</button>
      <button class="btn" disabled={at < 0 || at >= pages.length - 1} onclick={() => step(1)}>Next <ChevronRight size={14} /></button>
    </div>
    <div class="row">
      <button class="btn" class:on={place.done.includes(pageOn())} aria-pressed={place.done.includes(pageOn())} disabled={!pageOn() || watching()} onclick={togglePageDone} title="Mark this page complete and turn to the next"><Check size={14} /> Page complete</button>
    </div>
  {:else if part === 'sketch'}
    <div class="row">
      <button class="btn" disabled={!pageOn() || !place.size || watching()} onclick={wholePage}><RectangleVertical size={14} /> Whole page is one sketch</button>
    </div>
    <div class="row">
      <label class="row" title="How it is fitted from the third station on: a rubber sheet lands every station exactly">Fit
        <select value={k?.fit ?? 'rubber'} disabled={!k?.kind || k.kind === 'section' || watching()} onchange={(e) => setProp('scan.fit', e.currentTarget.value)}>
          <option value="rubber">Rubber sheet</option>
          <option value="warp">Stretch</option>
          <option value="rigid">Rigid</option>
        </select>
      </label>
      <button class="btn" disabled={!k || watching()} onclick={removeSketch}><Trash2 size={14} /> Delete sketch</button>
    </div>
  {:else}
    <div class="row"><label class="row"><input type="checkbox" bind:checked={place.hideDone} /> Hide complete</label></div>
    <div class="row"><button class="btn" onclick={() => showPanel('scans')} title="Add, find and hide pages"><ScanLine size={14} /> Scans</button></div>
  {/if}
</div>

<style>
  .col { display: flex; flex-direction: column; gap: 4px; justify-content: center; height: 100%; font-size: 12px; overflow: hidden; }
  .row { display: flex; align-items: center; gap: 6px; height: 22px; color: var(--text); white-space: nowrap; }
  label.row { gap: 4px; }
  select { height: 22px; box-sizing: border-box; padding: 0 6px; background: var(--panel-2); color: var(--text); border: 1px solid var(--line); border-radius: var(--radius); font: inherit; }
  select:disabled { opacity: 0.4; }
  .btn { display: inline-flex; align-items: center; gap: 5px; height: 22px; padding: 0 8px; background: none; border: 1px solid var(--line); border-radius: var(--radius); color: var(--text); font: inherit; cursor: pointer; }
  .btn:hover:not(:disabled) { background: var(--panel-2); }
  .btn:disabled { opacity: 0.4; cursor: default; }
  .btn.on { background: var(--accent-bg); border-color: var(--accent); }
</style>
