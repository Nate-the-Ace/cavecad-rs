<script lang="ts">
  // The Cross Section panel's contextual tab (spec 2026-12-23-panel-tabs): Station and Show.
  import { ChevronLeft, ChevronRight } from '@lucide/svelte';
  import { cave, option, setOption, wireFilter } from '../../lib/cave.svelte';
  import { engine } from '../../lib/engine';
  import { panelCommands } from '../../lib/panel-commands.svelte';

  let { part }: { part: 'station' | 'show' } = $props();
  // the same list the panel reads (it keeps cave.station on one of them)
  const stations = $derived.by(() => {
    if (part !== 'station') return [];
    void cave.version;
    try {
      return engine.sectionStations(cave.adjusted, true, wireFilter());
    } catch {
      return []; // the engine is not loaded yet
    }
  });
  const index = $derived(stations.findIndex((s) => s.id === cave.station));
</script>

{#if part === 'station'}
  <div class="col">
    <div class="row">
      <select bind:value={cave.station} aria-label="Station">
        {#each stations as s}<option value={s.id}>{s.label}{s.outlined ? '' : ' (no walls)'}{s.sketches ? ` · ${s.sketches} sketch${s.sketches === 1 ? '' : 'es'}` : ''}</option>{/each}
      </select>
    </div>
    <div class="row">
      <button class="btn" title="Previous station" disabled={index <= 0} onclick={() => panelCommands('section').step?.(-1)}><ChevronLeft size={14} /> Previous</button>
      <button class="btn" title="Next station" disabled={index < 0 || index >= stations.length - 1} onclick={() => panelCommands('section').step?.(1)}>Next <ChevronRight size={14} /></button>
    </div>
  </div>
{:else}
  <div class="col">
    <label class="row" title="The scanned section pages aligned under this Cross Section (only here)"><input type="checkbox" checked={option('showScansSection', true)} onchange={(e) => setOption('showScansSection', e.currentTarget.checked)} /> Scans</label>
    <label class="row" title="The passage outline from clips at the station"><input type="checkbox" checked={option('wallsSection', true)} onchange={(e) => setOption('wallsSection', e.currentTarget.checked)} /> Wall guides</label>
  </div>
{/if}
