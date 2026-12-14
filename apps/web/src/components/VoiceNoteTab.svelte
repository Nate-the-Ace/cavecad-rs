<script lang="ts">
  // The contextual tab of picked voice notes (in the Notes panel): where each is, its title (its Note) and, where it
  // applies, its text, straight from the property registry (lib/property-defs.ts). Several picked notes show what they
  // share and change together, one undo step in the Notes panel's history.
  import RegistryGroup from './RegistryGroup.svelte';
  import { cave } from '../lib/cave.svelte';
  import { loadSubjects } from '../lib/property-defs';
  import { noteTitle } from '../lib/voice-files';

  let { part }: { part: string; kind?: string } = $props();
  const ids = $derived(cave.picks.filter((p) => p.kind === 'voice').map((p) => p.id));
  const subjects = $derived.by(() => {
    void cave.version; // read again after a change
    return loadSubjects({ stations: [], shots: [], drawn: [], voiceNotes: ids });
  });
  const what = $derived.by(() => {
    const s = subjects[0];
    if (subjects.length !== 1 || s?.type !== 'voice') return `${subjects.length} voice notes`;
    return `${noteTitle(s.data)}${s.data.station_label ? ` at ${s.data.station_label}` : ''}`;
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
