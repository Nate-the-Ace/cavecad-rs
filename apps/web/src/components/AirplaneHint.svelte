<script lang="ts">
  // The phone's Survey tab, before an instrument is connected and while the phone still has a network: a suggestion to
  // turn on Airplane Mode for the cave (saves battery; CaveCAD works fully offline and syncs when back in signal).
  // Airplane Mode turns Bluetooth off too, so the order matters: Airplane Mode, Bluetooth back on, then Connect.
  // The app cannot switch Airplane Mode itself (iOS does not let apps), so this only says how.
  // "Got it" hides it until the app is opened again; "Don't show again" is kept on this device.
  import { Plane, X } from '@lucide/svelte';

  const KEY = 'cavecad.phone.airplaneHint';
  const read = () => {
    try {
      return localStorage.getItem(KEY) !== 'off';
    } catch {
      return true;
    }
  };

  let { linked }: { linked: boolean } = $props();
  let wanted = $state(read());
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

  function never() {
    wanted = false;
    try {
      localStorage.setItem(KEY, 'off');
    } catch {
      /* storage unavailable: hidden for this run */
    }
  }
</script>

{#if wanted && !hiddenNow && online && !linked}
  <div class="air" role="note" aria-label="Airplane Mode for the cave">
    <Plane size={18} />
    <p><b>Going underground?</b> Turn on Airplane Mode to save battery. CaveCAD works fully offline and syncs when you are back in signal. Then turn Bluetooth back on and Connect.</p>
    <div class="acts">
      <button onclick={() => (hiddenNow = true)} aria-label="Hide for now"><X size={16} /> Got it</button>
      <button class="never" onclick={never}>Don't show again</button>
    </div>
  </div>
{/if}

<style>
  .air { display: grid; grid-template-columns: auto minmax(0, 1fr); gap: 6px 10px; align-items: start; padding: 10px 12px; border: 1px solid var(--line); border-radius: var(--p-radius, 10px); background: var(--panel-2); color: var(--text); font-size: var(--p-font-small, 13px); }
  .air :global(svg) { margin-top: 2px; color: var(--accent); }
  .air p { margin: 0; line-height: 1.35; }
  .acts { grid-column: 2; display: flex; gap: 8px; }
  .acts button { display: inline-flex; align-items: center; gap: 4px; min-height: var(--p-hit, 40px); padding: 0 12px; border: 1px solid var(--line); border-radius: var(--p-radius, 10px); background: var(--panel); color: var(--text); font: inherit; touch-action: manipulation; cursor: pointer; }
  .acts .never { border-color: transparent; background: none; color: var(--muted); }
</style>
