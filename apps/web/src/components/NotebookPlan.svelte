<script lang="ts">
  // The iPad Notebook's plan: the trip on the page with the picked shot or station lit, the rest of the cave behind it.
  // Drawn again after every change, so a corrected reading is seen at once. A tap picks the nearest shot.
  import { cave } from '../lib/cave.svelte';
  import { engine } from '../lib/engine';
  import type { NotebookPage } from '../lib/notebook';

  let { page, onpick }: { page: NotebookPage; onpick: (shot: string) => void } = $props();
  let w = $state(400);
  let h = $state(300);

  const view = $derived.by(() => (void cave.version, void cave.adjusted, engine.sketchView('map', cave.adjusted)));
  const at = $derived(new Map(view.stations.map((s) => [s.label, s])));
  /** The page's shots with both ends placed. */
  const shots = $derived.by(() => {
    const out: { id: string; a: string; b: string }[] = [];
    let from = '';
    let shot = '';
    for (const r of page.rows) {
      if (r.kind === 'gap') from = shot = '';
      else if (r.kind === 'shot') shot = r.shot ?? '';
      else if (r.kind === 'station') {
        if (shot && from && at.has(from) && at.has(r.label)) out.push({ id: shot, a: from, b: r.label });
        from = r.label;
        shot = '';
      }
    }
    return out;
  });
  const lit = $derived(shots.find((s) => cave.pick.kind === 'leg' && s.id === cave.pick.id));
  /** The stations named: the lit shot's two, or the one picked. */
  const names = $derived(lit ? [lit.a, lit.b] : cave.pick.kind === 'station' ? view.stations.filter((s) => s.id === cave.pick.id).map((s) => s.label) : []);
  /** The lit shot (or the picked station's shots) with a little of what is round it; with nothing picked, the whole trip. */
  const box = $derived.by(() => {
    const near = lit ? [lit] : shots.filter((s) => names.includes(s.a) || names.includes(s.b));
    const on = (near.length ? near : shots).flatMap((s) => [at.get(s.a)!, at.get(s.b)!]);
    const pts = on.length ? on : view.stations;
    if (!pts.length) return null;
    const xs = pts.map((p) => p.x), ys = pts.map((p) => p.y);
    const [x0, x1, y0, y1] = [Math.min(...xs), Math.max(...xs), Math.min(...ys), Math.max(...ys)];
    // a pitch is a dot from above: never closer than the trip's usual shot would be
    const usual = shots.map((s) => Math.hypot(at.get(s.a)!.x - at.get(s.b)!.x, at.get(s.a)!.y - at.get(s.b)!.y)).sort((a, b) => a - b)[shots.length >> 1] ?? 1;
    const least = near.length ? Math.max(usual, 1) : 1;
    const part = near.length ? 0.55 : 1;
    const k = part * Math.min((w - 70) / Math.max(x1 - x0, least), (h - 60) / Math.max(y1 - y0, least));
    return { k, x: (x0 + x1) / 2, y: (y0 + y1) / 2 };
  });
  const X = (x: number) => +(w / 2 + (x - box!.x) * box!.k).toFixed(1);
  const Y = (y: number) => +(h / 2 - (y - box!.y) * box!.k).toFixed(1);
  const line = (a: { x: number; y: number }, b: { x: number; y: number }) => `M${X(a.x)} ${Y(a.y)}L${X(b.x)} ${Y(b.y)}`;
  function tap(e: MouseEvent) {
    if (!box) return;
    const r = (e.currentTarget as Element).getBoundingClientRect();
    const [px, py] = [e.clientX - r.left, e.clientY - r.top];
    let best = '';
    let near = 30;
    for (const s of shots) {
      const [a, b] = [at.get(s.a)!, at.get(s.b)!];
      const [ax, ay, bx, by] = [X(a.x), Y(a.y), X(b.x), Y(b.y)];
      const l = (bx - ax) ** 2 + (by - ay) ** 2;
      const t = l ? Math.min(1, Math.max(0, ((px - ax) * (bx - ax) + (py - ay) * (by - ay)) / l)) : 0;
      const d = Math.hypot(ax + t * (bx - ax) - px, ay + t * (by - ay) - py);
      if (d < near) [near, best] = [d, s.id];
    }
    if (best) onpick(best);
  }
</script>

<div class="plan" bind:clientWidth={w} bind:clientHeight={h}>
  {#if box}
    <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_noninteractive_element_interactions: the table picks the same shots -->
    <svg viewBox="0 0 {w} {h}" role="img" aria-label="Plan of this trip" onclick={tap}>
      <path class="rest" d={view.legs.map(([a, b]) => line(view.stations[a], view.stations[b])).join('')} />
      <path class="trip" d={shots.map((s) => line(at.get(s.a)!, at.get(s.b)!)).join('')} />
      {#if lit}<path class="lit" d={line(at.get(lit.a)!, at.get(lit.b)!)} />{/if}
      {#each names as n (n)}
        {@const p = at.get(n)}
        {#if p}<circle cx={X(p.x)} cy={Y(p.y)} r="5" /><text x={Math.min(X(p.x) + 9, w - 12 * n.length)} y={Y(p.y) - 8}>{n}</text>{/if}
      {/each}
    </svg>
  {/if}
</div>

<style>
  .plan { position: relative; min-width: 0; min-height: 0; overflow: hidden; background: var(--bg); }
  svg { position: absolute; inset: 0; width: 100%; height: 100%; }
  path { fill: none; stroke-linecap: round; stroke-linejoin: round; }
  .rest { stroke: var(--line); stroke-width: 2; }
  .trip { stroke: var(--muted); stroke-width: 2.5; }
  .lit { stroke: var(--accent); stroke-width: 6; }
  circle { fill: var(--accent); stroke: var(--text-strong, #fff); stroke-width: 1.5; }
  text { fill: var(--text-strong, var(--text)); font-size: 17px; font-weight: 600; stroke: var(--bg); stroke-width: 4px; paint-order: stroke; }
</style>
