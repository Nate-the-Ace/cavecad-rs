<script lang="ts">
  // The page in the Scans panel: drag draws a loop round a sketch, a click inside the picked one is a station, a click on
  // another picks it, and a point can be grabbed and moved with everything that follows from it moving too. Wheel or two
  // fingers zoom, Shift-drag or the middle button pans. The picked sketch's card and the name box sit on the page; a card with no room
  // beside its sketch goes under the page instead, never over a spot still to be clicked.
  import { Activity, AlertTriangle, Check, ChevronDown, CircleDashed, Clock, Map as MapIcon, Maximize, Scissors, Trash2, X } from '@lucide/svelte';
  import { untrack } from 'svelte';
  import { cave } from '../lib/cave.svelte';
  import { isMobile } from '../lib/deliver-file';
  import { engine, type ScanSketch, type SketchKind } from '../lib/engine';
  import { formatLength } from '../lib/units';
  import { mapUrl, scans } from '../lib/scans.svelte';
  import { act, addSketch, complete, pageOn, picked, pickSketch, place, removeSketch, setKind, take, trying, turnOf, watching } from '../lib/place.svelte';
  import { area, boxOf, nextName, offers, quarter, sketchTitle, slideWall, snapWall, stateWords } from '../lib/place-words';
  import { onPad } from '../lib/on-pad';
  import { pencilInUse } from '../lib/pencil';
  import NamePad from './NamePad.svelte';
  import PanelUndo from './PanelUndo.svelte';

  let {
    surveyed,
    walls,
    slim = false,
    open = $bindable(false),
  }: {
    /** Every station's name. */
    surveyed: string[];
    /** Left, right, up and down measured at the picked section's station. */
    walls: [number | null, number | null, number | null, number | null] | null;
    /** The list has no room beside the page: it opens from the page's name. */
    slim?: boolean;
    open?: boolean;
  } = $props();

  /** The iPad's Scans screen: the card is always at the bottom, names are given on a pad, and what a finger takes hold of is larger. */
  const ipad = onPad();
  const big = ipad ? 1.6 : 1;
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
  /** Quarter turns the page is looked at with. */
  const turn = $derived(turnOf(page));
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
    if (drag.what === 'wall') return kept.wall ? { ...kept, wall: snapWall(kept.names[0], drag.x, drag.y, turn) } : kept;
    const names = kept.names.map((n, i) => (i === drag!.what ? { ...n, x: drag!.x, y: drag!.y } : n));
    return { ...kept, names, wall: kept.wall && slideWall(kept.wall, kept.names[0], drag.x, drag.y) };
  });
  const standing = $derived(trying.now?.standing ?? k);
  const words = $derived(k && standing ? stateWords(standing.state, { ...k, ready: standing.ready }) : null);
  const twin = $derived(k?.twin ? list.find((q) => q.id === k.twin) : null);
  const next = $derived(k && k.kind && k.kind !== 'section' ? nextName(k.names.map((n) => n.label), surveyed) : '');

  // what follows from the sketch as it is: asked again after every change, and on every move of a drag
  $effect(() => {
    void place.list;
    void cave.adjusted;
    const id = kept?.id;
    untrack(() => {
      if (!drag) trying.now = id ? engine.sketchTry(id, {}, cave.adjusted) : null;
    });
  });

  $effect(() => {
    place.dragging = drag !== null;
  });

  let asked = 0;
  function follow() {
    if (asked) return;
    asked = requestAnimationFrame(() => {
      asked = 0;
      if (!drag || !kept) return;
      const m = k!;
      trying.now = engine.sketchTry(kept.id, { ...(drag.what === 'wall' ? {} : { pin: [drag.what, drag.x, drag.y] as [number, number, number] }), ...(m.wall ? { wall: [m.wall.x, m.wall.y] as [number, number] } : {}) }, cave.adjusted);
    });
  }

  // ---- the view ----
  function fit() {
    const s = place.size;
    if (!s) return;
    const [pw, ph] = turn % 2 ? [s.h, s.w] : [s.w, s.h];
    view = { x: s.w / 2, y: s.h / 2, z: Math.max(pw / Math.max(1, w), ph / Math.max(1, h)) * 1.03 };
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
  let tall = 0;
  $effect(() => {
    void w;
    void h;
    void place.size;
    void turn;
    untrack(() => {
      if (fitted) fit();
      // the card went under the page, or came back: what is on show stays where it is
      else if (tall && h !== tall) pan(0, (h - tall) / 2);
      tall = h;
    });
  });
  /** Moves the page by screen pixels, from `from` when a drag began there. */
  function pan(dx: number, dy: number, from = view) {
    const [x, y] = quarter(dx * view.z, dy * view.z, -turn);
    view = { ...view, x: from.x - x, y: from.y - y };
  }
  const at = (e: { clientX: number; clientY: number }): [number, number] => {
    const r = svg!.getBoundingClientRect();
    const [x, y] = quarter((e.clientX - r.left - w / 2) * view.z, (e.clientY - r.top - h / 2) * view.z, -turn);
    return [view.x + x, view.y + y];
  };
  const toBox = (x: number, y: number): [number, number] => {
    const [a, b] = quarter(x - view.x, y - view.y, turn);
    return [a / view.z + w / 2, b / view.z + h / 2];
  };
  function zoom(f: number, p: [number, number]) {
    const s = place.size;
    if (!s) return;
    const z = Math.min((Math.max(s.w, s.h) / 200) * 2, Math.max(0.05, view.z * f));
    const r = z / view.z;
    view = { x: p[0] - (p[0] - view.x) * r, y: p[1] - (p[1] - view.y) * r, z };
    fitted = false;
    under = false;
  }
  function wheel(e: WheelEvent) {
    e.preventDefault();
    zoom(Math.exp(e.deltaY * (e.ctrlKey ? 0.01 : 0.0015)), at(e));
  }

  // ---- the pointer ----
  let down: { x: number; y: number; view: typeof view; pan: boolean; grab: number | 'wall' | null; off: [number, number]; moved: boolean } | null = null;
  const fingers = new Map<number, { x: number; y: number }>();
  let pinch: { d: number; at: [number, number] } | null = null;
  /** The pencil on the page, if one is: the hand resting beside it is not a second finger. */
  let pen: number | null = null;
  const palm = (e: PointerEvent) => pen !== null && e.pointerId !== pen;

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
    if (palm(e)) return;
    if (e.pointerType === 'pen') {
      letGo();
      fingers.clear();
      pinch = null;
      pen = e.pointerId;
    }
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
    down = { x: e.clientX, y: e.clientY, view: { ...view }, pan: e.button === 1 || e.shiftKey || watching() || (ipad && grab === null && e.pointerType === 'touch' && pencilInUse()), grab, off: [from[0] - p[0], from[1] - p[1]], moved: false };
  }
  function move(e: PointerEvent) {
    if (palm(e)) return;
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
      pan(e.clientX - down.x, e.clientY - down.y, down.view);
      fitted = false;
      under = false;
    } else if (down.grab !== null) {
      drag = { what: down.grab, x: p[0] + down.off[0], y: p[1] + down.off[1] };
      follow();
    } else loop = [...loop!, p];
  }
  function release(e: PointerEvent) {
    if (palm(e)) return;
    pen = null;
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
    else if (!d.moved && (!d.pan || (ipad && !watching())) && d.grab === null) click(at(e));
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
  /** The tablet took the touch back (a resting palm, a system gesture): it is forgotten, or the next touch would count as
   *  a second finger for good. */
  function cancel(e: PointerEvent) {
    if (palm(e)) return;
    pen = null;
    fingers.delete(e.pointerId);
    if (!fingers.size) pinch = null;
    letGo();
  }
  /** Drops whatever is half done with the pointer. */
  function letGo() {
    down = null;
    loop = null;
    if (drag) {
      drag = null;
      trying.now = kept ? engine.sketchTry(kept.id, {}, cave.adjusted) : null;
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
        const s = snapWall(k.names[0], x, y, turn);
        if (Math.hypot(s.x - k.names[0].x, s.y - k.names[0].y) > 5 * view.z) act(() => engine.sketchSetWall(k!.id, s.side, s.x, s.y));
      }
      return;
    }
    // the nearest station likely there; with nothing to go by, the next in order
    const near = [...(trying.now?.predicted ?? [])].sort((a, b) => Math.hypot(a[2] - x, a[3] - y) - Math.hypot(b[2] - x, b[3] - y))[0];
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
      near: (trying.now?.predicted ?? []).map(([, n, x, y]): [string, number, number] => [n, x, y]),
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
  // On a tablet the keyboard covers the bottom of the screen, often the whole of this panel. iOS moves the page up to
  // show the field being typed in, but not for one inside a panel: there the name box is put on the page itself.
  const lifts = isMobile();
  /** Where the name box goes: by the spot clicked, inside the panel; on a tablet the same place on the screen. */
  const askAt = $derived.by((): [number, number] => {
    if (!place.ask) return [0, 0];
    const p = toBox(place.ask.x, place.ask.y);
    const x = Math.max(4, Math.min(w - 196, p[0] + 14));
    const y = Math.max(4, Math.min(h - 160, p[1] + 14));
    if (!lifts || !box) return [x, y];
    const b = box.getBoundingClientRect();
    return [b.left + x, b.top + y];
  });
  const lift = (el: HTMLElement) => {
    if (!lifts) return;
    document.body.append(el);
    return { destroy: () => el.remove() };
  };
  const ready = (i: HTMLInputElement) => {
    choice = 0;
    i.focus({ preventScroll: true });
    i.select();
  };
  const change = (i: number) => {
    const n = k!.names[i];
    if (!watching()) place.ask = { x: n.x, y: n.y, text: n.label, guess: true, was: n.label };
  };

  // ---- where the card sits: beside the sketch where there is room, else under the page ----
  let cardW = $state(300);
  let cardH = $state(70);
  let barH = $state(30);
  /** The card is under the page: once it has gone there it stays until another sketch is picked or the page is moved. */
  let under = $state(false);
  const loopOf = (q: ScanSketch): [number, number][] => (q.outline.length || !place.size ? q.outline : [[0, 0], [place.size.w, 0], [place.size.w, place.size.h], [0, place.size.h]]);
  const atFoot = $derived(under || ipad);
  /** Kept clear for the card, picked or not on the iPad, so the page does not jump as sketches are picked. */
  const foot = $derived(ipad ? Math.max(98, k ? cardH : 0) : under && k && !loop ? cardH : 0);
  const card = $derived.by(() => {
    if (!k || atFoot) return null;
    const [x0, y0, x1, y1] = boxOf(loopOf(k).length ? loopOf(k).map((q) => toBox(...q)) : [toBox(0, 0)]);
    const [far, low, high] = [w - cardW - 6, h - cardH - 6, barH + 6];
    const [x, y] = [Math.max(6, Math.min(far, x0)), Math.max(high, Math.min(low, y0))];
    const places = [[x, y1 + 8], [x, y0 - cardH - 8], [x1 + 8, y], [x0 - cardW - 8, y]];
    return places.find(([a, b]) => a >= 6 && a <= far && b >= high && b <= low) ?? null;
  });
  const kId = $derived(k?.id); // the id alone: a point being moved makes `k` anew at every step
  $effect(() => {
    void kId;
    void turn;
    untrack(() => (under = false));
  });
  $effect(() => {
    if (k && !loop && !drag && !card && h > 1) under = true;
  });

  const path = (o: [number, number][], close = true) => (o.length ? `M${o.map((p) => p.join(' ')).join('L')}${close ? 'Z' : ''}` : '');
  /** Where a sketch's name goes: the corner that is top left as the page is looked at. */
  const top = (q: ScanSketch): [number, number] => {
    const [x0, y0] = boxOf(loopOf(q).map(([x, y]) => quarter(x, y, turn)));
    return quarter(x0, y0, -turn);
  };
  /** Words stay upright on a turned page. */
  const upright = (x: number, y: number) => `translate(${x} ${y}) rotate(${-90 * turn})`;
  const tint = (q: ScanSketch) => (q.id === k?.id ? 'on' : q.twin ? 'warn' : stateWords(q.state, q).tone);
  /** Finished work is greyed; what is left stays bright. */
  const greyed = $derived(list.filter((q) => q.done && q.id !== k?.id && k?.twin !== q.id));
  const KINDS: [SketchKind, string, typeof MapIcon][] = [['plan', 'Plan', MapIcon], ['profile', 'Profile', Activity], ['section', 'Cross Section', Scissors]];
  const wallTo = $derived(k?.kind === 'section' && k.names.length ? (k.wall ?? (hover && !place.ask && inside(k.outline, ...hover) ? snapWall(k.names[0], hover[0], hover[1], turn) : null)) : null);
  const wallWords = $derived.by(() => {
    if (!wallTo) return '';
    const m = walls?.[['left', 'right', 'up', 'down'].indexOf(wallTo.side)];
    return m ? `${wallTo.side} ${formatLength(m, cave.units, 1)}` : wallTo.side;
  });
  const z = $derived(view.z);
  /** The iPad: with two stations named, the one farthest from them is the best to name next. */
  const farthest = $derived.by(() => {
    if (!ipad || k?.names.length !== 2) return '';
    const far = (p: [string, string, number, number]) => Math.min(...k.names.map((n) => Math.hypot(n.x - p[2], n.y - p[3])));
    return [...(trying.now?.predicted ?? [])].sort((a, b) => far(b as never) - far(a as never))[0]?.[0] ?? '';
  });
</script>

<div class="page" bind:this={box}>
  <div class="view" bind:clientWidth={w} bind:clientHeight={h} style:bottom="{foot}px">
  {#if scans.kind === 'pdf' && scans.url}
    <embed class="pdf" src={scans.url} type="application/pdf" title={scans.selected} />
  {:else if url}
    <!-- svelte-ignore a11y_no_static_element_interactions -->
    <svg bind:this={svg} viewBox="{(-w / 2) * z} {(-h / 2) * z} {w * z} {h * z}" class:grab={hot !== null} class:idle={watching()} onpointerdown={press} onpointermove={move} onpointerup={release} onpointercancel={cancel} onpointerleave={() => !down && (hover = null)} onwheel={wheel} oncontextmenu={(e) => e.preventDefault()}>
      <g transform="rotate({90 * turn}) translate({-view.x} {-view.y})">
        <image href={url} x="0" y="0" width={place.size?.w} height={place.size?.h} />
        {#each greyed as q (q.id)}<path d={path(loopOf(q))} class="grey" />{/each}
        {#each list as q (q.id)}
          <path d={path(loopOf(q))} class="loop {tint(q)}" class:est={q.state.state === 'estimated'} style="stroke-width:{(q.id === k?.id ? 2.6 : 1.8) * z}px;{q.state.state === 'estimated' ? `stroke-dasharray:${7 * z} ${5 * z}` : ''}" />
          {#if q.id !== k?.id}
            {@const t = sketchTitle(q) + (q.twin ? ', twice' : '')}
            <g transform={upright(...top(q))}>
              <rect x="0" y={-20 * z} width={(t.length * 7 + 14) * z} height={18 * z} class="tag {tint(q)}" />
              <text x={7 * z} y={-7 * z} class="tagtext" style="font-size:{12 * z}px">{t}</text>
            </g>
          {/if}
        {/each}
        {#if k && !loop}
          {#each trying.now?.predicted ?? [] as [id, n, x, y] (id)}
            <circle cx={x} cy={y} r={(id === farthest ? 17 : 9 * big) * z} class="ghost" style="stroke-width:{1.6 * z}px;stroke-dasharray:{3 * z} {3 * z}" />
            <text transform={upright(x, y)} dx={-10 * z} dy={-7 * z} class="ghosttext" style="font-size:{12 * z}px;stroke-width:{3 * z}px">{n}</text>
          {/each}
          {#if wallTo}
            <path d="M{k.names[0].x} {k.names[0].y}L{wallTo.x} {wallTo.y}" class="wall" style="stroke-width:{2 * z}px;{k.wall ? '' : `stroke-dasharray:${5 * z} ${4 * z}`}" />
            <text transform={upright(wallTo.x, wallTo.y)} dx={(wallTo.side === 'left' ? -8 : 8) * z} dy={-8 * z} class="walltext" class:end={wallTo.side === 'left'} style="font-size:{12 * z}px;stroke-width:{3 * z}px">{wallWords}</text>
          {/if}
          {#each k.names as n, i (n.station || n.label || i)}
            {#if hot === i || drag?.what === i}<circle cx={n.x} cy={n.y} r={12 * z} class="halo" />{/if}
            <circle cx={n.x} cy={n.y} r={6 * big * z} class="pin" class:wait={!n.known} style="stroke-width:{1.8 * z}px" />
            <g transform={upright(n.x, n.y)}>
              <rect x={9 * z} y={5 * z} width={(n.label.length * 8 + 10) * z} height={17 * z} class="pinback" class:wait={!n.known} />
              <text x={14 * z} y={18 * z} class="tagtext" style="font-size:{12.5 * z}px">{n.label}</text>
            </g>
          {/each}
          {#if k.wall}
            {#if hot === 'wall' || drag?.what === 'wall'}<circle cx={k.wall.x} cy={k.wall.y} r={12 * z} class="halo" />{/if}
            <circle cx={k.wall.x} cy={k.wall.y} r={5 * big * z} class="wallend" style="stroke-width:{2 * z}px" />
          {/if}
          {#if place.ask}<circle cx={place.ask.x} cy={place.ask.y} r={8 * z} class="ghost" style="stroke-width:{2.5 * z}px" />{/if}
        {/if}
        {#if loop}<path d={path(loop, false)} class="loop on" style="stroke-width:{2.4 * z}px" />{/if}
      </g>
    </svg>
    <img class="measure" src={url} alt="" onload={measure} />
  {:else if page}
    <div class="coming" role="status">Fetching the page…</div>
  {/if}
  </div>

  <div class="strip corner" bind:clientHeight={barH}>
    {#if slim}<button class="pick" aria-expanded={open} onclick={() => (open = !open)} title="Choose a page"><span class="nm">{scans.selected ? scans.selected.split('/').pop() : 'Pages'}</span> <ChevronDown size={14} /></button>{/if}
    {#if !ipad}<PanelUndo scope="scans" label="in the scans" />{/if}
    <button onclick={fit} disabled={!place.size} title="Fit the page" aria-label="Fit the page"><Maximize size={15} /></button>
    {#if place.message}<span class="msg" role="alert"><AlertTriangle size={14} /> {place.message}</span>{/if}
  </div>

  {#if k && words && !loop && !(slim && open)}
    <div class="card" class:under={atFoot} bind:offsetWidth={cardW} bind:offsetHeight={cardH} style={card ? `left:${card[0]}px;top:${card[1]}px` : ''} class:lifted={drag !== null}>
      <div class="r">
        {#each KINDS as [id, name, Icon] (id)}<button class:on={k.kind === id} aria-pressed={k.kind === id} disabled={watching()} onclick={() => setKind(id)}><Icon size={14} /> {name}</button>{/each}
        <button class="sq" disabled={watching()} onclick={removeSketch} title="Delete this sketch" aria-label="Delete this sketch"><Trash2 size={14} /></button>
        <button class="go" disabled={!standing?.ready || watching()} onclick={complete} title={standing?.ready ? 'Keep this sketch and close' : words.text}><Check size={14} /> Complete</button>
      </div>
      <div class="r">
        {#if k.kind}
          {#each k.names as n, i (n.station || n.label || i)}
            <span class="chip" class:wait={!n.known} title={n.known ? undefined : 'Not in the survey yet'}>
              <button class="name" onclick={() => change(i)} title="Change the name">{#if !n.known}<Clock size={13} />{/if}{n.label}</button>
              <button class="x" disabled={watching()} onclick={() => act(() => engine.editGroup(() => (k!.wall ? engine.sketchSetWall(k!.id, '') : 'ok') && engine.sketchRemovePin(k!.id, n.label)))} aria-label="Take {n.label} back" title="Take back"><X size={13} /></button>
            </span>
          {/each}
          {#if k.kind === 'section'}
            {#if !k.names.length}<span class="slot next">Station</span>{/if}
            {#if k.wall}<span class="chip"><span class="name">Wall {k.wall.side}</span><button class="x" disabled={watching()} onclick={() => act(() => engine.sketchSetWall(k!.id, ''))} aria-label="Take the wall back" title="Take back"><X size={13} /></button></span>
            {:else}<span class="slot" class:next={k.names.length > 0}>Wall</span>{/if}
          {:else if next || !k.names.length}<span class="slot next">{next || 'Station'}</span>{/if}
        {/if}
        <span class="st {words.tone}">
          {#if words.tone === 'wait'}<Clock size={14} />{:else if words.tone === 'warn'}<AlertTriangle size={14} />{:else if words.tone === 'est'}<CircleDashed size={14} />{:else}<Check size={14} />{/if}
          {words.tone === 'wait' && k.kind !== 'section' ? 'Waiting' : words.text}
        </span>
      </div>
      {#if twin}
        <div class="r"><span class="st warn"><AlertTriangle size={14} /> Same drawing as {sketchTitle(twin)}{twin.by_name ? `, by ${twin.by_name}` : ''}</span> <button class="end" onclick={() => pickSketch(twin!.id)}>Show it</button></div>
      {/if}
    </div>
  {/if}

  {#if place.ask && k && ipad}
    <NamePad text={place.ask.text} guess={place.ask.guess} {names} {surveyed} right={toBox(place.ask.x, place.ask.y)[0] < w / 2} bottom={foot} ontext={(text) => (place.ask = { ...place.ask!, text, guess: false })} ontake={take} onclose={() => (place.ask = null)} />
  {:else if place.ask && k}
    <div class="ask" class:lifts use:lift style="left:{askAt[0]}px;top:{askAt[1]}px">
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
  .page { position: relative; flex: 1; min-width: 0; min-height: 0; overflow: hidden; background: var(--bg); font-size: var(--fs); }
  .view { position: absolute; inset: 0; overflow: hidden; }
  .pdf { width: 100%; height: 100%; }
  .coming { position: absolute; inset: 0; display: grid; place-items: center; color: var(--muted); }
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
  .strip.corner { position: absolute; z-index: 2; }
  .pick { font-weight: 600; }
  .pick .nm { max-width: 200px; overflow: hidden; text-overflow: ellipsis; }
  .msg { display: inline-flex; align-items: center; gap: 6px; padding: 0 10px; color: var(--warn); }
  .card, .ask { position: absolute; box-sizing: border-box; background: var(--panel); border: 1px solid var(--accent); box-shadow: 0 6px 20px #0005; }
  .card { width: max-content; max-width: min(560px, calc(100% - 12px)); }
  .card.under { left: 0; right: 0; bottom: 0; width: auto; max-width: none; border-width: 1px 0 0; box-shadow: none; }
  .card.lifted { opacity: 0.6; pointer-events: none; }
  .r { display: flex; flex-wrap: wrap; align-items: stretch; }
  .r + .r { border-top: 1px solid var(--line); }
  .card button, .chip, .slot, .st { display: inline-flex; align-items: center; justify-content: center; gap: 6px; box-sizing: border-box; min-height: calc(var(--row) + 4px); white-space: nowrap; }
  .card button { padding: 0 11px; font: inherit; font-weight: 600; color: var(--text); background: none; border: 0; border-right: 1px solid var(--line); cursor: pointer; }
  .card button:hover:not(:disabled) { background: var(--panel-2); }
  .card button:disabled { opacity: 0.4; cursor: default; }
  .card button.on { color: var(--on-accent); background: var(--accent); opacity: 1; }
  .card .go { margin-left: auto; color: var(--on-accent); background: var(--accent); border-right: 0; }
  .card .go:hover:not(:disabled) { background: var(--accent); filter: brightness(1.08); }
  .card .end { margin-left: auto; border-right: 0; border-left: 1px solid var(--line); }
  .chip { border-right: 1px solid var(--line); font-weight: 600; }
  .chip .name { padding: 0 2px 0 11px; border: 0; }
  .chip .x { padding: 0 7px; border: 0; color: var(--muted); }
  .chip.wait .name { color: var(--warn); }
  .slot { padding: 0 11px; color: var(--muted); border-right: 1px solid var(--line); }
  .slot.next { color: var(--text-strong); box-shadow: inset 0 -2px 0 var(--accent); }
  .st { padding: 0 11px; }
  .r > .st:last-child { margin-left: auto; }
  .st.ok { color: var(--ok, #2f9a5f); }
  .st.est { color: var(--accent); }
  .st.wait, .st.warn { color: var(--warn); }
  .ask { z-index: 3; width: 192px; }
  .ask.lifts { position: fixed; z-index: 85; }
  .ask input { width: 100%; height: calc(var(--row) + 6px); box-sizing: border-box; padding: 0 10px; font: inherit; font-size: var(--fs-num); color: var(--text); background: var(--field); border: 0; outline: none; }
  .ask button { display: flex; align-items: center; justify-content: space-between; width: 100%; height: calc(var(--row) + 2px); padding: 0 10px; font: inherit; color: var(--text); background: none; border: 0; border-top: 1px solid var(--line); cursor: pointer; }
  .ask button:hover { background: var(--panel-2); }
  .ask button.on { background: var(--accent-bg); color: var(--text-strong); }
  .note { color: var(--warn); }
</style>
