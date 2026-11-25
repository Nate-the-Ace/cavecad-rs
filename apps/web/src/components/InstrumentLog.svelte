<script lang="ts">
  // The instrument log and capture (for an instrument that is not supported yet), shared by the desktop Survey
  // panel (a collapsible section, with its connection choices) and the phone's Settings > Connection (just the
  // buttons and a bounded log box: the Bluetooth choices have their own rows there). Capture connects to any
  // Bluetooth device and logs every frame it sends.
  import * as live from '../lib/survey.svelte';
  import { survey } from '../lib/survey.svelte';

  let { compact = false }: { compact?: boolean } = $props();
  let showCapture = $state(false);
  const linked = $derived(survey.status === 'connected' || survey.status === 'lost');
</script>

{#snippet buttons()}
  <div class="row">
    <button class="small" onclick={() => live.connect('capture')} disabled={linked}>Connect in capture mode</button>
    <button class="small" onclick={() => navigator.clipboard?.writeText(survey.frames.join('\n'))} disabled={survey.frames.length === 0}>Copy log</button>
    <button class="small" onclick={() => (survey.frames = [])} disabled={survey.frames.length === 0}>Clear</button>
  </div>
{/snippet}

{#if compact}
  <section class="phone" aria-label="Instrument log">
    {@render buttons()}
    <pre aria-label="Frames received">{survey.frames.join('\n') || 'No frames yet.'}</pre>
  </section>
{:else}
  <details class="capture" bind:open={showCapture}>
    <summary>Instrument log, and capture for an instrument that is not supported yet</summary>
    <p class="hint">Capture connects to any Bluetooth device and logs every frame it sends. The browser can only reach services it is told about in advance: list the service UUIDs (from a Bluetooth scanner app such as nRF Connect), separated by spaces or commas.</p>
    <label class="chk"><input type="checkbox" bind:checked={survey.anyDevice} /> Show every Bluetooth device when connecting (if the instrument is not offered by default)</label>
    <textarea bind:value={survey.services} rows="2" placeholder="service uuids, e.g. 0000ffe0-0000-1000-8000-00805f9b34fb" aria-label="Service UUIDs to reach"></textarea>
    {@render buttons()}
    <pre aria-label="Frames received">{survey.frames.join('\n') || 'No frames yet.'}</pre>
  </details>
{/if}

<style>
  button { font: inherit; padding: 10px 14px; min-height: 44px; border: 1px solid var(--line); border-radius: var(--radius); background: var(--panel-2); color: var(--text); cursor: pointer; display: inline-flex; align-items: center; justify-content: center; gap: 6px; touch-action: manipulation; }
  button:disabled { opacity: 0.45; cursor: default; }
  button.small { min-height: 34px; padding: 4px 10px; font-size: 13px; }
  .row { display: flex; flex-wrap: wrap; gap: 8px; }
  .row button { flex: 1; }
  .hint { color: var(--muted); font-size: 12px; }
  .chk { display: inline-flex; align-items: center; gap: 6px; min-height: 44px; }
  .chk input { width: 20px; height: 20px; }
  .capture summary { cursor: pointer; color: var(--muted); font-size: 13px; padding: 6px 0; }
  .capture textarea { width: 100%; box-sizing: border-box; font: inherit; font-size: 12px; padding: 6px; border: 1px solid var(--line); border-radius: var(--radius); background: var(--panel-2); color: var(--text); margin: 6px 0; }
  .capture pre { max-height: 200px; overflow: auto; font-size: 11px; background: var(--panel-2); padding: 6px; border-radius: var(--radius); margin: 8px 0 0; white-space: pre-wrap; word-break: break-all; }
  /* Phone: the buttons on top, the log fills the rest of the screen and is the one thing that scrolls. */
  .phone { display: flex; flex-direction: column; gap: 8px; height: 100%; min-height: 0; }
  .phone .row { flex-wrap: nowrap; flex: none; }
  .phone button.small { min-height: 44px; font-size: 14px; padding: 4px 6px; }
  .phone pre { flex: 1 1 0; min-height: 60px; overflow: auto; margin: 0; font-size: 11px; background: var(--panel-2); padding: 8px; border-radius: var(--radius); white-space: pre-wrap; word-break: break-all; -webkit-user-select: text; user-select: text; touch-action: pan-y; }
</style>
