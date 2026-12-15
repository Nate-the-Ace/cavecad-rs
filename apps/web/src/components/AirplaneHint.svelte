<script lang="ts" module>
  // Whether the tip is shown at all, kept on this device (Settings > Survey has the switch).
  const KEY = 'cavecad.phone.airplaneHint';
  const read = () => {
    try {
      return localStorage.getItem(KEY) !== 'off';
    } catch {
      return true;
    }
  };
  export const airplaneTip = $state({ on: read() });
  /** Settings > Survey: show the Airplane Mode tip, or never. */
  export function setAirplaneTip(on: boolean) {
    airplaneTip.on = on;
    try {
      localStorage.setItem(KEY, on ? 'on' : 'off');
    } catch {
      /* storage unavailable: for this run only */
    }
  }
</script>

<script lang="ts">
  // The phone's Survey tab, before an instrument is connected and while the phone still has a network: a one-line
  // suggestion to turn on Airplane Mode for the cave. The app cannot switch Airplane Mode itself (iOS does not let
  // apps). × hides it until the app is opened again; Settings > Survey turns it off for good.
  import { Plane, X } from '@lucide/svelte';

  let { linked }: { linked: boolean } = $props();
  let hiddenNow = $state(false);
  // navigator.onLine is false in Airplane Mode (or with no network at all): then there is nothing to suggest
  let online = $state(typeof navigator === 'undefined' || navigator.onLine !== false);
  $effect(() => {
    const on = () => (online = true);
    const off = () => (online = false);
    addEventListener('online', on);
    addEventListener('offline', off);
    return () => {
      removeEventListener('online', on);
      removeEventListener('offline', off);
    };
  });
</script>

{#if airplaneTip.on && !hiddenNow && online && !linked}
  <div class="air" role="note" aria-label="Airplane Mode for the cave">
    <Plane size={18} />
    <span class="t">Going underground? Airplane Mode saves battery.</span>
    <button onclick={() => (hiddenNow = true)} aria-label="Hide for now"><X size={18} /></button>
  </div>
{/if}

<style>
  .air { display: flex; gap: 8px; align-items: center; padding: 0 0 0 10px; border: 1px solid var(--line); border-radius: var(--p-radius, 10px); background: var(--panel-2); color: var(--text); font-size: var(--p-font-small, 13px); }
  .air > :global(svg) { flex: none; color: var(--accent); }
  .t { flex: 1 1 auto; min-width: 0; line-height: 1.3; padding: 4px 0; }
  button { flex: none; display: inline-flex; align-items: center; justify-content: center; min-width: var(--p-hit, 44px); min-height: var(--p-hit, 44px); padding: 0; border: 0; background: none; color: var(--muted); touch-action: manipulation; cursor: pointer; }
</style>
