<script lang="ts">
  // The contextual tab of picked photos (in the Photos panel): where each is and its caption, straight from the property
  // registry (lib/property-defs.ts: the photo's Station, and its Note, which is its caption). Several picked photos show
  // what they share and change together, one undo step in the Photos panel's history.
  import RegistryGroup from './RegistryGroup.svelte';
  import { cave } from '../lib/cave.svelte';
  import { loadSubjects } from '../lib/property-defs';

  let { part }: { part: string; kind?: string } = $props();
  const ids = $derived(cave.picks.filter((p) => p.kind === 'photo').map((p) => p.id));
  const subjects = $derived.by(() => {
    void cave.version; // read again after a change
    return loadSubjects({ stations: [], shots: [], drawn: [], photos: ids });
  });
  const what = $derived.by(() => {
    const s = subjects[0];
    if (subjects.length !== 1 || s?.type !== 'photo') return `${subjects.length} photos`;
    return s.data.station_label ? `Photo at ${s.data.station_label}` : 'Photo (no station yet)';
  });
</script>

{#if part === 'info'}
  <div class="info" title={what}>{what}</div>
{:else}
  <RegistryGroup part={part} {subjects} />
{/if}

<style>
  .info { display: flex; align-items: center; height: 100%; max-width: 220px; font-size: 12px; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
</style>
