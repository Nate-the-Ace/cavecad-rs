<script lang="ts">
  import { liveScans } from '../lib/live-scan';
  import { liveSketch, place, take } from '../lib/place.svelte';
  import { caveMode } from '../lib/cave-mode.svelte';
  import { drawGrips } from '../lib/grips';
  import { paneGripHover } from '../lib/grip-menu.svelte';
  import { phone } from '../lib/phone.svelte';
  import { padCave } from '../lib/pad-cave.svelte';
  import { drawHalo, type HaloLine } from '../lib/halo';
  import { onMount, untrack } from 'svelte';
  import { onTheme } from '../lib/theme';
  import { Maximize } from '@lucide/svelte';
  import PanelUndo from '../components/PanelUndo.svelte';
  import { offerCommands } from '../lib/panel-commands.svelte';
  import { lens, shownDirections } from '../lib/photo-directions.svelte';
  import { drawViewDirection } from '../lib/viewport/photo-mark';
  import { GRID_OPACITY_DEFAULT, drawGrid, gridChoice } from '../lib/sketch-grid';
  import { looks, viewKindLook } from '../lib/ink';
  import { markViewUsed, registerSelectAll } from '../lib/select-all';
  import { copyGhost, copyOp, copyPress, endCopy, endPaste, pasteGhost, pasteOp, pastePlace, registerClipView, snapToSelection } from '../lib/view-clip.svelte';
  import { paintCopy } from '../lib/copy-ghost';
  import type { Drawn } from '../lib/clip';
  import { openNewText, openTextEdit } from '../lib/text-edit.svelte';
  import { openContextMenu } from '../lib/context-menu.svelte';
  import { lineItems, offerLineStack, viewItems } from '../lib/context-items';
  import { closeCycle, type Candidate } from '../lib/cycle.svelte';
  import { photos } from '../lib/photos.svelte';
  import { playingCloud, restingClouds } from '../lib/clip-clouds.svelte';
  import { guideSets } from '../lib/clip-walls.svelte';
  import { drawGuides, guideThings } from '../lib/clip-walls';
  import { cloudOpacity, profileDots } from '../lib/depth-view';
  import { cave, changed, option, setOption, selectedIds, selectIds, toggleSelected, setPick, togglePick, setShowSections, haloFade, haloOn, haloReach, toolStyle, gatherSelected, wireFilter } from '../lib/cave.svelte';
  import { scanTripShown } from '../lib/layers.svelte';
  import { defaultBandOffset, drawHandles, drawStrokes, glyphCurves, hits, leaderEnd, ornamentFor } from '../lib/section-glyph';
  import { LineEditor, endpointNear, endsOnItsStart, joinFit } from '../lib/line-editor';
import { PaneSnap } from '../lib/snap-pane';
import { snap, snapping } from '../lib/snap.svelte';
import { planFrame } from '../lib/snap-types';
  import { Touches } from '../lib/touch';
  import { PenGuard, SideButtonMenu, isEraser, widthFor } from '../lib/pen';
  import { EraserDrag, eraserRadiusPx, isEraseTool, paintEraser } from '../lib/eraser-drag';
  import { drawStationMarker, isStampKind, leaderLook, liveWords, needsWords, stampEditSpot, symbolDef, withLabelSpot } from '../lib/symbols';
  import { placeSymbol } from '../lib/symbol-placement';
  import { drawsALoop, isFillKind } from '../lib/fills';
  import { cursorsFor, presence as room, reportCursor } from '../lib/presence.svelte';
  import { drawCursor } from '../lib/presence-draw';
  import { FIT_SPACING, fitStroke, smooth } from '../lib/spline';
  import { drawing, liveStyle } from '../lib/line-style.svelte';
  import { tolerancePx } from '../lib/commands';
  import type { BandSection } from '../lib/engine';
  import { formatLength, inUnits, metresPer, niceNumber, unitName } from '../lib/units';
  import { engine, loadEngine, SCAN_LOOK_DEFAULT, type BandAxis, type ProfileScene, type RunInfo, type ScanPlacement } from '../lib/engine';
  import { drawScan } from '../lib/scan-draw';
  import { cleanScan, cleaned, have, placedOutline, scanImage, scans, scansUnder } from '../lib/scans.svelte';
  import { placedRef } from '../lib/scan-ref';
  import { drawScanOutline } from '../lib/scan-draw';
  import { CAPTURE } from '../lib/capture-build';

  let wrap: HTMLDivElement;
  let canvas: HTMLCanvasElement;
  let width = $state(0);
  let height = $state(0);
  let runs = $state<RunInfo[]>([]);
  let band = $state<ProfileScene | null>(null);
  /** Labels of the benchmark stations (drawn with a dot in their triangle). */
  let fixed = new Set<string>();
  /** Label of the picked station (ringed in the highlight colour). */
  let pickedLabel = '';
  let message = $state('');
  /** The toolbar's height: no elevation label is drawn under it. */
  let barH = $state(32);
  /** Scans placed on this band, drawn under the survey. */
  let placed: ScanPlacement[] = [];

  // View: pixels per metre (uniform, so the profile is true to scale), and where s=0, z=0 sits.
  let scale = 1;
  let ox = 0;
  let oy = 0;
  let frame = 0;
  // Drawn lines can be selected and their fit points moved, added and deleted.
  const editor = new LineEditor({
    lines: () => band?.sketches ?? [],
    toScreen: (p) => toScreen(p[0], p[1]),
    toWorld: (x, y) => toWorld(x, y),
    selected: () => (selectedIds().length === 1 ? cave.selected : ''),
    ids: () => selectedIds(),
    arrowOp: (id) => (cave.arrowOp.id === id ? cave.arrowOp.op : ''),
    arrowDone: () => (cave.arrowOp = { id: '', op: '' }),
    commitLeader: (id, pts, style) => {
      const r = engine.editLeader(id, pts, style, cave.adjusted);
      message = r === 'ok' ? '' : r;
      changed();
    },
    select: (id, additive) => (additive ? toggleSelected(id) : cave.gathering ? gatherSelected(id) : selectIds(id ? [id] : [])),
    append: () => phone.on && !cave.tool,
    commit: (id, pts, widths, straight) => {
      const r = engine.commitLine(id, pts, widths, cave.adjusted, straight);
      message = r === 'ok' ? '' : r;
      changed();
    },
    setStraight: (id, straight) => {
      const r = engine.setLineStraight(id, straight);
      message = r === 'ok' ? '' : r;
      changed();
    },
    remove: (id) => {
      engine.deleteLine(id);
      changed();
    },
    redraw: () => schedule(),
    snap: (x, y, id) => psnap.pick(x, y, id)?.p ?? null,
    paperPx: () => (scale * drawing.scale) / 1000,
    ornament: (l) => ornamentFor(l.kind ?? '', l.id ?? '', smooth(l.points, null, 10, !!l.closed, (l as { straight?: string }).straight).pts, !!l.closed, (band?.stations ?? []).map((s) => [s.s, s.z] as [number, number]), l.style).lines,
  });
  // the Handbook's clip recorder (lib/handbook-clip.ts) finds the selected line's fit points on the page with this
  if (CAPTURE)
    (window as unknown as { __profileHandles: () => [number, number][] }).__profileHandles = () => {
      const r = canvas.getBoundingClientRect();
      return editor.handles().map((p) => [r.left + p[0], r.top + p[1]]);
    };

  // Object snap, the same as on the map: markers, tooltip, guides, the one-pick menu (Shift or Ctrl right click).
  const psnap: PaneSnap = new PaneSnap({
    lines: () => (band?.sketches ?? []).map((k) => ({ id: k.id ?? '', kind: k.kind ?? '', points: k.points as number[][], closed: !!k.closed, text: k.text })),
    extra: () => [...((band?.stations ?? []).map((st, i) => ({ id: `station-${i}`, kind: 'station' as const, frame: planFrame(0), geom: { type: 'point' as const, at: [st.s, st.z, 0] as [number, number, number] }, label: st.label ?? '' }))), ...guideThings(wallSnap, planFrame(0))],
    tf: () => ({ scale, tx: ox, ty: oy }),
    size: () => ({ w: width, h: height }),
    wants: (): boolean => (!!cave.tool && !isEraseTool(cave.tool)) || (copyOp.on && copyOp.view === 'profile') || (pasteOp.on && pasteOp.view === 'profile') || editor.dragging || !!cave.arrowOp.op,
    redraw: () => schedule(),
    stamp: (kind) => isStampKind(kind),
    openMenu: (x, y) => (snap.menu = { x, y }),
  });
  // A new tool starts with a clean pick (and the eraser's circle goes when the Eraser is put down).
  $effect(() => {
    void cave.tool;
    untrack(() => {
      psnap.done();
      if (!isEraseTool(cave.tool) && !eraser.active && eraserAt) {
        eraserAt = null;
        schedule();
      }
    });
  });
  // a sketch being dragged on its scan page moves here too
  let followed = false; // it was drawn here on the last move: drawn once more when it leaves or is let go
  $effect(() => {
    const l = liveSketch();
    const here = l?.spot?.view === `profile:${cave.run}` || !!placed.some((q) => q.sketch && q.sketch === l?.sketch.id);
    if (here || followed) schedule();
    followed = here;
  });
  $effect(() => {
    void cave.selected;
    void cave.also;
    schedule();
  });
  // the selected line is fitted again at another detail
  let handledRefit = cave.refit.seq; // a panel opened later does not redo old requests
  $effect(() => {
    const r = cave.refit;
    if (r.seq === handledRefit) return;
    handledRefit = r.seq;
    untrack(() => editor.refitLine(r.id, r.detail));
  });
  // other people's pointers move
  $effect(() => {
    for (const o of Object.values(room.cursors)) void o.seen;
    void room.people.length;
    schedule();
  });

  // Cross-section sketches sit beside their stations; a drag moves one, and the drop is saved.
  const liveOffsets = new Map<string, [number, number]>();
  let dragSection: { id: string; x: number; y: number } | null = null;
  const offsetOf = (s: BandSection): [number, number] => liveOffsets.get(s.id) ?? s.placement ?? defaultBandOffset(s.sketches);
  const anchorOf = (s: BandSection): [number, number] => {
    const o = offsetOf(s);
    return toScreen(s.s + o[0], s.z + o[1]);
  };
  const sectionAt = (x: number, y: number): BandSection | null => {
    if (!cave.showSections.profile || !band) return null;
    for (const s of [...band.sections].reverse()) if (hits(s.sketches, anchorOf(s), scale, x, y)) return s;
    return null;
  };
  let live: { pts: [number, number][]; widths: number[]; pressure: boolean } | null = null;
  /** A symbol being placed: where it was pressed and where the pointer is (live shows it placed: lib/symbol-placement.ts). */
  let stampRaw: [[number, number], [number, number]] | null = null;

  const toWorld = (x: number, y: number): [number, number] => [(x - ox) / scale, (oy - y) / scale];
  const toScreen = (s: number, z: number): [number, number] => [ox + s * scale, oy - z * scale];

  let ready = false;

  function refresh() {
    if (!wrap || !ready) return;
    runs = engine.profileRuns(cave.adjusted);
    if (!runs.some((r) => r.key === cave.run)) cave.run = runs[0]?.key ?? '';
    band = cave.run ? engine.profileBand(cave.run, cave.adjusted, wireFilter()) : null;
    axes = cave.run ? engine.profileAxes(cave.run, cave.adjusted) : null;
    placed = cave.run ? engine.scanPlacements(`profile:${cave.run}`, cave.adjusted).filter((p) => scanTripShown(p.trip) && have(p.path)) : [];
    const dots = band ? engine.scene(cave.adjusted, wireFilter()).stations : [];
    fixed = new Set(dots.filter((x) => x.benchmark).map((x) => x.label));
    pickedLabel = cave.pick.kind === 'station' ? (dots.find((x) => x.id === cave.pick.id)?.label ?? '') : '';
    schedule();
  }

  // Re-read whenever a cave opens, is edited, or the run or adjustment changes.
  $effect(() => {
    void cave.version;
    void cave.adjusted;
    void cave.run;
    void cave.pick;
    void scans.paths.length; // scans appear when they are added or their folder is opened
    void scans.fetched; // a page of the cave arrived from the server
    void option('showScansProfile', true);
    void option('sketchGrid', '2');
    void option('gridOpacity', GRID_OPACITY_DEFAULT);
    void haloOn();
    void option('handInk', false); // Ink style redraws every line
    void option('layerLooks', false); // so does Layer looks
    void haloReach();
    void haloFade();
    void option('scanOpacity', 0.5);
    void cave.picks; // a picked scan is outlined
    void cleaned.ready; // a cleaned page became ready
    void cave.showSections.profile; // sketches beside stations appear and disappear with the toggle
    void cave.units; // axis labels and run lengths redraw in the new units
    // refresh() both reads and writes panel state; only the three values above may re-trigger it.
    untrack(refresh);
  });
  // Frame the band only when the run itself changes, not after every sketch.
  let framed = '';
  $effect(() => {
    const key = band ? `${band.key}:${band.stations.length}` : '';
    const w = width;
    untrack(() => {
      if (key !== framed && w > 0) {
        framed = key;
        fit();
      }
    });
  });

  $effect(() => offerCommands('profile', { fit }));

  function fit() {
    if (!band?.bounds || width === 0) return;
    const [s0, z0, s1, z1] = band.bounds;
    const w = Math.max(s1 - s0, 1);
    const h = Math.max(z1 - z0, 1);
    const pad = 48;
    scale = Math.min((width - 2 * pad) / w, (height - 2 * pad) / h);
    ox = (width - scale * (s0 + s1)) / 2;
    oy = (height + scale * (z0 + z1)) / 2;
    schedule();
  }

  // A style being dragged in the ribbon shows at once (a redraw only: nothing is read again).
  $effect(() => {
    void liveStyle.v;
    void drawing.scale; // a new drawing scale sizes dashes and fills again
    schedule();
  });

  // each band station's ground direction (by id): the photo directions are projected forward along the band
  let axes = $state<BandAxis[] | null>(null);
  const photoDirs = $derived.by(() => shownDirections((id) => axes?.find((a) => a.id === id)?.along ?? null));
  $effect(() => {
    void photoDirs;
    untrack(schedule);
  });

  // depth points of station clips placed by their cards, as outline dots (screen only; Map menu > Clip depth points)
  const clipDots = $derived.by(() => {
    void photos.playing;
    void photos.place;
    if (!option('showClipPoints', true)) return [];
    const play = playingCloud(0.15);
    return [...restingClouds(0.15), ...(play ? [play.cloud] : [])];
  });
  $effect(() => {
    void clipDots;
    untrack(schedule);
  });
  // wall guides from clips (lib/clip-walls.svelte.ts): the open station's, and those kept while the clip layer is on;
  // dashed, snapped to; derived, never stored
  const wallSets = $derived(guideSets());
  const wallGuides = $derived(wallSets.flatMap((w) => w.profile));
  const wallSnap = $derived(wallSets.flatMap((w) => (w.snap ? w.profile : [])));
  $effect(() => {
    void wallGuides;
    untrack(schedule);
  });

  function schedule() {
    if (!frame) frame = requestAnimationFrame(() => ((frame = 0), draw()));
  }

  const css = () => {
    const c = getComputedStyle(document.documentElement);
    const v = (n: string) => c.getPropertyValue(n).trim();
    return { bg: v('--panel-2'), text: v('--text'), muted: v('--muted'), accent: v('--accent'), line: v('--line'), warn: v('--warn') };
  };

  function stroke(g: CanvasRenderingContext2D, pts: [number, number][], widths: number[] | null, color: string, base = 2.6) {
    g.strokeStyle = color;
    g.lineCap = 'round';
    g.lineJoin = 'round';
    for (let i = 1; i < pts.length; i++) {
      const a = toScreen(pts[i - 1][0], pts[i - 1][1]);
      const b = toScreen(pts[i][0], pts[i][1]);
      g.lineWidth = base * (widths ? (widths[i - 1] + widths[i]) / 2 : 1);
      g.beginPath();
      g.moveTo(a[0], a[1]);
      g.lineTo(b[0], b[1]);
      g.stroke();
    }
  }

  function draw() {
    if (!canvas || width === 0) return;
    const dpr = window.devicePixelRatio || 1;
    canvas.width = Math.round(width * dpr);
    canvas.height = Math.round(height * dpr);
    const g = canvas.getContext('2d')!;
    g.setTransform(dpr, 0, 0, dpr, 0, 0);
    const c = css();
    g.fillStyle = c.bg;
    g.fillRect(0, 0, width, height);
    g.font = '11px system-ui, sans-serif';
    if (!band) {
      g.fillStyle = c.muted;
      g.textAlign = 'center';
      g.fillText('Open a cave, then pick a run.', width / 2, height / 2);
      return;
    }
    const ground = gridChoice(option('sketchGrid', '2'));
    if (ground) drawGrid(g, { scale, tx: ox, ty: oy }, width, height, c.text, ground, option('gridOpacity', GRID_OPACITY_DEFAULT), [0, engine.geoEntranceXyz(cave.adjusted)[2] ?? 0]);

    // grid: elevation lines every nice step, labelled at the left
    const per = metresPer(cave.units); // metres in one display unit
    const step = niceNumber(60 / scale / per) * per;
    g.strokeStyle = c.line;
    g.fillStyle = c.muted;
    g.lineWidth = 1;
    g.textAlign = 'left';
    const [zTop] = toWorld(0, 0).slice(1);
    const [zBottom] = toWorld(0, height).slice(1);
    for (let z = Math.ceil(zBottom / step) * step; z <= zTop; z += step) {
      const y = toScreen(0, z)[1];
      g.beginPath();
      g.moveTo(0, y);
      g.lineTo(width, y);
      g.stroke();
      if (y - 14 > 8 + barH) g.fillText(`${+inUnits(z, cave.units).toFixed(2)} ${unitName(cave.units)}`, 6, y - 3); // none under the toolbar
    }

    // the rock halo: a soft glow from the passage walls out into the rock, with rock marks fading with it
    if (haloOn()) {
      const lines: HaloLine[] = [...band.ceiling, ...band.floor].map((l) => ({ pts: l.map((p) => toScreen(p[0], p[1])) }));
      // walls drawn in this view count too, as you sketch them
      for (const k of editor.display()) {
        if (k.kind === 'wall' && k.points.length >= 2) lines.push({ pts: smooth(k.points as [number, number][], null, 8, k.closed, k.straight).pts.map((p) => toScreen(p[0], p[1])), closed: k.closed });
      }
      // where no ceiling or floor was measured the glow follows the survey line itself, so it never breaks off
      for (const l of band.legs) lines.push({ pts: [toScreen(l[0], l[1]), toScreen(l[2], l[3])] });
      const inside: [number, number][][] = [];
      const st = band.stations;
      for (let i = 1; i < st.length; i++) {
        const a = st[i - 1];
        const b = st[i];
        if (a.up == null || a.down == null || b.up == null || b.down == null) continue;
        inside.push([toScreen(a.s, a.z + a.up), toScreen(b.s, b.z + b.up), toScreen(b.s, b.z - b.down), toScreen(a.s, a.z - a.down)]);
      }
      drawHalo(g, width, height, lines, { reach: Math.min(Math.max(haloReach() * scale, 14), 400), fade: haloFade(), tint: c.accent, ink: c.muted, toWorld, toScreen, inside });
    }

    // scans placed on this band lie under everything the survey draws
    if (option('showScansProfile', true)) {
      for (const sp of liveScans(placed, `profile:${cave.run}`, liveSketch())) {
        // each scan's own look in this view (kept in the cave); a picked one is outlined
        const look = sp.look ?? SCAN_LOOK_DEFAULT;
        const img = look.clean ? cleanScan(sp.path, look.strength, c.text, schedule) : scanImage(sp.path, schedule);
        if (img) drawScan(g, img, sp, { ox, oy, scale }, look.opacity);
        if (cave.picks.some((pk) => pk.kind === 'scan' && pk.id === placedRef(sp, `profile:${cave.run}`))) {
          const outline = placedOutline(sp);
          if (outline) drawScanOutline(g, outline, { ox, oy, scale }, c.accent);
        }
      }
    }

    // the survey's lines: in the theme's look, or with the Layer looks switch on in their layers' (as the Map's 3D lines)
    const wallLook = viewKindLook('profile-wall');
    const splayLook = viewKindLook('splay');
    const legLook = viewKindLook('centerline');
    // the walls the survey's measurements give: light and dashed, a reference to trace against
    g.setLineDash([5, 4]);
    g.globalAlpha = 0.5 * (wallLook?.opacity ?? 1);
    for (const line of [...band.ceiling, ...band.floor]) stroke(g, line, null, wallLook?.color ?? c.muted, wallLook ? Math.max(0.75, wallLook.weight * 0.6) : 1.1);
    // ledges and overhangs (a side read 2.5/10): dashed in the Map's ledge colour, with a short mark at each station that read one
    g.globalAlpha = 1;
    g.setLineDash([6, 4]);
    for (const line of band.ledges ?? []) stroke(g, line, null, c.warn, 1.6);
    g.setLineDash([5, 4]);
    g.fillStyle = c.warn;
    for (const [s, z] of band.ledge_marks ?? []) {
      const [x, y] = toScreen(s, z);
      g.fillRect(x - 5, y - 1.2, 10, 2.4);
    }
    g.globalAlpha = splayLook?.opacity ?? 1;
    // near-level splays: real wall hits that say nothing about the ceiling or floor, so ticks, not line points
    g.fillStyle = splayLook?.color ?? c.muted;
    for (const [s, z] of band.flat) {
      const [x, y] = toScreen(s, z);
      g.fillRect(x - 1.5, y - 1.5, 3, 3);
    }
    g.setLineDash([]);
    g.globalAlpha = legLook?.opacity ?? 1;
    for (const l of band.legs) stroke(g, [[l[0], l[1]], [l[2], l[3]]], null, legLook?.color ?? c.text, legLook?.weight ?? 2);
    g.globalAlpha = 1;
    const look = looks();
    drawStrokes(g, editor.display(), toScreen, look, 1, new Set(selectedIds()), (band?.stations ?? []).map((s) => [s.s, s.z] as [number, number]));
    drawGrips(g, editor.grips(), c.accent, c.bg, editor.hot);
    if (pasteOp.on && pasteOp.view === 'profile' && cursorW) {
      paintCopy(g, null, toScreen(cursorW[0], cursorW[1]), pasteGhost('profile', cursorW), (tg, lines) => drawStrokes(tg, lines.map((l) => ({ ...l, points: l.points as [number, number][] })), toScreen, look, 1, '', (band?.stations ?? []).map((s) => [s.s, s.z] as [number, number])), true);
    }
    if (copyOp.on && copyOp.view === 'profile' && cursorW) {
      const ghost = copyGhost('profile', cursorW);
      paintCopy(g, copyOp.base ? toScreen(copyOp.base[0], copyOp.base[1]) : null, toScreen(cursorW[0], cursorW[1]), ghost?.lines ?? null, (tg, lines) => drawStrokes(tg, lines.map((l) => ({ ...l, points: l.points as [number, number][] })), toScreen, look, 1, '', (band?.stations ?? []).map((s) => [s.s, s.z] as [number, number])));
    }
    if (pickupAt && cave.tool && !live) {
      // the end of an open line the next stroke would carry on from
      g.strokeStyle = c.accent;
      g.lineWidth = 2;
      g.beginPath();
      g.arc(pickupAt[0], pickupAt[1], 9, 0, Math.PI * 2);
      g.stroke();
    }
    if (cave.showSections.profile) {
      for (const sec of band.sections) {
        const st = toScreen(sec.s, sec.z);
        const at = anchorOf(sec);
        const to = (u: number, v: number): [number, number] => [at[0] + u * scale, at[1] - v * scale];
        const shell = leaderEnd(st, glyphCurves(sec.sketches, to));
        // The leader ties the drawing to its station and stops at the drawing's outer shell.
        g.strokeStyle = c.muted;
        g.lineWidth = 1;
        g.setLineDash([4, 3]);
        g.beginPath();
        g.moveTo(st[0], st[1]);
        g.lineTo(shell.end[0], shell.end[1]);
        g.stroke();
        g.setLineDash([]);
        drawStrokes(g, sec.sketches, to, look, 1, '', [[0, 0]]);
        g.fillStyle = c.muted;
        g.textAlign = 'center';
        g.fillText(sec.label, shell.below[0], shell.below[1]);
        g.textAlign = 'left';
      }
    }
    if (live && live.pts.length > 1) drawStrokes(g, [{ kind: cave.tool || 'sketch', text: isStampKind(cave.tool) ? liveWords(cave.tool, option('label', '')) : undefined, points: live.pts, widths: live.pressure ? live.widths : null, closed: false }], toScreen, look);
    // the eraser: what it has swept this drag, and its circle at the pointer (also while the Eraser waits)
    if (eraser.active || eraserAt) paintEraser(g, eraser.path.map((p) => toScreen(p[0], p[1])), eraserAt, eraserRadiusPx(scale), c.accent);
    // other people's pointers in this view
    for (const o of cursorsFor('profile', cave.run)) {
      const [ox, oy] = toScreen(o.x, o.y);
      drawCursor(g, ox, oy, o.person?.name ?? '', o.person?.color ?? '#888888', o.person?.avatar ?? null);
    }

    g.fillStyle = c.text;
    g.textAlign = 'left';
    for (const st of band.stations) {
      const [x, y] = toScreen(st.s, st.z);
      if (st.label === pickedLabel) {
        g.fillStyle = c.accent;
        g.globalAlpha = 0.28;
        g.beginPath();
        g.arc(x, y, 12, 0, Math.PI * 2);
        g.fill();
        g.globalAlpha = 1;
        g.strokeStyle = c.accent;
        g.lineWidth = 3;
        g.stroke();
        g.fillStyle = c.text;
      }
      g.strokeStyle = fixed.has(st.label) ? c.accent : c.text;
      g.lineWidth = 1.3;
      drawStationMarker(g, x, y, fixed.has(st.label), 5);
      g.fillStyle = c.muted;
      g.fillText(st.label, x + 5, y - 6);
      g.fillStyle = c.text;
    }
    // the selected station's photo and clip directions: tilt, forward or back along the profile (orange, screen only)
    const rad = (d: number) => (d * Math.PI) / 180;
    for (const d of photoDirs) {
      const st = axes?.find((x) => x.id === d.station); // by id: labels can repeat
      if (!st || d.now.profile === null) continue;
      const [x, y] = toScreen(st.s, st.z);
      drawViewDirection(g, x, y, { angle: rad(d.now.profile), len: 40 * d.now.profile_len, half: rad(lens().v), wedge: d.profileSweep ? [rad(d.profileSweep[0]), rad(d.profileSweep[1])] : null, mark: null });
    }
    // depth points of station clips as outline dots (screen only)
    for (const c of clipDots) {
      const st = band?.stations.find((x) => x.label === c.label);
      if (!st) continue;
      g.fillStyle = `rgba(232, 89, 12, ${cloudOpacity(0.45, c.faint)})`; // faint: placed by the compass, or before the first card
      const d = profileDots(c.points, engine.passageBearing(c.station), st.s, st.z);
      for (let i = 0; i + 1 < d.length; i += 2) {
        const [x, y] = toScreen(d[i], d[i + 1]);
        g.fillRect(x - 1, y - 1, 2, 2);
      }
    }
    drawGuides(g, wallGuides, toScreen);
    psnap.draw(g);
  }

  // ---- input: pen and mouse draw, fingers pan, middle button pans, wheel zooms ---------------
  // Fingers: one draws (with a tool running) or pans, two pan and pinch-zoom together.
  const touches = new Touches();
  const guard = new PenGuard();
  // The Eraser tool, and a pen's eraser end (or its side button, with that setting on): a drag cuts the lines it passes over.
  const eraser = new EraserDrag();
  const sideMenu = new SideButtonMenu();
  /** Where the eraser's circle is drawn (screen pixels): at the pointer while erasing, or while the Eraser waits. */
  let eraserAt: [number, number] | null = null;
  let gesturing = false;
  let panning: { x: number; y: number } | null = null;
  let lastMiddle = 0;

  /** A stroke starts at the pointer: a snap in reach, else the raw point. False when the pick only set something up (a track point). */
  function startPoint(e: PointerEvent): boolean {
    if (!live) return false;
    const r = canvas.getBoundingClientRect();
    const x = e.clientX - r.left;
    const y = e.clientY - r.top;
    const used = psnap.land(psnap.pick(x, y)?.p ?? toWorld(x, y));
    if (!used) {
      live = null;
      schedule();
      return false;
    }
    live.pts.push(used);
    live.widths.push(live.pressure ? widthFor(e.pressure) : 1);
    return true;
  }

  function addPoint(e: PointerEvent) {
    if (!live) return;
    const rect = canvas.getBoundingClientRect();
    const p = toWorld(e.clientX - rect.left, e.clientY - rect.top);
    const last = live.pts[live.pts.length - 1];
    if (last && Math.hypot(p[0] - last[0], p[1] - last[1]) * scale < 1.5) return;
    live.pts.push(p);
    // Pressure only changes how thick the line is drawn, never where it goes.
    live.widths.push(live.pressure ? widthFor(e.pressure) : 1);
  }

  function onDown(e: PointerEvent) {
    markViewUsed('profile');
    canvas.setPointerCapture(e.pointerId);
    if (e.button === 0 && cave.tool.startsWith('brush-')) {
      // the brushes strew rock in plan: they work on the Map only
      engine.log('info', 'draw', 'The brushes work on the Map (Top view). Drag through a passage there.');
      return;
    }
    if (e.button === 0 && place.ask && band) {
      // a spot on a scan page is waiting for its station's name: the station pressed is it, and nothing else happens
      const r = canvas.getBoundingClientRect();
      const [x, y] = [e.clientX - r.left, e.clientY - r.top];
      const near = band.stations.map((st) => ({ label: st.label, at: toScreen(st.s, st.z) })).map((q) => ({ ...q, d: Math.hypot(q.at[0] - x, q.at[1] - y) })).sort((a, b) => a.d - b.d)[0];
      if (near && near.d < 14) take(near.label);
      return;
    }
    canvas.focus();
    if (e.pointerType === 'pen') {
      guard.pen(e);
      // A pen landing means anything a resting hand started was never a gesture.
      if (touches.count) {
        touches.clear();
        gesturing = false;
        live = null;
        panning = null;
        editor.cancel();
      }
      if (isEraser(e, option('penButtonErases', false))) {
        if (!isEraser(e)) sideMenu.used(); // the side button: its right click must not open the menu
        startErase(e);
        return;
      }
    }
    if (e.pointerType === 'touch' && !guard.touchDown(e)) {
      engine.log('warn', 'touch', `A touch was ignored: ${guard.lastRejected}.`);
      return; // a palm or a fist: ignore it completely
    }
    if (e.pointerType === 'touch' && touches.down(e) >= 2) {
      // A second finger: this was the start of a gesture, not a line.
      gesturing = true;
      live = null;
      panning = null;
      eraser.cancel();
      editor.cancel();
      schedule();
      return;
    }
    const middle = e.button === 1;
    if (middle) {
      e.preventDefault();
      if (e.timeStamp - lastMiddle < 350) fit();
      lastMiddle = e.timeStamp;
    }
    if (isEraseTool(cave.tool)) {
      // The Eraser never draws or selects: a press erases, and the middle button (or a finger, when fingers do not draw) pans.
      if (!middle && e.button === 0 && (e.pointerType !== 'touch' || option('finger', true)) && band) startErase(e);
      else panning = { x: e.clientX, y: e.clientY };
      return;
    }
    if (e.button === 0 && !cave.tool && pasteOp.on && pasteOp.view === 'profile') {
      // a paste waits: the press says where it goes
      const r = canvas.getBoundingClientRect();
      const x = e.clientX - r.left;
      const y = e.clientY - r.top;
      const used = psnap.land(psnap.pick(x, y)?.p ?? toWorld(x, y));
      if (used) pastePlace('profile', used);
      schedule();
      return;
    }
    if (e.button === 0 && !cave.tool && copyOp.on && copyOp.view === 'profile') {
      // the Copy command: the first press is the base point, each after drops a copy
      const r = canvas.getBoundingClientRect();
      const x = e.clientX - r.left;
      const y = e.clientY - r.top;
      const w = toWorld(x, y);
      const used = psnap.land(psnap.pick(x, y)?.p ?? (copyOp.base ? w : snapToSelection('profile', w, 10 / (scale || 1))));
      if (used) copyPress('profile', used);
      schedule();
      return;
    }
    if (e.button === 0 && !cave.tool) {
      const r = canvas.getBoundingClientRect();
      if (editor.press(e.clientX - r.left, e.clientY - r.top, e.shiftKey || e.metaKey || e.ctrlKey)) return;
    }
    if (e.button === 0) {
      const rect = canvas.getBoundingClientRect();
      const grab = sectionAt(e.clientX - rect.left, e.clientY - rect.top);
      if (grab) {
        dragSection = { id: grab.id, x: e.clientX, y: e.clientY };
        return;
      }
    }
    const draws = !!cave.tool && !middle && e.button === 0 && (e.pointerType !== 'touch' || option('finger', true)) && !!band;
    if (draws && cave.tool === 'name') {
      message = 'Passage names are drawn in the Map';
      return;
    }
    if (draws) {
      if (isStampKind(cave.tool)) {
        // A symbol: press where it goes, drag to say which way is up and how big.
        const r = canvas.getBoundingClientRect();
        const x = e.clientX - r.left;
        const y = e.clientY - r.top;
        const p = psnap.land(psnap.pick(x, y)?.p ?? toWorld(x, y));
        if (!p) {
          schedule();
          return;
        }
        stampRaw = [p, [p[0], p[1]]];
        live = { pts: [p, [p[0], p[1]]], widths: [1, 1], pressure: false };
      } else {
        live = { pts: [], widths: [], pressure: e.pointerType === 'pen' && option('pressure', true) };
        startPoint(e);
      }
    } else {
      panning = { x: e.clientX, y: e.clientY };
    }
  }

  // Where the next stroke would pick an open line up: shown while a drawing tool waits.
  let pickupAt: [number, number] | null = null;
  function showPickup(x: number, y: number) {
    const hit = cave.tool && !isStampKind(cave.tool) ? endpointNear(band?.sketches ?? [], cave.tool, (p) => toScreen(p[0], p[1]), x, y) : null;
    const next = hit ? hit.at : null;
    if ((next?.[0] ?? -1) !== (pickupAt?.[0] ?? -1) || (next?.[1] ?? -1) !== (pickupAt?.[1] ?? -1)) {
      pickupAt = next;
      schedule();
    }
  }

  /** The eraser touches down: its drag starts here (nothing is erased until it lifts). */
  function startErase(e: PointerEvent) {
    const r = canvas.getBoundingClientRect();
    eraserAt = [e.clientX - r.left, e.clientY - r.top];
    eraser.start(toWorld(eraserAt[0], eraserAt[1]), cave.tool === 'trim' && !isEraser(e)); // a pen's eraser end always erases
    schedule();
  }

  /** The eraser lifts: the drag cuts the lines this band shows, as one undoable edit. */
  function finishErase() {
    if (eraser.finish(editor.erasable(), 'profile', cave.run)) changed();
    schedule();
  }

  /** Where the pointer last was, in this view's own space (for paste and the Copy command). */
  let cursorW: [number, number] | null = null;
  function onMove(e: PointerEvent) {
    if (e.pointerType !== 'touch') {
      // tell the others where this pointer is (rate limited; nothing is sent until room presence plugs in)
      const rr = canvas.getBoundingClientRect();
      const w = toWorld(e.clientX - rr.left, e.clientY - rr.top);
      cursorW = w;
      if (copyOp.on || pasteOp.on) schedule();
      reportCursor('profile', cave.run, w[0], w[1], cave.tool);
    }
    if (e.pointerType === 'pen') guard.pen(e);
    if (e.pointerType === 'touch' && guard.ignored(e)) return;
    if (e.pointerType === 'touch') {
      const g = touches.move(e);
      if (g) {
        // Two fingers: pan with the middle of them, zoom with how far apart they are.
        const r0 = canvas.getBoundingClientRect();
        const mx = g.cx - r0.left;
        const my = g.cy - r0.top;
        ox = mx - (mx - ox) * g.scale + g.dx;
        oy = my - (my - oy) * g.scale + g.dy;
        scale *= g.scale;
        schedule();
        return;
      }
      if (gesturing) return; // one finger left after a gesture: wait until all are lifted
    }
    const r = canvas.getBoundingClientRect();
    if (eraser.active || isEraseTool(cave.tool) || isEraser(e, option('penButtonErases', false))) {
      // the circle follows the pointer; during a drag every sample the pointer gave extends the eraser's path
      eraserAt = [e.clientX - r.left, e.clientY - r.top];
      if (eraser.active) {
        const samples = e.getCoalescedEvents?.() ?? [];
        for (const ev of samples.length > 0 ? samples : [e]) eraser.move(toWorld(ev.clientX - r.left, ev.clientY - r.top));
      }
      schedule();
      if (eraser.active) return;
    } else if (eraserAt) {
      eraserAt = null;
      schedule();
    }
    if (!editor.dragging && psnap.active()) {
      psnap.pick(e.clientX - r.left, e.clientY - r.top);
      schedule(); // the markers follow the pointer
    }
    if (editor.move(e.clientX - r.left, e.clientY - r.top)) return;
    paneGripHover('profile', editor, e, r); // resting on a grip of the selected line opens its menu
    if (!live && !panning && cave.tool && !isEraseTool(cave.tool)) showPickup(e.clientX - r.left, e.clientY - r.top);
    if (dragSection) {
      const s = band?.sections.find((k) => k.id === dragSection!.id);
      if (s) {
        const o = offsetOf(s);
        liveOffsets.set(s.id, [o[0] + (e.clientX - dragSection.x) / scale, o[1] - (e.clientY - dragSection.y) / scale]);
      }
      dragSection.x = e.clientX;
      dragSection.y = e.clientY;
      schedule();
    } else if (live) {
      // Coalesced events give every sample the pen produced between frames. Some browsers return
      // none (or no such method), so fall back to the event itself.
      if (isStampKind(cave.tool)) {
        const r2 = canvas.getBoundingClientRect();
        const at = psnap.pick(e.clientX - r2.left, e.clientY - r2.top)?.p ?? toWorld(e.clientX - r2.left, e.clientY - r2.top);
        if (stampRaw) {
          stampRaw[1] = at;
          live.pts = placeSymbol(cave.tool, symbolDef(cave.tool)?.prims, stampRaw[0], at, option('symbolSize', 1.5));
        } else live.pts[1] = at;
      } else {
        const samples = e.getCoalescedEvents?.() ?? [];
        for (const ev of samples.length > 0 ? samples : [e]) addPoint(ev);
      }
      schedule();
    } else if (panning) {
      ox += e.clientX - panning.x;
      oy += e.clientY - panning.y;
      panning = { x: e.clientX, y: e.clientY };
      schedule();
    }
  }

  // A plain click on a station's triangle picks it (the ribbon then shows its station tab).
  let pressedAt: [number, number] = [0, 0];
  function pickStation(e: MouseEvent) {
    const lines = editor.takeStack();
    // a click during Copy or Paste is a point for that command: it picks nothing under it (picking would end the Copy)
    if (cave.tool || copyOp.on || pasteOp.on || !band || Math.hypot(e.clientX - pressedAt[0], e.clientY - pressedAt[1]) > ((e as unknown as PointerEvent).pointerType === 'touch' ? 10 : 4)) return;
    const r = canvas.getBoundingClientRect();
    let best: { label: string } | null = null;
    let bestD = 11;
    for (const st of band.stations) {
      const [x, y] = toScreen(st.s, st.z);
      const d = Math.hypot(x - (e.clientX - r.left), y - (e.clientY - r.top));
      if (d <= bestD) {
        bestD = d;
        best = st;
      }
    }
    const sc = best ? engine.scene(cave.adjusted, wireFilter()) : null;
    const lockedIds = new Set(sc?.locked ?? []); // a station on a locked layer or trip is drawn, never picked (as on the Map)
    const hit = best && sc ? sc.stations.find((x) => x.label === best!.label && !lockedIds.has(x.id)) : undefined;
    if (lines.length) {
      if (phone.on) return; // a tap that adds the line to the selection keeps the rest of it, and offers no list
      // a drawn line under the click wins (it is drawn over the survey); the station, if any, is offered in the stacked list
      setPick('', '');
      const station: Candidate[] = hit ? [{ key: `station:${hit.id}`, label: `Station ${hit.label}`, choose: () => ((cave.station = hit.id), setPick('station', hit.id)) }] : [];
      offerLineStack(e.clientX, e.clientY, lines, editor.display(), station);
      return;
    }
    closeCycle();
    if (hit) {
      if (phone.on) togglePick('station', hit.id);
      else setPick('station', hit.id);
      cave.station = hit.id;
    } else {
      // a placed scan lies under everything: picked when nothing else is there (Shift, or a tap on the phone, adds)
      const under = cave.run ? scansUnder(placed, `profile:${cave.run}`, toWorld(e.clientX - r.left, e.clientY - r.top)) : [];
      if (under.length) {
        if (phone.on || e.shiftKey) togglePick('scan', under[0]);
        else setPick('scan', under[0]);
      } else if (cave.pick.kind) setPick('', ''); // a click on nothing lets go
    }
  }

  function onUp(e?: PointerEvent) {
    if (e?.pointerType === 'pen') guard.pen(e);
    if (e?.pointerType === 'touch' && guard.ignored(e)) {
      guard.touchUp(e);
      return;
    }
    if (e?.pointerType === 'touch') {
      const left = touches.up(e);
      if (gesturing) {
        // A gesture never commits a stroke; it ends when every finger is up.
        if (left === 0) gesturing = false;
        panning = null;
        return;
      }
      if (e.type === 'pointercancel') {
        // The system took the touch (a palm, a system gesture): drop the stroke.
        live = null;
        panning = null;
        eraser.cancel();
        editor.cancel();
        schedule();
        return;
      }
    }
    panning = null;
    if (eraser.active) {
      // a cancelled pointer erases nothing; a lift applies the whole drag at once
      if (e?.type === 'pointercancel') eraser.cancel();
      else finishErase();
      sideMenu.lifted();
      if (e?.pointerType !== 'mouse' && !isEraseTool(cave.tool)) eraserAt = null; // a pen or finger left: no circle stays behind
      schedule();
      return;
    }
    if (e?.type === 'pointerup') {
      const r = canvas.getBoundingClientRect();
      if (editor.tap(e.clientX - r.left, e.clientY - r.top)) {
        schedule();
        return;
      }
    }
    if (editor.release()) return;
    if (dragSection) {
      const id = dragSection.id;
      dragSection = null;
      const o = liveOffsets.get(id);
      if (o) {
        const r = engine.placeSection(id, 'profile', [o[0], o[1], 0]);
        if (r !== 'ok') message = r;
        changed();
      }
      liveOffsets.clear();
      return;
    }
    if (!live) return;
    const stroked = live;
    live = null;
    // The end of the stroke snaps like its start (the points between follow the pen).
    if (e && stroked.pts.length >= 2) {
      const rr = canvas.getBoundingClientRect();
      const end = psnap.pick(e.clientX - rr.left, e.clientY - rr.top);
      if (end) stroked.pts[stroked.pts.length - 1] = end.p;
    }
    psnap.done();
    if (isStampKind(cave.tool) && stroked.pts.length === 2 && cave.run) {
      const [press, q] = stampRaw ?? (stroked.pts as [[number, number], [number, number]]);
      stampRaw = null;
      const sa = toScreen(press[0], press[1]);
      const sb = toScreen(q[0], q[1]);
      // Just a click: a symbol of the chosen size, its usual way up, attached where it was clicked.
      const tap = Math.hypot(sa[0] - sb[0], sa[1] - sb[1]) < 6;
      const [p0, p1] = placeSymbol(cave.tool, symbolDef(cave.tool)?.prims, press, tap ? null : q, option('symbolSize', 1.5));
      const a = toScreen(p0[0], p0[1]);
      if (needsWords(cave.tool) && !option('label', '').trim()) {
        // the words are typed in place, after the click and drag that set where, how big and which way
        const spot = stampEditSpot(cave.tool, [a, toScreen(p1[0], p1[1])], leaderLook('', (scale * drawing.scale) / 1000));
        const r = canvas.getBoundingClientRect();
        const tool = cave.tool;
        const where = cave.run;
        if (spot)
          openNewText(r.left + spot.x, r.top + spot.y, spot.size, (words) => {
            const made = engine.addSketch(where, tool, [p0, p1], null, false, cave.adjusted, words);
            message = made === 'ok' ? '' : made;
            changed();
            schedule();
          }, 'Type the text', spot.angle);
        schedule();
        return;
      }
      const result = engine.addSketch(cave.run, cave.tool, withLabelSpot(cave.tool, [p0, p1], option('label', '')), null, false, cave.adjusted, option('label', ''));
      message = result === 'ok' ? '' : result;
      changed();
      schedule();
      // a leader placed without words asks for them at once
      if (result === 'ok' && cave.tool === 'callout' && !option('label', '').trim()) {
        const spot = stampEditSpot('callout', [a, toScreen(p1[0], p1[1])], leaderLook('', (scale * drawing.scale) / 1000));
        const r = canvas.getBoundingClientRect();
        if (spot) openTextEdit(engine.lastAddedId(), '', r.left + spot.x, r.top + spot.y, spot.size, 'Type the note');
      }
      return;
    }
    if (stroked.pts.length >= 2 && cave.run) {
      // A freehand stroke becomes a smooth curve through a few fit points.
      // an area fill or a stone outline is always a loop, and so is a line drawn back onto its own start
      const wantClosed = option('close', false) || drawsALoop(cave.tool) || endsOnItsStart(stroked.pts.map((p) => toScreen(p[0], p[1])));
      const fit = fitStroke(stroked.pts, stroked.pressure ? stroked.widths : null, tolerancePx(option('detail', 5)) / scale, wantClosed, FIT_SPACING);
      const closed = wantClosed && fit.pts.length >= 3;
      if (isFillKind(cave.tool) && !closed) {
        message = 'A fill needs a loop: draw all the way around the area.';
        schedule();
        return;
      }
      // Starting on the end of an open line of the same kind carries that line on instead of starting a new one.
      const start = toScreen(stroked.pts[0][0], stroked.pts[0][1]);
      const pickup = endpointNear(band?.sketches ?? [], cave.tool, (p) => toScreen(p[0], p[1]), start[0], start[1]);
      let result: string;
      if (pickup) {
        const joined = joinFit(pickup.line, fit, pickup.atStart);
        result = engine.editLine(pickup.line.id, joined.pts, joined.widths, cave.adjusted);
        cave.selected = '';
      } else {
        result = engine.addSketch(cave.run, cave.tool, fit.pts, fit.widths, closed, cave.adjusted, '', toolStyle());
      }
      message = result === 'ok' ? '' : result;
      changed();
    }
    schedule();
  }

  function onWheel(e: WheelEvent) {
    e.preventDefault();
    const rect = canvas.getBoundingClientRect();
    const mx = e.clientX - rect.left;
    const my = e.clientY - rect.top;
    const f = Math.exp(-e.deltaY * 0.0015);
    ox = mx - (mx - ox) * f;
    oy = my - (my - oy) * f;
    scale *= f;
    schedule();
  }

  function doUndo() {
    if (engine.undo('profile')) changed();
  }
  function doRedo() {
    if (engine.redo('profile')) changed();
  }
  function onKey(e: KeyboardEvent) {
    if (psnap.key(e)) {
      e.preventDefault();
      return;
    }
    if (editor.key(e)) {
      e.preventDefault();
      return;
    }
    if (!(e.metaKey || e.ctrlKey) || e.key.toLowerCase() !== 'z') return;
    e.preventDefault();
    if (e.shiftKey) doRedo();
    else doUndo();
  }

  onMount(() => {
    const offClip = registerClipView('profile', {
      lines: () => (band?.sketches ?? []) as unknown as (Drawn & { id: string })[],
      target: () => cave.run,
      cursor: () => cursorW,
      centre: () => (width > 0 ? toWorld(width / 2, height / 2) : null),
    });
    const offSelectAll = registerSelectAll('profile', () => selectIds(editor.allIds()));
    const ro = new ResizeObserver(() => {
      width = wrap.clientWidth;
      height = wrap.clientHeight;
      schedule();
    });
    ro.observe(wrap);
    const offTheme = onTheme(schedule);
    loadEngine().then(() => {
      ready = true;
      refresh();
    });
    return () => {
      offSelectAll();
      offClip();
      ro.disconnect();
      offTheme();
    };
  });
</script>

<div class="profile" data-canvas bind:this={wrap}>
  <canvas
    bind:this={canvas}
    tabindex="0"
    style="width:{width}px;height:{height}px;cursor:{cave.tool ? 'crosshair' : 'grab'}"
    onpointerdowncapture={(e) => (pressedAt = [e.clientX, e.clientY])}
    onpointerdown={onDown}
    onpointermove={onMove}
    onpointerup={onUp}
    onpointercancel={onUp}
    onpointerleave={() => {
      if (eraserAt && !eraser.active) {
        eraserAt = null; // the circle goes with the pointer
        schedule();
      }
    }}
    onwheel={onWheel}
    onclick={pickStation}
    ondblclick={(e) => {
      const r = canvas.getBoundingClientRect();
      if (cave.tool) return;
      // a double click on a symbol, text or leader edits its words in place; on a curve it adds a fit point
      const w = editor.wordsAt(e.clientX - r.left, e.clientY - r.top);
      if (w) openTextEdit(w.id, w.text, r.left + w.x, r.top + w.y, w.size, w.kind === 'text' ? 'Type the text' : w.kind === 'callout' ? 'Type the note' : 'Label', w.angle);
      else editor.addPoint(e.clientX - r.left, e.clientY - r.top);
    }}
    onkeydown={onKey}
    oncontextmenu={(e) => {
      e.preventDefault();
      if (sideMenu.swallow(e)) return; // the pen's side button erased: it was not a right click
      if (psnap.rightClick(e)) return;
      if (pasteOp.on) {
        endPaste(); // a right click drops a waiting paste
        return;
      }
      if (copyOp.on) {
        endCopy(); // a right click ends the Copy command
        return;
      }
      if (cave.tool) {
        cave.tool = ''; // a right click ends the command
        return;
      }
      const r = canvas.getBoundingClientRect();
      const similar = editor.contextAt(e.clientX - r.left, e.clientY - r.top);
      if (!similar) return openContextMenu(e.clientX, e.clientY, viewItems('profile', fit));
      const w = editor.wordsAt(e.clientX - r.left, e.clientY - r.top);
      const editWords = w ? () => openTextEdit(w.id, w.text, r.left + w.x, r.top + w.y, w.size, w.kind === 'text' ? 'Type the text' : w.kind === 'callout' ? 'Type the note' : 'Label', w.angle) : null;
      openContextMenu(e.clientX, e.clientY, lineItems('profile', similar, editWords));
    }}
  ></canvas>
  <!-- in the cave the iPad has the run, undo and fit in its own bars (PadCave) -->
  <div class="bar strip corner" class:gone={padCave.on} class:pocket={phone.on} bind:clientHeight={barH}>
    <select bind:value={cave.run} aria-label="Run">
      {#each runs as r}<option value={r.key}>{phone.on ? `Run ${r.key}` : `${r.key} · ${r.stations} stations · ${formatLength(r.length, cave.units)}${r.tie ? ` · from ${r.tie}` : ''}`}</option>{/each}
    </select>
    {#if phone.on && !caveMode.on}
      <!-- the phone has no ribbon: the Profile tab's Show switches stay here (not in cave mode: only what drawing needs) -->
      <label class="show" title="Show the cross sections drawn at stations, next to their stations (drag one to place it)"><input type="checkbox" checked={cave.showSections.profile} onchange={(e) => (setShowSections('profile', e.currentTarget.checked), schedule())} /> Sections</label>
      <!-- this Profile's own scans switch: the Map and the Cross Section keep theirs -->
      <label class="show" title="Show the scanned profile pages aligned under this Profile (only here; the Map and the Cross Section have their own)"><input type="checkbox" checked={option('showScansProfile', true)} onchange={(e) => setOption('showScansProfile', e.currentTarget.checked)} /> Scans</label>
    {/if}
    <PanelUndo scope="profile" label="in the profile" />
    <button title="Fit band (or double middle-click)" onclick={fit}><Maximize size={15} /></button>
  </div>
  {#if band?.note || message || (band && (band.omitted > 0 || band.unplaced > 0))}
    <div class="note">
      {#if message}{message}{:else if band?.note}{band.note}{:else if band && band.unplaced > 0}{band.unplaced} sketch{band.unplaced === 1 ? '' : 'es'} hang on stations that are not on this band.{:else if band}{band.omitted} station{band.omitted === 1 ? '' : 's'} on side branches are not on this band.{/if}
    </div>
  {/if}
</div>

<style>
  .profile { position: relative; height: 100%; overflow: hidden; background: var(--panel-2); }
  canvas { position: absolute; inset: 0; display: block; touch-action: none; outline: none; }
  .bar { position: absolute; top: 8px; left: 8px; right: 8px; display: flex; flex-wrap: wrap; gap: 6px; align-items: center; padding: 6px 8px; background: var(--panel); border: 1px solid var(--line); border-radius: var(--radius); font-size: var(--small, 12px); width: fit-content; max-width: calc(100% - 16px); }
  select, button { font: inherit; padding: 3px 8px; border: 1px solid var(--line); border-radius: var(--sq, 6px); background: var(--panel); color: var(--text); cursor: pointer; display: inline-grid; place-items: center; }
  select { max-width: 260px; }
  .show { display: flex; gap: 4px; align-items: center; color: var(--muted); }
  button:disabled { opacity: 0.4; cursor: default; }
  .bar.gone { display: none; }
  /* the phone in the cave: the run alone, in the corner */
  .bar.pocket { top: 0; left: 0; right: auto; padding: 0; border-width: 0 1px 1px 0; }
  .bar.pocket > :global(:not(select)) { display: none; }
  .bar.pocket select { min-height: 48px; padding: 0 12px; border: 0; font-size: 18px; }
  .note { position: absolute; left: 8px; bottom: 8px; padding: 4px 8px; font-size: var(--small, 12px); color: var(--muted); background: var(--panel); border: 1px solid var(--line); border-radius: var(--radius); }
</style>
