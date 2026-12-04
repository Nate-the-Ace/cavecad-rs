<script lang="ts">
  // A small plan (top view, north up) of a cave with parts of it marked: the survey legs and drawn lines as the backdrop,
  // `damaged` marks in red and `after` marks in amber (what each means is the caller's to say). Only the picture.
  import type { DamagePlanData } from '../lib/engine';

  let { plan, width = 200, height = 130, label = 'Plan of the cave with parts of it marked' }: { plan: DamagePlanData; width?: number; height?: number; label?: string } = $props();

  const PAD = 8;
  /** Fits the plan's bounds into the picture, north up, one scale both ways. */
  const fit = $derived.by(() => {
    const b = plan.bounds;
    if (!b) return null;
    const w = Math.max(b[2] - b[0], 1e-6), h = Math.max(b[3] - b[1], 1e-6);
    const k = Math.min((width - 2 * PAD) / w, (height - 2 * PAD) / h);
    const ox = (width - w * k) / 2, oy = (height - h * k) / 2;
    return { x: (x: number) => ox + (x - b[0]) * k, y: (y: number) => height - oy - (y - b[1]) * k };
  });
  const seg = (s: number[]) => (fit ? { x1: fit.x(s[0]), y1: fit.y(s[1]), x2: fit.x(s[2]), y2: fit.y(s[3]) } : null);
  const path = (pts: number[][]) => (fit ? pts.map((p) => `${fit!.x(p[0]).toFixed(1)},${fit!.y(p[1]).toFixed(1)}`).join(' ') : '');
</script>

{#if fit}
  <svg viewBox="0 0 {width} {height}" {width} {height} role="img" aria-label={label}>
    {#each plan.drawn as line}<polyline class="drawn" points={path(line)} />{/each}
    {#each plan.legs as l}{@const s = seg(l)}{#if s}<line class="leg" {...s} />{/if}{/each}
    {#each plan.after.lines as line}<polyline class="after" points={path(line)} />{/each}
    {#each plan.after.segs as l}{@const s = seg(l)}{#if s}<line class="after" {...s} />{/if}{/each}
    {#each plan.after.dots as d}<circle class="after dot" cx={fit.x(d[0])} cy={fit.y(d[1])} r="3" />{/each}
    {#each plan.damaged.lines as line}<polyline class="hurt" points={path(line)} />{/each}
    {#each plan.damaged.segs as l}{@const s = seg(l)}{#if s}<line class="hurt" {...s} />{/if}{/each}
    {#each plan.damaged.dots as d}<circle class="hurt dot" cx={fit.x(d[0])} cy={fit.y(d[1])} r="4" />{/each}
  </svg>
{:else}
  <p class="quiet">Nothing is surveyed in the cave at this point, so there is no plan to show.</p>
{/if}

<style>
  svg { background: var(--bg); border: 1px solid var(--line); border-radius: 4px; flex: none; max-width: 100%; height: auto; }
  .leg { stroke: var(--muted); stroke-width: 1; }
  .drawn { stroke: var(--line); stroke-width: 1; fill: none; }
  .after { stroke: var(--warn); stroke-width: 2.5; fill: none; stroke-linecap: round; }
  .hurt { stroke: var(--danger); stroke-width: 3.5; fill: none; stroke-linecap: round; }
  .dot.after { fill: var(--warn); stroke: none; }
  .dot.hurt { fill: var(--danger); stroke: var(--bg); stroke-width: 1; }
  .quiet { margin: 0; font-size: 12px; color: var(--muted); white-space: normal; }
</style>
