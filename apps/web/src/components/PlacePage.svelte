<script lang="ts">
  // Trim & Place's page: drag draws a loop round a sketch, a click inside the picked one is a station, a click on
  // another picks it, and a point can be grabbed and moved with everything that follows from it moving too. Wheel or two
  // fingers zoom, Shift-drag or the middle button pans. The picked sketch's card and the name box sit on the page.
  import { Activity, AlertTriangle, Check, Clock, Expand, Map as MapIcon, Scissors, Trash2, X } from '@lucide/svelte';
  import { untrack } from 'svelte';
  import { cave } from '../lib/cave.svelte';
  import { engine, type ScanSketch, type SketchKind, type SketchTry } from '../lib/engine';
  import { formatLength } from '../lib/units';
  import { mapUrl, scans } from '../lib/scans.svelte';
  import { act, addSketch, complete, pageOn, picked, pickSketch, place, removeSketch, setKind, take, watching } from '../lib/place.svelte';
  import { area, boxOf, nextName, offers, sketchTitle, snapWall, stateWords } from '../lib/place-words';
  import PanelUndo from './PanelUndo.svelte';

  let {
    surveyed,
    walls,
    trial = $bindable(null),
    moving = $bindable(false),
  }: {
    /** Every station's name. */
    surveyed: string[];
    /** Left, right, up and down measured at the picked section's station. */
    walls: [number | null, number | null, number | null, number | null] | null;
    /** The picked sketch as it stands with the point being dragged, for the small view. */
    trial?: SketchTry | null;
    /** A point is being dragged: the small view draws the bend coarsely to keep up. */
    moving?: boolean;
  } = $props();

  let box = $state<HTMLDivElement>();
  let svg = $state<SVGSVGElement>();
  let w = $state(1);
  let h = $state(1);
  /** What is in the middle of the view (scan pixels), and scan pixels to one on the screen. */
  let view = $state({ x: 0, y: 0, z: 1 });
  let loop = $state<[number, number][] | null>(null);
  let hover = $state<[number, number] | null>(null);
  let hot = $state<number | 'wall' | null>(null);
  /** The point being moved, where it is now. */
  let drag = $state<{ what: number | 'wall'; x: number; y: number } | null>(null);

  const page = $derived(pageOn());
  const url = $derived.by(() => {
    void scans.fetched;
    void scans.shown;
    return page ? mapUrl(page) : null;
  });
  const list = $derived(place.size ? place.list.filter((k) => k.page === page) : []);
  const kept = $derived(place.size ? picked() : null);
  /** The picked sketch, with the point being moved where the pointer has it. */
  const k = $derived.by((): ScanSketch | null => {
    if (!kept || !drag) return kept;
    if (drag.what === 'wall') return kept.wall ? { ...kept, wall: snapWall(kept.names[0], drag.x, drag.y) } : kept;
    const names = kept.names.map((n, i) => (i === drag!.what ? { ...n, x: drag!.x, y: drag!.y } : n));
    return { ...kept, names, wall: kept.wall && slid(kept.wall, drag.x, drag.y) };
  });
  const slid = (wall: NonNullable<ScanSketch['wall']>, x: number, y: number) => (wall.side === 'left' || wall.side === 'right' ? { ...wall, y } : { ...wall, x });
  const standing = $derived(trial?.standing ?? k);
  const words = $derived(k && standing ? stateWords(standing.state, { ...k, ready: standing.ready }) : null);
  const twin = $derived(k?.twin ? list.find((q) => q.id === k.twin) : null);
  const next = $derived(k && k.kind && k.kind !== 'section' ? nextName(k.names.map((n) => n.label), surveyed) : '');

  // what follows from the sketch as it is: asked again after every change, and on every move of a drag
  $effect(() => {
    void place.list;
    void cave.adjusted;
    const id = kept?.id;
    untrack(() => {
      if (!drag) trial = id ? engine.sketchTry(id, {}, cave.adjusted) : null;
    });
  });

  $effect(() => {
    moving = drag !== null;
  });

  let asked = 0;
  function follow() {
    if (asked) return;
    asked = requestAnimationFrame(() => {
      asked = 0;
      if (!drag || !kept) return;
      const m = k!;
      trial = engine.sketchTry(kept.id, { ...(drag.what === 'wall' ? {} : { pin: [drag.what, drag.x, drag.y] as [number, number, number] }), ...(m.wall ? { wall: [m.wall.x, m.wall.y] as [number, number] } : {}) }, cave.adjusted);
    });
  }

  // ---- the view ----
  function fit() {
    const s = place.size;
    if (!s) return;
    view = { x: s.w / 2, y: s.h / 2, z: Math.max(s.w / Math.max(1, w), s.h / Math.max(1, h)) * 1.03 };
    fitted = true;
  }
  const measure = (e: Event) => {
    const i = e.currentTarget as HTMLImageElement;
    place.size = { w: i.naturalWidth || 1, h: i.naturalHeight || 1 };
  };
  /** Until the person zooms or pans, a panel made larger or smaller keeps the page fitted. */
  let fitted = true;
  $effect(() => {
    void page;
    untrack(() => {
      place.size = null;
      fitted = true;
      loop = null;
      drag = null;
    });
  });
  $effect(() => {
    void w;
    void h;
    void place.size;
    untrack(() => fitted && fit());
  });
  const at = (e: { clientX: number; clientY: number }): [number, number] => {
    const r = svg!.getBoundingClientRect();
    return [view.x + (e.clientX - r.left - w / 2) * view.z, view.y + (e.clientY - r.top - h / 2) * view.z];
  };
  const toBox = (x: number, y: number): [number, number] => [(x - view.x) / view.z + w / 2, (y - view.y) / view.z + h / 2];
  function zoom(f: number, p: [number, number]) {
    const s = place.size;
    if (!s) return;
    const z = Math.min((Math.max(s.w, s.h) / 200) * 2, Math.max(0.05, view.z * f));
    const r = z / view.z;
    view = { x: p[0] - (p[0] - view.x) * r, y: p[1] - (p[1] - view.y) * r, z };
    fitted = false;
  }
  function wheel(e: WheelEvent) {
    e.preventDefault();
    zoom(Math.exp(e.deltaY * (e.ctrlKey ? 0.01 : 0.0015)), at(e));
  }

  // ---- the pointer ----
  let down: { x: number; y: number; view: typeof view; pan: boolean; grab: number | 'wall' | null; off: [number, number]; moved: boolean } | null = null;
  const fingers = new Map<number, { x: number; y: number }>();
  let pinch: { d: number; at: [number, number] } | null = null;

  /** The point of the picked sketch under the pointer. */
  function grabAt([x, y]: [number, number], touch = false): number | 'wall' | null {
    if (!k || watching()) return null;
    let best: number | 'wall' | null = null;
    let near = (touch ? 22 : 12) * view.z;
    k.names.forEach((n, i) => {
      const d = Math.hypot(n.x - x, n.y - y);
      if (d < near) [near, best] = [d, i];
    });
    if (k.wall && Math.hypot(k.wall.x - x, k.wall.y - y) < near) best = 'wall';
    return best;
  }
  const spread = () => {
    const [a, b] = [...fingers.values()];
    return { d: Math.hypot(a.x - b.x, a.y - b.y), at: at({ clientX: (a.x + b.x) / 2, clientY: (a.y + b.y) / 2 }) };
  };

  function press(e: PointerEvent) {
    if (!place.size || e.button === 2) return;
    e.preventDefault();
    box?.closest<HTMLElement>('[data-panel]')?.focus({ preventScroll: true });
    svg!.setPointerCapture(e.pointerId);
    fingers.set(e.pointerId, { x: e.clientX, y: e.clientY });
    if (fingers.size === 2) {
      letGo();
      pinch = spread();
      return;
    }
    const p = at(e);
    const grab = e.button === 1 || e.shiftKey ? null : grabAt(p, e.pointerType === 'touch');
    const from = grab === null || !k ? p : grab === 'wall' ? [k.wall!.x, k.wall!.y] : [k.names[grab].x, k.names[grab].y];
    down = { x: e.clientX, y: e.clientY, view: { ...view }, pan: e.button === 1 || e.shiftKey || watching(), grab, off: [from[0] - p[0], from[1] - p[1]], moved: false };
  }
  function move(e: PointerEvent) {
    const p = at(e);
    hover = p;
    if (fingers.has(e.pointerId)) fingers.set(e.pointerId, { x: e.clientX, y: e.clientY });
    if (pinch && fingers.size === 2) {
      const now = spread();
      if (now.d > 1) zoom(pinch.d / now.d, now.at);
      const after = spread();
      view = { ...view, x: view.x + pinch.at[0] - after.at[0], y: view.y + pinch.at[1] - after.at[1] };
      pinch = { d: after.d, at: spread().at };
      return;
    }
    if (!down) {
      hot = grabAt(p);
      return;
    }
    if (!down.moved && Math.hypot(e.clientX - down.x, e.clientY - down.y) < 4) return;
    if (!down.moved) {
      down.moved = true;
      place.ask = null;
      if (!down.pan && down.grab === null) loop = [at({ clientX: down.x, clientY: down.y })];
    }
    if (down.pan) {
      view = { ...view, x: down.view.x - (e.clientX - down.x) * view.z, y: down.view.y - (e.clientY - down.y) * view.z };
      fitted = false;
    } else if (down.grab !== null) {
      drag = { what: down.grab, x: p[0] + down.off[0], y: p[1] + down.off[1] };
      follow();
    } else loop = [...loop!, p];
  }
  function release(e: PointerEvent) {
    fingers.delete(e.pointerId);
    if (pinch) {
      if (!fingers.size) pinch = null;
      return;
    }
    const d = down;
    down = null;
    if (!d) return;
    if (loop) {
      const s = place.size!;
      const o = loop.map(([x, y]): [number, number] => [Math.min(s.w, Math.max(0, x)), Math.min(s.h, Math.max(0, y))]);
      loop = null;
      if (o.length > 4 && area(o) > 900 * view.z * view.z) addSketch(o, 1.5 * view.z);
    } else if (drag) drop();
    else if (!d.moved && !d.pan && d.grab === null) click(at(e));
  }
  /** Writes a point where it was let go: one undo step, whatever moved with it. */
  function drop() {
    const [m, what, was] = [k!, drag!.what, kept!];
    act(() =>
      engine.editGroup(() => {
        if (what !== 'wall') {
          const r = engine.sketchSetPin(was.id, was.names[what].label, m.names[what].x, m.names[what].y);
          if (r !== 'ok' || !m.wall) return r;
        }
        return m.wall ? engine.sketchSetWall(was.id, m.wall.side, m.wall.x, m.wall.y) : 'ok';
      }),
    );
    drag = null;
  }
  /** Drops whatever is half done with the pointer. */
  function letGo() {
    down = null;
    loop = null;
    if (drag) {
      drag = null;
      trial = kept ? engine.sketchTry(kept.id, {}, cave.adjusted) : null;
    }
  }
  /** Escape: puts back a point being moved, else closes the name box, else lets go of the sketch. */
  export function escape(): void {
    if (down || drag || loop) letGo();
    else if (place.ask) place.ask = null;
    else place.sel = '';
  }

  function inside(o: [number, number][], x: number, y: number): boolean {
    if (!o.length) return true;
    let r = false;
    for (let i = 0, j = o.length - 1; i < o.length; j = i++) if (o[i][1] > y !== o[j][1] > y && x < ((o[j][0] - o[i][0]) * (y - o[i][1])) / (o[j][1] - o[i][1]) + o[i][0]) r = !r;
    return r;
  }
  function click([x, y]: [number, number]) {
    const hits = list.filter((q) => inside(q.outline, x, y)).sort((a, b) => (a.outline.length ? area(a.outline) : Infinity) - (b.outline.length ? area(b.outline) : Infinity));
    if (!hits.length) {
      place.sel = '';
      place.ask = null;
      return;
    }
    if (!k || !hits.some((q) => q.id === k!.id)) return pickSketch(hits[0].id);
    if (!k.kind) return;
    if (k.kind === 'section') {
      if (!k.names.length) place.ask = { x, y, text: '', guess: true };
      else if (!k.wall) {
        const s = snapWall(k.names[0], x, y);
        if (Math.hypot(s.x - k.names[0].x, s.y - k.names[0].y) > 5 * view.z) act(() => engine.sketchSetWall(k!.id, s.side, s.x, s.y));
      }
      return;
    }
    // the nearest station likely there; with nothing to go by, the next in order
    const near = [...(trial?.predicted ?? [])].sort((a, b) => Math.hypot(a[2] - x, a[3] - y) - Math.hypot(b[2] - x, b[3] - y))[0];
    place.ask = { x, y, text: near ? near[1] : next, guess: true };
  }

  // ---- the name box ----
  let choice = $state(0);
  const names = $derived.by(() => {
    const a = place.ask;
    if (!a || !k?.kind) return [];
    return offers({
      typed: a.text,
      guess: a.guess,
      kind: k.kind,
      at: [a.x, a.y],
      near: (trial?.predicted ?? []).map(([, n, x, y]): [string, number, number] => [n, x, y]),
      surveyed,
      on: k.names.map((n) => n.label).filter((n) => n !== a.was),
      sections: place.list.filter((q) => q.kind === 'section' && q.id !== k!.id).flatMap((q) => q.names.map((n) => n.label)),
    });
  });
  function askKey(e: KeyboardEvent) {
    e.stopPropagation();
    if (e.key === 'ArrowDown' || e.key === 'ArrowUp') {
      e.preventDefault();
      if (names.length) choice = (choice + (e.key === 'ArrowDown' ? 1 : names.length - 1)) % names.length;
    } else if (e.key === 'Enter') take(names[choice]?.name ?? place.ask!.text);
    else if (e.key === 'Escape') {
      place.ask = null;
      box?.closest<HTMLElement>('[data-panel]')?.focus({ preventScroll: true });
    }
  }
  const ready = (i: HTMLInputElement) => {
    choice = 0;
    i.focus({ preventScroll: true });
    i.select();
  };
  const change = (i: number) => {
    const n = k!.names[i];
    if (!watching()) place.ask = { x: n.x, y: n.y, text: n.label, guess: true, was: n.label };
  };

  // ---- where the card sits: under the sketch, else over it, else at the bottom ----
  let cardW = $state(300);
  let cardH = $state(70);
  const loopOf = (q: ScanSketch): [number, number][] => (q.outline.length || !place.size ? q.outline : [[0, 0], [place.size.w, 0], [place.size.w, place.size.h], [0, place.size.h]]);
  const card = $derived.by(() => {
    if (!k) return { x: 0, y: 0 };
    const [x0, y0, x1, y1] = boxOf(loopOf(k).length ? loopOf(k) : [[0, 0]]);
    // under the sketch, over it, or in a corner: wherever it hides the fewest spots still to be clicked or moved
    const [a, b, c] = [toBox(x0, y0), toBox(x0, y1), toBox(x1, y0)];
    const left = Math.max(6, Math.min(w - cardW - 6, a[0]));
    const [low, far] = [h - cardH - 8, w - cardW - 6];
    const spots = [...k.names.map((n) => toBox(n.x, n.y)), ...(k.wall ? [toBox(k.wall.x, k.wall.y)] : []), ...(trial?.predicted ?? []).map((q) => toBox(q[2], q[3]))];
    const places = [[left, b[1] + 8], [left, a[1] - cardH - 8], [c[0] + 8, a[1]], [6, low], [far, low], [far, 40], [6, 40]].filter(([x, y]) => x >= 6 && x <= Math.max(6, far) && y >= 6 && y <= Math.max(6, low));
    const hides = ([x, y]: number[]) => spots.filter((s) => s[0] > x - 14 && s[0] < x + cardW + 14 && s[1] > y - 14 && s[1] < y + cardH + 14).length;
    const best = places.reduce((m, q) => (hides(q) < hides(m) ? q : m), places[0] ?? [6, Math.max(6, low)]);
    return { x: best[0], y: best[1] };
  });

  const path = (o: [number, number][], close = true) => (o.length ? `M${o.map((p) => p.join(' ')).join('L')}${close ? 'Z' : ''}` : '');
  const top = (q: ScanSketch) => boxOf(loopOf(q));
  const tint = (q: ScanSketch) => (q.id === k?.id ? 'on' : q.twin ? 'warn' : stateWords(q.state, q).tone);
  /** Finished work is greyed; what is left stays bright. */
  const greyed = $derived(list.filter((q) => q.done && q.id !== k?.id && k?.twin !== q.id));
  const KINDS: [SketchKind, string, typeof MapIcon][] = [['plan', 'Plan', MapIcon], ['profile', 'Profile', Activity], ['section', 'Cross Section', Scissors]];
  const wallTo = $derived(k?.kind === 'section' && k.names.length ? (k.wall ?? (hover && !place.ask && inside(k.outline, ...hover) ? snapWall(k.names[0], hover[0], hover[1]) : null)) : null);
  const wallWords = $derived.by(() => {
    if (!wallTo) return '';
    const m = walls?.[['left', 'right', 'up', 'down'].indexOf(wallTo.side)];
    return m ? `${wallTo.side} ${formatLength(m, cave.units, 1)}` : wallTo.side;
  });
  const z = $derived(view.z);
</script>

<div class="page" bind:this={box} bind:clientWidth={w} bind:clientHeight={h}>
  {#if url}
    <!-- svelte-ignore a11y_no_static_element_interactions -->
    <svg bind:this={svg} viewBox="{view.x - (w / 2) * z} {view.y - (h / 2) * z} {w * z} {h * z}" class:grab={hot !== null} class:idle={watching()} onpointerdown={press} onpointermove={move} onpointerup={release} onpointercancel={letGo} onpointerleave={() => !down && (hover = null)} onwheel={wheel} oncontextmenu={(e) => e.preventDefault()}>
      <image href={url} x="0" y="0" width={place.size?.w} height={place.size?.h} />
      {#each greyed as q (q.id)}<path d={path(loopOf(q))} class="grey" />{/each}
      {#each list as q (q.id)}
        <path d={path(loopOf(q))} class="loop {tint(q)}" class:est={q.state.state === 'estimated'} style="stroke-width:{(q.id === k?.id ? 2.6 : 1.8) * z}px;{q.state.state === 'estimated' ? `stroke-dasharray:${7 * z} ${5 * z}` : ''}" />
        {#if q.id !== k?.id}
          {@const b = top(q)}
          {@const t = sketchTitle(q) + (q.twin ? ', twice' : '')}
          <rect x={b[0]} y={b[1] - 20 * z} width={(t.length * 7 + 14) * z} height={18 * z} rx={4 * z} class="tag {tint(q)}" />
          <text x={b[0] + 7 * z} y={b[1] - 7 * z} class="tagtext" style="font-size:{12 * z}px">{t}</text>
        {/if}
      {/each}
      {#if k && !loop}
        {#each trial?.predicted ?? [] as [id, n, x, y] (id)}
          <circle cx={x} cy={y} r={9 * z} class="ghost" style="stroke-width:{1.6 * z}px;stroke-dasharray:{3 * z} {3 * z}" />
          <text {x} {y} dx={-10 * z} dy={-7 * z} class="ghosttext" style="font-size:{12 * z}px;stroke-width:{3 * z}px">{n}</text>
        {/each}
        {#if wallTo}
          <path d="M{k.names[0].x} {k.names[0].y}L{wallTo.x} {wallTo.y}" class="wall" style="stroke-width:{2 * z}px;{k.wall ? '' : `stroke-dasharray:${5 * z} ${4 * z}`}" />
          <text x={wallTo.x} y={wallTo.y} dx={(wallTo.side === 'left' ? -8 : 8) * z} dy={-8 * z} class="walltext" class:end={wallTo.side === 'left'} style="font-size:{12 * z}px;stroke-width:{3 * z}px">{wallWords}</text>
        {/if}
        {#each k.names as n, i (n.station || n.label || i)}
          {#if hot === i || drag?.what === i}<circle cx={n.x} cy={n.y} r={12 * z} class="halo" />{/if}
          <circle cx={n.x} cy={n.y} r={6 * z} class="pin" class:wait={!n.known} style="stroke-width:{1.8 * z}px" />
          <rect x={n.x + 9 * z} y={n.y + 5 * z} width={(n.label.length * 8 + 10) * z} height={17 * z} rx={4 * z} class="pinback" class:wait={!n.known} />
          <text x={n.x + 14 * z} y={n.y + 18 * z} class="tagtext" style="font-size:{12.5 * z}px">{n.label}</text>
        {/each}
        {#if k.wall}
          {#if hot === 'wall' || drag?.what === 'wall'}<circle cx={k.wall.x} cy={k.wall.y} r={12 * z} class="halo" />{/if}
          <circle cx={k.wall.x} cy={k.wall.y} r={5 * z} class="wallend" style="stroke-width:{2 * z}px" />
        {/if}
        {#if place.ask}<circle cx={place.ask.x} cy={place.ask.y} r={8 * z} class="ghost" style="stroke-width:{2.5 * z}px" />{/if}
      {/if}
      {#if loop}<path d={path(loop, false)} class="loop on" style="stroke-width:{2.4 * z}px" />{/if}
    </svg>
    <img class="measure" src={url} alt="" onload={measure} />
  {/if}

  <div class="top">
    <PanelUndo scope="place" label="in Trim & Place" />
    <button class="sq" onclick={fit} disabled={!place.size} title="Fit the page" aria-label="Fit the page"><Expand size={15} /></button>
    {#if place.message}<span class="msg" role="alert"><AlertTriangle size={13} /> {place.message}</span>{/if}
  </div>

  {#if k && words && !loop}
    <div class="card" bind:clientWidth={cardW} bind:clientHeight={cardH} style="left:{card.x}px;top:{card.y}px" class:lifted={drag !== null}>
      <div class="r">
        <span class="seg" role="group" aria-label="What this sketch is">
          {#each KINDS as [id, name, Icon] (id)}<button class:on={k.kind === id} aria-pressed={k.kind === id} disabled={watching()} onclick={() => setKind(id)}><Icon size={14} /> {name}</button>{/each}
        </span>
        <button class="sq" disabled={watching()} onclick={removeSketch} title="Delete this sketch" aria-label="Delete this sketch"><Trash2 size={14} /></button>
        <button class="go" disabled={!standing?.ready || watching()} onclick={complete} title={standing?.ready ? 'Keep this sketch and close' : words.text}><Check size={14} /> Complete</button>
      </div>
      <div class="chips">
        {#if k.kind}
          {#each k.names as n, i (n.station || n.label || i)}
            <span class="chip" class:wait={!n.known} title={n.known ? undefined : 'Not in the survey yet'}>
              {#if !n.known}<Clock size={12} />{/if}
              <button class="name" onclick={() => change(i)} title="Change the name">{n.label}</button>
              <button class="x" disabled={watching()} onclick={() => act(() => engine.editGroup(() => (k!.wall ? engine.sketchSetWall(k!.id, '') : 'ok') && engine.sketchRemovePin(k!.id, n.label)))} aria-label="Take {n.label} back" title="Take back"><X size={12} /></button>
            </span>
          {/each}
          {#if k.kind === 'section'}
            {#if !k.names.length}<span class="chip slot next">Station</span>{/if}
            {#if k.wall}<span class="chip">Wall {k.wall.side} <button class="x" disabled={watching()} onclick={() => act(() => engine.sketchSetWall(k!.id, ''))} aria-label="Take the wall back" title="Take back"><X size={12} /></button></span>
            {:else}<span class="chip slot" class:next={k.names.length > 0}>Wall</span>{/if}
          {:else if next || !k.names.length}<span class="chip slot next">{next || 'Station'}</span>{/if}
        {/if}
        <span class="r st {words.tone}">
          {#if words.tone === 'wait'}<Clock size={13} />{:else if words.tone === 'warn'}<AlertTriangle size={13} />{:else}<Check size={13} />{/if}
          {words.tone === 'wait' && k.kind !== 'section' ? 'Waiting' : words.text}
        </span>
      </div>
      {#if twin}
        <div class="r st warn"><AlertTriangle size={13} /> Same drawing as {sketchTitle(twin)}{twin.by_name ? `, by ${twin.by_name}` : ''} <button class="show" onclick={() => pickSketch(twin!.id)}>Show it</button></div>
      {/if}
    </div>
  {/if}

  {#if place.ask && k}
    {@const p = toBox(place.ask.x, place.ask.y)}
    <div class="ask" style="left:{Math.max(4, Math.min(w - 196, p[0] + 14))}px;top:{Math.max(4, Math.min(h - 160, p[1] + 14))}px">
      {#key `${place.ask.x} ${place.ask.y}`}
        <input use:ready value={place.ask.text} oninput={(e) => ((place.ask = { ...place.ask!, text: e.currentTarget.value, guess: false }), (choice = 0))} onkeydown={askKey} placeholder="Station name" aria-label="Station name" autocomplete="off" autocapitalize="characters" spellcheck="false" maxlength="60" />
      {/key}
      {#each names as n, i (n.name)}
        <button class:on={i === choice} onclick={() => take(n.name)}><span>{n.name}</span>{#if n.note}<span class="note">{n.note}</span>{/if}</button>
      {/each}
    </div>
  {/if}
</div>

<style>
  .page { position: relative; flex: 1; min-width: 0; min-height: 0; overflow: hidden; background: var(--bg); }
  svg:not(:global(.lucide)) { position: absolute; inset: 0; width: 100%; height: 100%; cursor: crosshair; touch-action: none; user-select: none; -webkit-user-select: none; }
  svg.grab { cursor: move; }
  svg.idle { cursor: grab; }
  .measure { position: absolute; width: 1px; height: 1px; opacity: 0; pointer-events: none; }
  .grey { fill: #5c646c; opacity: 0.62; }
  .loop { fill: none; stroke-linejoin: round; stroke: #c47c0a; }
  .loop.on { stroke: #2f7bf0; fill: #4590ff14; }
  .loop.ok { stroke: #2f9a5f; }
  .loop.est { stroke: #4a7fc0; }
  .loop.on.est { stroke: #2f7bf0; }
  .tag { fill: #c47c0a; }
  .tag.ok { fill: #2f9a5f; }
  .tag.est { fill: #4a7fc0; }
  .tagtext { fill: #fff; font-family: system-ui, sans-serif; font-weight: 600; }
  .ghost { fill: none; stroke: #2f7bf0; }
  .ghosttext { fill: #1f5fc4; stroke: #fff; paint-order: stroke; text-anchor: end; font-family: system-ui, sans-serif; }
  .wall { fill: none; stroke: #2f7bf0; }
  .walltext { fill: #1f5fc4; stroke: #fff; paint-order: stroke; font-family: system-ui, sans-serif; font-weight: 600; }
  .walltext.end { text-anchor: end; }
  .halo { fill: #4590ff33; }
  .pin { fill: #2f7bf0; stroke: #fff; }
  .pinback { fill: #2f7bf0; }
  .pin.wait, .pinback.wait { fill: #b86f06; }
  .wallend { fill: #fff; stroke: #2f7bf0; }
  button { display: inline-flex; align-items: center; gap: 5px; height: 24px; padding: 0 8px; font: inherit; font-size: 12px; white-space: nowrap; color: var(--text); background: var(--panel-2); border: 1px solid var(--line); border-radius: var(--radius); cursor: pointer; }
  button:hover:not(:disabled) { background: var(--hover); }
  button:disabled { opacity: 0.4; cursor: default; }
  .top { position: absolute; left: 8px; top: 8px; display: flex; gap: 5px; align-items: center; }
  .top :global(button) { display: inline-flex; align-items: center; justify-content: center; width: 26px; height: 24px; padding: 0; color: var(--text); background: var(--panel-2); border: 1px solid var(--line); border-radius: var(--radius); cursor: pointer; }
  .top :global(button:disabled) { opacity: 0.4; cursor: default; }
  .msg { display: inline-flex; align-items: center; gap: 5px; padding: 3px 8px; font-size: 12px; color: var(--warn); background: var(--panel); border: 1px solid var(--warn); border-radius: var(--radius); }
  .card { position: absolute; display: flex; flex-direction: column; gap: 6px; padding: 7px; max-width: min(480px, calc(100% - 12px)); background: var(--panel); border: 1px solid var(--accent); border-radius: 9px; box-shadow: 0 6px 20px #0005; }
  .card.lifted { opacity: 0.6; pointer-events: none; }
  .r { display: flex; align-items: center; gap: 5px; flex-wrap: wrap; }
  .sq { width: 26px; padding: 0; justify-content: center; }
  .seg { display: inline-flex; }
  .seg button { border-radius: 0; margin-left: -1px; }
  .seg button:first-child { border-radius: var(--radius) 0 0 var(--radius); margin-left: 0; }
  .seg button:last-child { border-radius: 0 var(--radius) var(--radius) 0; }
  .seg .on { background: var(--accent-bg); color: var(--text-strong); border-color: var(--accent); }
  .go { margin-left: auto; background: var(--accent); border-color: var(--accent); color: #fff; }
  .go:hover:not(:disabled) { background: var(--accent); filter: brightness(1.08); }
  .chips { display: flex; flex-wrap: wrap; align-items: center; gap: 5px; }
  .chip { display: inline-flex; align-items: center; gap: 4px; height: 22px; padding: 0 4px 0 8px; font-size: 12px; border: 1px solid var(--line); border-radius: 11px; }
  .chip.slot { padding: 0 9px; border-style: dashed; color: var(--muted); }
  .chip.next { border-color: var(--accent); color: var(--text-strong); }
  .chip.wait { border-color: var(--warn); color: var(--warn); }
  .chip button { height: 18px; padding: 0; border: 0; background: none; color: inherit; }
  .chip .name:hover { text-decoration: underline; background: none; }
  .chip .x { width: 18px; justify-content: center; border-radius: 9px; }
  .st { margin-left: 4px; font-size: 12px; flex-wrap: nowrap; }
  .st.ok { color: var(--ok, #2f9a5f); }
  .st.est { color: var(--accent); }
  .st.wait, .st.warn { color: var(--warn); }
  .show { margin-left: auto; }
  .ask { position: absolute; z-index: 3; width: 192px; box-sizing: border-box; padding: 5px; background: var(--panel); border: 1px solid var(--accent); border-radius: 8px; box-shadow: 0 6px 20px #0005; }
  .ask input { width: 100%; height: 28px; box-sizing: border-box; padding: 0 8px; font: inherit; font-size: 14px; color: var(--text); background: var(--field); border: 1px solid var(--line); border-radius: var(--radius); }
  .ask button { width: 100%; justify-content: space-between; border: 0; background: none; }
  .ask button.on { background: var(--accent-bg); color: var(--text-strong); }
  .note { font-size: 11px; color: var(--warn); }
</style>
