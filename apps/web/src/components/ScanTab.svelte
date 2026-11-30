<script lang="ts">
  // The contextual tab of picked scans (placed under the Map, a Profile or a Cross Section): their settings in that view,
  // straight from the property registry (lib/property-defs.ts SCAN_PROPERTIES), kept in the cave. Several picked scans
  // show what they share and change together.
  import RibbonProps from './RibbonProps.svelte';
  import { cave } from '../lib/cave.svelte';
  import { loadSubjects } from '../lib/property-defs';
  import { parseScanRef } from '../lib/scan-ref';

  let { part }: { part: string; kind?: string } = $props();
  const ids = $derived(cave.picks.filter((p) => p.kind === 'scan').map((p) => p.id));
  const subjects = $derived.by(() => {
    void cave.version; // read again after a change
    return loadSubjects({ stations: [], shots: [], drawn: [], scans: ids });
  });
  /** What the picked scans are, for the first group. */
  const what = $derived.by(() => {
    const refs = ids.map(parseScanRef).filter((r) => r !== null);
    if (refs.length !== 1) return `${refs.length} scans`;
    const r = refs[0];
    const name = r.path.replace(/\|#(\d+)$/, ' (sketch $1)').split('/').pop() ?? r.path;
    const where = r.view === 'map' ? 'under the Map' : r.view.startsWith('profile:') ? 'in a Profile' : 'in a Cross Section';
    return `${name} · ${where}`;
  });
</script>

{#if part === 'info'}
  <div class="info" title={what}>{what}</div>
{:else if part === 'clean'}
  <RibbonProps {subjects} ids={['scan.clean', 'scan.strength']} />
{:else if part === 'show'}
  <RibbonProps {subjects} ids={['scan.opacity']} />
{/if}

<style>
  .info { display: flex; align-items: center; height: 100%; max-width: 220px; font-size: 12px; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
</style>
