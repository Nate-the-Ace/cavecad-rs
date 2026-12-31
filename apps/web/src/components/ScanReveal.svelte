<script lang="ts">
  // Show a scan page or folder where it really is on this computer. The desktop app opens Finder or Explorer there; a
  // browser may not, so it asks once where the scans folder lives and hands back the full path, copied.
  import { isDesktop } from '../lib/desktop';
  import { cleanRoot, copyPathHint, fullPath, osOf, revealHint, revealLabel } from '../lib/scan-location';
  import { realPlaces, realRoot, revealReal, scans, setRealRoot } from '../lib/scans.svelte';

  const os = osOf(navigator.platform ?? '', navigator.userAgent ?? '');
  let asking = $state<{ path: string } | null>(null);
  let rootText = $state('');
  let wrong = $state(false);
  let revealed = $state<{ full: string; copied: boolean } | null>(null);

  export async function reveal(path: string): Promise<void> {
    revealed = null;
    if (isDesktop() && realPlaces(path).length) return void revealReal(path);
    const root = realRoot(scans.folder);
    if (!root) {
      asking = { path };
      rootText = '';
      wrong = false;
      return;
    }
    const full = fullPath(root, path);
    let copied = false;
    try {
      await navigator.clipboard.writeText(full);
      copied = true;
    } catch {
      /* not allowed here: the path is shown to copy by hand */
    }
    revealed = { full, copied };
  }

  function save() {
    const root = cleanRoot(rootText);
    wrong = !root;
    if (!root || !asking) return;
    setRealRoot(scans.folder, root);
    const path = asking.path;
    asking = null;
    if (path) void reveal(path);
  }
</script>

{#if asking}
  <div class="strip" role="group" aria-label="Where the scans folder is">
    <span class="say" title={copyPathHint(os)}>Full path of “{scans.folder}”</span>
    <input class:wrong title={copyPathHint(os)} bind:value={rootText} placeholder={os === 'windows' ? 'C:\\Users\\you\\Documents\\scans' : '/Users/you/Documents/scans'} aria-label="Full path of the scans folder" aria-invalid={wrong} onkeydown={(e) => (e.key === 'Enter' ? save() : e.key === 'Escape' && ((asking = null), e.stopPropagation()))} />
    {#if wrong}<span class="say err" role="alert">Starts with / or a drive letter</span>{/if}
    <button onclick={save}>{asking.path ? `Save and ${revealLabel(os).replace(/^./, (c) => c.toLowerCase())}` : 'Save'}</button>
    <button onclick={() => (asking = null)}>Cancel</button>
  </div>
{:else if revealed}
  <div class="strip" role="status">
    <span class="say" title={revealHint(os)}><b>{revealed.copied ? 'Copied:' : 'Copy it:'}</b> <code>{revealed.full}</code></span>
    <button onclick={() => ((asking = { path: '' }), (rootText = realRoot(scans.folder)), (revealed = null))} title="The folder moved, or the path was wrong">Change folder location</button>
    <button onclick={() => (revealed = null)}>Dismiss</button>
  </div>
{/if}

<style>
  .say { display: inline-flex; align-items: center; gap: 6px; padding: 0 10px; min-width: 0; }
  .err { color: var(--danger); }
  input { flex: 1; min-width: 200px; }
  input.wrong { box-shadow: inset 0 0 0 2px var(--danger); }
  code { font-family: var(--mono, monospace); user-select: all; -webkit-user-select: all; word-break: break-all; }
  .strip button { border-left: 1px solid var(--line); border-right: 0; }
  .strip button:first-of-type { margin-left: auto; }
</style>
