<script lang="ts">
  // The round handle over the Map that turns a plan placed on one station (Estimated) by hand: from its station, out
  // along the sketch's own up. Nothing is written until it is let go; Escape puts it back. The arrow keys turn it a
  // degree at a time (Shift: ten).
  import { cave } from '../lib/cave.svelte';
  import { engine } from '../lib/engine';
  import { spotAt } from '../lib/place-draw';
  import { picked, place, setProp, watching, trying } from '../lib/place.svelte';
  import type { CaveView } from '../lib/viewport/cave-view';

  let { view, stations, frame }: { view: CaveView | null; stations: { id: string; at: [number, number, number] }[]; /** Counts the view's drawings. */ frame: number } = $props();

  /** From the station to the middle of the handle, px. */
  const REACH = 70;
  const handle = $derived.by(() => {
    void frame;
    const k = picked();
    const standing = trying.now?.standing ?? k;
    if (!view?.canDrawHere || !k || k.kind !== 'plan' || !standing?.spot || standing.state.state !== 'estimated' || watching()) return null;
    const n = k.names.find((q) => q.known);
    const st = n && stations.find((s) => s.id === n.station)?.at;
    if (!n || !st) return null;
    const [o, u] = [spotAt(standing.spot, n.x, n.y), spotAt(standing.spot, n.x, n.y - 10)];
    const a = view.project(st);
    const b = view.project([st[0] + u[0] - o[0], st[1] + u[1] - o[1], st[2]]);
    if (!a || !b) return null;
    const d = Math.hypot(b[0] - a[0], b[1] - a[1]) || 1;
    return { id: k.id, turn: k.turn, st, a, b: [a[0] + ((b[0] - a[0]) / d) * REACH, a[1] + ((b[1] - a[1]) / d) * REACH] };
  });

  let held: { id: string; st: number[]; from: number; was: number; now: number } | null = null;
  let asked = 0;
  const angle = (e: PointerEvent, st: number[]): number | null => {
    const p = view?.planPoint(e.clientX, e.clientY);
    return p ? Math.atan2(p[1] - st[1], p[0] - st[0]) : null;
  };
  function down(e: PointerEvent) {
    e.stopPropagation();
    if (e.button !== 0 || !handle) return;
    const from = angle(e, handle.st);
    if (from === null) return;
    (e.currentTarget as HTMLElement).setPointerCapture(e.pointerId);
    held = { id: handle.id, st: handle.st, from, was: handle.turn, now: handle.turn };
  }
  function move(e: PointerEvent) {
    const a = held && angle(e, held.st);
    if (!held || a === null) return;
    const d = a - held.from;
    held.now = held.was + Math.atan2(Math.sin(d), Math.cos(d));
    if (asked) return;
    asked = requestAnimationFrame(() => {
      asked = 0;
      if (!held) return;
      trying.now = engine.sketchTry(held.id, { turn: held.now }, cave.adjusted);
      place.dragging = true;
    });
  }
  function up() {
    const h = held;
    held = null;
    if (h && h.now !== h.was && place.sel === h.id) setProp('sketch.turn', (h.now * 180) / Math.PI);
    place.dragging = false;
  }
  function putBack() {
    if (!held) return;
    trying.now = engine.sketchTry(held.id, {}, cave.adjusted);
    held = null;
    place.dragging = false;
  }
  function key(e: KeyboardEvent) {
    const by = e.key === 'ArrowLeft' ? 1 : e.key === 'ArrowRight' ? -1 : 0;
    if (!by || held || !handle) return;
    e.preventDefault();
    e.stopPropagation();
    setProp('sketch.turn', (handle.turn * 180) / Math.PI + by * (e.shiftKey ? 10 : 1));
  }
</script>

<svelte:window onkeydowncapture={(e) => { if (held && e.key === 'Escape') { e.stopPropagation(); putBack(); } }} />

{#if handle}
  <svg aria-hidden="true"><line x1={handle.a[0]} y1={handle.a[1]} x2={handle.b[0]} y2={handle.b[1]} /></svg>
  <button aria-label="Turn the sketch" title="Turn the sketch" style:left="{handle.b[0]}px" style:top="{handle.b[1]}px" onpointerdown={down} onpointermove={move} onpointerup={up} onpointercancel={putBack} onkeydown={key}></button>
{/if}

<style>
  svg { position: absolute; inset: 0; width: 100%; height: 100%; pointer-events: none; }
  line { stroke: var(--accent); stroke-width: 2; }
  button { position: absolute; width: 18px; height: 18px; margin: -9px 0 0 -9px; padding: 0; border: 2px solid var(--accent); border-radius: 50%; background: #fff; cursor: grab; touch-action: none; }
  button::after { content: ''; position: absolute; inset: -12px; border-radius: 50%; } /* room for a finger */
  button:active { cursor: grabbing; }
</style>
