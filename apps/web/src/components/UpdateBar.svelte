<script lang="ts">
  // The desktop app's "a new version is ready" bar (lib/desktop-update.svelte.ts). Shown only in the desktop app,
  // only once an update is downloaded and verified, and gone after "Later" until the next start.
  import { can } from '../lib/can.svelte';
  import { openUserMenu } from '../lib/user-menu';
  import { restartIntoUpdate, update } from '../lib/desktop-update.svelte';
</script>

{#if update.found && !update.hidden}
  <div class="bar" role="status">
    {#if update.found.installable}
      <span><b>CaveCAD {update.found.version} is ready.</b> {update.problem}</span>
      <button class="go" onclick={() => void restartIntoUpdate()} disabled={update.installing}>{update.installing ? 'Restarting…' : 'Restart now'}</button>
    {:else}
      <span><b>CaveCAD {update.found.version} is out.</b> This copy cannot replace itself.</span>
      {#if can('server')}<button class="go" onclick={() => openUserMenu('account')}>Download…</button>{/if}
    {/if}
    <button onclick={() => (update.hidden = true)} disabled={update.installing}>Later</button>
  </div>
{/if}

<style>
  .bar {
    display: flex;
    align-items: center;
    gap: 12px;
    padding: 6px 12px;
    background: var(--accent-soft, #1d3a5c);
    color: var(--text, #e6edf3);
    font-size: var(--fs, 13px);
    border-bottom: 1px solid var(--border, #30363d);
  }
  .bar span {
    flex: 1;
  }
  button {
    font: inherit;
  }
  /* the desktop: cells the height of the strip */
  :global(.shell.docked) > .bar { display: flex; align-items: stretch; flex: none; padding-left: 12px; background: var(--accent-bg); color: var(--text); font-size: var(--fs, 13px); border-bottom: 1px solid var(--line); }
  :global(.shell.docked) > .bar span { flex: 1; align-self: center; padding: 5px 0; }
  :global(.shell.docked) > .bar button { min-height: 32px; padding: 0 14px; border: 0; border-left: 1px solid var(--line); border-radius: 0; background: none; color: var(--text); font: inherit; font-weight: 600; cursor: pointer; }
  :global(.shell.docked) > .bar button:hover { background: var(--panel-2); }
</style>
