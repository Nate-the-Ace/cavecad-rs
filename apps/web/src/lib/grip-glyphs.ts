// The grip glyph library: the small shapes a selected thing's grips are drawn as (a square on a vertex, a flat wide
// bar on a midpoint, ...). Each glyph is one entry: how to trace it and what counts as a press on it, both in the
// glyph's own frame (centred on the grip, x along the line there). A new shape is one `registerGlyph` call from any
// file; nothing here or in the views changes. Pure: no engine, no stores.

/** One grip shape. Sizes are in screen pixels; the frame is centred on the grip with x along the line at that place. */
export interface GripGlyph {
  /** Its name: what a grip kind asks for (`square`, `bar`, ...). Permanent once used. */
  id: string;
  /** Traces the outline into `g`'s current path, centred on the origin (the caller has moved and turned the canvas). */
  trace: (g: CanvasRenderingContext2D) => void;
  /** True when the point (`u` along, `v` across, from the centre) counts as on the glyph, `pad` pixels of slack around it. */
  hit: (u: number, v: number, pad: number) => boolean;
  /** How far the glyph reaches along the line from its centre (so two grips on a short stretch are not drawn over each other). */
  halfLength: number;
}

const glyphs = new Map<string, GripGlyph>();

/** Adds a glyph to the library (or replaces the one of the same name). Returns it. */
export function registerGlyph(glyph: GripGlyph): GripGlyph {
  glyphs.set(glyph.id, glyph);
  return glyph;
}

/** The glyph of that name; an unknown name gets the square, so a grip is never invisible. */
export function glyphOf(id: string): GripGlyph {
  return glyphs.get(id) ?? glyphs.get('square')!;
}

/** Every glyph in the library, by name. */
export const glyphIds = (): string[] => [...glyphs.keys()];

/** A box glyph: `halfLength` along the line, `halfThick` across it. */
export function boxGlyph(id: string, halfLength: number, halfThick: number): GripGlyph {
  return {
    id,
    halfLength,
    trace: (g) => g.rect(-halfLength, -halfThick, 2 * halfLength, 2 * halfThick),
    hit: (u, v, pad) => Math.abs(u) <= halfLength + pad && Math.abs(v) <= halfThick + pad,
  };
}

/** A glyph that is a closed polygon (`corners` in the glyph's frame); a press counts within its bounding circle. */
export function polygonGlyph(id: string, corners: [number, number][]): GripGlyph {
  const radius = Math.max(...corners.map(([x, y]) => Math.hypot(x, y)));
  return {
    id,
    halfLength: Math.max(...corners.map(([x]) => Math.abs(x))),
    trace: (g) => {
      corners.forEach(([x, y], i) => (i ? g.lineTo(x, y) : g.moveTo(x, y)));
      g.closePath();
    },
    hit: (u, v, pad) => Math.hypot(u, v) <= radius + pad,
  };
}

/** A round glyph. */
export function circleGlyph(id: string, radius: number): GripGlyph {
  return { id, halfLength: radius, trace: (g) => g.arc(0, 0, radius, 0, Math.PI * 2), hit: (u, v, pad) => Math.hypot(u, v) <= radius + pad };
}

// The glyphs CaveCAD starts with. `square` and `bar` are the vertex and midpoint grips; the rest are ready for grips
// added later (a turn handle, a direction, a locked point).
registerGlyph(boxGlyph('square', 4.5, 4.5));
registerGlyph(boxGlyph('bar', 9, 2.5));
registerGlyph(circleGlyph('circle', 5));
registerGlyph(polygonGlyph('diamond', [[6, 0], [0, 6], [-6, 0], [0, -6]]));
registerGlyph(polygonGlyph('triangle', [[7, 0], [-5, 6], [-5, -6]]));

/** How a grip is coloured: its outline, its inside, and whether the pointer is on it (then it is filled with the outline's colour). */
export interface GlyphLook {
  color: string;
  bg: string;
  hot?: boolean;
}

/** Paints one glyph at `at` (screen pixels), turned by `angle` (radians). */
export function drawGlyph(g: CanvasRenderingContext2D, id: string, at: [number, number], angle: number, look: GlyphLook): void {
  const glyph = glyphOf(id);
  g.save();
  g.translate(at[0], at[1]);
  g.rotate(angle);
  g.lineWidth = 1.5;
  g.setLineDash([]);
  g.fillStyle = look.hot ? look.color : look.bg;
  g.strokeStyle = look.color;
  g.beginPath();
  glyph.trace(g);
  g.fill();
  g.stroke();
  g.restore();
}

/** True when screen point (`x`, `y`) is on the glyph `id` drawn at `at`, turned by `angle`, with `pad` pixels of slack. */
export function hitsGlyph(id: string, at: [number, number], angle: number, x: number, y: number, pad: number): boolean {
  const dx = x - at[0];
  const dy = y - at[1];
  return glyphOf(id).hit(dx * Math.cos(angle) + dy * Math.sin(angle), -dx * Math.sin(angle) + dy * Math.cos(angle), pad);
}
