<script lang="ts">
  // Settings > Connection (phone): the instrument link and the X1 quick reference; the developer tools (every
  // Bluetooth device, the instrument log in capture mode for an instrument that is not supported yet, the service
  // UUIDs, the frame log) folded under Diagnostics. The X1's standard, accuracy check and guided calibration are the
  // desktop's (their stored values are untouched here). No simulator on the phone.
  import { BookOpen, Bluetooth, ChevronRight, Copy, Trash2, Unplug } from '@lucide/svelte';
  import CalibrationGuide from './CalibrationGuide.svelte';
  import QuickRef from './QuickRef.svelte';
  import * as live from '../lib/survey.svelte';
  import { survey } from '../lib/survey.svelte';
  import { isLinked, linkLabel, showsDetail } from '../lib/phone-survey';
  import './settings.css';

  const linked = $derived(isLinked(survey.status));
  let quickRef = $state(false);
</script>

<div class="set">
  <div class="row">
    <span class="status" class:on={survey.status === 'connected'} class:warn={survey.status === 'lost' || survey.status === 'error'} role="status">{linkLabel(survey.status, survey.device)}</span>
    {#if linked}
      <button onclick={live.disconnect}><Unplug size={18} /> Disconnect</button>
    {:else}
      <button class="on" onclick={() => void live.connect('auto')}><Bluetooth size={18} /> Connect</button>
    {/if}
  </div>
  {#if survey.detail && showsDetail(survey.status)}<p class="line warn" role="alert">{survey.detail}</p>{/if}
  <button class="ref" onclick={() => (quickRef = true)}><BookOpen size={16} /> X1 quick reference</button>
  <details class="diag">
    <summary>Diagnostics <ChevronRight size={18} class="chev" /></summary>
    <div class="fold">
      <label class="chk"><input type="checkbox" bind:checked={survey.anyDevice} /> Show every Bluetooth device</label>
      <div class="row">
        <span class="lab">Log</span>
        <button onclick={() => void live.connect('capture')} disabled={linked}>Capture</button>
        <button onclick={() => navigator.clipboard?.writeText(survey.frames.join('\n'))} disabled={survey.frames.length === 0} aria-label="Copy log"><Copy size={16} /></button>
        <button onclick={() => (survey.frames = [])} disabled={survey.frames.length === 0} aria-label="Clear log"><Trash2 size={16} /></button>
      </div>
      <input type="text" bind:value={survey.services} placeholder="Capture service UUIDs" aria-label="Service UUIDs to reach" autocapitalize="off" autocomplete="off" spellcheck="false" />
      <pre class="log" aria-label="Instrument log">{survey.frames.join('\n') || 'No frames yet.'}</pre>
    </div>
  </details>
</div>

{#if survey.calibration}
  <div class="calib" role="dialog" aria-modal="true" aria-label="Guided calibration"><CalibrationGuide guide={survey.calibration} /></div>
{/if}
{#if quickRef}<QuickRef page="cavway-x1" onclose={() => (quickRef = false)} />{/if}

<style>
  .set summary { justify-content: space-between; min-height: var(--p-hit); }
  details[open] > summary :global(.chev) { transform: rotate(90deg); }
  .status { min-height: var(--p-row); display: flex; align-items: center; padding: 0 10px; border: 1px solid var(--line); border-radius: var(--sq, 999px); color: var(--muted); white-space: nowrap; overflow: hidden; text-overflow: ellipsis; box-sizing: border-box; }
  .status.on { border-color: var(--accent); color: var(--text); }
  .status.warn { border-color: var(--warn); color: var(--warn); }
  .set .ref { flex: none; min-height: var(--p-hit); }
  .diag summary { min-height: var(--p-hit); }
  .fold { display: flex; flex-direction: column; gap: var(--p-gap); padding: 0 8px 8px; }
  .log { height: 30vh; min-height: 48px; overflow: auto; margin: 0; font-size: var(--small, 11px); background: var(--panel-2); padding: var(--p-pad); border-radius: var(--p-radius); white-space: pre-wrap; word-break: break-all; -webkit-user-select: text; user-select: text; touch-action: pan-y; }
  /* the calibration guide over the whole phone screen, until its Close guide */
  .calib { position: fixed; inset: 0; z-index: 60; background: var(--panel); padding: calc(env(safe-area-inset-top) + var(--p-pad)) var(--p-pad) calc(env(safe-area-inset-bottom) + var(--p-pad)); box-sizing: border-box; overflow: auto; }
  .calib :global(.guide) { border: 0; padding: 0; gap: var(--p-gap); }
  .calib :global(.circles) { max-width: none; }
  .calib :global(.row button) { min-height: var(--p-row); }
</style>
