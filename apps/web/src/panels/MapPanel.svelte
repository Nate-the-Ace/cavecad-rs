<script lang="ts">
  // The Map. On the dock (desktop, web, iPad) the live shot strip sits over its bottom while instruments are on and the
  // Survey panel is not visible (D3 B; user window > Options > Survey turns it off); the phone mounts its own strip
  // over the Sketch screen, so this file draws only the view there.
  import Viewport3D from '../components/Viewport3D.svelte';
  import LiveStrip from '../components/LiveStrip.svelte';
  import { phone } from '../lib/phone.svelte';
  import { phonePrefs } from '../lib/phone-prefs.svelte';
  import { showInstruments } from '../lib/features';
  import { liveStripOnDock } from '../lib/phone-livestrip';
  import { survey } from '../lib/survey.svelte';
  import { panelState, showPanel } from '../lib/workspace.svelte';
  import { offerMap, padCave } from '../lib/pad-cave.svelte';

  // shown only while a survey device is in use (connecting, connected, or dropped): no device, no "Connect" bar over the Map
  const strip = $derived(liveStripOnDock({ phone: phone.on, instruments: showInstruments, enabled: phonePrefs.liveStrip, surveyVisible: !!panelState.visible.survey, status: survey.status }));

  // the iPad's in-cave screen lifts this box out of the dock (lib/pad-cave.svelte.ts)
  let dock = $state<HTMLElement | null>(null);
  let inner = $state<HTMLElement | null>(null);
  $effect(() => (dock && inner ? offerMap(dock, inner) : undefined));
</script>

{#if phone.on}
  <Viewport3D />
{:else}
  <div class="mapdock" data-canvas class:incave={padCave.on} bind:this={dock}>
    <div class="inner" bind:this={inner}><Viewport3D /></div>
    {#if strip && !padCave.on}<LiveStrip dock onDetail={() => showPanel('survey')} />{/if}
  </div>
{/if}

<style>
  .mapdock { position: relative; width: 100%; height: 100%; container: mapdock / size; }
  /* its middle stays put while the box around it slides, whichever of the two is larger */
  .inner { position: absolute; left: 50%; top: 50%; width: 100%; height: 100%; transform: translate(-50%, -50%); }
  .mapdock:global(.lifted) { position: fixed; z-index: 40; overflow: hidden; }
  .incave :global(.cube) { display: none; } /* the view is held from the top there, and the tools stand where it is */
</style>
