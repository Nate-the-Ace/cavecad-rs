<script lang="ts">
  // The bring-in window's plan (north up): your stations and theirs, from the preview's positions (cave-fold `Placed`,
  // adjusted with the ties made so far). Until a tie exists their survey floats: it is drawn dashed, beside yours (moved
  // right by the width of yours plus a margin), since its own coordinates mean nothing against yours yet. Tied stations
  // are ringed. A click picks the nearest station within 12 px (plain hit-testing: the plan is an SVG with no camera or
  // drawn lines, so the object-snap engine has nothing to add here) and reports it with `onpick`.
  import type { BringInPreview, BringInTie } from '../lib/engine';

  type Placed = BringInPreview['positions'][number];
  let {
    positions,
    ties = [],
    armed = '',
    rename = null,
    onpick,
  }: {
    positions: Placed[];
    ties?: BringInTie[];
    /** One of their stations picked first (its id), waiting for the station of yours it is. */
    armed?: string;
    /** The name each of their stations will have (id to name), when it differs from its own. */
    rename?: Map<string, string> | null;
    /** A station was clicked: its id and whether it is theirs. Absent: the plan only shows. */
    onpick?: (id: string, theirs: boolean) => void;
  } = $props();

  let w = $state(0);
  let h = $state(0);
  const PAD = 28;
  const HIT = 12;

  const tiedTheirs = $derived(new Set(ties.map((t) => t.theirs)));
  const tiedYours = $derived(new Set(ties.map((t) => t.yours)));
  const floating = $derived(ties.length === 0);

  function box(ps: { x: number; y: number }[]) {
    let x0 = Infinity, y0 = Infinity, x1 = -Infinity, y1 = -Infinity;
    for (const p of ps) {
      x0 = Math.min(x0, p.x); y0 = Math.min(y0, p.y); x1 = Math.max(x1, p.x); y1 = Math.max(y1, p.y);
    }
    return ps.length ? { x0, y0, x1, y1 } : null;
  }

  /** Every station where it is drawn (metres, north up): theirs moved beside yours while they float. */
  const placed = $derived.by(() => {
    const yours = positions.filter((p) => !p.theirs);
    const theirs = positions.filter((p) => p.theirs);
    let dx = 0, dy = 0;
    const yb = box(yours), tb = box(theirs);
    if (floating && yb && tb) {
      const width = yb.x1 - yb.x0;
      dx = yb.x1 + Math.max(width * 0.15, 5) - tb.x0;
      dy = yb.y1 - tb.y1; // tops level
    }
    return [...yours, ...theirs.map((p) => ({ ...p, x: p.x + dx, y: p.y + dy }))];
  });

  /** Metres to pixels: one scale for both axes, the whole plan fitted with a margin. */
  const tf = $derived.by(() => {
    const b = box(placed) ?? { x0: 0, y0: 0, x1: 1, y1: 1 };
    const sw = Math.max(b.x1 - b.x0, 1), sh = Math.max(b.y1 - b.y0, 1);
    const s = Math.max(Math.min((w - 2 * PAD) / sw, (h - 2 * PAD) / sh), 1e-6);
    return { s, tx: (w - sw * s) / 2 - b.x0 * s, ty: (h - sh * s) / 2 + b.y1 * s };
  });
  const px = (p: { x: number; y: number }) => [tf.tx + p.x * tf.s, tf.ty - p.y * tf.s] as const;

  const dots = $derived(placed.map((p) => {
    const [x, y] = px(p);
    return { ...p, px: x, py: y, name: (p.theirs && rename?.get(p.id)) || p.label };
  }));
  const labels = $derived(dots.length <= 160); // a big cave's names would cover the plan: they show on hover
  const theirBox = $derived.by(() => {
    if (!floating) return null;
    const b = box(dots.filter((d) => d.theirs).map((d) => ({ x: d.px, y: d.py })));
    return b ? { x: b.x0 - 10, y: b.y0 - 10, w: b.x1 - b.x0 + 20, h: b.y1 - b.y0 + 20 } : null;
  });

  let hover = $state('');
  function nearest(e: MouseEvent): string {
    const r = (e.currentTarget as SVGElement).getBoundingClientRect();
    const x = e.clientX - r.left, y = e.clientY - r.top;
    let best = '', d = HIT * HIT;
    for (const p of dots) {
      const k = (p.px - x) ** 2 + (p.py - y) ** 2;
      if (k <= d) {
        d = k;
        best = `${p.theirs ? 't' : 'y'}:${p.id}`;
      }
    }
    return best;
  }
  function click(e: MouseEvent) {
    const hit = nearest(e);
    if (hit && onpick) onpick(hit.slice(2), hit[0] === 't');
  }
</script>

<div class="plan" bind:clientWidth={w} bind:clientHeight={h}>
  <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions: the stations are also tied from the list beside the plan -->
  <svg width={w} height={h} onclick={click} onmousemove={(e) => (hover = onpick ? nearest(e) : '')} onmouseleave={() => (hover = '')} class:picks={!!onpick && !!hover}>
    <text x="10" y="16" class="cap">Plan · N up</text>
    {#if theirBox}
      <rect x={theirBox.x} y={theirBox.y} width={theirBox.w} height={theirBox.h} rx="6" class="float" />
      <text x={theirBox.x} y={theirBox.y - 4} class="tl">theirs, not tied yet</text>
    {/if}
    {#each dots as d (`${d.theirs}:${d.id}`)}
      {@const tied = d.theirs ? tiedTheirs.has(d.id) : tiedYours.has(d.id)}
      {@const hot = hover === `${d.theirs ? 't' : 'y'}:${d.id}` || (d.theirs && armed === d.id)}
      <g class:theirs={d.theirs} class:yours={!d.theirs}>
        <circle cx={d.px} cy={d.py} r="3" class:hollow={d.theirs && floating}><title>{d.theirs ? 'Theirs' : 'Yours'}: {d.name}</title></circle>
        {#if tied && !d.theirs}<circle cx={d.px} cy={d.py} r="8" class="ring" />{/if}
        {#if hot}<circle cx={d.px} cy={d.py} r="7" class="hot" />{/if}
        {#if labels || hot}
          <text x={d.theirs ? d.px - 6 : d.px + 5} y={d.theirs ? d.py + 14 : d.py - 5} text-anchor={d.theirs ? 'end' : 'start'}>{d.name}</text>
        {/if}
      </g>
    {/each}
  </svg>
</div>

<style>
  .plan { position: absolute; inset: 0; overflow: hidden; background: var(--bg); }
  svg { display: block; }
  svg.picks { cursor: pointer; }
  text { font-size: var(--small, 10px); font-family: system-ui, sans-serif; }
  .cap { fill: var(--muted); font-size: var(--small, 11px); }
  .yours circle { fill: var(--accent); }
  .yours text { fill: var(--accent); }
  .theirs circle { fill: var(--theirs, #d9480f); }
  .theirs text, .tl { fill: var(--theirs, #d9480f); }
  .theirs circle.hollow { fill: var(--panel); stroke: var(--theirs, #d9480f); stroke-width: 1.5; stroke-dasharray: 2 1.5; }
  .float { fill: none; stroke: var(--theirs, #d9480f); stroke-width: 1.2; stroke-dasharray: 5 3; }
  .tl { font-size: var(--small, 11px); }
  circle.ring { fill: none; stroke: var(--ok, #16794a); stroke-width: 2; }
  circle.hot { fill: none; stroke: var(--text-strong); stroke-width: 1.5; }
</style>
