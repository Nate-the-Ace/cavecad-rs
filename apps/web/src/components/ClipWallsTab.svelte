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
  .row { align-items: center; }
  .name { min-width: 150px; padding: 0 10px; }
  .said { margin: 0; align-self: center; padding: 0 10px; max-width: 320px; font-size: var(--fs, 13px); line-height: 1.3; color: var(--muted); white-space: normal; display: -webkit-box; -webkit-line-clamp: 3; line-clamp: 3; -webkit-box-orient: vertical; overflow: hidden; }
</style>
