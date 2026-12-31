<script lang="ts">
  // Trim & Place's small view: where the sketches of the Map, a Profile or a Cross Section land on the survey, moving
  // with a point being dragged. A plan placed on one station has a handle to turn it by. Below it, the stations being
  // waited for.
  import { Clock } from '@lucide/svelte';
  import { untrack } from 'svelte';
  import { cave } from '../lib/cave.svelte';
  import { engine, type SketchKind, type SketchSpot, type SketchTry, type SketchView } from '../lib/engine';
  import { drawSketch, spotAt } from '../lib/place-draw';
  import { pageOn, picked, pickSketch, place, setProp, take, watching } from '../lib/place.svelte';
  import { waitingFor } from '../lib/place-words';
  import { have, scanImage, scans } from '../lib/scans.svelte';

  let { trial = $bindable(null), dragging = $bindable(false), coarse = false }: { trial?: SketchTry | null; dragging?: boolean; /** Something is being dragged on the page. */ coarse?: boolean } = $props();

  const TABS: [SketchKind, string][] = [['plan', 'Map'], ['profile', 'Profile'], ['section', 'Cross Section']];
  let canvas = $state<HTMLCanvasElement>();
  let w = $state(1);
  let h = $state(1);
  let drawn = $state(0);
  /** Zoom and pan on top of the fit. */
  let look = $state({ k: 1, x: 0, y: 0 });

  const k = $derived(picked());
  /** The view on show: the picked sketch's own when it belongs in this tab, else the one last looked at. */
  const view = $derived.by(() => {
    if (place.tab === 'plan') return 'map';
    if (k?.kind === place.tab && k.view) return k.view;
    if (k?.kind === place.tab && place.tab === 'section' && k.names.length) return '';
    const here = place.list.filter((q) => q.kind === place.tab && q.view && q.page === pageOn());
    if (here.length) return here[here.length - 1].view;
    return place.tab === 'profile' ? (cave.run ? `profile:${cave.run}` : '') : cave.station ? `section:${cave.station}` : '';
  });
  const survey = $derived.by((): SketchView => {
    void cave.version;
    return view ? engine.sketchView(view, cave.adjusted) : { stations: [], legs: [], walls: null };
  });
  const shown = $derived(place.list.filter((q) => q.view === view && q.id !== k?.id && q.spot && have(q.page)));
  const spot = $derived<SketchSpot | null>(k && k.view === view ? (trial?.standing.spot ?? null) : null);
  const waiting = $derived(waitingFor(place.list));
  const empty = $derived(survey.stations.length ? '' : place.tab === 'section' ? (k?.kind === 'section' && k.names.length ? `${k.names[0].label} is not surveyed yet` : 'No station') : 'Nothing surveyed yet');

  $effect(() => {
    void view;
    untrack(() => (look = { k: 1, x: 0, y: 0 }));
  });

  /** The view's metres on the screen, with everything surveyed (or a passage's width) in it. */
  let held: { x0: number; y0: number; x1: number; y1: number } | null = null;
  const extent = $derived.by(() => {
    // while something is dragged the view stands still under it
    if ((dragging || coarse) && held) return held;
    let [x0, y0, x1, y1] = [Infinity, Infinity, -Infinity, -Infinity];
    const add = (x: number, y: number) => ([x0, y0, x1, y1] = [Math.min(x0, x), Math.min(y0, y), Math.max(x1, x), Math.max(y1, y)]);
    // about the sketch when it is placed, so a long cave does not make it a speck
    const near = k?.kind === place.tab && k.view === view ? k.names.map((n) => survey.stations.find((s) => s.id === n.station)).filter((s) => !!s) : [];
    for (const s of near.length ? near : survey.stations) add(s.x, s.y);
    if (k && spot) for (const p of k.outline) add(...spotAt(spot, p[0], p[1]));
    if (survey.walls) {
      const [l, r, u, d] = survey.walls.map((v) => v ?? 1);
      add(-l, -d);
      add(r, u);
    }
    if (x0 > x1) [x0, y0, x1, y1] = [-5, -5, 5, 5];
    held = { x0, y0, x1, y1 };
    return held;
  });
  const frame = $derived.by(() => {
    const { x0, y0, x1, y1 } = extent;
    const pad = Math.max(1, Math.max(x1 - x0, y1 - y0) * 0.08);
    const s = Math.min(w / (x1 - x0 + 2 * pad), h / (y1 - y0 + 2 * pad)) * look.k;
    return { s, ox: w / 2 - ((x0 + x1) / 2) * s + look.x, oy: h / 2 + ((y0 + y1) / 2) * s + look.y };
  });
  const to = (x: number, y: number): [number, number] => [frame.ox + frame.s * x, frame.oy - frame.s * y];

  /** The handle that turns a plan placed on one station: its station, and the knob straight up the page from it. */
  const handle = $derived.by(() => {
    if (!k || !spot || place.tab !== 'plan' || trial?.standing.state.state !== 'estimated' || watching()) return null;
    const n = k.names.find((q) => q.known);
    if (!n) return null;
    const [a, b] = [to(...spotAt(spot, n.x, n.y)), to(...spotAt(spot, n.x, n.y - 10))];
    const d = Math.hypot(b[0] - a[0], b[1] - a[1]) || 1;
    const r = Math.min(w, h) * 0.3;
    return { a, b: [a[0] + ((b[0] - a[0]) / d) * r, a[1] + ((b[1] - a[1]) / d) * r] as [number, number] };
  });

  $effect(() => {
    void drawn;
    void scans.fetched;
    void cave.version;
    const g = canvas?.getContext('2d');
    if (!g || !canvas) return;
    const dpr = window.devicePixelRatio || 1;
    if (canvas.width !== Math.round(w * dpr) || canvas.height !== Math.round(h * dpr)) {
      canvas.width = Math.round(w * dpr);
      canvas.height = Math.round(h * dpr);
    }
    g.setTransform(dpr, 0, 0, dpr, 0, 0);
    g.clearRect(0, 0, w, h);
    const css = getComputedStyle(canvas);
    const c = (n: string) => css.getPropertyValue(n).trim();
    const again = () => (drawn += 1);
    const one = (page: string, outline: [number, number][], at: SketchSpot, on: boolean, guess: boolean) => {
      const img = scanImage(page, again);
      if (img) drawSketch(g, img, outline, at, to, { dragging: on && (dragging || coarse), edge: on ? c('--accent') : c('--muted'), dashed: guess });
    };
    for (const q of shown) one(q.page, q.outline, q.spot!, false, q.state.state === 'estimated');
    if (k && spot) one(k.page, k.outline, spot, true, trial?.standing.state.state === 'estimated');
    g.strokeStyle = '#ff7a45';
    g.lineWidth = 1.5;
    g.beginPath();
    for (const [a, b] of survey.legs) {
      g.moveTo(...to(survey.stations[a].x, survey.stations[a].y));
      g.lineTo(...to(survey.stations[b].x, survey.stations[b].y));
    }
    if (survey.walls && survey.stations.length) {
      const [l, r, u, d] = survey.walls.map((v) => v ?? 0);
      g.moveTo(...to(-l, 0));
      g.lineTo(...to(r, 0));
      g.moveTo(...to(0, u));
      g.lineTo(...to(0, -d));
    }
    g.stroke();
    g.font = '600 11px system-ui, sans-serif';
    g.lineWidth = 3;
    g.strokeStyle = c('--panel');
    // names only where they do not run into each other
    const taken: [number, number][] = [];
    const on = new Set(k?.names.map((n) => n.station));
    for (const s of [...survey.stations].sort((a, b) => Number(on.has(b.id)) - Number(on.has(a.id)))) {
      const [x, y] = to(s.x, s.y);
      if (x < -20 || y < -20 || x > w + 20 || y > h + 20) continue;
      g.fillStyle = '#ff7a45';
      g.beginPath();
      g.arc(x, y, 3, 0, 7);
      g.fill();
      if (taken.some((t) => Math.abs(t[0] - x) < 30 && Math.abs(t[1] - y) < 13)) continue;
      taken.push([x, y]);
      g.fillStyle = c('--text-strong');
      g.strokeText(s.label, x + 5, y - 5);
      g.fillText(s.label, x + 5, y - 5);
    }
    if (handle) {
      g.strokeStyle = c('--accent');
      g.lineWidth = 2;
      g.beginPath();
      g.moveTo(...handle.a);
      g.lineTo(...handle.b);
      g.stroke();
      g.fillStyle = '#fff';
      g.beginPath();
      g.arc(...handle.b, 7, 0, 7);
      g.fill();
      g.stroke();
    }
    if (empty) {
      g.fillStyle = c('--muted');
      g.font = '12px system-ui, sans-serif';
      g.textAlign = 'center';
      g.fillText(empty, w / 2, h / 2);
      g.textAlign = 'start';
    }
  });

  // ---- the pointer: turn by the handle, pick a station's name for the spot being asked about, or pan ----
  let down: { x: number; y: number; look: typeof look; moved: boolean; turn: { from: number; was: number; now: number } | null } | null = null;
  let over = $state('');
  const at = (e: MouseEvent): [number, number] => {
    const r = canvas!.getBoundingClientRect();
    return [e.clientX - r.left, e.clientY - r.top];
  };
  const onKnob = ([x, y]: [number, number]) => !!handle && Math.hypot(handle.b[0] - x, handle.b[1] - y) < 16;
  const station = ([x, y]: [number, number]) => {
    let best: { d: number; label: string } = { d: 14, label: '' };
    for (const s of survey.stations) {
      const p = to(s.x, s.y);
      const d = Math.hypot(p[0] - x, p[1] - y);
      if (d < best.d) best = { d, label: s.label };
    }
    return best.label;
  };
  const angle = ([x, y]: [number, number]) => Math.atan2(-(y - handle!.a[1]), x - handle!.a[0]);
  let asked = 0;
  function press(e: PointerEvent) {
    if (e.button === 2) return;
    canvas!.setPointerCapture(e.pointerId);
    const p = at(e);
    down = { x: e.clientX, y: e.clientY, look: { ...look }, moved: false, turn: onKnob(p) ? { from: angle(p), was: k!.turn, now: k!.turn } : null };
  }
  function move(e: PointerEvent) {
    const p = at(e);
    if (!down) {
      over = onKnob(p) ? 'grab' : place.ask && station(p) ? 'pointer' : '';
      return;
    }
    if (!down.moved && Math.hypot(e.clientX - down.x, e.clientY - down.y) < 3) return;
    down.moved = true;
    if (!down.turn) {
      look = { ...look, x: down.look.x + e.clientX - down.x, y: down.look.y + e.clientY - down.y };
      return;
    }
    const d = angle(p) - down.turn.from;
    down.turn.now = down.turn.was + Math.atan2(Math.sin(d), Math.cos(d));
    dragging = true;
    if (!asked)
      asked = requestAnimationFrame(() => {
        asked = 0;
        if (down?.turn && k) trial = engine.sketchTry(k.id, { turn: down.turn.now }, cave.adjusted);
      });
  }
  function release(e: PointerEvent) {
    const d = down;
    down = null;
    dragging = false;
    if (d?.turn && d.moved) setProp('sketch.turn', (d.turn.now * 180) / Math.PI);
    else if (d && !d.moved && place.ask) {
      const n = station(at(e));
      if (n) take(n);
    }
  }
  /** Escape while turning: puts it back. Says whether there was anything to put back. */
  export function escape(): boolean {
    if (!down?.turn) return false;
    down = null;
    dragging = false;
    if (k) trial = engine.sketchTry(k.id, {}, cave.adjusted);
    return true;
  }
  function wheel(e: WheelEvent) {
    e.preventDefault();
    const f = Math.exp(-e.deltaY * (e.ctrlKey ? 0.01 : 0.0015));
    const n = Math.min(60, Math.max(0.2, look.k * f));
    const r = n / look.k;
    const [x, y] = at(e);
    // the metre under the pointer stays under it
    const [mx, my] = [(x - frame.ox) / frame.s, (frame.oy - y) / frame.s];
    look = { ...look, k: n };
    const s = frame.s;
    void r;
    look = { k: n, x: look.x + x - (frame.ox + s * mx), y: look.y + y - (frame.oy - s * my) };
  }
</script>

<div class="result">
  <div class="tabs" role="tablist" aria-label="Where it lands">
    {#each TABS as [id, name] (id)}<button role="tab" aria-selected={place.tab === id} class:on={place.tab === id} onclick={() => (place.tab = id)}>{name}</button>{/each}
  </div>
  <div class="view" bind:clientWidth={w} bind:clientHeight={h}>
    <canvas bind:this={canvas} style:cursor={over || 'default'} aria-label="Where the sketches land on the survey" onpointerdown={press} onpointermove={move} onpointerup={release} onpointercancel={() => escape()} onwheel={wheel} ondblclick={() => (look = { k: 1, x: 0, y: 0 })}></canvas>
  </div>
  {#if waiting.length}
    <div class="waiting">
      <div class="head">Waiting for {waiting.length} station{waiting.length === 1 ? '' : 's'}</div>
      {#each waiting as q (q.name)}
        <button onclick={() => pickSketch(q.ids[(q.ids.indexOf(place.sel) + 1) % q.ids.length])}><Clock size={13} /> {q.name} <span class="n">{q.ids.length} sketch{q.ids.length === 1 ? '' : 'es'}</span></button>
      {/each}
    </div>
  {/if}
</div>

<style>
  .result { display: flex; flex-direction: column; min-width: 0; min-height: 0; height: 100%; }
  .tabs { flex: none; display: flex; gap: 4px; padding: 4px 8px 0; background: var(--bg); border-bottom: 1px solid var(--line); }
  .tabs button { height: 28px; padding: 0 8px; font: inherit; font-size: 12px; color: var(--muted); background: none; border: 0; border-bottom: 2px solid transparent; cursor: pointer; }
  .tabs button.on { color: var(--text-strong); border-bottom-color: var(--accent); }
  .view { position: relative; flex: 1; min-height: 120px; overflow: hidden; background: var(--panel); }
  canvas { position: absolute; inset: 0; width: 100%; height: 100%; touch-action: none; }
  .waiting { flex: none; max-height: 190px; overflow: auto; padding: 6px 8px; border-top: 1px solid var(--line); }
  .head { margin: 2px 4px 4px; font-size: 11.5px; color: var(--muted); }
  .waiting button { display: flex; align-items: center; gap: 5px; width: 100%; height: 24px; padding: 0 6px; font: inherit; font-size: 12px; color: var(--warn); background: none; border: 0; border-radius: 4px; cursor: pointer; }
  .waiting button:hover { background: var(--hover); }
  .n { margin-left: auto; font-size: 11px; color: var(--muted); }
</style>
