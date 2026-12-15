<script lang="ts">
  // The contextual tab of picked clip measurements (from the Photos panel's list): their Note (the measurement's
  // words), straight from the property registry. Several picked measurements change together, one undo step in Photos.
  import RegistryGroup from './RegistryGroup.svelte';
  import { cave } from '../lib/cave.svelte';
  import { loadSubjects } from '../lib/property-defs';

  let { part }: { part: string; kind?: string } = $props();
  const ids = $derived(cave.picks.filter((p) => p.kind === 'measure').map((p) => p.id));
  const subjects = $derived.by(() => {
    void cave.version;
    return loadSubjects({ stations: [], shots: [], drawn: [], measures: ids });
  });
</script>

{#if part === 'info'}
  <div class="info">{ids.length === 1 ? 'Measurement on a clip' : `${ids.length} measurements`}</div>
{:else}
  <RegistryGroup part={part} {subjects} />
{/if}

<style>
  .info { display: flex; align-items: center; height: 100%; font-size: 12px; white-space: nowrap; }
</style>
