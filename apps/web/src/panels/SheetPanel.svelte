<script lang="ts">
  // The sheet: the cave's map on a piece of paper at a plot scale, with a border, title block, scale bar
  // and north arrow. What is drawn here is what the Print and PNG buttons in its bar produce.
  import { onDestroy, onMount, untrack } from 'svelte';
  import { ChevronDown, FilePlus2, Maximize, SquarePlus } from '@lucide/svelte';
  import { onTheme } from '../lib/theme';
  import { cave, changed, clearPick, option, setPick, togglePick } from '../lib/cave.svelte';
  import { gridName } from '../lib/sheet-props';
  import PanelUndo from '../components/PanelUndo.svelte';
  import SheetGroup from '../components/SheetGroup.svelte';
  import { engine, loadEngine } from '../lib/engine';
  import { layerOf, looks, onInk } from '../lib/ink';
  import { followUnits, scaleText, sheet, sheetInk } from '../lib/sheet.svelte';
  import { drawSheet, drawStoredSheet, overflows } from '../lib/sheet-draw';
  import type { SheetDef } from '../lib/engine';
  import { vf, pickFrame, addViewframe, addFrame } from '../lib/viewframe.svelte';
  import { currentSheet, sheetExtras, shownSheet, storedRender } from '../lib/sheet-export';
  import { grid, isSectionGroup, openGrid, doneGrid, gridParams, toggleStation } from '../lib/section-grid.svelte';
  import { showPanel } from '../lib/workspace.svelte';
  import { RATIO_RANGE } from '../lib/sheet-scale';
  import { drawSheetPicks, quickWindows, sheetHits, storedWindows, type SheetWindow } from '../lib/sheet-hit';
  import { clearSheetPick, copyingLook, pasteLookOn, pickOnSheet, setCopyingLook, sheetPicked } from '../lib/sheet-pick.svelte';
  import { highlightColor } from '../lib/section-glyph';
  import type { ProfileSketch3d } from '../lib/engine';

  let canvas: HTMLCanvasElement;
  let box: HTMLDivElement;
  let ready = $state(false);
  let note = $state('');
  let size = $state({ w: 600, h: 400 });
  /** The stored sheets of this cave (each with its own viewframes), and the one shown ('' = the quick sheet). */
  let stored = $state<SheetDef[]>([]);
  let chosen = $state('');
  /** The sheet list is open. */
  let listOpen = $state(false);
  /** Your own sheets (not made by a section grid). */
  const own = $derived(stored.filter((d) => !d.auto || !isSectionGroup(d.auto.group)));
  /** Each section grid with its sheets, in the order they were made. */
  const gridRows = $derived.by(() => {
    const m = new Map<string, SheetDef[]>();
    for (const d of stored) if (d.auto && isSectionGroup(d.auto.group)) m.set(d.auto.group, [...(m.get(d.auto.group) ?? []), d]);
    return [...m].map(([group, sheets]) => ({ group, sheets }));
  });
  const chosenName = $derived(stored.find((d) => d.id === chosen)?.name ?? 'Quick sheet');
  const isPicked = (kind: string, id: string) => cave.picks.some((p) => p.kind === kind && p.id === id);
  /** Picks what the shown sheet is: its grid, the sheet itself, or nothing (the quick sheet). */
  function pickShown() {
    const g = stored.find((d) => d.id === chosen)?.auto?.group;
    if (g && isSectionGroup(g)) openGrid(g);
    else if (chosen) setPick('sheet', chosen);
    else if (cave.pick.kind === 'sheet') clearPick();
  }
  /** A row of the list: shows that sheet and picks it; Shift adds it (or its grid) to what is picked instead. */
  function choose(e: MouseEvent, id: string) {
    held = '';
    const g = stored.find((d) => d.id === id)?.auto?.group;
    const ofGrid = !!g && isSectionGroup(g);
    if (e.shiftKey && id) return togglePick(ofGrid ? 'sectiongrid' : 'sheet', ofGrid ? g! : id);
    listOpen = false;
    if (chosen === id) pickShown();
    else chosen = id; // the effect below picks it
  }
  /** A grid's row: shows its first sheet and picks the grid (Shift adds the grid). */
  function chooseGrid(e: MouseEvent, group: string) {
    held = '';
    if (e.shiftKey) return togglePick('sectiongrid', group);
    listOpen = false;
    const first = stored.find((d) => d.auto?.group === group);
    if (!first) return;
    if (chosen === first.id) openGrid(group);
    else chosen = first.id;
  }
  /** Pixels per inch and paper height of the stored sheet as last drawn (to turn a pointer into paper inches). */
  let shown = { k: 1, w: 0, h: 0, ox: 0, oy: 0 };
  /** How the paper is looked at: zoom over the fit-to-panel size, and how far it is dragged (px). */
  const view = { zoom: 1, pan: [0, 0] as [number, number], sheet: '' };
  /** A drag of the paper itself (empty paper, outside it, or the middle button). */
  let viewDrag: { x: number; y: number; pan: [number, number]; moved: boolean } | null = null;
  /** Paper inches (from the lower left) under a pointer. */
  function paperAt(e: PointerEvent | WheelEvent | MouseEvent): [number, number] {
    const r = canvas.getBoundingClientRect();
    return [(e.clientX - r.left - shown.ox) / shown.k, shown.h - (e.clientY - r.top - shown.oy) / shown.k];
  }
  /** Pixels per inch and where the paper's top left sits for paper `w` x `h` inches, at the current zoom and pan. */
  function place(w: number, h: number) {
    const pad = 16;
    const fit = Math.max(5, Math.min((size.w - pad * 2) / w, (size.h - pad * 2) / h));
    const k = fit * view.zoom;
    return { k, w, h, ox: (size.w - w * k) / 2 + view.pan[0], oy: (size.h - h * k) / 2 + view.pan[1] };
  }
  /** Back to the whole sheet in the panel. */
  function fitView() {
    view.zoom = 1;
    view.pan = [0, 0];
    paint();
  }
  /** Zooms the paper by `by` about a point of the canvas (px), keeping the paper under it in place. */
  function zoomAt(sx: number, sy: number, by: number) {
    const zoom = Math.min(40, Math.max(0.5, view.zoom * by));
    const px = (sx - shown.ox) / shown.k;
    const py = (sy - shown.oy) / shown.k;
    view.zoom = zoom;
    const n = place(shown.w, shown.h);
    view.pan = [view.pan[0] + sx - (n.ox + px * n.k), view.pan[1] + sy - (n.oy + py * n.k)];
    paint();
  }
  function beginView(e: PointerEvent) {
    viewDrag = { x: e.clientX, y: e.clientY, pan: [...view.pan], moved: false };
    canvas.setPointerCapture(e.pointerId);
  }
  /** The topmost viewframe under a paper point, from the stored sheet. */
  function frameAt(p: [number, number]) {
    const def = stored.find((d) => d.id === chosen);
    if (!def) return null;
    for (let i = def.frames.length - 1; i >= 0; i--) {
      const f = def.frames[i];
      if (p[0] >= f.rect[0] && p[0] <= f.rect[2] && p[1] >= f.rect[1] && p[1] <= f.rect[3]) return { def, f };
    }
    return null;
  }
  /** What a drag is doing to the picked frame: moving it, resizing it from a grip, or panning its map (focused inside). */
  let drag: { mode: 'move' | 'grip' | 'pan'; grip: number; x: number; y: number; rect: [number, number, number, number]; center: [number, number] } | null = null;
  let lockedTold = 0;

  /** The 8 grips of a frame (corners, then edge middles), paper inches. Index 0..3 corners: lower left, lower right, upper right, upper left. */
  function grips(r: [number, number, number, number]): [number, number][] {
    const [x0, y0, x1, y1] = r;
    const mx = (x0 + x1) / 2;
    const my = (y0 + y1) / 2;
    return [[x0, y0], [x1, y0], [x1, y1], [x0, y1], [mx, y0], [x1, my], [mx, y1], [x0, my]];
  }
  /** Paper inches moved by `d` turned into metres moved on the map, through the frame's scale and twist. */
  function paperToMap(f: { feet_per_inch: number; twist: number }, d: [number, number]): [number, number] {
    const m = f.feet_per_inch * 0.3048; // metres per inch of paper
    const t = (f.twist * Math.PI) / 180;
    return [(Math.cos(t) * d[0] + Math.sin(t) * d[1]) * m, (-Math.sin(t) * d[0] + Math.cos(t) * d[1]) * m];
  }
  function tellLocked() {
    if (Date.now() - lockedTold < 4000) return;
    lockedTold = Date.now();
    engine.log('info', 'sheet', 'This viewframe is locked: unlock it in its tab (Lock) to pan or zoom its map.');
  }
  /** The picked frame of the shown sheet (a live copy from `stored`). */
  function picked() {
    const def = stored.find((d) => d.id === chosen);
    const f = vf.sheet === chosen ? def?.frames.find((q) => q.id === vf.frame) : undefined;
    return def && f ? { def, f } : null;
  }
  /** What the sheet was last drawn with, for picking what is drawn: its map windows, the lines, the paper's height. */
  let drawn: { windows: SheetWindow[]; lines: ProfileSketch3d[]; h: number } = { windows: [], lines: [], h: 0 };
  /** The ids picked on the shown sheet (none when the pick is on another sheet or is something else). */
  const pickedHere = (): string[] => (cave.pick.kind === 'sheetlines' && cave.pick.id === chosen ? sheetPicked() : []);
  /**
   * A left click on a drawn line, symbol or word (Map Style redirect R4): plain picks it, Ctrl/⌘ adds or drops it, for its
   * own Look in the "Picked on sheet" tab. Shift is left to the frames. True when the click was taken.
   */
  function pickLineAt(e: PointerEvent, p: [number, number]): boolean {
    if (e.shiftKey) return false;
    const toggle = e.ctrlKey || e.metaKey;
    const id = sheetHits(drawn.windows, drawn.h, drawn.lines, p, shown.k)[0];
    if (copyingLook() && pickedHere().length) {
      // Copy look (spec K1): what is clicked takes the picked item's look; the pick stays, and empty paper does nothing
      if (id) pasteLookOn(id);
      paint();
      return true;
    }
    if (!id) return toggle && pickedHere().length > 0; // Ctrl/⌘ on nothing keeps what is picked
    box.focus();
    pickOnSheet(chosen, id, toggle);
    paint();
    return true;
  }
  /** A click (no drag) on the quick sheet's empty paper lets go of what is picked on it. */
  let clearOnClick = false;
  function onDown(e: PointerEvent) {
    if (e.button === 1) {
      e.preventDefault();
      return beginView(e); // the middle button always moves the paper
    }
    if (e.button !== 0) return;
    if (!chosen) {
      // the quick sheet: its lines can be picked; anywhere else moves the paper
      if (pickLineAt(e, paperAt(e))) return;
      clearOnClick = !e.ctrlKey && !e.metaKey;
      return beginView(e);
    }
    box.focus();
    const p = paperAt(e);
    const cur = picked();
    const near = 7 / shown.k; // grip reach, in inches
    if (cur && !vf.inside) {
      const gi = grips(cur.f.rect).findIndex((g) => Math.abs(g[0] - p[0]) <= near && Math.abs(g[1] - p[1]) <= near);
      if (gi >= 0) return begin(e, 'grip', gi, cur.f); // resizing keeps the scale, so a section cell may be resized too
    }
    if (cur && vf.inside && !isSectionFrame(cur.f)) {
      const r = cur.f.rect;
      if (p[0] >= r[0] && p[0] <= r[2] && p[1] >= r[1] && p[1] <= r[3]) {
        if (cur.f.locked) return tellLocked();
        return begin(e, 'pan', -1, cur.f);
      }
    }
    if (pickLineAt(e, p)) return; // a line, symbol or word before the frame it is in
    const hit = frameAt(p);
    if (!hit) {
      // empty paper (or off it): drag to move the paper; a click picks the sheet itself (a grid's sheet, its grid)
      vf.sheet = '';
      vf.frame = '';
      vf.inside = false;
      pickShown();
      paint();
      return beginView(e);
    }
    if (e.shiftKey) {
      addFrame(chosen, hit.f.id); // several frames: their shared settings in the ribbon
      paint();
      return;
    }
    pickFrame(chosen, hit.f.id);
    begin(e, 'move', -1, hit.f);
    paint();
  }
  function begin(e: PointerEvent, mode: 'move' | 'grip' | 'pan', grip: number, f: { rect: [number, number, number, number]; center: [number, number] }) {
    drag = { mode, grip, x: e.clientX, y: e.clientY, rect: [...f.rect] as [number, number, number, number], center: [...f.center] as [number, number] };
    canvas.setPointerCapture(e.pointerId);
  }
  function onMove(e: PointerEvent) {
    if (viewDrag) {
      const dx = e.clientX - viewDrag.x;
      const dy = e.clientY - viewDrag.y;
      if (Math.abs(dx) + Math.abs(dy) > 2) viewDrag.moved = true;
      view.pan = [viewDrag.pan[0] + dx, viewDrag.pan[1] + dy];
      paint();
      return;
    }
    if (!drag) return;
    const cur = picked();
    if (!cur) return;
    const f = cur.f;
    const dx = (e.clientX - drag.x) / shown.k;
    const dy = -(e.clientY - drag.y) / shown.k;
    const r0 = drag.rect;
    if (drag.mode === 'pan') {
      const m = paperToMap(f, [dx, dy]);
      f.center = [drag.center[0] - m[0], drag.center[1] - m[1]];
    } else if (drag.mode === 'move') {
      f.rect = [r0[0] + dx, r0[1] + dy, r0[2] + dx, r0[3] + dy];
    } else {
      // resize from a grip; the map stays where it is on the paper (its centre follows the box's middle)
      let [x0, y0, x1, y1] = r0;
      const g = drag.grip;
      if (g === 0 || g === 3 || g === 7) x0 += dx;
      if (g === 1 || g === 2 || g === 5) x1 += dx;
      if (g === 0 || g === 1 || g === 4) y0 += dy;
      if (g === 2 || g === 3 || g === 6) y1 += dy;
      const min = 0.4;
      if (x1 - x0 < min) [x0, x1] = g === 0 || g === 3 || g === 7 ? [x1 - min, x1] : [x0, x0 + min];
      if (y1 - y0 < min) [y0, y1] = g === 0 || g === 1 || g === 4 ? [y1 - min, y1] : [y0, y0 + min];
      f.rect = [x0, y0, x1, y1];
      const shift: [number, number] = [(x0 + x1) / 2 - (r0[0] + r0[2]) / 2, (y0 + y1) / 2 - (r0[1] + r0[3]) / 2];
      const m = paperToMap(f, shift);
      f.center = [drag.center[0] + m[0], drag.center[1] + m[1]];
    }
    paintLive(cur.def);
  }
  function onUp() {
    if (viewDrag) {
      if (clearOnClick && !viewDrag.moved) clearSheetPick();
      clearOnClick = false;
      viewDrag = null;
      return;
    }
    if (!drag) return;
    const moved = drag;
    drag = null;
    const cur = picked();
    if (!cur) return;
    const same = moved.rect.every((v, i) => Math.abs(v - cur.f.rect[i]) < 1e-9) && Math.abs(moved.center[0] - cur.f.center[0]) < 1e-9 && Math.abs(moved.center[1] - cur.f.center[1]) < 1e-9;
    if (!same) {
      if (cur.def.auto) cur.def.auto.edited = true; // a hand-changed sheet is kept when the grid is made again
      const r = engine.sheetPut(cur.def);
      if (r !== 'ok') engine.log('warn', 'sheet', r);
    }
    readStored();
    paint();
  }
  /** A cell of a section grid (its scale and centre come from the grid). */
  const isSectionFrame = (f: { shows: string }) => f.shows.startsWith('section:');
  /** Double-click inside a frame works inside it (its map has the focus); outside goes back to the paper. */
  function onDbl(e: MouseEvent) {
    const hit = chosen ? frameAt(paperAt(e)) : null;
    if (!hit && !vf.inside) return fitView(); // double-click empty paper: the whole sheet again
    if (!chosen) return;
    if (hit) {
      pickFrame(chosen, hit.f.id);
      // a section grid's cell keeps the grid's one scale and its station in the middle: no working inside it
      if (isSectionFrame(hit.f)) vf.inside = false;
      else {
        vf.inside = true;
        if (hit.f.locked) tellLocked();
      }
    } else vf.inside = false;
    paint();
  }
  /** The wheel zooms the paper about the pointer; with a frame focused (double-clicked), it zooms that frame's map instead (not when locked). */
  function onWheel(e: WheelEvent) {
    const cur = picked();
    if (!chosen || !cur || !vf.inside || isSectionFrame(cur.f)) {
      e.preventDefault();
      const r = canvas.getBoundingClientRect();
      // a mouse wheel's notch or a trackpad's glide (pinch arrives as a wheel with Ctrl)
      const step = e.deltaMode === 1 ? e.deltaY * 16 : e.deltaY;
      zoomAt(e.clientX - r.left, e.clientY - r.top, Math.exp(-step * (e.ctrlKey ? 0.01 : 0.002)));
      return;
    }
    e.preventDefault();
    if (cur.f.locked) return tellLocked();
    const f = cur.f;
    const p = paperAt(e);
    const mid: [number, number] = [(f.rect[0] + f.rect[2]) / 2, (f.rect[1] + f.rect[3]) / 2];
    const before = paperToMap(f, [p[0] - mid[0], p[1] - mid[1]]);
    // kept to the registry's range, 1:10 to 1:100 000
    f.feet_per_inch = Math.min(RATIO_RANGE[1] / 12, Math.max(RATIO_RANGE[0] / 12, f.feet_per_inch * (e.deltaY > 0 ? 1.15 : 1 / 1.15)));
    const after = paperToMap(f, [p[0] - mid[0], p[1] - mid[1]]);
    f.center = [f.center[0] + before[0] - after[0], f.center[1] + before[1] - after[1]]; // the point under the pointer stays put
    if (cur.def.auto) cur.def.auto.edited = true; // a grid's sheet zoomed by hand is kept when the grid is laid out again
    const r = engine.sheetPut(cur.def);
    if (r !== 'ok') engine.log('warn', 'sheet', r);
    readStored();
    paint();
  }
  function onKey(e: KeyboardEvent) {
    const mod = e.metaKey || e.ctrlKey;
    if (mod && e.key.toLowerCase() === 'z') {
      e.preventDefault();
      if (e.shiftKey) engine.redo('sheets');
      else engine.undo('sheets');
      changed();
      return;
    }
    if (e.key !== 'Escape') return;
    if (copyingLook()) {
      setCopyingLook(false); // Escape ends Copy look first, keeping what is picked
      e.stopPropagation();
    } else if (vf.inside) {
      vf.inside = false;
      e.stopPropagation(); // the ribbon's Escape would let go of the pick (and so of the section grid) too
    } else if (grid.group) {
      doneGrid(); // ends work on a section grid (and picking its stations)
      e.stopPropagation();
    } else {
      pickFrame('', '');
      if (cave.pick.kind === 'sheet') clearPick();
      clearSheetPick();
    }
    paint();
  }
  /** The picked frame's grips (or, focused inside, a heavy border), over the drawn sheet. */
  function drawPicked(g: CanvasRenderingContext2D, rects: Map<string, [number, number, number, number]>) {
    const r = vf.sheet === chosen ? rects.get(vf.frame) : undefined;
    if (!r) return;
    const P = (q: [number, number]): [number, number] => [q[0] * shown.k, (shown.h - q[1]) * shown.k]; // (drawn through the paper's offset)
    g.save();
    g.strokeStyle = '#188cff';
    if (vf.inside) {
      g.lineWidth = 3;
      const a = P([r[0], r[3]]);
      const b = P([r[2], r[1]]);
      g.strokeRect(a[0], a[1], b[0] - a[0], b[1] - a[1]);
    } else {
      g.fillStyle = '#188cff';
      for (const q of grips(r)) {
        const [x, y] = P(q);
        g.fillRect(x - 4, y - 4, 8, 8);
      }
    }
    g.restore();
  }
  /** A station's cross section for a section frame (adjusted, gaps not filled, as the Cross Section panel shows it). */
  const sectionOf = (station: string) => engine.sectionAt(true, station, false);

  /** Draws the sheet from a definition being dragged (not stored yet), so a drag is smooth and makes one undo step. */
  function paintLive(def: SheetDef) {
    const { scene, lines, art } = currentSheet();
    const r = storedRender(def.id);
    if (!r) return;
    for (const pf of r.frames) {
      const f = def.frames.find((q) => q.id === pf.id);
      if (!f) continue;
      pf.rect = [...f.rect] as [number, number, number, number];
      pf.clip = [];
      pf.center = [...f.center] as [number, number];
      pf.k = 1 / (f.feet_per_inch * 0.3048);
    }
    const g = canvas.getContext('2d');
    if (!g) return;
    const dpr = window.devicePixelRatio || 1;
    g.setTransform(dpr, 0, 0, dpr, 0, 0);
    drawStoredSheet(g, r, scene, lines, shown.k, looks({ pxPerMm: shown.k / 25.4 }, true), vf.frame, sheetInk.colour, sectionOf, art, sheetExtras(def.id));
    drawPicked(g, new Map(def.frames.map((f) => [f.id, f.rect])));
  }

  /** The viewframe last added or picked, outlined in the highlight colour. */
  let chosenFrame = $state('');

  function readStored() {
    try {
      stored = engine.sheetsList();
    } catch {
      stored = [];
    }
    // a sheet gone (a section grid laid out again on fewer sheets): the grid's first sheet, else the quick sheet
    if (chosen && !stored.some((d) => d.id === chosen)) chosen = (grid.group && stored.find((d) => d.auto?.group === grid.group)?.id) || '';
    // the grid itself undone: work on it ends
    if (grid.group && !gridParams(grid.group)) doneGrid();
    // a grid asked for that has no sheet (no sections): nothing to show
    if (grid.show && !stored.some((d) => d.auto?.group === grid.show)) grid.show = '';
  }

  // the ribbon asked to show a new section grid: choose its first sheet once it is stored
  $effect(() => {
    const want = grid.show;
    const list = stored;
    if (!want) return;
    const first = list.find((d) => d.auto?.group === want);
    if (first)
      untrack(() => {
        grid.show = '';
        chosen = first.id;
      });
  });
  /** The sheet the current pick is on, for a panel opened by the ribbon (Pick stations, Add viewframe, Focus inside):
   * a picked frame's sheet, a picked sheet, or the first sheet of the grid being worked on; '' for none. */
  function sheetOfPick(): { id: string; keep: boolean } {
    const list = engine.sheetsList();
    const has = (id: string) => !!id && list.some((d) => d.id === id);
    if (cave.picks.some((p) => p.kind === 'viewframe') && has(vf.sheet)) return { id: vf.sheet, keep: true };
    if (cave.pick.kind === 'sheet' && has(cave.pick.id)) return { id: cave.pick.id, keep: true };
    if (cave.pick.kind === 'sheetlines' && has(cave.pick.id)) return { id: cave.pick.id, keep: true };
    if (grid.group) return { id: list.find((d) => d.auto?.group === grid.group)?.id ?? '', keep: false };
    return { id: '', keep: false };
  }
  /** The panel has shown the pick's sheet once the engine was ready (a fresh mount starts on what is picked). */
  let seeded = false;
  /** The sheet the panel started on with a frame or sheet kept picked: the effect's run for it picks nothing. */
  let held = '';
  // choosing a sheet shows it and picks it (decision 9): a grid's sheet picks its grid, your own sheet the sheet, the
  // quick sheet lets go of a picked sheet; work on another grid ends. Nothing happens until the engine is ready, and the
  // first time it is, the panel starts on the sheet of what is picked, so opening it never cancels Pick stations nor
  // lets go of a picked frame.
  $effect(() => {
    let id = chosen;
    const on = ready;
    untrack(() => {
      if (!on) return;
      if (id) engine.sheetUnband(id); // a sheet an older version kept a furniture band on: its main frame grows to the whole box, once
      let keep = !!held && held === id; // the run that follows the start below
      held = '';
      if (!seeded) {
        seeded = true;
        const from = sheetOfPick();
        if (from.id && from.id !== id) {
          chosen = id = from.id;
          keep = from.keep; // a picked frame or sheet stays picked as it is
          if (keep) held = id;
        }
      }
      const g = stored.find((d) => d.id === id)?.auto?.group ?? engine.sheetsList().find((d) => d.id === id)?.auto?.group;
      if (grid.group && !grid.show && g !== grid.group) doneGrid();
      // lines picked on this very sheet stay picked (the panel opened again on it)
      if (!keep && !(cave.pick.kind === 'sheetlines' && cave.pick.id === id)) pickShown();
    });
  });
  // picking a grid's stations: a station picked on the Map goes in or out of the grid, and the grid's tab and this panel come back
  $effect(() => {
    const { kind, id } = cave.pick;
    if (!grid.picking || kind !== 'station' || !id) return;
    untrack(() => {
      const g = grid.group;
      toggleStation(g, id);
      setPick('sectiongrid', g);
      showPanel('sheet'); // bring the Sheet panel (and the grid's tab) back to the front
    });
  });
  // whatever is picked let go of: a cell of the grid's shown sheet let go of brings the grid's tab back; anything else ends work on the grid
  let lastKind = '';
  $effect(() => {
    const kind = cave.pick.kind;
    untrack(() => {
      const was = lastKind;
      lastKind = kind;
      if (kind || !grid.group || grid.show) return;
      const onGridSheet = stored.find((d) => d.id === chosen)?.auto?.group === grid.group;
      if ((was === 'viewframe' || was === 'sheetlines') && onGridSheet) openGrid(grid.group);
      else doneGrid();
    });
  });
  // no frame picked any more (Done, Escape, another kind picked): no grips left drawn, no working inside
  $effect(() => {
    const any = cave.picks.some((p) => p.kind === 'viewframe');
    untrack(() => {
      if (any || !vf.frame) return;
      vf.sheet = '';
      vf.frame = '';
      vf.inside = false;
      paint();
    });
  });
  /** The stations that can be cut (survey order) and whether each is in the grid, for the pick list. */
  const pickList = $derived.by(() => {
    void cave.version;
    if (!grid.picking || !grid.group) return [];
    const p = gridParams(grid.group);
    const inGrid = new Set(p?.stations ?? []);
    try {
      return engine.sectionStations(true, false).map((s) => ({ ...s, on: inGrid.has(s.id) }));
    } catch {
      return [];
    }
  });

  /** A new stored sheet over the middle of the cave, at the quick sheet's paper and scale. */
  function newSheet() {
    const { plan, scene } = currentSheet();
    const b = scene.bounds;
    const cx = b ? (b[0] + b[3]) / 2 : 0;
    const cy = b ? (b[1] + b[4]) / 2 : 0;
    const papers = engine.sheetOptions().papers;
    const paper = papers.find((p) => Math.abs(p.w - Math.min(plan.w, plan.h)) < 0.01 && Math.abs(p.h - Math.max(plan.w, plan.h)) < 0.01)?.name ?? papers[0]?.name ?? '';
    const r = engine.sheetNew(`Sheet ${stored.length + 1}`, paper, plan.w > plan.h, cx, cy, plan.feet_per_inch || 50);
    if (r.startsWith('error')) return engine.log('warn', 'sheet', r);
    // the main frame sits above the title band, so it is smaller than the quick sheet's map: pick the most detailed
    // standard scale at which the whole cave fits inside it
    const def = engine.sheetsList().find((d) => d.id === r);
    const main = def?.frames[0];
    if (def && main && b) {
      const ftX = ((b[3] - b[0]) / 0.3048) * 1.08;
      const ftY = ((b[4] - b[1]) / 0.3048) * 1.08;
      const need = Math.max(ftX / (main.rect[2] - main.rect[0]), ftY / (main.rect[3] - main.rect[1]));
      const scales = engine.sheetOptions().scales.map((sc) => sc.feet_per_inch).sort((x, y) => x - y);
      main.feet_per_inch = scales.find((f) => f >= need) ?? Math.ceil(need);
      const put = engine.sheetPut(def);
      if (put !== 'ok') engine.log('warn', 'sheet', put);
    }
    readStored();
    chosen = r;
    chosenFrame = '';
    paint();
  }

  /** Adds a viewframe to the shown sheet (lib/viewframe.svelte.ts) and picks it. */
  function addFrameHere() {
    if (!chosen) return;
    const id = addViewframe(chosen);
    if (id.startsWith('error')) return engine.log('warn', 'sheet', id);
    readStored();
    pickFrame(chosen, id);
    paint();
  }
  loadEngine().then(() => (ready = true));

  /** Sizes the canvas to the panel and draws the paper's shadow and white; returns a context whose
   * origin is the paper's top left (so the sheet drawing needs no change for zoom and pan). */
  function paper(w: number, h: number): CanvasRenderingContext2D | null {
    if (view.sheet !== chosen) {
      view.sheet = chosen; // another sheet starts whole
      view.zoom = 1;
      view.pan = [0, 0];
    }
    const at = place(w, h);
    const dpr = window.devicePixelRatio || 1;
    canvas.width = Math.round(size.w * dpr);
    canvas.height = Math.round(size.h * dpr);
    canvas.style.width = `${size.w}px`;
    canvas.style.height = `${size.h}px`;
    const g = canvas.getContext('2d');
    if (!g) return null;
    g.setTransform(dpr, 0, 0, dpr, 0, 0);
    g.clearRect(0, 0, size.w, size.h);
    g.save();
    g.shadowColor = 'rgba(0, 0, 0, 0.35)';
    g.shadowBlur = 14;
    g.shadowOffsetY = 2;
    g.fillStyle = '#fff';
    g.fillRect(at.ox, at.oy, w * at.k, h * at.k);
    g.restore();
    g.setTransform(dpr, 0, 0, dpr, at.ox * dpr, at.oy * dpr);
    shown = at;
    return g;
  }
  const zoomText = () => (view.zoom === 1 ? '' : ` · zoom ${Math.round(view.zoom * 100)}%`);

  function paint() {
    if (!ready || !canvas) return;
    const { plan, scene, lines, art, extras } = currentSheet();
    const rendered = chosen ? storedRender(chosen) : null;
    if (rendered) {
      // a stored sheet: the map through each of its viewframes
      const sg = paper(rendered.w, rendered.h);
      if (!sg) return;
      const k = shown.k;
      drawStoredSheet(sg, rendered, scene, lines, k, looks({ pxPerMm: k / 25.4 }, true), vf.sheet === chosen ? vf.frame : '', sheetInk.colour, sectionOf, art, sheetExtras(chosen));
      drawPicked(sg, new Map(rendered.frames.map((f) => [f.id, f.rect])));
      drawn = { windows: storedWindows(rendered.frames, layerOf), lines, h: rendered.h };
      drawSheetPicks(sg, drawn.windows, drawn.h, lines, new Set(pickedHere()), k, highlightColor()); // in the app's accent, over the sheet
      note = (rendered.warnings.join(' ') || `${rendered.frames.length} viewframe${rendered.frames.length === 1 ? '' : 's'}`) + zoomText();
      return;
    }
    // the whole sheet, as large as the panel allows
    const g = paper(plan.w, plan.h);
    if (!g) return;
    const k = shown.k;
    drawSheet(g, plan, scene, lines, k, looks({ pxPerMm: k / 25.4 }, true), sheetInk.colour, art, extras); // k pixels per paper inch at this zoom: a paper mm is k / 25.4 of them, as in the PDF
    drawn = { windows: quickWindows(plan, scene.bounds), lines, h: plan.h };
    drawSheetPicks(g, drawn.windows, drawn.h, lines, new Set(pickedHere()), k, highlightColor());
    const per = plan.feet_per_inch;
    note = (overflows(plan, scene.bounds) ? 'The cave does not fit this paper at this scale: pick a bigger sheet or a smaller scale.' : sheet.feetPerInch === 0 && !plan.fits ? 'No scale fits this cave on this paper.' : `Plotted at ${scaleText(per, cave.units)}`) + zoomText();
  }

  $effect(() => {
    void cave.version;
    void cave.adjusted;
    void cave.fileName;
    void cave.units;
    void ready;
    void size;
    void sheet.paper;
    void sheet.turned;
    void sheet.feetPerInch;
    void sheet.name;
    void sheet.lines;
    void sheet.title;
    void sheet.bar;
    void sheet.north;
    void sheet.key;
    void sheet.showLegend;
    void sheetInk.colour;
    void option('handInk', false); // Ink style redraws every line
    shownSheet.id = chosen; // Print and PNG save the sheet shown here
    void vf.frame;
    void vf.inside;
    untrack(() => {
      followUnits(cave.units); // the paper of the units, until one is picked
      readStored();
      paint();
    });
  });

  // what is picked on the sheet changed (picked, Ctrl/⌘-added, Done, Escape, something else picked): redraw its highlight
  $effect(() => {
    void cave.pick.kind;
    void cave.pick.id;
    void sheetPicked().join('\n');
    untrack(paint);
  });

  // picking a grid's stations needs this panel: closed, map clicks are the Map's own again
  onDestroy(() => {
    grid.picking = false;
    doneGrid(); // the Section grid tab must not stay editable once this panel is gone
  });

  onMount(() => {
    const ro = new ResizeObserver(() => (size = { w: box.clientWidth, h: box.clientHeight }));
    ro.observe(box);
    canvas.addEventListener('wheel', onWheel, { passive: false }); // so the wheel zooms the paper, not the page
    const off = onTheme(() => untrack(paint));
    const offInk = onInk(() => untrack(paint)); // a Map Style change repaints a colour sheet
    return () => {
      canvas.removeEventListener('wheel', onWheel);
      ro.disconnect();
      off?.();
      offInk();
    };
  });
  void engine;
</script>

<!-- svelte-ignore a11y_no_noninteractive_tabindex -->
<div class="sheetpanel" data-canvas bind:this={box} tabindex="0" role="application" aria-label="Sheet" onkeydown={onKey}>
  <div class="bar strip corner">
    <PanelUndo scope="sheets" label="sheets" />
    <div class="chooser">
      <button class="which" aria-haspopup="listbox" aria-expanded={listOpen} title="Which sheet: the quick sheet, your own sheets, and each section grid's. Click shows and picks; Shift-click adds to what is picked" onclick={() => (listOpen = !listOpen)}>{chosenName} <ChevronDown size={13} /></button>
      {#if listOpen}
        <div class="list" role="listbox" aria-label="Sheets">
          <button role="option" aria-selected={chosen === ''} onclick={(e) => choose(e, '')}>Quick sheet</button>
          {#each own as d (d.id)}<button role="option" aria-selected={chosen === d.id} class:picked={isPicked('sheet', d.id)} onclick={(e) => choose(e, d.id)}>{d.name}</button>{/each}
          {#each gridRows as g (g.group)}
            <button role="option" aria-selected={false} class="grid" class:picked={isPicked('sectiongrid', g.group)} onclick={(e) => chooseGrid(e, g.group)}>{gridName(g.group)}</button>
            {#each g.sheets as d (d.id)}<button role="option" aria-selected={chosen === d.id} class="sub" onclick={(e) => choose(e, d.id)}>{d.name}</button>{/each}
          {/each}
        </div>
      {/if}
    </div>
    <button onclick={newSheet} class="icon" aria-label="New sheet" title="New sheet: a sheet of your own, kept in the cave, at the paper and scale set in this bar"><FilePlus2 size={15} strokeWidth={1.6} /></button>
    <button onclick={fitView} class="icon" aria-label="Fit" title="Fit: the whole sheet in the panel again (or double-click empty paper). The wheel zooms about the pointer; drag empty paper or with the middle button to move it"><Maximize size={15} strokeWidth={1.6} /></button>
    <button onclick={addFrameHere} disabled={!chosen} class="icon" aria-label="Add viewframe" title="Add viewframe: a window onto the map at twice the detail. Click a frame to pick it (drag to move, grips to resize, scale in its tab; Shift-click adds frames); double-click inside to pan and zoom its map, Esc to come out, in the sheet's free space beside the title block"><SquarePlus size={15} strokeWidth={1.6} /></button>
    <!-- Print and PNG before the selects, so a narrow panel cuts off a select, never them -->
    <SheetGroup part="save" />
    <SheetGroup part="paper" />
  </div>
  {#if grid.picking && grid.group}
    <div class="picklist" role="group" aria-label="Stations in the grid">
      <div class="muted" title="Tick them here or click them on the map">Stations</div>
      {#each pickList as s (s.id)}
        <label title={s.sketches ? `${s.sketches} sketch${s.sketches === 1 ? '' : 'es'}` : 'No sketch yet'}><input type="checkbox" checked={s.on} onchange={() => toggleStation(grid.group, s.id)} /> {s.label}{s.sketches ? '' : ' ·'}</label>
      {/each}
    </div>
  {/if}
  <canvas bind:this={canvas} aria-label="The sheet" onpointerdown={onDown} onpointermove={onMove} onpointerup={onUp} ondblclick={onDbl} onauxclick={(e) => e.preventDefault()}></canvas>
  <div class="note">{note}</div>
</div>
<svelte:window onpointerdown={(e) => listOpen && !(e.target as Element | null)?.closest?.('.chooser') && (listOpen = false)} />

<style>
  .sheetpanel { position: relative; width: 100%; height: 100%; display: grid; place-items: center; background: var(--panel-2); overflow: hidden; }
  canvas { position: absolute; inset: 0; touch-action: none; }
  .bar { position: absolute; top: 8px; left: 8px; right: 8px; display: flex; flex-wrap: nowrap; align-items: center; gap: 6px; z-index: 2; pointer-events: none; }
  .bar > :global(*) { pointer-events: auto; }
  .bar button { font-size: var(--small, 12px); white-space: nowrap; }
  .bar .icon { display: flex; align-items: center; justify-content: center; padding: 2px 5px; }
  .picklist { position: absolute; top: 40px; left: 8px; bottom: 28px; width: 120px; overflow: auto; z-index: 2; background: var(--panel); border: 1px solid var(--line); border-radius: var(--radius); padding: 6px; font-size: var(--small, 12px); display: flex; flex-direction: column; gap: 2px; }
  .picklist .muted { color: var(--muted); font-size: var(--small, 11px); margin-bottom: 4px; }
  .picklist label { display: flex; align-items: center; gap: 4px; white-space: nowrap; }
  .chooser { position: relative; }
  .which { font-size: var(--small, 12px); max-width: 220px; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .list { position: absolute; top: calc(100% + 4px); left: 0; z-index: 3; display: flex; flex-direction: column; min-width: 200px; max-height: 60vh; overflow: auto; padding: 4px; background: var(--panel); border: 1px solid var(--line); border-radius: var(--radius); box-shadow: 0 6px 24px rgba(0, 0, 0, 0.35); }
  .list button { text-align: left; font-size: var(--small, 12px); padding: 4px 8px; border: 0; border-radius: var(--sq, 4px); background: none; color: var(--text); cursor: pointer; }
  .list button:hover { background: var(--panel-2); }
  .list button[aria-selected='true'] { font-weight: 600; }
  .list button.picked { background: var(--accent-bg); color: var(--accent); }
  .list .grid { margin-top: 4px; color: var(--muted); }
  .list .sub { padding-left: 20px; }
  .note { position: absolute; left: 12px; bottom: 8px; font-size: var(--small, 12px); color: var(--muted); pointer-events: none; }
</style>
