<script lang="ts">
  // Walls from clips, the ribbon's contextual tab (lib/clip-walls.svelte.ts): `cut` is the height above the station and
  // the slice thickness, typed in the person's units (stored in metres); `result` is what Make wall lines said. Both fit
  // the ribbon's fixed body: two short rows at most.
  import LengthField from './LengthField.svelte';
  import { option, setOption } from '../lib/cave.svelte';
  import { clipWalls } from '../lib/clip-walls.svelte';
  import { WALL_DEFAULTS } from '../lib/clip-walls';
  import { CLIP_WALLS_OPTIONS } from '../lib/commands';

  let { part, measure = false }: { part: 'cut' | 'result'; measure?: boolean } = $props();
  const hint = (id: string) => CLIP_WALLS_OPTIONS.find((d) => d.id === id)?.hint ?? '';
  const id = (name: string) => `clipwalls-${name}${measure ? '-m' : ''}`;
</script>

{#if part === 'cut'}
  <div class="cut">
    <div class="row" title={hint('wallsHeight')}>
      <span class="name">Height above station</span>
      <LengthField id={id('height')} bind:value={() => option('wallsHeight', WALL_DEFAULTS.height), (v) => v !== null && setOption('wallsHeight', v)} />
    </div>
    <div class="row" title={hint('wallsSlice')}>
      <span class="name">Slice</span>
      <LengthField id={id('slice')} min={0.01} bind:value={() => option('wallsSlice', WALL_DEFAULTS.thickness), (v) => v !== null && setOption('wallsSlice', v)} />
    </div>
  </div>
{:else}
  <p class="said" role="status">{clipWalls.message}</p>
{/if}

<style>
  .cut { display: flex; flex-direction: column; justify-content: center; gap: 4px; height: 100%; font-size: 12px; }
  .row { display: flex; align-items: center; gap: 8px; height: 26px; white-space: nowrap; }
  .name { min-width: 128px; color: var(--text); }
  .cut :global(input) { padding: 2px 6px; width: 6em; }
  .said { margin: 0; max-width: 300px; font-size: 12px; line-height: 1.35; color: var(--muted); white-space: normal; display: -webkit-box; -webkit-line-clamp: 3; line-clamp: 3; -webkit-box-orient: vertical; overflow: hidden; }
</style>
