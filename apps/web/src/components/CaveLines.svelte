<script lang="ts">
  // A cave's survey as a little picture (lib/shelf-view.ts `drawCave`): the whole of it, or one trip in the accent
  // colour with the rest behind it.
  import { Route } from '@lucide/svelte';
  import type { CaveSummary } from '../lib/engine';
  import { drawCave } from '../lib/shelf-view';

  let { summary, trip = null, w, h, thick = 1 }: { summary: CaveSummary | null; trip?: number | null; w: number; h: number; thick?: number } = $props();
  const pic = $derived(summary ? drawCave(summary, trip, w, h) : null);
</script>

{#if pic}
  <svg class="lines" viewBox={pic.box} fill="none" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
    <path d={pic.rest} stroke="currentColor" stroke-width={3 * thick * pic.k} />
    {#if pic.lit}<path d={pic.lit} stroke="var(--accent)" stroke-width={5 * thick * pic.k} />{/if}
    {#each pic.ends as [x, y]}<circle cx={x} cy={y} r={4 * thick * pic.k} fill="var(--panel)" stroke="var(--text)" stroke-width={1.8 * thick * pic.k} />{/each}
  </svg>
{:else}<Route size={thick < 1 ? 18 : 28} strokeWidth={1.5} />{/if}
