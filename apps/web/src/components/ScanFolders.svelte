<script lang="ts">
  // The Scan folders window: which folders the Scans list is drawn from. Remove from Scans takes a folder out of sight for
  // everyone and leaves its files; Delete asks first. Desktop layout only (a phone has no such folders).
  import { CircleMinus, CirclePlus, Folder, FolderOpen, ImagePlus, Trash2, X } from '@lucide/svelte';
  import PanelUndo from './PanelUndo.svelte';
  import { onServer } from '../lib/cave-pages.svelte';
  import { runBetween } from '../lib/pick-run';
  import { room } from '../lib/room.svelte';
  import { osOf, revealLabel } from '../lib/scan-location';
  import { isMobile } from '../lib/deliver-file';
  import { addScans, revealReal, scans } from '../lib/scans.svelte';
  import { deleteFolders, folderLines, scanFoldersWindow, takeOut } from '../lib/scan-folders.svelte';
  import { isDesktop } from '../lib/desktop';

  const os = osOf(navigator.platform ?? '', navigator.userAgent ?? '');
  const lines = $derived(scanFoldersWindow.open ? folderLines() : []);
  let chosen = $state<string[]>([]);
  let anchor = '';
  let busy = $state(false);
  const picked = $derived(lines.filter((l) => chosen.includes(l.path)));
  const back = $derived(picked.length > 0 && picked.every((l) => l.off));
  const watcher = $derived(room.role === 'watcher');

  function pick(e: MouseEvent | KeyboardEvent, path: string) {
    const all = lines.map((l) => l.path);
    if (e.shiftKey && all.includes(anchor)) chosen = runBetween(all, anchor, path);
    else {
      chosen = e.metaKey || e.ctrlKey ? (chosen.includes(path) ? chosen.filter((p) => p !== path) : [...chosen, path]) : [path];
      anchor = path;
    }
  }
  const close = () => {
    scanFoldersWindow.open = false;
    chosen = [];
  };
  async function remove() {
    busy = true;
    try {
      await deleteFolders(picked);
    } finally {
      busy = false;
    }
  }
  function onkeydown(e: KeyboardEvent) {
    if (e.key !== 'Escape') return;
    e.stopPropagation();
    close();
  }
  const size = (n: number) => (n < 1e6 ? `${Math.ceil(n / 1e3)} KB` : `${(n / 1e6).toFixed(n < 1e7 ? 1 : 0)} MB`);
  const some = (n: number, of: number) => (!n ? 'No' : n === of ? 'Yes' : `${n} of ${of}`);
  const focus = (n: HTMLElement) => n.focus();
</script>

{#if scanFoldersWindow.open}
  <div class="veil" role="presentation" onclick={close}>
    <!-- svelte-ignore a11y_click_events_have_key_events -->
    <div class="box" role="dialog" aria-modal="true" aria-label="Scan folders" tabindex="-1" use:focus onclick={(e) => e.stopPropagation()} {onkeydown}>
      <header>
        <h2>Scan folders</h2>
        <PanelUndo scope="scans" label="in the scans" />
        <span class="grow"></span>
        <button class="x" aria-label="Close" title="Close (Esc)" onclick={close}><X size={16} /></button>
      </header>
      {#if isDesktop() && scans.root}
        <div class="where"><FolderOpen size={14} /><code title={scans.root}>{scans.root}</code><button onclick={() => void revealReal('')}>{revealLabel(os)}</button></div>
      {/if}
      <div class="list">
        <table>
          <thead><tr><th>Folder</th><th class="num">Pages</th><th class="num">Size</th><th>On this {os === 'mac' ? 'Mac' : 'computer'}</th>{#if onServer()}<th>On the server</th>{/if}<th>In Scans</th></tr></thead>
          <tbody>
            {#each lines as l (l.path)}
              <tr class:sel={chosen.includes(l.path)} class:off={l.off} tabindex="0" aria-selected={chosen.includes(l.path)} onclick={(e) => pick(e, l.path)} onkeydown={(e) => { if (e.key === 'Enter' || e.key === ' ') { e.preventDefault(); pick(e, l.path); } }}>
                <td class="name" title={l.path}><Folder size={13} /> {l.path || 'Not in a folder'}</td>
                <td class="num">{l.pages.length}</td>
                <td class="num">{size(l.size)}</td>
                <td>{some(l.here, l.pages.length)}</td>
                {#if onServer()}<td>{some(l.server, l.pages.length)}</td>{/if}
                <td>{l.off ? 'Removed' : 'Shown'}</td>
              </tr>
            {/each}
          </tbody>
        </table>
      </div>
      {#if scans.message}<div class="msg" role="status">{scans.message}</div>{/if}
      <footer>
        <button disabled={watcher || busy} onclick={() => void addScans()}><ImagePlus size={14} /> {isMobile() ? 'Add scans…' : 'Add folder…'}</button>
        <span class="grow"></span>
        <button disabled={watcher || busy || !picked.length || picked.some((l) => !l.path)} title={back ? 'Shows these folders in Scans again' : 'Takes these folders out of Scans for everyone. No file is deleted, and new pictures in them stay out too.'} onclick={() => takeOut(picked.map((l) => l.path), !back)}>{#if back}<CirclePlus size={14} /> Show in Scans{:else}<CircleMinus size={14} /> Remove from Scans{/if}</button>
        <button class="danger" disabled={watcher || busy || !picked.some((l) => l.pages.length)} onclick={() => void remove()}><Trash2 size={14} /> Delete…</button>
      </footer>
    </div>
  </div>
{/if}

<style>
  .veil { position: fixed; inset: 0; background: rgba(0, 0, 0, 0.5); display: grid; place-items: center; z-index: 50; }
  .box { width: min(820px, 96vw); max-height: min(640px, 92vh); background: var(--panel); color: var(--text); border: 1px solid var(--line); border-radius: 10px; display: flex; flex-direction: column; outline: none; overflow: hidden; font-size: 13px; }
  header { display: flex; align-items: center; gap: 12px; padding: 10px 12px 10px 16px; border-bottom: 1px solid var(--line); }
  h2 { margin: 0; font-size: 16px; }
  .grow { flex: 1; }
  .x { display: grid; place-items: center; width: 30px; height: 30px; padding: 0; border: 0; border-radius: 6px; background: none; color: var(--muted); }
  .where { display: flex; align-items: center; gap: 8px; padding: 10px 16px; color: var(--muted); }
  .where code { flex: 1; min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .list { flex: 1; min-height: 80px; overflow: auto; }
  table { width: 100%; border-collapse: collapse; }
  th { position: sticky; top: 0; background: var(--panel); text-align: left; font-size: 11px; color: var(--muted); padding: 6px 10px; border-bottom: 1px solid var(--line); white-space: nowrap; }
  td { padding: 5px 10px; border-bottom: 1px solid var(--line); white-space: nowrap; }
  .name { max-width: 340px; overflow: hidden; text-overflow: ellipsis; padding-left: 16px; }
  .num { text-align: right; font-variant-numeric: tabular-nums; }
  tbody tr { cursor: pointer; user-select: none; }
  tbody tr:hover { background: var(--panel-2); }
  tbody tr:focus-visible { outline: 2px solid var(--accent); outline-offset: -2px; }
  tr.sel, tbody tr.sel:hover { background: var(--accent-bg); }
  tr.off td { color: var(--muted); }
  .msg { padding: 8px 16px 0; color: var(--muted); }
  footer { display: flex; align-items: center; gap: 8px; padding: 12px 16px; }
  button { display: inline-flex; align-items: center; gap: 6px; font: inherit; padding: 5px 11px; border: 1px solid var(--line); border-radius: 6px; background: var(--panel-2); color: var(--text); cursor: pointer; }
  button:disabled { opacity: 0.45; cursor: default; }
  .danger { color: var(--danger); }
</style>
