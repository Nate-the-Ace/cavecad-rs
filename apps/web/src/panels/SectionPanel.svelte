<script lang="ts">
  import { drawGrips } from '../lib/grips';
  import { paneGripHover } from '../lib/grip-menu.svelte';
  import { phone } from '../lib/phone.svelte';
  import { CAPTURE } from '../lib/capture-build';
  // Cross Section: the passage cut across at a station, drawn from the walls measured there (the
  // same ring the 3D tube is built from), with a pen or mouse to sketch the real shape on top.
  // Sections live at stations: pick one here (or click a station on the map). Sketches belong to
  // their station and follow it when the survey is adjusted.
  import { drawHalo, type HaloLine } from '../lib/halo';
  import { onMount, untrack } from 'svelte';
  import { lens, shownDirections } from '../lib/photo-directions.svelte';
  import { drawViewDirection } from '../lib/viewport/photo-mark';
  import { onTheme } from '../lib/theme';
  import { Maximize, ChevronLeft, ChevronRight } from '@lucide/svelte';
  import PanelUndo from '../components/PanelUndo.svelte';
  import { GRID_OPACITY_DEFAULT, drawGrid, gridChoice } from '../lib/sketch-grid';
  import { looks } from '../lib/ink';
  import { drawHandles, drawStrokes, ornamentFor } from '../lib/section-glyph';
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
  import { markViewUsed, registerSelectAll } from '../lib/select-all';
  import { copyGhost, copyOp, copyPress, endCopy, endPaste, pasteGhost, pasteOp, pastePlace, registerClipView, snapToSelection } from '../lib/view-clip.svelte';
  import { paintCopy } from '../lib/copy-ghost';
  import type { Drawn } from '../lib/clip';
  import { openNewText, openTextEdit } from '../lib/text-edit.svelte';
  import { openContextMenu } from '../lib/context-menu.svelte';
  import { lineItems, offerLineStack, viewItems } from '../lib/context-items';
  import { photos } from '../lib/photos.svelte';
  import { playingCloud, restingClouds } from '../lib/clip-clouds.svelte';
  import { guideSets } from '../lib/clip-walls.svelte';
  import { drawGuides, guideThings } from '../lib/clip-walls';
  import { cloudOpacity, sectionDots } from '../lib/depth-view';
  import { cave, changed, option, setOption, selectedIds, selectIds, toggleSelected, setPick, togglePick, filter, wireFilter, haloFade, haloReach, toolStyle, gatherSelected } from '../lib/cave.svelte';
  import { drawScan } from '../lib/scan-draw';
  import { cleanScan, cleaned, givePoint, have, placedOutline, scanImage, scans, scansUnder, waitingForPoint } from '../lib/scans.svelte';
  import { piecePath, scanRefId } from '../lib/scan-ref';
  import { drawScanOutline } from '../lib/scan-draw';
  import { engine, loadEngine, SCAN_LOOK_DEFAULT, type ScanPlacement, type SectionStation, type StationSection } from '../lib/engine';
  import { metresPer, niceNumber, unitName } from '../lib/units';
  import { captureShots, sectionCut } from '../lib/capture-shots.svelte';
  import { LIDAR_SECTION_COLOR, cssColor, tagSpot } from '../lib/capture-pure';

  let wrap: HTMLDivElement;
  let canvas: HTMLCanvasElement;
  let width = $state(0);
  let height = $state(0);
  let ready = $state(false);
  let stations = $state.raw<SectionStation[]>([]);
  let section = $state.raw<StationSection | null>(null);
  let message = $state('');
  let barH = $state(50);

  // View: pixels per metre, and where the station (the origin) sits on the canvas.
  let scale = 20;
  let ox = 0;
  let oy = 0;
  let frame = 0;
  let framed = '';
  let live: { pts: [number, number][]; widths: number[]; pressure: boolean } | null = null;
  /** A symbol being placed: where it was pressed and where the pointer is (live shows it placed: lib/symbol-placement.ts). */
  let stampRaw: [[number, number], [number, number]] | null = null;

  // Drawn lines can be selected and their fit points moved, added and deleted.
  /** Where the last press began (a click that moved further is a drag, not a click). */
  let clickFrom: [number, number] = [0, 0];
  const editor = new LineEditor({
    lines: () => section?.sketches ?? [],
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
    ornament: (l) => ornamentFor(l.kind ?? '', l.id ?? '', smooth(l.points, null, 10, !!l.closed, (l as { straight?: string }).straight).pts, !!l.closed, [[0, 0]] as [number, number][]).lines,
    hidden: (kind) => !!kind && filter.hiddenTypes.includes(kind),
  });

  // Object snap, the same as on the map: markers, tooltip, guides, the one-pick menu (Shift or Ctrl right click).
  const psnap: PaneSnap = new PaneSnap({
    lines: () => (section?.sketches ?? []).map((k) => ({ id: k.id ?? '', kind: k.kind ?? '', points: k.points as number[][], closed: !!k.closed, text: k.text })),
    extra: () => [...(section ? [{ id: 'station', kind: 'station' as const, frame: planFrame(0), geom: { type: 'point' as const, at: [0, 0, 0] as [number, number, number] }, label: section.label }, ...section.measured.map((p, i) => ({ id: `measured-${i}`, kind: 'node' as const, frame: planFrame(0), geom: { type: 'point' as const, at: [p[0], p[1], 0] as [number, number, number] }, label: '' }))] : []), ...guideThings(wallSnap, planFrame(0))],
    tf: () => ({ scale, tx: ox, ty: oy }),
    size: () => ({ w: width, h: height }),
    wants: (): boolean => (!!cave.tool && !isEraseTool(cave.tool)) || (copyOp.on && copyOp.view === 'section') || (pasteOp.on && pasteOp.view === 'section') || editor.dragging || !!cave.arrowOp.op,
    redraw: () => schedule(),
    stamp: (kind) => isStampKind(kind),
    hidden: (kind) => !!kind && filter.hiddenTypes.includes(kind),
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

  const index = $derived(stations.findIndex((s) => s.id === cave.station));
  const toWorld = (x: number, y: number): [number, number] => [(x - ox) / scale, (oy - y) / scale];
  const toScreen = (u: number, v: number): [number, number] => [ox + u * scale, oy - v * scale];
  // the Handbook's clip recorder (lib/handbook-clip.ts) finds the measured wall points (LRUD) on the page with this
  if (CAPTURE)
    (window as unknown as { __sectionWalls: () => [number, number][] }).__sectionWalls = () => {
      const r = canvas.getBoundingClientRect();
      return (section?.measured ?? []).map((p) => {
        const [x, y] = toScreen(p[0], p[1]);
        return [r.left + x, r.top + y];
      });
    };

  /** Scans placed on this section, drawn under the sketch. */
  let placed: ScanPlacement[] = [];

  /** The station shown is a fixed one of the survey (its triangle gets a dot). */
  let fixedHere = false;

  function refresh() {
    if (!ready) return;
    stations = engine.sectionStations(cave.adjusted, true, wireFilter());
    if (!stations.some((s) => s.id === cave.station)) cave.station = (stations.find((s) => s.outlined) ?? stations[0])?.id ?? '';
    section = cave.station ? engine.sectionAt(cave.adjusted, cave.station, true, wireFilter()) : null;
    placed = cave.station ? engine.scanPlacements(`section:${cave.station}`, cave.adjusted).filter((p) => !filter.hiddenTrips.includes(p.trip) && have(p.path)) : [];
    fixedHere = !!cave.station && engine.scene(cave.adjusted).stations.some((x) => x.id === cave.station && x.benchmark);
    frameOnce();
    loadLidar();
    schedule();
  }

  // Re-read whenever the cave changes, a station is picked, or the adjustment or trip filter does.
  $effect(() => {
    void cave.version;
    void cave.adjusted;
    void cave.station;
    void filter.hiddenTrips.length;
    void scans.paths.length; // scans appear when they are added or their folder is opened
    void scans.fetched; // a page of the cave arrived from the server
    void option('showScansSection', true);
    void option('sketchGrid', '2');
    void option('gridOpacity', GRID_OPACITY_DEFAULT);
    void option('halo', true);
    void option('handInk', false); // Ink style redraws every line
    void haloReach();
    void haloFade();
    void option('scanOpacity', 0.5);
    void cave.picks; // a picked scan is outlined
    void cleaned.ready; // a cleaned page became ready
    void ready;
    untrack(refresh);
  });

  $effect(() => {
    void cave.units;
    void barH;
    void width;
    void height;
    untrack(frameOnce);
    schedule();
  });

  // The LiDAR cross section from CaveCAD Capture on this phone: every room within 3 m of the station, cut in the very
  // plane this panel draws in (the section's own right and up), [across, up] metres from the station.
  let lidar: [number, number][][] = [];
  let lidarSeq = 0;
  function loadLidar() {
    const seq = ++lidarSeq;
    const s = section;
    if (!s || !captureShots.linked || !option('captureSection', true)) {
      lidar = [];
      schedule();
      return;
    }
    sectionCut(s.id, s.label, s.right, s.up)
      .then((cut) => {
        if (seq !== lidarSeq) return;
        lidar = cut?.lines ?? [];
        schedule();
      })
      .catch((e) => engine.log('warn', 'capture', `LiDAR section at ${s.label} not cut: ${String(e)}`));
  }
  // (refresh() cuts it again whenever the section itself is read again)
  $effect(() => {
    void captureShots.rows;
    void captureShots.linked;
    void option('captureSection', true);
    untrack(loadLidar);
  });

  /** Frames the section whenever a different station is shown (not after every stroke). */
  function frameOnce() {
    if (section && framed !== section.id && width > 0) {
      framed = section.id;
      fit();
    }
  }

  function fit() {
    const s = section;
    if (!s || width === 0) return;
    const all = [...s.outline, ...s.measured, ...s.sketches.flatMap((k) => k.points)];
    const reach = Math.max(1, ...all.flatMap((p) => [Math.abs(p[0]), Math.abs(p[1])])) * 1.12;
    const top = barH + 16;
    const room = [width / 2 - 20, (height - top - 48) / 2];
    scale = Math.max(2, Math.min(room[0], room[1]) / reach);
    ox = width / 2;
    oy = top + (height - top - 48) / 2;
    schedule();
  }

  // A style being dragged in the ribbon shows at once (a redraw only: nothing is read again).
  $effect(() => {
    void liveStyle.style;
    void liveStyle.id;
    void drawing.scale; // a new drawing scale sizes dashes and fills again
    schedule();
  });

  const photoDirs = $derived.by(() => shownDirections());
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
  const wallGuides = $derived(wallSets.flatMap((w) => w.section));
  const wallSnap = $derived(wallSets.flatMap((w) => (w.snap ? w.section : [])));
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
    return { text: v('--text'), muted: v('--muted'), line: v('--line'), accent: v('--accent'), accentBg: v('--accent-bg'), panel: v('--panel') };
  };

  function draw() {
    if (!canvas || width === 0) return;
    const dpr = window.devicePixelRatio || 1;
    canvas.width = Math.round(width * dpr);
    canvas.height = Math.round(height * dpr);
    const g = canvas.getContext('2d')!;
    g.setTransform(dpr, 0, 0, dpr, 0, 0);
    g.clearRect(0, 0, width, height);
    const c = css();
    const s = section;
    if (!s) return;
    const ground = gridChoice(option('sketchGrid', '2'));
    if (ground) drawGrid(g, { scale, tx: ox, ty: oy }, width, height, c.text, ground, option('gridOpacity', GRID_OPACITY_DEFAULT));

    // the rock halo: a soft glow from the measured walls out into the rock, with rock marks fading with it
    if (option('halo', true)) {
      // the glow follows the walls as drawn (as you sketch); with none drawn yet, the measured outline
      const drawn: HaloLine[] = editor
        .display()
        .filter((k) => k.kind === 'wall' && k.points.length >= 2)
        .map((k) => ({ pts: smooth(k.points as [number, number][], null, 8, k.closed, k.straight).pts.map((p) => toScreen(p[0], p[1])), closed: k.closed }));
      const lines = drawn.length ? drawn : s.outline.length >= 3 ? [{ pts: s.outline.map((p) => toScreen(p[0], p[1])), closed: true }] : [];
      if (lines.length) drawHalo(g, width, height, lines, { reach: Math.min(Math.max(haloReach() * 0.3 * scale, 14), 300), fade: haloFade(), tint: c.accent, ink: c.muted, toWorld, toScreen });
    }

    // scans placed on this section lie under everything drawn here
    if (option('showScansSection', true)) {
      for (const sp of placed) {
        // each scan's own look in this view (kept in the cave); a picked one is outlined
        const look = sp.look ?? SCAN_LOOK_DEFAULT;
        const img = look.clean ? cleanScan(sp.path, look.strength, c.text, schedule) : scanImage(sp.path, schedule);
        if (img) drawScan(g, img, sp, { ox, oy, scale }, look.opacity);
        if (cave.picks.some((pk) => pk.kind === 'scan' && pk.id === scanRefId({ trip: sp.trip, view: `section:${cave.station}`, path: piecePath(sp.path, sp.piece) }))) {
          const outline = placedOutline(sp);
          if (outline) drawScanOutline(g, outline, { ox, oy, scale }, c.accent);
        }
      }
    }

    // the station: its survey point triangle, where the section is cut
    const [cx, cy] = toScreen(0, 0);
    g.strokeStyle = c.text;
    g.lineWidth = 1.6;
    drawStationMarker(g, cx, cy, fixedHere, 9);
    // the photo and clip directions at this station: across the passage, ⊙ toward you or ⊗ away (orange, screen only)
    const rad = (d: number) => (d * Math.PI) / 180;
    for (const d of photoDirs) {
      if (d.station !== cave.station || !d.now.section) continue;
      const [sx, sy] = d.now.section;
      const mark = d.now.along !== null && Math.abs(d.now.along) > 0.5 ? (d.now.along > 0 ? 'away' : 'toward') : null;
      drawViewDirection(g, cx, cy, { angle: Math.atan2(sy, sx), len: 40 * Math.hypot(sx, sy), half: rad(lens().h), wedge: d.sectionSweep ? [rad(d.sectionSweep[0]), rad(d.sectionSweep[1])] : null, mark });
    }

    // depth points of the clips at this station, a 1 m slice across the passage, as outline dots (screen only)
    for (const c of clipDots) {
      if (c.station !== cave.station) continue;
      g.fillStyle = `rgba(232, 89, 12, ${cloudOpacity(0.45, c.faint)})`; // faint: placed by the compass, or before the first card
      const d = sectionDots(c.points, engine.passageBearing(c.station));
      for (let i = 0; i + 1 < d.length; i += 2) {
        const [x, y] = toScreen(d[i], d[i + 1]);
        g.fillRect(x - 1, y - 1, 2, 2);
      }
    }

    // the measured outline: a guide to trace against, never the passage itself
    if (s.outline.length >= 3) {
      g.beginPath();
      s.outline.forEach((p, i) => {
        const [x, y] = toScreen(p[0], p[1]);
        if (i === 0) g.moveTo(x, y);
        else g.lineTo(x, y);
      });
      g.closePath();
      g.fillStyle = c.accentBg;
      g.globalAlpha = 0.4;
      g.fill();
      g.globalAlpha = 1;
      // light and dashed: only a reference to trace against
      g.setLineDash([6, 4]);
      g.strokeStyle = c.muted;
      g.globalAlpha = 0.5;
      g.lineWidth = 1.2;
      g.lineJoin = 'round';
      g.stroke();
      g.globalAlpha = 1;
      g.setLineDash([]);
    }
    // the LiDAR section: solid magenta (rooms merge here, so one colour), with a small tag
    if (lidar.length) {
      const col = cssColor(LIDAR_SECTION_COLOR);
      g.strokeStyle = col;
      g.lineWidth = 2.4;
      g.lineJoin = 'round';
      g.lineCap = 'round';
      for (const l of lidar) {
        g.beginPath();
        l.forEach((p, i) => {
          const [x, y] = toScreen(p[0], p[1]);
          if (i === 0) g.moveTo(x, y);
          else g.lineTo(x, y);
        });
        g.stroke();
      }
      const tag = tagSpot(lidar);
      if (tag) {
        const [x, y] = toScreen(tag[0], tag[1]);
        g.fillStyle = col;
        g.font = '600 10px system-ui, sans-serif';
        g.fillText('LiDAR', x + 4, y - 4);
      }
    }
    g.fillStyle = c.muted;
    for (const p of s.measured) {
      const [x, y] = toScreen(p[0], p[1]);
      g.beginPath();
      g.arc(x, y, 3.2, 0, Math.PI * 2);
      g.fill();
    }

    // what has been sketched
    const look = looks();
    drawStrokes(g, editor.display(), toScreen, look, 1, new Set(selectedIds()), [[0, 0]]);
    drawGrips(g, editor.grips(), c.accent, c.panel, editor.hot);
    if (pasteOp.on && pasteOp.view === 'section' && cursorW) {
      paintCopy(g, null, toScreen(cursorW[0], cursorW[1]), pasteGhost('section', cursorW), (tg, lines) => drawStrokes(tg, lines.map((l) => ({ ...l, points: l.points as [number, number][] })), toScreen, look, 1, '', [[0, 0]]), true);
    }
    if (copyOp.on && copyOp.view === 'section' && cursorW) {
      const ghost = copyGhost('section', cursorW);
      paintCopy(g, copyOp.base ? toScreen(copyOp.base[0], copyOp.base[1]) : null, toScreen(cursorW[0], cursorW[1]), ghost?.lines ?? null, (tg, lines) => drawStrokes(tg, lines.map((l) => ({ ...l, points: l.points as [number, number][] })), toScreen, look, 1, '', [[0, 0]]));
    }
    if (pickupAt && cave.tool && !live) {
      // the end of an open line the next stroke would carry on from
      g.strokeStyle = c.accent;
      g.lineWidth = 2;
      g.beginPath();
      g.arc(pickupAt[0], pickupAt[1], 9, 0, Math.PI * 2);
      g.stroke();
    }
    if (live && live.pts.length > 1) drawStrokes(g, [{ kind: cave.tool || 'sketch', text: isStampKind(cave.tool) ? liveWords(cave.tool, option('label', '')) : undefined, points: live.pts, widths: live.pressure ? live.widths : null, closed: false }], toScreen, look);
    // the eraser: what it has swept this drag, and its circle at the pointer (also while the Eraser waits)
    if (eraser.active || eraserAt) paintEraser(g, eraser.path.map((p) => toScreen(p[0], p[1])), eraserAt, eraserRadiusPx(scale), c.accent);
    // other people's pointers in this view
    for (const o of cursorsFor('section', cave.station)) {
      const [ox, oy] = toScreen(o.x, o.y);
      drawCursor(g, ox, oy, o.person?.name ?? '', o.person?.color ?? '#888888', o.person?.avatar ?? null);
    }

    // up arrow and what it means
    g.fillStyle = c.muted;
    g.strokeStyle = c.muted;
    g.font = '11px system-ui, sans-serif';
    g.lineWidth = 1.5;
    const ay = height - 56;
    g.beginPath();
    g.moveTo(width - 28, ay);
    g.lineTo(width - 28, ay - 26);
    g.moveTo(width - 33, ay - 20);
    g.lineTo(width - 28, ay - 26);
    g.lineTo(width - 23, ay - 20);
    g.stroke();
    g.textAlign = 'right';
    g.fillText(s.up_means === 'north' ? 'north' : 'up', width - 38, ay - 10);

    // scale bar in the chosen units
    const per = metresPer(cave.units);
    const len = niceNumber(100 / scale / per);
    g.strokeStyle = c.text;
    g.fillStyle = c.text;
    g.lineWidth = 2;
    g.textAlign = 'left';
    g.beginPath();
    g.moveTo(16, height - 44);
    g.lineTo(16 + len * per * scale, height - 44);
    g.stroke();
    g.fillText(`${len} ${unitName(cave.units)}`, 16, height - 50);
    drawGuides(g, wallGuides, toScreen);
    psnap.draw(g);
  }

  // ---- input: pen and mouse draw, fingers and middle button pan, wheel zooms -------------------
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
    markViewUsed('section');
    canvas.setPointerCapture(e.pointerId);
    if (e.button === 0 && cave.tool.startsWith('brush-')) {
      // the brushes strew rock in plan: they work on the Map only
      engine.log('info', 'draw', 'The brushes work on the Map (Top view). Drag through a passage there.');
      return;
    }
    canvas.focus();
    if (e.button === 0 && cave.station && waitingForPoint(`section:${cave.station}`)) {
      // Aligning a scan: this place is what the spot picked on the scan is.
      const r = canvas.getBoundingClientRect();
      const w = toWorld(e.clientX - r.left, e.clientY - r.top);
      givePoint(w[0], w[1]);
      return;
    }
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
      if (!middle && e.button === 0 && (e.pointerType !== 'touch' || option('finger', true)) && section) startErase(e);
      else panning = { x: e.clientX, y: e.clientY };
      return;
    }
    if (e.button === 0 && !cave.tool && pasteOp.on && pasteOp.view === 'section') {
      // a paste waits: the press says where it goes
      const r = canvas.getBoundingClientRect();
      const x = e.clientX - r.left;
      const y = e.clientY - r.top;
      const used = psnap.land(psnap.pick(x, y)?.p ?? toWorld(x, y));
      if (used) pastePlace('section', used);
      schedule();
      return;
    }
    if (e.button === 0 && !cave.tool && copyOp.on && copyOp.view === 'section') {
      // the Copy command: the first press is the base point, each after drops a copy
      const r = canvas.getBoundingClientRect();
      const x = e.clientX - r.left;
      const y = e.clientY - r.top;
      const w = toWorld(x, y);
      const used = psnap.land(psnap.pick(x, y)?.p ?? (copyOp.base ? w : snapToSelection('section', w, 10 / (scale || 1))));
      if (used) copyPress('section', used);
      schedule();
      return;
    }
    if (e.button === 0 && !cave.tool) {
      const r = canvas.getBoundingClientRect();
      if (editor.press(e.clientX - r.left, e.clientY - r.top, e.shiftKey || e.metaKey || e.ctrlKey)) return;
    }
    const draws = !!cave.tool && !middle && e.button === 0 && (e.pointerType !== 'touch' || option('finger', true)) && !!section;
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
    const hit = cave.tool && !isStampKind(cave.tool) ? endpointNear(section?.sketches ?? [], cave.tool, (p) => toScreen(p[0], p[1]), x, y) : null;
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

  /** The eraser lifts: the drag cuts the lines drawn at this station, as one undoable edit. */
  function finishErase() {
    if (eraser.finish(editor.erasable(), 'section', cave.station)) changed();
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
      reportCursor('section', cave.station, w[0], w[1], cave.tool);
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
    paneGripHover('section', editor, e, r); // resting on a grip of the selected line opens its menu
    if (!live && !panning && cave.tool && !isEraseTool(cave.tool)) showPickup(e.clientX - r.left, e.clientY - r.top);
    if (live) {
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
    if (isStampKind(cave.tool) && stroked.pts.length === 2 && cave.station) {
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
        const where = cave.station;
        if (spot)
          openNewText(r.left + spot.x, r.top + spot.y, spot.size, (words) => {
            const made = engine.addSectionSketch(where, tool, [p0, p1], null, false, cave.adjusted, words);
            message = made === 'ok' ? '' : made;
            changed();
            schedule();
          }, 'Type the text', spot.angle);
        schedule();
        return;
      }
      const result = engine.addSectionSketch(cave.station, cave.tool, withLabelSpot(cave.tool, [p0, p1], option('label', '')), null, false, cave.adjusted, option('label', ''));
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
    if (stroked.pts.length >= 2 && cave.station) {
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
      const pickup = endpointNear(section?.sketches ?? [], cave.tool, (p) => toScreen(p[0], p[1]), start[0], start[1]);
      let result: string;
      if (pickup) {
        const joined = joinFit(pickup.line, fit, pickup.atStart);
        result = engine.editLine(pickup.line.id, joined.pts, joined.widths, cave.adjusted);
        cave.selected = '';
      } else {
        result = engine.addSectionSketch(cave.station, cave.tool, fit.pts, fit.widths, closed, cave.adjusted, '', toolStyle());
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
    if (engine.undo('section')) changed();
  }
  function doRedo() {
    if (engine.redo('section')) changed();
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

  function step(by: number) {
    const next = stations[index + by];
    if (next) cave.station = next.id;
  }

  const caption = $derived.by(() => {
    const s = section;
    if (!s) return '';
    if (s.note) return s.note;
    const n = s.measured.length;
    const base = `${n} measured wall point${n === 1 ? '' : 's'} at ${s.label}${s.inferred ? ', inferred from neighbouring stations (no measurements here)' : ''}. The dashed outline is a guide to trace against.`;
    return base;
  });

  onMount(() => {
    const offClip = registerClipView('section', {
      lines: () => (section?.sketches ?? []) as unknown as (Drawn & { id: string })[],
      target: () => cave.station,
      cursor: () => cursorW,
      centre: () => (width > 0 ? toWorld(width / 2, height / 2) : null),
    });
    const offSelectAll = registerSelectAll('section', () => selectIds(editor.allIds()));
    const ro = new ResizeObserver(() => {
      width = wrap.clientWidth;
      height = wrap.clientHeight;
      schedule();
    });
    ro.observe(wrap);
    const offTheme = onTheme(schedule);
    loadEngine().then(() => (ready = true));
    return () => {
      offSelectAll();
      offClip();
      ro.disconnect();
      offTheme();
      cancelAnimationFrame(frame);
    };
  });
</script>

<div class="section" bind:this={wrap}>
  <canvas
    bind:this={canvas}
    tabindex="0"
    style="width:{width}px;height:{height}px;cursor:{cave.tool ? 'crosshair' : 'grab'}"
    onpointerdowncapture={(e) => (clickFrom = [e.clientX, e.clientY])}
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
    onclick={(e) => {
      // a click (not a drag) on stacked lines lists them (selection cycling); the topmost is already selected
      const lines = editor.takeStack();
      // a click during Copy or Paste is a point for that command: it picks nothing under it (picking would end the Copy)
      if (cave.tool || copyOp.on || pasteOp.on || Math.hypot(e.clientX - clickFrom[0], e.clientY - clickFrom[1]) > 4) return;
      if (lines.length) return offerLineStack(e.clientX, e.clientY, lines, editor.display());
      // a placed scan lies under everything: picked when no line is there (Shift, or a tap on the phone, adds)
      const r = canvas.getBoundingClientRect();
      const under = cave.station ? scansUnder(placed, `section:${cave.station}`, toWorld(e.clientX - r.left, e.clientY - r.top)) : [];
      if (under.length) {
        if (phone.on || e.shiftKey) togglePick('scan', under[0]);
        else setPick('scan', under[0]);
      } else if (cave.pick.kind === 'scan') setPick('', ''); // a click on nothing lets go of a picked scan
    }}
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
      if (!similar) return openContextMenu(e.clientX, e.clientY, viewItems('section', fit));
      const w = editor.wordsAt(e.clientX - r.left, e.clientY - r.top);
      const editWords = w ? () => openTextEdit(w.id, w.text, r.left + w.x, r.top + w.y, w.size, w.kind === 'text' ? 'Type the text' : w.kind === 'callout' ? 'Type the note' : 'Label', w.angle) : null;
      openContextMenu(e.clientX, e.clientY, lineItems('section', similar, editWords));
    }}
  ></canvas>
  <div class="bar" bind:clientHeight={barH}>
    <button title="Previous station" disabled={index <= 0} onclick={() => step(-1)}><ChevronLeft size={15} /></button>
    <select bind:value={cave.station} aria-label="Station">
      {#each stations as s}<option value={s.id}>{s.label}{s.outlined ? '' : ' (no walls)'}{s.sketches ? ` · ${s.sketches} sketch${s.sketches === 1 ? '' : 'es'}` : ''}</option>{/each}
    </select>
    <button title="Next station" disabled={index < 0 || index >= stations.length - 1} onclick={() => step(1)}><ChevronRight size={15} /></button>
    {#if captureShots.linked}<label class="show" title="The LiDAR rooms within 3 m of this station, cut in this section's plane (solid magenta)"><input type="checkbox" checked={option('captureSection', true)} onchange={(e) => setOption('captureSection', e.currentTarget.checked)} /> LiDAR section</label>{/if}
    <!-- this Cross Section's own scans switch: the Map and the Profile keep theirs -->
    <label class="show" title="Show the scanned section pages aligned under this Cross Section (only here; the Map and the Profile have their own)"><input type="checkbox" checked={option('showScansSection', true)} onchange={(e) => setOption('showScansSection', e.currentTarget.checked)} /> Scans</label>
    <PanelUndo scope="section" label="in this cross section" />
    <button title="Fit (or double middle-click)" onclick={fit}><Maximize size={15} /></button>
  </div>
  {#if ready && !stations.length}
    <div class="empty">Open a cave with surveyed legs to cut cross sections at its stations.</div>
  {:else if message}
    <div class="note warn" role="status">{message}</div>
  {:else if caption}
    <div class="note" class:warn={!!section?.note} role="status">{caption}</div>
  {/if}
</div>

<style>
  .section { position: relative; height: 100%; overflow: hidden; background: var(--panel-2); }
  canvas { position: absolute; inset: 0; display: block; touch-action: none; outline: none; }
  .bar { position: absolute; top: 8px; left: 8px; right: 8px; display: flex; gap: 6px; align-items: center; flex-wrap: wrap; padding: 6px 8px; background: var(--panel); border: 1px solid var(--line); border-radius: var(--radius); font-size: 12px; width: fit-content; max-width: calc(100% - 16px); }
  select, button { font: inherit; padding: 3px 8px; border: 1px solid var(--line); border-radius: 6px; background: var(--panel); color: var(--text); cursor: pointer; display: inline-grid; place-items: center; }
  select { max-width: 200px; }
  .show { display: flex; gap: 4px; align-items: center; color: var(--muted); }
  button:disabled { opacity: 0.4; cursor: default; }
  .note { position: absolute; left: 8px; right: 8px; bottom: 8px; padding: 6px 10px; font-size: 12px; color: var(--muted); background: var(--panel); border: 1px solid var(--line); border-radius: var(--radius); }
  .note.warn { color: var(--text); border-color: var(--warn); }
  .empty { position: absolute; inset: 0; display: grid; place-items: center; padding: 16px; text-align: center; color: var(--muted); font-size: 13px; }
  .show { display: flex; gap: 4px; align-items: center; color: var(--muted); font-size: 12px; white-space: nowrap; }
</style>
