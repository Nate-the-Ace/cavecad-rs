// Draws a laid-out sheet on a canvas: the paper, the furniture the engine made, and the map (the
// passage walls, the survey legs and everything drawn on the map) at the sheet's scale. The same
// function draws the screen preview and the exported picture, so what you see is what you print. In black (the
// default) everything is one ink on white paper; in colour the sheet is the cave's Map Style: its paper, each kind in
// its colour and each line in its own look, with the furniture in an ink that reads on that paper.

import type { Scene, SheetPlan, ProfileSketch3d, RenderedSheet, PlacedFrame, SheetShape, StationSection } from './engine';
import { drawStrokes } from './section-glyph';
import { paperColor, paperInk, type Look, type LookFn } from './ink';
import { weightPx } from './item-look';
import { frameTransform, mapTransform } from './sheet-geom';
import { drawKeyRamp, type KeyRampInfo } from './sheet-key';
import { drawPassage, type PassageArt } from './sheet-passage-draw';

// the transforms live in sheet-geom.ts so the Sheet panel's picking (sheet-hit.ts) uses exactly these
export { frameTransform, mapTransform };

const FT_PER_M = 1 / 0.3048;

/** Sets the canvas to stroke survey linework in a sheet look: its colour, paper weight, opacity and pattern. */
function strokeIn(g: CanvasRenderingContext2D, l: Look): void {
  g.strokeStyle = l.color;
  g.globalAlpha = l.alpha;
  g.lineWidth = l.weight;
  g.setLineDash(l.dash);
}

/** The Map Style kind a survey leg is drawn as. */
const legKind = (style: string): string => (style === 'closure' ? 'closure' : style === 'tie' ? 'tie' : 'centerline');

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
export function drawSheet(g: CanvasRenderingContext2D, plan: SheetPlan, scene: Scene | null, lines: ProfileSketch3d[], px: number, look: LookFn, colour = false, art: PassageArt | null = null): void {
  const H = plan.h * px;
  const P = (p: [number, number]): [number, number] => [p[0] * px, H - p[1] * px];
  g.save();
  const back = colour ? paperColor() : '#ffffff';
  const ink = colour ? paperInk() : '#111111';
  g.fillStyle = back;
  g.fillRect(0, 0, plan.w * px, H);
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
  const printLook = colour ? look : (kind: string, style?: string, pxPerM?: number, own?: string): Look => ({ ...look(kind, style, pxPerM, own), color: ink });
  // the passage: texture, fills, overlaps and the walls split over and under (sheet-passage-draw.ts)
  const mapArea: [number, number, number, number] = [plan.map[0] * px, H - plan.map[3] * px, (plan.map[2] - plan.map[0]) * px, (plan.map[3] - plan.map[1]) * px];
  const drewWalls = art ? drawPassage(g, art, toPx, { back, colour, pxPerMm: px / 25.4, wall: printLook('wall'), area: mapArea }) : false;
  if (scene) {
    // the survey's own linework in its Map Style kinds (black on white in black-and-white printing)
    if (!drewWalls) {
      strokeIn(g, printLook('wall')); // on a printed map the survey's walls are the cave's walls
      for (const wall of scene.walls) {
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
    lines.map((l) => ({ id: l.id, kind: l.kind, points: l.points.map((p) => [p[0], p[1]] as [number, number]), widths: l.widths, closed: l.closed, text: l.text, style: l.style, look: l.look })),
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
  drawShapes(g, plan.shapes, P, px, back, keyInfo(art, colour));
  g.restore();
}

/**
 * Draws a stored sheet: white paper, the live map seen through each of its viewframes (clipped to the frame,
 * at the frame's own scale and turn, with Ink style, fills and everything drawn on the map), then the
 * furniture. `px` is pixels per inch of paper. `chosen` outlines one frame (the one being worked on).
 */
export function drawStoredSheet(g: CanvasRenderingContext2D, sheet: RenderedSheet, scene: Scene | null, lines: ProfileSketch3d[], px: number, look: LookFn, chosen = '', colour = false, section: (station: string) => StationSection | null = () => null, art: PassageArt | null = null): void {
  const H = sheet.h * px;
  const P = (p: [number, number]): [number, number] => [p[0] * px, H - p[1] * px];
  g.save();
  const back = colour ? paperColor() : '#ffffff';
  const ink = colour ? paperInk() : '#111111';
  g.fillStyle = back;
  g.fillRect(0, 0, sheet.w * px, H);
  g.strokeStyle = ink;
  g.fillStyle = ink;
  g.lineCap = 'round';
  g.lineJoin = 'round';
  const printLook = colour ? look : (kind: string, style?: string, pxPerM?: number, own?: string): Look => ({ ...look(kind, style, pxPerM, own), color: ink });
  for (const f of sheet.frames) {
    const to = frameTransform(f);
    const toPx = (x: number, y: number) => P(to(x, y));
    // paper behind the frame, so a frame laid over another (a detail over the main map) shows only its own map
    g.save();
    g.fillStyle = back;
    g.fillRect(f.rect[0] * px, H - f.rect[3] * px, (f.rect[2] - f.rect[0]) * px, (f.rect[3] - f.rect[1]) * px);
    g.restore();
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
          sec.sketches.map((k) => ({ id: k.id, kind: k.kind, points: k.points, widths: k.widths, closed: k.closed, text: k.text, style: k.style, look: k.look })),
          toPx,
          printLook,
          1, // the look's weight is already its paper size in these pixels (looks({ pxPerMm }, true)): no sheet scale on top
          '',
          [],
          back, // the masks behind symbols and words are the paper's colour
        );
        if (!hidden.has('lrud')) {
          strokeIn(g, printLook('lrud')); // the measured LRUD ends
          g.setLineDash([]); // (a ring too small to carry a pattern)
          for (const m of sec.measured) {
            const [x, y] = toPx(m[0], m[1]);
            g.beginPath();
            g.arc(x, y, 0.025 * px, 0, Math.PI * 2);
            g.stroke();
          }
        }
        if (!hidden.has('mark')) {
          const [x, y] = toPx(0, 0);
          const s = 0.05 * px;
          const st = printLook('station'); // the station the section is cut at: its colour and opacity, a fine stroke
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
    // the passage: texture, fills, overlaps and the walls split over and under (sheet-passage-draw.ts)
    const frameArea: [number, number, number, number] = [f.rect[0] * px, H - f.rect[3] * px, (f.rect[2] - f.rect[0]) * px, (f.rect[3] - f.rect[1]) * px];
    const drewWalls = art ? drawPassage(g, art, toPx, { back, colour, pxPerMm: px / 25.4, wall: hidden.has('passage-wall') ? null : printLook('wall'), area: frameArea }) : false;
    if (scene) {
      if (!drewWalls && !hidden.has('passage-wall')) {
        strokeIn(g, printLook('wall')); // on a printed map the survey's walls are the cave's walls
        for (const wall of scene.walls) {
          g.beginPath();
          wall.forEach((p, i) => (i === 0 ? g.moveTo(...toPx(p[0], p[1])) : g.lineTo(...toPx(p[0], p[1]))));
          g.stroke();
        }
      }
      if (!hidden.has('centerline')) {
        for (const l of scene.legs) {
          strokeIn(g, printLook(legKind(l.style)));
          g.beginPath();
          g.moveTo(...toPx(l.from[0], l.from[1]));
          g.lineTo(...toPx(l.to[0], l.to[1]));
          g.stroke();
        }
      }
      strokeDone(g, ink);
    }
    drawStrokes(
      g,
      lines.filter((l) => !hidden.has(l.kind)).map((l) => ({ id: l.id, kind: l.kind, points: l.points.map((p) => [p[0], p[1]] as [number, number]), widths: l.widths, closed: l.closed, text: l.text, style: l.style, look: l.look })),
      toPx,
      printLook,
      1, // the look's weight is already its paper size in these pixels (looks({ pxPerMm }, true)): no sheet scale on top
      '',
      (scene?.stations ?? []).map((s) => [s.at[0], s.at[1]] as [number, number]),
      back, // the masks behind symbols and words are the paper's colour
    );
    g.restore();
    // the frame's own border, and its label above it
    g.lineWidth = Math.max(1, px / 90);
    g.strokeStyle = f.id === chosen ? '#188cff' : ink;
    g.strokeRect(f.rect[0] * px, H - f.rect[3] * px, (f.rect[2] - f.rect[0]) * px, (f.rect[3] - f.rect[1]) * px);
    g.strokeStyle = ink;
    if (f.label) {
      g.font = `${0.14 * px}px system-ui, sans-serif`;
      g.fillText(f.label, f.rect[0] * px, H - f.rect[3] * px - 0.06 * px);
    }
  }
  g.strokeStyle = ink; // the furniture in the sheet's ink
  g.fillStyle = ink;
  drawShapes(g, sheet.shapes, P, px, back, keyInfo(art, colour));
  g.restore();
}

/** The sheet's furniture (title block, scale bar, key, north arrow, match lines), in inches. */
function drawShapes(g: CanvasRenderingContext2D, shapes: SheetShape[], P: (p: [number, number]) => [number, number], px: number, back: string, key: KeyRampInfo | null = null) {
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
      } else g.strokeRect(a[0], b[1], b[0] - a[0], a[1] - b[1]);
    } else if (s.t === 'fill') {
      g.beginPath();
      s.pts.forEach((q, i) => (i === 0 ? g.moveTo(...P(q)) : g.lineTo(...P(q))));
      g.closePath();
      g.fill();
    } else if (s.t === 'keyramp') {
      const [a, b] = [P([s.rect[0], s.rect[1]]), P([s.rect[2], s.rect[3]])];
      drawKeyRamp(g, [a[0], b[1], b[0], a[1]], s.caption, key);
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
