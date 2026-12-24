// Draws a laid-out sheet on a canvas: the paper, the furniture the engine made, and the map (the
// passage walls, the survey legs and everything drawn on the map) at the sheet's scale. The same
// function draws the screen preview and the exported picture, so what you see is what you print. In black (the
// default) everything is one ink on white paper; in colour the sheet is the cave's Map Style: its paper, each kind in
// its colour and each line in its own look, with the furniture in an ink that reads on that paper.

import type { Pt, Scene, SheetPlan, ProfileSketch3d, RenderedSheet, PlacedFrame, SheetShape, StationSection, LegendEntry, ProfileScene } from './engine';
import { drawStrokes, setSheetInk } from './section-glyph';
import { drawStamp } from './symbols';
import { layerOf, paperColor, paperInk, type Look, type LookFn } from './ink';
import { frameShows, surveyDrops, type NoPlot } from './frame-layers';
import { weightPx } from './item-look';
import { frameTransform, mapTransform } from './sheet-geom';
import { drawKeyRamp, type KeyRampInfo } from './sheet-key';
import { drawPaperBacking, drawPaperTexture, drawPassage, type PassageArt } from './sheet-passage-draw';
import { frameKind, insetOutline, legendSlots, mainFrame, marginBoxPx, profileRun, styledColour } from './sheet-layout';

// the transforms live in sheet-geom.ts so the Sheet panel's picking (sheet-hit.ts) uses exactly these
export { frameTransform, mapTransform };

const FT_PER_M = 1 / 0.3048;

/** What a sheet draws beyond the map and the engine's furniture: the legend's entries (`sheetLegend`) and, for profile
 *  frames, a run's extended profile (`profileBand`). */
export interface SheetExtras {
  legend?: LegendEntry[];
  profile?: (run: string) => ProfileScene | null;
  /** Drawing to print (print, PDF, a saved picture): things that do not plot (`noplot`) are left out. The preview draws them. */
  printing?: boolean;
  noplot?: NoPlot;
  /** The survey walls in plan and the passage built without some trips (they have no id of their own): what a frame
   *  whose trip overrides, or a print whose Plot off, leaves trips out draws (`surveyWithout`). */
  without?: (trips: string[]) => { walls: Pt[][]; art: PassageArt | null };
  /** A run's profile band built without some trips (`profileWithout`): a profile frame's ceiling and floor then. */
  profileWithout?: (run: string, trips: string[]) => ProfileScene | null;
}

/** How the furniture is drawn: the paper and ink, colour or B&W, the key's ramp, the legend's entries and the looks. */
interface FurnitureInk {
  back: string;
  ink: string;
  colour: boolean;
  key: KeyRampInfo | null;
  legend: LegendEntry[];
  look: LookFn;
  /** Lays the sheet's paper texture over a furniture backing (canvas pixels), lined up with the rest of the paper. */
  paper?: (area: [number, number, number, number]) => void;
}

/** Sets the canvas to stroke survey linework in a sheet look: its colour, paper weight, opacity and pattern. */
function strokeIn(g: CanvasRenderingContext2D, l: Look): void {
  g.strokeStyle = l.color;
  g.globalAlpha = l.alpha;
  g.lineWidth = l.weight;
  g.setLineDash(l.dash);
}

/** The Map Style kind a survey leg is drawn as. */
const legKind = (style: string): string => (style === 'closure' ? 'closure' : style === 'tie' ? 'tie' : 'centerline');

/** The layer a survey leg is judged and drawn by: a plain leg's Centreline, a closure or tie leg its role's layer
 *  (Closures, Ties), as cave-scene judges it (`shot_shown`); its trip goes by its shot. */
const legLayer = (style: string): string | undefined => layerOf(legKind(style));

/** The survey walls and passage art a frame draws: built again without `drops` when it leaves trips out. */
function wallsFor(scene: Scene | null, art: PassageArt | null, drops: string[], extras: SheetExtras): { walls: Pt[][]; art: PassageArt | null } {
  if (!drops.length || !extras.without) return { walls: scene?.walls ?? [], art };
  const w = extras.without(drops);
  return { walls: w.walls, art: art ? w.art : null };
}

/** Puts the canvas back to plain strokes in `ink` after survey linework. */
function strokeDone(g: CanvasRenderingContext2D, ink: string): void {
  g.globalAlpha = 1;
  g.setLineDash([]);
  g.strokeStyle = ink;
}

/** What the key explains on this sheet (null with no passage look). */
function keyInfo(art: PassageArt | null | undefined, colour: boolean): KeyRampInfo | null {
  if (!art) return null;
  return { mode: art.look.fillMode, range: art.passage?.z_range ?? [0, 0], units: art.units, bw: !colour };
}

/** True when the cave, at the sheet's scale, is bigger than the box the map may use. */
export function overflows(plan: SheetPlan, bounds: [number, number, number, number, number, number] | null): boolean {
  if (!bounds) return false;
  const k = FT_PER_M / plan.feet_per_inch;
  return (bounds[3] - bounds[0]) * k > plan.map[2] - plan.map[0] + 1e-6 || (bounds[4] - bounds[1]) * k > plan.map[3] - plan.map[1] + 1e-6;
}

/** Paints the sheet at `px` pixels per inch of paper onto a canvas already sized to the paper. */
export function drawSheet(g: CanvasRenderingContext2D, plan: SheetPlan, scene: Scene | null, lines: ProfileSketch3d[], px: number, look: LookFn, colour = false, art: PassageArt | null = null, extras: SheetExtras = {}): void {
  const H = plan.h * px;
  const P = (p: [number, number]): [number, number] => [p[0] * px, H - p[1] * px];
  setSheetInk(art?.look.ink); // hand ink on sheets comes from the cave's Map Style, not the device's View > Ink style
  g.save();
  const back = colour ? paperColor() : '#ffffff';
  const ink = colour ? paperInk() : '#111111';
  g.fillStyle = back;
  g.fillRect(0, 0, plan.w * px, H);
  // the paper texture over the whole sheet inside its margins (and again over the furniture's backings)
  const margins = marginBoxPx(plan.w, plan.h, px);
  if (art) drawPaperTexture(g, art.look, art.seed, colour, px / 25.4, margins, margins);
  g.strokeStyle = ink;
  g.fillStyle = ink;
  g.lineCap = 'round';
  g.lineJoin = 'round';
  // the map, clipped to its box
  const to = mapTransform(plan, scene?.bounds ?? null);
  const toPx = (x: number, y: number) => P(to(x, y));
  g.save();
  g.beginPath();
  g.rect(plan.map[0] * px, H - plan.map[3] * px, (plan.map[2] - plan.map[0]) * px, (plan.map[3] - plan.map[1]) * px);
  g.clip();
  const printLook = colour ? look : (kind: string, style?: string, pxPerM?: number, own?: string, layer?: string): Look => ({ ...look(kind, style, pxPerM, own, layer), color: ink });
  const shows = frameShows(null, extras.printing, extras.noplot); // the quick sheet has no frame: only Plot, when printing
  const wallsShow = shows(layerOf('passage-wall'));
  const survey = wallsFor(scene, art, surveyDrops(null, extras.printing, extras.noplot), extras);
  // the passage: fills, overlaps and the walls split over and under (sheet-passage-draw.ts)
  const mapArea: [number, number, number, number] = [plan.map[0] * px, H - plan.map[3] * px, (plan.map[2] - plan.map[0]) * px, (plan.map[3] - plan.map[1]) * px];
  const drewWalls = survey.art ? drawPassage(g, survey.art, toPx, { back, colour, pxPerMm: px / 25.4, wall: wallsShow ? printLook('wall') : null, area: mapArea, paper: margins }) : false;
  if (scene) {
    // the survey's own linework in its Map Style kinds (black on white in black-and-white printing)
    if (!drewWalls && wallsShow) {
      strokeIn(g, printLook('wall')); // on a printed map the survey's walls are the cave's walls
      for (const wall of survey.walls) {
        g.beginPath();
        wall.forEach((p, i) => {
          const [x, y] = toPx(p[0], p[1]);
          if (i === 0) g.moveTo(x, y);
          else g.lineTo(x, y);
        });
        g.stroke();
      }
    }
    for (const l of scene.legs) {
      if (!shows(legLayer(l.style), l.shot)) continue;
      strokeIn(g, printLook(legKind(l.style)));
      const [a, b] = [toPx(l.from[0], l.from[1]), toPx(l.to[0], l.to[1])];
      g.beginPath();
      g.moveTo(a[0], a[1]);
      g.lineTo(b[0], b[1]);
      g.stroke();
    }
    strokeDone(g, ink);
  }
  drawStrokes(
    g,
    lines.filter((l) => shows(layerOf(l.kind, l.layer), l.id)).map((l) => ({ id: l.id, kind: l.kind, points: l.points.map((p) => [p[0], p[1]] as [number, number]), widths: l.widths, closed: l.closed, text: l.text, style: l.style, look: l.look, layer: l.layer })),
    toPx,
    printLook,
    1, // the look's weight is already its paper size in these pixels (looks({ pxPerMm }, true)): no sheet scale on top
    '',
    (scene?.stations ?? []).map((s) => [s.at[0], s.at[1]] as [number, number]),
    back, // the masks behind symbols and words are the paper's colour
  );
  g.restore();
  // the furniture
  g.strokeStyle = ink; // the furniture in the sheet's ink
  g.fillStyle = ink;
  drawShapes(g, plan.shapes, P, px, { back, ink, colour, key: keyInfo(art, colour), legend: extras.legend ?? [], look: printLook, paper: backingPaper(g, art, colour, px, margins) });
  g.restore();
}

/**
 * Draws a stored sheet: white paper, the live map seen through each of its viewframes (clipped to the frame,
 * at the frame's own scale and turn, with Ink style, fills and everything drawn on the map), then the
 * furniture. `px` is pixels per inch of paper. `chosen` outlines one frame (the one being worked on).
 */
export function drawStoredSheet(g: CanvasRenderingContext2D, sheet: RenderedSheet, scene: Scene | null, lines: ProfileSketch3d[], px: number, look: LookFn, chosen = '', colour = false, section: (station: string) => StationSection | null = () => null, art: PassageArt | null = null, extras: SheetExtras = {}): void {
  const H = sheet.h * px;
  const P = (p: [number, number]): [number, number] => [p[0] * px, H - p[1] * px];
  setSheetInk(art?.look.ink); // hand ink on sheets comes from the cave's Map Style, not the device's View > Ink style
  g.save();
  const back = colour ? paperColor() : '#ffffff';
  const ink = colour ? paperInk() : '#111111';
  g.fillStyle = back;
  g.fillRect(0, 0, sheet.w * px, H);
  // the paper texture over the whole sheet inside its margins (and again over each frame's and furniture's backing)
  const margins = marginBoxPx(sheet.w, sheet.h, px);
  if (art) drawPaperTexture(g, art.look, art.seed, colour, px / 25.4, margins, margins);
  g.strokeStyle = ink;
  g.fillStyle = ink;
  g.lineCap = 'round';
  g.lineJoin = 'round';
  const inInk = (l: LookFn): LookFn => (colour ? l : (kind: string, style?: string, pxPerM?: number, own?: string, layer?: string): Look => ({ ...l(kind, style, pxPerM, own, layer), color: ink }));
  const printLook = inInk(look);
  const main = mainFrame(sheet.frames);
  for (const f of sheet.frames) {
    // through this frame: its VP looks over the layers' (the thing's own look still wins), and what it shows
    const frameLook = inInk(look.inFrame?.(f) ?? look);
    const shows = frameShows(f, extras.printing, extras.noplot);
    const to = frameTransform(f);
    const toPx = (x: number, y: number) => P(to(x, y));
    // paper behind the frame, so a frame laid over another (a detail over the main map) shows only its own map; the
    // paper's texture goes on again over it, lined up with the rest of the sheet
    const backing: [number, number, number, number] = [f.rect[0] * px, H - f.rect[3] * px, (f.rect[2] - f.rect[0]) * px, (f.rect[3] - f.rect[1]) * px];
    g.save();
    g.fillStyle = back;
    g.fillRect(...backing);
    g.restore();
    if (art) drawPaperTexture(g, art.look, art.seed, colour, px / 25.4, backing, margins);
    g.save();
    g.beginPath();
    if (f.clip.length >= 3) f.clip.forEach((q, i) => (i === 0 ? g.moveTo(...P(q)) : g.lineTo(...P(q))));
    else g.rect(f.rect[0] * px, H - f.rect[3] * px, (f.rect[2] - f.rect[0]) * px, (f.rect[3] - f.rect[1]) * px);
    g.closePath();
    g.clip();
    const hidden = new Set(f.hidden);
    if (f.shows.startsWith('section:')) {
      const sec = section(f.shows.slice('section:'.length));
      if (sec) {
        drawStrokes(
          g,
          sec.sketches.filter((k) => shows(layerOf(k.kind, k.layer), k.id)).map((k) => ({ id: k.id, kind: k.kind, points: k.points, widths: k.widths, closed: k.closed, text: k.text, style: k.style, look: k.look, layer: k.layer })),
          toPx,
          frameLook,
          1, // the look's weight is already its paper size in these pixels (looks({ pxPerMm }, true)): no sheet scale on top
          '',
          [],
          back, // the masks behind symbols and words are the paper's colour
        );
        if (!hidden.has('lrud') && shows(layerOf('lrud'))) {
          strokeIn(g, frameLook('lrud')); // the measured LRUD ends
          g.setLineDash([]); // (a ring too small to carry a pattern)
          for (const m of sec.measured) {
            const [x, y] = toPx(m[0], m[1]);
            g.beginPath();
            g.arc(x, y, 0.025 * px, 0, Math.PI * 2);
            g.stroke();
          }
        }
        if (!hidden.has('mark') && shows(layerOf('station'))) {
          const [x, y] = toPx(0, 0);
          const s = 0.05 * px;
          const st = frameLook('station'); // the station the section is cut at: its colour and opacity, a fine stroke
          strokeIn(g, st);
          g.lineWidth = weightPx(Math.min(st.mm, 0.25), st.sheetPxPerMm ?? 0);
          g.setLineDash([]);
          g.beginPath();
          g.moveTo(x - s, y);
          g.lineTo(x + s, y);
          g.moveTo(x, y - s);
          g.lineTo(x, y + s);
          g.stroke();
        }
        strokeDone(g, ink);
      }
      g.restore();
      if (f.id === chosen) {
        g.lineWidth = Math.max(1, px / 90);
        g.strokeStyle = '#188cff';
        g.strokeRect(f.rect[0] * px, H - f.rect[3] * px, (f.rect[2] - f.rect[0]) * px, (f.rect[3] - f.rect[1]) * px);
        g.strokeStyle = ink;
      }
      continue;
    }
    const kind = frameKind(f.shows);
    if (kind === 'profile') {
      const run = profileRun(f.shows);
      const band = extras.profile?.(run) ?? null;
      const drops = surveyDrops(f, extras.printing, extras.noplot, true);
      const walls = drops.length && extras.profileWithout ? extras.profileWithout(run, drops) : band;
      drawProfileFrame(g, band, walls, toPx, frameLook, shows, back, ink);
    } else if (kind === 'inset') {
      const survey = wallsFor(scene, null, surveyDrops(f, extras.printing, extras.noplot), extras);
      drawInsetFrame(g, scene, survey.walls, toPx, frameLook, shows, px, main && main !== f && frameKind(main.shows) === 'plan' ? insetOutline(main, f).map(P) : null, ink);
    } else if (kind === 'plan') {
      // the passage: fills, overlaps and the walls split over and under (sheet-passage-draw.ts)
      const frameArea: [number, number, number, number] = [f.rect[0] * px, H - f.rect[3] * px, (f.rect[2] - f.rect[0]) * px, (f.rect[3] - f.rect[1]) * px];
      const wallsShow = shows(layerOf('passage-wall'));
      const survey = wallsFor(scene, art, surveyDrops(f, extras.printing, extras.noplot), extras);
      const drewWalls = survey.art ? drawPassage(g, survey.art, toPx, { back, colour, pxPerMm: px / 25.4, wall: wallsShow ? frameLook('wall') : null, area: frameArea, paper: margins }) : false;
      if (scene) {
        if (!drewWalls && wallsShow) {
          strokeIn(g, frameLook('wall')); // on a printed map the survey's walls are the cave's walls
          for (const wall of survey.walls) {
            g.beginPath();
            wall.forEach((p, i) => (i === 0 ? g.moveTo(...toPx(p[0], p[1])) : g.lineTo(...toPx(p[0], p[1]))));
            g.stroke();
          }
        }
        for (const l of scene.legs) {
          if (!shows(legLayer(l.style), l.shot)) continue;
          strokeIn(g, frameLook(legKind(l.style)));
          g.beginPath();
          g.moveTo(...toPx(l.from[0], l.from[1]));
          g.lineTo(...toPx(l.to[0], l.to[1]));
          g.stroke();
        }
        strokeDone(g, ink);
      }
      drawStrokes(
        g,
        lines.filter((l) => shows(layerOf(l.kind, l.layer), l.id)).map((l) => ({ id: l.id, kind: l.kind, points: l.points.map((p) => [p[0], p[1]] as [number, number]), widths: l.widths, closed: l.closed, text: l.text, style: l.style, look: l.look, layer: l.layer })),
        toPx,
        frameLook,
        1, // the look's weight is already its paper size in these pixels (looks({ pxPerMm }, true)): no sheet scale on top
        '',
        (scene?.stations ?? []).map((s) => [s.at[0], s.at[1]] as [number, number]),
        back, // the masks behind symbols and words are the paper's colour
      );
    }
    g.restore();
    // the frame's own border (its label is one of the sheet's shapes, placed by the engine)
    g.lineWidth = Math.max(1, px / 90);
    g.strokeStyle = f.id === chosen ? '#188cff' : ink;
    g.strokeRect(f.rect[0] * px, H - f.rect[3] * px, (f.rect[2] - f.rect[0]) * px, (f.rect[3] - f.rect[1]) * px);
    g.strokeStyle = ink;
  }
  g.strokeStyle = ink; // the furniture in the sheet's ink
  g.fillStyle = ink;
  drawShapes(g, sheet.shapes, P, px, { back, ink, colour, key: keyInfo(art, colour), legend: extras.legend ?? [], look: printLook, paper: backingPaper(g, art, colour, px, margins) });
  g.restore();
}

/** Draws a polyline through canvas points. */
function polyline(g: CanvasRenderingContext2D, pts: [number, number][]): void {
  if (pts.length < 2) return;
  g.beginPath();
  pts.forEach((p, i) => (i === 0 ? g.moveTo(p[0], p[1]) : g.lineTo(p[0], p[1])));
  g.stroke();
}

/** A profile band as the engine gives it, with each leg's shot and kind (`centerline` or `tie`). */
type BandWithShots = ProfileScene & { leg_shots?: string[]; leg_kinds?: string[] };

/** A profile frame (already clipped): the run's extended profile from its band — profile walls (from `walls`: the band
 *  built without the trips the frame or a print leaves out), survey legs (each judged by its kind's layer and its
 *  shot) and the profile sketches — in the sheet's looks, `[along, up]` metres through the frame. */
function drawProfileFrame(g: CanvasRenderingContext2D, band: BandWithShots | null, walls: ProfileScene | null, toPx: (x: number, y: number) => [number, number], look: LookFn, shows: (layer?: string, id?: string) => boolean, back: string, ink: string): void {
  if (!band) return;
  if (walls && shows(layerOf('profile-wall'))) {
    strokeIn(g, look('wall'));
    for (const run of [...walls.ceiling, ...walls.floor]) polyline(g, run.map((q) => toPx(q[0], q[1])));
  }
  band.legs.forEach((l, i) => {
    const kind = band.leg_kinds?.[i] === 'tie' ? 'tie' : 'centerline';
    if (!shows(layerOf(kind), band.leg_shots?.[i])) return;
    strokeIn(g, look(kind));
    polyline(g, [toPx(l[0], l[1]), toPx(l[2], l[3])]);
  });
  strokeDone(g, ink);
  drawStrokes(
    g,
    band.sketches.filter((k) => shows(layerOf(k.kind, k.layer), k.id)).map((k) => ({ id: k.id, kind: k.kind, points: k.points, widths: k.widths, closed: k.closed, text: k.text, style: k.style, look: k.look, layer: k.layer })),
    toPx,
    look,
    1, // the look's weight is already its paper size in these pixels
    '',
    band.stations.map((st) => [st.s, st.z] as [number, number]),
    back,
  );
}

/** An inset frame (already clipped): the whole cave thin — its walls (`walls`: without the trips the frame or a print
 *  leaves out) and survey legs, through the frame's VP Show, trip overrides and Plot — and the main frame's extent
 *  (`outline`, canvas points) dashed in the survey line's ink. */
function drawInsetFrame(g: CanvasRenderingContext2D, scene: Scene | null, walls: Pt[][], toPx: (x: number, y: number) => [number, number], look: LookFn, shows: (layer?: string, id?: string) => boolean, px: number, outline: [number, number][] | null, ink: string): void {
  const mm = px / 25.4;
  if (scene) {
    g.setLineDash([]);
    if (shows(layerOf('passage-wall'))) {
      const wall = look('wall');
      g.strokeStyle = wall.color;
      g.globalAlpha = wall.alpha;
      g.lineWidth = Math.max(0.5, 0.18 * mm);
      for (const w of walls) polyline(g, w.map((p) => toPx(p[0], p[1])));
    }
    g.lineWidth = Math.max(0.5, 0.13 * mm);
    for (const l of scene.legs) {
      if (!shows(legLayer(l.style), l.shot)) continue;
      const leg = look(legKind(l.style));
      g.strokeStyle = leg.color;
      g.globalAlpha = leg.alpha;
      polyline(g, [toPx(l.from[0], l.from[1]), toPx(l.to[0], l.to[1])]);
    }
  }
  if (outline) {
    g.globalAlpha = 1;
    g.strokeStyle = look('centerline').color;
    g.lineWidth = Math.max(1, 0.3 * mm);
    g.setLineDash([1.5 * mm, 1 * mm]);
    polyline(g, [...outline, outline[0]]);
  }
  strokeDone(g, ink);
}

/** The legend: its caption along the top and up to 12 entries in its columns, each a short sample in its layer's sheet
 *  look (colour, weight, pattern: one entry per layer, so a layer of your own shows its own look), or the family's sample
 *  symbol, beside its words. */
function drawLegend(g: CanvasRenderingContext2D, s: Extract<SheetShape, { t: 'legend' }>, P: (p: [number, number]) => [number, number], px: number, f: FurnitureInk): void {
  g.save();
  g.fillStyle = f.ink;
  g.textBaseline = 'alphabetic';
  g.font = `${0.12 * px}px system-ui, sans-serif`;
  const [cx, cy] = P([s.rect[0] + 0.12, s.rect[3] - 0.2]);
  g.fillText(s.caption, cx, cy);
  for (const [i, slot] of legendSlots(s.rect, s.cols, s.rows, f.legend.length).entries()) {
    const e = f.legend[i];
    const [a, y] = P([slot.x + 0.12, slot.y]);
    const [b] = P([slot.x + 0.5, slot.y]);
    g.save();
    if (e.kind.startsWith('symfam-') && e.sample) {
      const l = f.look(e.sample, undefined, undefined, undefined, e.layer);
      g.strokeStyle = l.color;
      g.fillStyle = l.color;
      g.globalAlpha = l.alpha;
      g.lineWidth = Math.max(1, l.weight * 0.7);
      const m = (a + b) / 2;
      drawStamp(g, e.sample, [m, y], [m, y - 0.09 * px]);
    } else {
      strokeIn(g, f.look(e.kind, undefined, undefined, undefined, e.layer));
      polyline(g, [[a, y], [b, y]]);
    }
    g.restore();
    const [tx, ty] = P([slot.x + 0.6, slot.y - 0.04]);
    g.font = `${0.11 * px}px system-ui, sans-serif`;
    g.fillText(e.label, tx, ty, Math.max(1, (slot.w - 0.66) * px));
  }
  g.restore();
}

/** Lays the paper texture (never rock) over a furniture backing, lined up with the sheet's; undefined with no art. */
function backingPaper(g: CanvasRenderingContext2D, art: PassageArt | null, colour: boolean, px: number, margins: [number, number, number, number]): FurnitureInk['paper'] {
  if (!art) return undefined;
  return (area) => drawPaperBacking(g, art.look, art.seed, colour, px / 25.4, area, margins);
}

/** The sheet's furniture (title block, scale bar, key, north arrow, match lines), in inches. */
function drawShapes(g: CanvasRenderingContext2D, shapes: SheetShape[], P: (p: [number, number]) => [number, number], px: number, f: FurnitureInk) {
  const { back, key } = f;
  g.lineWidth = Math.max(1, px / 100);
  for (const s of shapes) {
    if (s.t === 'line' || s.t === 'dash') {
      g.setLineDash(s.t === 'dash' ? [px * 0.08, px * 0.06] : []);
      g.beginPath();
      g.moveTo(...P(s.a));
      g.lineTo(...P(s.b));
      g.stroke();
      g.setLineDash([]);
    } else if (s.t === 'rect' || s.t === 'back') {
      const [a, b] = [P(s.a), P(s.b)];
      if (s.t === 'back') {
        g.save();
        g.fillStyle = back;
        g.fillRect(a[0], b[1], b[0] - a[0], a[1] - b[1]);
        g.restore();
        // the same paper as the rest of the sheet, not a flat patch of its colour
        f.paper?.([a[0], b[1], b[0] - a[0], a[1] - b[1]]);
      } else g.strokeRect(a[0], b[1], b[0] - a[0], a[1] - b[1]);
    } else if (s.t === 'fill') {
      g.beginPath();
      s.pts.forEach((q, i) => (i === 0 ? g.moveTo(...P(q)) : g.lineTo(...P(q))));
      g.closePath();
      g.fill();
    } else if (s.t === 'keyramp') {
      const [a, b] = [P([s.rect[0], s.rect[1]]), P([s.rect[2], s.rect[3]])];
      drawKeyRamp(g, [a[0], b[1], b[0], a[1]], s.caption, key);
    } else if (s.t === 'legend') {
      drawLegend(g, s, P, px, f);
    } else if (s.t === 'styled') {
      // a word of the page look: serif and/or in the paper's colour (a banner's name on its dark strip)
      const [x, y] = P(s.at);
      g.save();
      g.font = `${s.h * px}px ${s.serif ? 'Georgia, "Times New Roman", serif' : 'system-ui, sans-serif'}`;
      g.textBaseline = 'alphabetic';
      g.fillStyle = styledColour(s.paper, f.colour, back, f.ink);
      g.fillText(s.s, x, y);
      g.restore();
    } else {
      const [x, y] = P(s.at);
      g.font = `${s.h * px}px system-ui, sans-serif`;
      g.textBaseline = 'alphabetic';
      if (s.t === 'turned') {
        g.save();
        g.translate(x, y);
        g.rotate((-s.deg * Math.PI) / 180);
        g.fillText(s.s, 0, 0);
        g.restore();
      } else g.fillText(s.s, x, y);
    }
  }
}
