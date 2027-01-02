<script lang="ts">
  // The Scans panel's contextual tab: Add, Page, Sketch and List. Previous, Next and Page complete go by the list on screen.
  import { Check, ChevronLeft, ChevronRight, EyeOff, FolderCog, FolderOpen, ImagePlus, RectangleVertical, RotateCw, ScanLine, Trash2 } from '@lucide/svelte';
  import { onServer as caveOnServer } from '../../lib/cave-pages.svelte';
  import { pageOn, picked, place, removeSketch, setProp, step, togglePageDone, turnPage, watching, wholePage } from '../../lib/place.svelte';
  import { scanFoldersWindow } from '../../lib/scan-folders.svelte';
  import { addScans, reopenRemembered, scanner, scanPaper, scans } from '../../lib/scans.svelte';
  import { inHere } from '../../lib/where';

  let { part }: { part: 'add' | 'page' | 'sketch' | 'list' } = $props();
  const at = $derived(place.order.indexOf(scans.selected));
  const k = $derived(picked());
  const done = $derived(place.done.includes(scans.selected));
</script>

<div class="col">
  {#if part === 'add'}
    <div class="row">
      <button class="btn" data-tour="scans-add" disabled={watching()} onclick={() => void addScans()} title={`Add pictures or PDFs, or a whole folder of them. ${caveOnServer() ? 'They are kept with the cave on the CaveCAD server, so your other devices and anyone you share it with see them too.' : `They are kept with the cave ${inHere()}, and go inside its file when you save it.`} You can also drop them on the Scans panel.`}><ImagePlus size={14} /> <span>Add scans…</span></button>
    </div>
    <div class="row">
      {#if scanner.here}
        <button class="btn" disabled={watching()} onclick={() => void scanPaper()}><ScanLine size={14} /> <span>Scan pages</span></button>
      {:else}
      <button class="btn" disabled={watching() || !scans.remembered} onclick={() => void reopenRemembered()} title={scans.remembered ? `Read “${scans.remembered}” again` : 'Read the folder you used last time again'}><FolderOpen size={14} /> <span>Reopen folder</span></button>
      {/if}
    </div>
  {:else if part === 'page'}
    <div class="row">
      <button class="btn" disabled={at <= 0} onclick={() => step(-1)} title="Previous page"><ChevronLeft size={14} /> <span>Previous</span></button>
      <button class="btn" disabled={at < 0 || at >= place.order.length - 1} onclick={() => step(1)} title="Next page"><ChevronRight size={14} /> <span>Next</span></button>
    </div>
    <div class="row">
      <button class="btn" class:on={done} aria-pressed={done} disabled={!scans.selected || watching()} onclick={togglePageDone} title={done ? 'Mark this page not complete' : 'Mark this page complete and turn to the next that is not'}><Check size={14} /> <span>Page complete</span></button>
      <button class="btn" disabled={!pageOn()} onclick={turnPage} title="Turn the page a quarter to look at it (what is placed stays as it is)"><RotateCw size={14} /> <span>Turn</span></button>
    </div>
  {:else if part === 'sketch'}
    <div class="row">
      <button class="btn" disabled={!pageOn() || !place.size || watching() || place.list.some((q) => q.page === pageOn())} onclick={wholePage} title="The whole page is one sketch"><RectangleVertical size={14} /> <span>Whole page is one sketch</span></button>
    </div>
    <div class="row">
      <select aria-label="Fit" title="How it is fitted from the third station on: a rubber sheet lands every station exactly" value={k?.fit ?? 'rubber'} disabled={!k?.kind || k.kind === 'section' || watching()} onchange={(e) => setProp('scan.fit', e.currentTarget.value)}>
        <option value="rubber">Rubber sheet</option>
        <option value="warp">Stretch</option>
        <option value="rigid">Rigid</option>
      </select>
      <button class="btn" disabled={!k || watching()} onclick={removeSketch} title="Delete sketch"><Trash2 size={14} /> <span>Delete sketch</span></button>
    </div>
  {:else}
    <div class="row">
      <button class="btn" class:on={place.hideDone} aria-pressed={place.hideDone} onclick={() => (place.hideDone = !place.hideDone)} title="Hide the pages that are complete"><EyeOff size={14} /> <span>Hide complete</span></button>
    </div>
    <div class="row">
      <button class="btn" disabled={watching()} onclick={() => (scanFoldersWindow.open = true)} title={scans.root || 'Choose which folders the list shows'}><FolderCog size={14} /> <span>Choose folders…</span></button>
    </div>
  {/if}
</div>
