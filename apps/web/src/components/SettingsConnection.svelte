<script lang="ts">
  // Settings > Connection: the instrument link (status, connect/disconnect, the simulator and which device it
  // pretends to be), how Bluetooth devices are found, and the instrument log, the one list that scrolls.
  import SimulatorOptions from './SimulatorOptions.svelte';
  import InstrumentLog from './InstrumentLog.svelte';
  import * as live from '../lib/survey.svelte';
  import { survey } from '../lib/survey.svelte';
  import './settings.css';

  const linked = $derived(survey.status === 'connected' || survey.status === 'connecting' || survey.status === 'lost');
  const simulating = $derived(survey.kind === 'simulator' && linked);
  const status = $derived(
    survey.status === 'connected' ? `Connected: ${survey.device || 'instrument'}`
    : survey.status === 'connecting' ? 'Connecting…'
    : survey.status === 'lost' ? 'Connection lost, reconnecting…'
    : survey.status === 'error' ? 'Could not connect'
    : survey.status === 'unsupported' ? 'No Bluetooth here'
    : 'No instrument connected'
  );
</script>

<div class="set">
  <p class="status" class:on={survey.status === 'connected'} class:warn={survey.status === 'lost' || survey.status === 'error'} role="status">
    <b>{status}</b>
    {#if survey.detail && survey.status !== 'connected'}<span>{survey.detail}</span>{/if}
  </p>
  <div class="row">
    {#if linked}
      <button onclick={live.disconnect}>Disconnect</button>
    {:else}
      <button class="on" onclick={() => void live.connect('auto')}>Connect instrument</button>
    {/if}
    <button class:on={simulating} aria-pressed={simulating} onclick={() => (simulating ? live.disconnect() : void live.connect('simulator'))}>Simulator {simulating ? 'on' : 'off'}</button>
  </div>
  <div class="sim"><SimulatorOptions /></div>
  <label class="chk"><input type="checkbox" bind:checked={survey.anyDevice} /> <span>Show every Bluetooth device<small>If the instrument is not offered by default</small></span></label>
  <input type="text" bind:value={survey.services} placeholder="Capture service UUIDs, space or comma separated" aria-label="Service UUIDs to reach" autocapitalize="off" autocorrect="off" spellcheck="false" />
  <h3>Instrument log</h3>
  <div class="log"><InstrumentLog compact /></div>
</div>

<style>
  .status { margin: 0; padding: 6px 10px; border: 1px solid var(--line); border-radius: var(--radius); display: flex; flex-direction: column; gap: 2px; min-height: 44px; box-sizing: border-box; justify-content: center; flex: none; font-size: 15px; }
  .status span { color: var(--muted); font-size: 13px; display: -webkit-box; -webkit-line-clamp: 2; line-clamp: 2; -webkit-box-orient: vertical; overflow: hidden; }
  .status.on { border-color: var(--accent); }
  .status.warn { border-color: var(--warn); color: var(--warn); }
  .sim { flex: none; }
  /* The device and quirk selects of the desktop ribbon, here side by side at finger size. */
  .sim :global(.sim) { flex-direction: row; min-width: 0; height: auto; gap: 8px; font-size: 14px; }
  .sim :global(label) { flex: 1 1 0; min-width: 0; height: auto; }
  .sim :global(span) { display: none; }
  .sim :global(select) { height: 44px; font-size: 16px; padding: 0 8px; }
  .log { flex: 1 1 0; min-height: 0; }
</style>
