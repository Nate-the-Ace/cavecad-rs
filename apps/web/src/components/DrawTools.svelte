<script lang="ts">
  // The drawing tools. Pick one, then draw in whichever view you like: the line goes to that view's
  // context (the open profile, the cross-section station, the map plan). Pick it again, or press
  // Escape, to put it down.
  import { BrickWall, Minus, CircleDashed, Pencil, Route, Droplets, Waves, TrendingDown, Type, Equal, MoveHorizontal, ArrowDownToLine, Slash, Zap, AlignJustify, Mountain, MoveUpRight, Gem, MoveRight, Spline } from '@lucide/svelte';
  import { cave, setTool } from '../lib/cave.svelte';
  import { engine, loadEngine, type TypeStyle } from '../lib/engine';

  /** Which group of tools this shows (the Draw tab has one ribbon group for each). */
  let { group = 'Linework' }: { group?: string } = $props();

  let tools = $state<TypeStyle[]>([]);
  // Re-read when the group changes: the collapsed menu reuses this one component for every group.
  $effect(() => {
    const wanted = group;
    loadEngine().then(() => (tools = engine.drawToolGroups().find((g) => g.name === wanted)?.tools ?? []));
  });
  const icons: Record<string, typeof Route> = { wall: BrickWall, ledge: Minus, pit: CircleDashed, sketch: Pencil, flowstone: Droplets, rimstone: Waves, slope: TrendingDown, stone: Gem, flowline: MoveRight, text: Type, name: Spline, callout: MoveUpRight, glyphs: Mountain, presumed: Equal, narrow: MoveHorizontal, dripline: ArrowDownToLine, joint: Slash, fault: Zap, bedding: AlignJustify, contour: Mountain };
</script>

<div class="tools" role="group" aria-label="Drawing tools">
  {#each tools as t}
    {@const Icon = icons[t.key] ?? Route}
    <button class="tool" data-tour={`tool-${t.label}`} class:pressed={cave.tool === t.key} aria-pressed={cave.tool === t.key} title={cave.tool === t.key ? `Put ${t.label} down (Esc)` : `Draw ${t.label}: then draw in the Map, Profile or Cross Section`} onclick={() => setTool(t.key)}>
      <Icon size={22} strokeWidth={1.6} />
      <span>{t.label}</span>
    </button>
  {/each}
</div>
