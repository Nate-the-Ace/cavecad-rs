<script lang="ts">
  import { onMount } from 'svelte';
  import Ribbon from './components/Ribbon.svelte';
  import NewCave from './components/NewCave.svelte';
  import { initWorkspace } from './lib/workspace.svelte';
  import { engine, loadEngine, loadBuildInfo, type BuildInfo } from './lib/engine';
  import { cave, unsaved } from './lib/cave.svelte';
  import { guardUnload } from './lib/files';
  import { installDiagnostics } from './lib/diagnostics';
  import { live, readInviteFromUrl } from './lib/sync.svelte';
  import CaveShelf from './components/CaveShelf.svelte';
  import LiveShare from './components/LiveShare.svelte';
  import { viewChanged } from './lib/p2p.svelte';
  import { scans } from './lib/scans.svelte';
  import { autosaveSoon, flush, loadShelf, shelf } from './lib/shelf.svelte';
  import { checkRemembered } from './lib/scans.svelte';
  import PhoneShell from './components/PhoneShell.svelte';
  import { shellMode } from './lib/shell';

  const app = shellMode() === 'app'; // the phone app's one-panel shell, chosen by ?shell=app

  let version = $state('loading engine…');
  let info = $state<BuildInfo | null>(null);
  let failed = $state<string | null>(null);
  let host = $state<HTMLDivElement>();

  onMount(() => {
    const teardown = app ? () => {} : initWorkspace(host!);
    installDiagnostics();
    readInviteFromUrl();
    void checkRemembered(); // the scans kept from last time come back before any panel is opened
    const unguard = guardUnload();
    document.addEventListener('visibilitychange', keepNow);
    window.addEventListener('pagehide', keepNow);
    (async () => {
      try {
        await loadEngine();
        version = engine.version();
        await loadShelf();
        // A clean slate: the shelf opens first, unless someone sent an invite to a room.
        if (!cave.hasCave && shelf.startup && !live.pending) shelf.open = true;
      } catch (e) {
        failed = String(e);
      }
      info = await loadBuildInfo();
    })();
    return () => {
      unguard();
      document.removeEventListener('visibilitychange', keepNow);
      window.removeEventListener('pagehide', keepNow);
      teardown();
    };
  });

  // Edits are kept on the shelf a moment after they are made.
  $effect(() => {
    void cave.version;
    autosaveSoon();
  });
  // The host tells guests where it is looking.
  $effect(() => {
    void cave.trip;
    void cave.run;
    void cave.station;
    void scans.selected;
    viewChanged();
  });
  const keepNow = () => void flush();

  const dirty = $derived(unsaved());
  $effect(() => {
    document.title = `${dirty ? '• ' : ''}CaveCAD`; // a dot in the tab says there is something unsaved
  });

  const built = $derived(info?.builtAt ? new Date(info.builtAt).toLocaleTimeString() : '');
</script>

{#if app}
  <PhoneShell />
{:else}
<div class="shell">
  <Ribbon />
  <NewCave />
  <CaveShelf />
  <LiveShare />
  {#if info?.error}
    <div class="banner">Rust build failed. The page is showing the last good build.<pre>{info.error}</pre></div>
  {/if}
  {#if failed}<p class="err">Engine failed to load: {failed}</p>{/if}
  <div class="workspace" bind:this={host}></div>
  <footer>
    <span>{version}</span>
    {#if dirty}<span class="unsaved" title="Changes since the cave was opened or last saved. Save with Ctrl/Cmd+S.">Unsaved changes</span>{/if}
    {#if info}<span>build {info.git}{info.dirty ? '+' : ''} · {built}</span>{/if}
  </footer>
</div>
{/if}

<style>
  .shell { display: flex; flex-direction: column; height: 100%; }
  .workspace { flex: 1; min-height: 0; border-top: 1px solid var(--line); }
  .err, .banner { color: var(--danger); margin: 0; }
  .banner { background: var(--accent-bg); padding: 8px 12px; }
  .banner pre { margin: 4px 0 0; font-family: var(--mono); font-size: 12px; white-space: pre-wrap; }
  .unsaved { color: var(--warn); font-weight: 600; }
  footer { display: flex; gap: 16px; padding: 4px 12px; font-size: 12px; color: var(--muted);
    border-top: 1px solid var(--line); background: var(--panel); }
</style>
