<script lang="ts">
  // The Scans panel's contextual tab (spec 2026-12-23-panel-tabs): Add, Tools, Place, List, Matches and Go to.
  import { inHere } from '../../lib/where';
  import { BookOpen, Check, CloudUpload, Crosshair, FolderOpen, ImagePlus, Scissors } from '@lucide/svelte';
  import { cave } from '../../lib/cave.svelte';
  import { addScans, align, reopenRemembered, scans, trimming, uploadLocal } from '../../lib/scans.svelte';
  import { onServer as caveOnServer, pages } from '../../lib/cave-pages.svelte';
  import { room } from '../../lib/room.svelte';
  import { showPanel } from '../../lib/workspace.svelte';
  import { MAX_PIECES, checkMatches, keepMatches, scansView, setPiece, toggleAlign, toggleTrim, workable } from '../../lib/scans-view.svelte';

  let { part }: { part: 'add' | 'tools' | 'place' | 'list' | 'matches' | 'goto' } = $props();
  const watcher = $derived(room.role === 'watcher');
  /** Place in, Station and Sketch apply while a page is being trimmed or aligned. */
  const placing = $derived(workable() && (align.on || trimming.on));
</script>

{#if part === 'add'}
  <div class="col">
    <div class="row">
      <button class="btn" data-tour="scans-add" disabled={watcher} onclick={() => void addScans()} title={`Add scan pages (pictures or PDFs, or a whole folder of them) to this cave. ${caveOnServer() ? 'They are kept with the cave on the CaveCAD server, so your other devices and anyone you share it with see them too. ' : `They are kept with the cave ${inHere()}, and go inside its file when you save it. `}You can also drop them on the Scans panel.`}><ImagePlus size={14} /> Add scans…</button>
    </div>
    <div class="row">
      <button class="btn" disabled={watcher || !scans.remembered} onclick={() => void reopenRemembered()} title={scans.remembered ? `Read “${scans.remembered}” again` : 'Read the folder you used last time again'}><FolderOpen size={14} /> Reopen folder</button>
    </div>
  </div>
{:else if part === 'tools'}
  <div class="col">
    <div class="row">
      <button class="btn" class:on={trimming.on} disabled={!workable()} onclick={toggleTrim} title="Keep only the part of the scan you trace round (the sketch), so the rest does not clutter the views"><Scissors size={14} /> Trim to outline</button>
    </div>
    <div class="row">
      <button class="btn" data-tour="scans-align" class:on={align.on} disabled={!workable()} onclick={toggleAlign} title="Match spots on this scan to stations so it lies under the Map and you can trace over it. The page then goes with the trips of the stations it is matched to."><Crosshair size={14} /> Align under map</button>
    </div>
  </div>
{:else if part === 'place'}
  <div class="col">
    <div class="row">
      <label class="row" title="Which drawing the scan is placed in. Each has its own placement and outline, so one page can serve the Map, a Profile and a Cross Section.">Place in
        <select bind:value={align.kind} disabled={!placing} aria-label="Place the scan in">
          <option value="map">Map</option>
          <option value="profile" disabled={!cave.run}>Profile{cave.run ? ` (run ${cave.run})` : ''}</option>
          <option value="section">Cross Section</option>
        </select>
      </label>
      <label class="row" title="A page can hold several sketches (two plan sketches, or a row of cross sections). Each has its own outline and matches: trim and align them one at a time.">Sketch
        <select value={String(scansView.piece)} disabled={!placing} aria-label="Which sketch on the page" onchange={(e) => setPiece(e.currentTarget.value)}>
          {#each Array.from({ length: scansView.pieces }, (_, i) => i + 1) as n}<option value={String(n)}>{n} of {scansView.pieces}</option>{/each}
          {#if scansView.pieces < MAX_PIECES}<option value="new">+ Another sketch on this page</option>{/if}
        </select>
      </label>
    </div>
    <div class="row">
      <label class="row" title="The station whose cross section this sketch is. The Cross Section panel turns to it too.">Station
        <select value={cave.station} disabled={!placing || align.kind !== 'section'} aria-label="Cross section station" onchange={(e) => (cave.station = e.currentTarget.value)}>
          <option value="" disabled>Station…</option>
          {#each scansView.stations as s}<option value={s.id}>{s.station}</option>{/each}
        </select>
      </label>
    </div>
  </div>
{:else if part === 'list'}
  <div class="col">
    <div class="row">
      <label class="row" title="Show only the pages that still need attention"><input type="checkbox" bind:checked={scansView.hideDone} disabled={!scans.shown.length} /> Hide complete <span class="n">{scansView.done}/{scans.shown.length}</span></label>
    </div>
    <div class="row">
      <button class="btn" disabled={watcher || !scansView.localOnly || !!pages.total} onclick={() => void uploadLocal()} title={caveOnServer() ? 'Keep the pages read from a folder on this computer with the cave, so your other devices and people you share it with see them' : 'Keep the pages read from a folder on this computer with the cave and inside its file'}><CloudUpload size={14} /> Keep with cave</button>
    </div>
  </div>
{:else if part === 'matches'}
  <div class="col">
    <div class="row">
      <button class="btn" onclick={checkMatches} title="Turn on matching to move or add matches"><Crosshair size={14} /> Check matches</button>
    </div>
    <div class="row">
      <button class="btn" onclick={keepMatches} title="The matches are still right: stop flagging this page until the survey changes again"><Check size={14} /> Keep matches</button>
    </div>
  </div>
{:else}
  <div class="col">
    <div class="row">
      <button class="btn" onclick={() => showPanel('notebook')} title="Show the notebook page for the trip"><BookOpen size={14} /> Notebook</button>
    </div>
  </div>
{/if}

<style>
  .col { display: flex; flex-direction: column; gap: 4px; justify-content: center; height: 100%; font-size: 12px; overflow: hidden; }
  .row { display: flex; align-items: center; gap: 6px; height: 22px; color: var(--text); white-space: nowrap; }
  label.row { gap: 4px; }
  .n { color: var(--muted); font-size: 11px; }
  select { height: 22px; max-width: 160px; box-sizing: border-box; padding: 0 6px; background: var(--panel-2); color: var(--text); border: 1px solid var(--line); border-radius: var(--radius); font: inherit; }
  select:disabled { opacity: 0.4; }
  .btn { display: inline-flex; align-items: center; gap: 5px; height: 22px; padding: 0 8px; background: none; border: 1px solid var(--line); border-radius: var(--radius); color: var(--text); font: inherit; cursor: pointer; }
  .btn:hover:not(:disabled) { background: var(--panel-2); }
  .btn:disabled { opacity: 0.4; cursor: default; }
  .btn.on { background: var(--accent-bg); border-color: var(--accent); }
</style>
