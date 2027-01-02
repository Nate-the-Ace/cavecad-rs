<script lang="ts">
  // One of the iPad's jobs, full screen (spec 2026-12-31-ipad-app-scope-design): the Scans or the Notebook under a bar with
  // the way back to the shelf. Draw is the in-cave screen without its trip (PadCave).
  import { Check, ChevronLeft, ChevronRight, ImagePlus, RotateCw, ScanLine } from '@lucide/svelte';
  import PanelUndo from './PanelUndo.svelte';
  import NotebookPanel from '../panels/NotebookPanel.svelte';
  import ScansPanel from '../panels/ScansPanel.svelte';
  import { pad, toShelf } from '../lib/pad.svelte';
  import { cave } from '../lib/cave.svelte';
  import { pageOn, place, step, togglePageDone, turnPage, watching } from '../lib/place.svelte';
  import { addScans, scanner, scanPaper, scans } from '../lib/scans.svelte';
  import { shade } from '../lib/motion';

  const at = $derived(place.order.indexOf(scans.selected));
  const done = $derived(place.done.includes(scans.selected));
</script>

<div class="job" transition:shade role="region" aria-label={pad.job === 'scans' ? 'Scans' : 'Notebook'}>
  <header>
    <button onclick={toShelf}><ChevronLeft size={22} />Caves</button>
    <b>{cave.name}</b>
    {#if pad.job === 'scans'}
      {#if scanner.here}<button disabled={watching()} onclick={() => void scanPaper()}><ScanLine size={22} /><span>Scan&nbsp;<i>pages</i></span></button>{/if}
      <button disabled={watching()} onclick={() => void addScans()}><ImagePlus size={22} />Photos</button>
      <span class="grow"></span>
      <PanelUndo scope="scans" label="in the scans" />
      <button class="sq" disabled={!pageOn()} onclick={turnPage} aria-label="Turn the page"><RotateCw size={22} /></button>
      <button class:on={done} aria-pressed={done} disabled={!scans.selected || watching()} onclick={togglePageDone}><Check size={22} />Page complete</button>
      <button class="sq" disabled={at <= 0} onclick={() => step(-1)} aria-label="Previous page"><ChevronLeft size={24} /></button>
      <button class="sq" disabled={at < 0 || at >= place.order.length - 1} onclick={() => step(1)} aria-label="Next page"><ChevronRight size={24} /></button>
    {:else}
      <span class="grow"></span>
      <PanelUndo scope="notebook" label="in the notebook" />
    {/if}
  </header>
  <div class="body">{#if pad.job === 'scans'}<ScansPanel />{:else}<NotebookPanel pad />{/if}</div>
</div>

<style>
  /* over the shelf (40), under every sheet and window (60 and up) */
  .job { --radius: 0px; --p-radius: 0px; --sq: 0px; --row: 44px; --fs: 17px; --fs-num: 18px; position: fixed; inset: 0; z-index: 45; box-sizing: border-box; display: flex; flex-direction: column; padding: env(safe-area-inset-top) env(safe-area-inset-right) env(safe-area-inset-bottom) env(safe-area-inset-left); background: var(--panel); color: var(--text); }
  /* a panel's plain buttons: square, as everywhere; at no weight, so a panel's own style wins */
  :global(:where(.job button)) { appearance: none; border: 1px solid var(--line); border-radius: 0; background: var(--panel-2); }
  header { flex: none; display: flex; height: 48px; border-bottom: 1px solid var(--line); font-size: 17px; }
  header i { font-style: normal; }
  header b { line-height: 47px; min-width: 0; padding: 0 14px; border-right: 1px solid var(--line); white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  header button { flex: none; display: inline-flex; align-items: center; justify-content: center; gap: 8px; padding: 0 12px; border: 0; border-right: 1px solid var(--line); border-radius: 0; background: none; color: inherit; font: inherit; white-space: nowrap; touch-action: manipulation; }
  header > :global(button[aria-label^='Undo']), header > :global(button[aria-label^='Redo']) { flex: none; display: grid; place-items: center; width: 48px; padding: 0; border-width: 0 0 0 1px; background: none; }
  header > :global(button:disabled) { opacity: 0.35; }
  .body :global(.strip.corner button) { min-width: 44px; min-height: 44px; }
  header .grow ~ button { border-right: 0; border-left: 1px solid var(--line); }
  header .sq { width: 48px; padding: 0; }
  header button:disabled { opacity: 0.35; }
  header .on { background: var(--accent); color: var(--on-accent, #fff); }
  @media (max-width: 1000px) { header i { display: none; } header button:not(.sq) { padding: 0 9px; gap: 6px; } header b { padding: 0 9px; } }
  .grow { flex: 1; }
  .body { flex: 1; min-height: 0; }
</style>
