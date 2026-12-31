<script lang="ts">
  // The last sync's one line with a Details link (desktop and web: a small bar at the bottom of the window; the phone
  // shows the line in Settings > Cave, with its own Details button), and the Details sheet: what came in, worked out from
  // what the merge applied (lib/handoff.ts `syncDetails`), nothing stored.
  import { X } from '@lucide/svelte';
  import { lastSync, noteSync } from '../lib/sync-result.svelte';
  import { phone } from '../lib/phone.svelte';
  import { openBringIn, undoBringIn } from '../lib/bring-in.svelte';

  // "Bring it into <name>…" on a same-name cave added as its own, and Undo on a bring-in's line (lib/bring-in.svelte.ts)
  async function bringItIn() {
    const b = lastSync.bringIn;
    if (!b) return;
    const why = await openBringIn(b.copyId, b.into);
    if (why) noteSync({ message: why });
  }
  async function undo() {
    const id = lastSync.undo;
    if (!id) return;
    lastSync.undo = '';
    const said = await undoBringIn(id);
    if (lastSync.message !== said) noteSync({ message: said });
  }

  const close = () => {
    lastSync.shown = false;
    lastSync.open = false;
  };
  function keys(e: KeyboardEvent) {
    if (lastSync.open && e.key === 'Escape') lastSync.open = false;
  }
</script>

<svelte:window onkeydown={keys} />
{#if lastSync.shown && !phone.on}
  <div class="syncbar" role="status">
    <span class="msg">{lastSync.message}</span>
    {#if lastSync.details.length}<button class="link" onclick={() => (lastSync.open = true)}>Details</button>{/if}
    {#if lastSync.bringIn}<button class="link" onclick={() => void bringItIn()}>Bring it into {lastSync.bringIn.name}…</button>{/if}
    {#if lastSync.undo}<button class="link" onclick={() => void undo()}>Undo</button>{/if}
    <button class="x" title="Close" aria-label="Close" onclick={close}><X size={14} /></button>
  </div>
{/if}
{#if lastSync.open}
  <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions: Escape closes it (keys) -->
  <div class="back" onclick={() => (lastSync.open = false)}></div>
  <div class="sheet dwin" class:phone={phone.on} role="dialog" aria-modal="true" aria-label="What came in">
    <h3>What came in</h3>
    <ul>
      {#each lastSync.details as line}<li>{line}</li>{/each}
    </ul>
    <div class="foot"><button class="done" onclick={() => (lastSync.open = false)}>Done</button></div>
  </div>
{/if}

<style>
  .syncbar { position: fixed; left: 50%; bottom: 12px; transform: translateX(-50%); z-index: 70; display: flex; align-items: center; gap: 10px; max-width: min(720px, calc(100vw - 32px)); padding: 6px 8px 6px 12px; background: var(--panel); border: 1px solid var(--line); border-radius: var(--radius); box-shadow: 0 6px 18px rgb(0 0 0 / 0.2); font-size: var(--fs, 13px); color: var(--text); }
  .msg { min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .link { flex: none; background: none; border: 0; padding: 0; color: var(--accent); cursor: pointer; font-size: var(--fs, 13px); text-decoration: underline; }
  .x { flex: none; display: inline-flex; background: none; border: 0; padding: 2px; cursor: pointer; color: var(--muted); }
  .back { position: fixed; inset: 0; z-index: 80; background: rgb(0 0 0 / 0.3); }
  .sheet { position: fixed; z-index: 81; left: 50%; top: 50%; transform: translate(-50%, -50%); width: min(440px, calc(100vw - 32px)); max-height: 70vh; overflow: auto; padding: 14px 16px; background: var(--panel); border: 1px solid var(--line); border-radius: var(--radius); box-shadow: 0 10px 30px rgb(0 0 0 / 0.3); color: var(--text); }
  .sheet.phone { top: auto; bottom: 0; transform: translateX(-50%); width: 100vw; max-height: 80vh; border-radius: var(--radius) var(--radius) 0 0; }
  h3 { margin: 0 0 8px; font-size: 15px; }
  ul { margin: 0 0 12px; padding-left: 18px; font-size: var(--fs, 13px); line-height: 1.5; }
  .done { float: right; }
</style>
