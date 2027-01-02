<script lang="ts">
  // Settings > Cave (phone): the open cave's name (with the unsaved dot), Surface Data (the same dialog the desktop
  // ribbon opens: App mounts it, this only raises it), syncing with the desktop or another phone through one file
  // (lib/handoff-flow.ts: the share sheet to send it, the file picker to bring one in), and one Export… sheet: the drawing
  // as DXF and the station checklist as CSV (lib/phone-export.ts: the share sheet where there is one, otherwise a download).
  import { untrack } from 'svelte';
  import { Download, FolderInput, HardDrive, Mountain, PenTool, Send, Table, Undo2 } from '@lucide/svelte';
  import { shelf } from '../lib/shelf.svelte';
  import { onServer } from '../lib/cave-pages.svelte';
  import { idbPages } from '../lib/local-pages-idb';
  import { MAX_TOTAL_BYTES, caveSpace, clipsCrowd, spaceText, type CaveSpace } from '../lib/local-pages';
  import { cave, unsaved } from '../lib/cave.svelte';
  import { surface } from '../lib/surface.svelte';
  import { exportCaveDxf, exportStationsCsv } from '../lib/phone-export';
  import { clipsToFree, freeClips, freedCount, keepClipsAgain, syncFromFile, syncToFile } from '../lib/handoff-flow';
  import type { FreeableClip } from '../lib/sync-holdings';
  import { lastSync } from '../lib/sync-result.svelte';
  import './settings.css';

  let message = $state('');
  let busy = $state(false);
  async function run(f: () => Promise<string | null>) {
    if (busy) return;
    busy = true;
    try {
      message = (await f()) ?? '';
    } catch (e) {
      message = e instanceof Error ? e.message : String(e);
    } finally {
      busy = false;
    }
  }
  let exporting = $state(false);
  function exportAs(f: () => Promise<string | null>) {
    exporting = false;
    void run(f);
  }
  const syncIn = async () => (await syncFromFile())?.message ?? null;
  const dirty = $derived(cave.hasCave && unsaved());
  let free = $state<{ clips: FreeableClip[]; offer: string }>({ clips: [], offer: '' });
  let freed = $state(0);
  async function refresh() {
    free = await clipsToFree();
    freed = freedCount();
  }
  $effect(() => {
    void cave.opened;
    void lastSync.message; // a sync may have taught this device what another one holds
    void refresh();
  });
  const freeUp = async () => {
    const m = await freeClips(free.clips);
    await refresh();
    return m;
  };
  const keepAll = async () => {
    const m = keepClipsAgain();
    await refresh();
    return m;
  };
  // the cave's space in this browser (a cave kept here: every free user's, a member's cave with no room)
  let space = $state<CaveSpace | null>(null);
  $effect(() => {
    void cave.version;
    const id = shelf.currentId;
    const here = cave.hasCave && !onServer();
    untrack(() => {
      if (!here || !id) {
        space = null;
        return;
      }
      idbPages.list(id).then((k) => (space = caveSpace(k))).catch(() => (space = null));
    });
  });
  const pct = (n: number) => `${Math.min(100, (n / MAX_TOTAL_BYTES) * 100)}%`;
</script>

<div class="set">
  <div class="name" role="status" aria-label="Open cave{dirty ? ', unsaved changes' : ''}">
    <span class="n">{cave.hasCave ? cave.name || 'Untitled cave' : 'No cave open'}</span>
    {#if dirty}<i class="dot" title="Unsaved changes"></i>{/if}
  </div>
  <button class="big" onclick={() => (surface.dialog = true)} disabled={!cave.hasCave}><Mountain size={18} /> Surface Data</button>
  <button class="big" onclick={() => run(syncToFile)} disabled={!cave.hasCave || busy}><Send size={18} /> Sync to another device</button>
  <button class="big" onclick={() => run(syncIn)} disabled={busy}><FolderInput size={18} /> Sync from another device</button>
  <button class="big" onclick={() => (exporting = true)} disabled={!cave.hasCave || busy}><Download size={18} /> Export…</button>
  {#if message}<p class="line" role="status">{message}</p>{/if}
  {#if message && lastSync.shown && lastSync.message === message && lastSync.details.length}<button class="big" onclick={() => (lastSync.open = true)}>Details</button>{/if}
  {#if free.offer}<button class="big" onclick={() => run(freeUp)} disabled={busy}><HardDrive size={18} /> {free.offer}</button>{/if}
  {#if freed}<button class="big" onclick={() => run(keepAll)} disabled={busy}><Undo2 size={18} /> Keep freed clips on this phone again</button>{/if}
  {#if space}
    <div class="space" aria-label="Space used by this cave on this device">
      <p class="line">Kept with this cave on this device</p>
      <div class="bar"><i style:width={pct(space.photos)} class="ph"></i><i style:width={pct(space.clips)} class="cl"></i><i style:width={pct(space.notes)} class="nt"></i><i style:width={pct(space.other)} class="ot"></i></div>
      <p class="line">{spaceText(space)}</p>
      {#if clipsCrowd(space)}<p class="line warn">Clips take most of the room.</p>{/if}
    </div>
  {/if}
</div>

{#if exporting}
  <div class="veil" role="presentation" onclick={() => (exporting = false)}></div>
  <div class="sheet" role="dialog" aria-label="Export">
    <header><b>Export</b><button class="done" onclick={() => (exporting = false)}>Done</button></header>
    <button onclick={() => exportAs(exportCaveDxf)} disabled={busy}><PenTool size={18} /> Drawing (DXF)</button>
    <button onclick={() => exportAs(exportStationsCsv)} disabled={busy}><Table size={18} /> Stations (CSV)</button>
  </div>
{/if}

<style>
  .space { padding: 0 var(--p-pad); }
  .bar { height: 10px; border-radius: var(--sq, 5px); background: var(--panel-2); overflow: hidden; display: flex; }
  .bar i { display: block; height: 100%; }
  .bar .ph { background: #2563eb; }
  .bar .cl { background: #7a3fd0; }
  .bar .nt { background: #16794a; }
  .bar .ot { background: #98a2b3; }
  .warn { color: var(--warn, #a15c00); }
  .name { display: flex; align-items: center; gap: 8px; min-height: var(--p-hit); flex: none; padding: 0 var(--p-pad); font-size: var(--p-font); font-weight: 600; }
  .name .n { min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .dot { flex: none; width: 8px; height: 8px; border-radius: 50%; background: var(--warn, #f0a020); }
  .veil { position: fixed; inset: 0; z-index: 50; background: rgba(0, 0, 0, 0.4); }
  .sheet {
    position: fixed; left: 0; right: 0; bottom: 0; z-index: 51; display: flex; flex-direction: column; gap: var(--p-gap);
    padding: var(--p-pad) var(--p-pad) calc(var(--p-pad) + env(safe-area-inset-bottom)); box-sizing: border-box;
    background: var(--panel); color: var(--text); border-top: 1px solid var(--line); border-radius: var(--sq, 12px 12px 0 0);
  }
  .sheet header { display: flex; align-items: center; justify-content: space-between; padding-left: 4px; }
  .sheet button { font: inherit; font-size: var(--p-font); min-height: var(--p-hit); padding: 0 12px; border: 1px solid var(--line); border-radius: var(--p-radius); background: var(--panel-2); color: var(--text); display: inline-flex; align-items: center; justify-content: flex-start; gap: 10px; cursor: pointer; touch-action: manipulation; box-sizing: border-box; }
  .sheet button:disabled { opacity: 0.45; cursor: default; }
  .sheet .done { justify-content: center; min-width: 72px; background: var(--accent); border-color: var(--accent); color: var(--on-accent, #fff); font-weight: 600; }
  .set .big { flex: none; min-height: var(--p-hit); justify-content: flex-start; padding: 0 12px; gap: 10px; }
</style>
