// Sketches on scanned pages in words and lists: what a sketch is called, how it stands, the order of the list, and which station
// name to offer (spec 2026-12-31-trim-and-place-design). Engine-free: tests/place.check.ts.
import type { ScanSketch, SketchKind, SketchState } from './engine';

export const KIND_NAME: Record<SketchKind, string> = { plan: 'Plan', profile: 'Profile', section: 'Cross Section' };

const natural = (a: string, b: string): number => a.localeCompare(b, 'en', { numeric: true, sensitivity: 'base' });
const key = (n: string): string => n.trim().toUpperCase();

/** What a sketch is called: its kind and the stations at its ends. */
export function sketchTitle(k: Pick<ScanSketch, 'kind' | 'names'>): string {
  if (!k.kind) return 'New sketch';
  const n = k.names.map((p) => p.label).filter(Boolean).sort(natural);
  const ends = k.kind === 'section' ? (n[0] ?? '') : n.length > 1 ? `${n[0]} to ${n[n.length - 1]}` : (n[0] ?? '');
  return `${k.kind === 'section' ? 'Section' : KIND_NAME[k.kind]} ${ends}`.trim();
}

export type Tone = 'ok' | 'est' | 'wait' | 'warn';

/** How a sketch stands, in words. */
export function stateWords(s: SketchState, k: Pick<ScanSketch, 'kind' | 'names' | 'ready'>): { tone: Tone; text: string } {
  if (s.state === 'placed') return { tone: 'ok', text: 'Placed' };
  if (s.state === 'estimated') return { tone: 'est', text: 'Estimated' };
  if (s.state === 'waiting') return { tone: 'wait', text: `Waiting for ${s.of.join(', ') || 'the survey'}` };
  if (s.of === 'kind') return { tone: 'warn', text: 'What is it?' };
  if (s.of === 'wall') return { tone: 'warn', text: 'No wall yet' };
  if (s.of === 'size') return { tone: 'warn', text: k.kind === 'section' ? 'Needs a wall' : 'Needs another station' };
  return { tone: 'warn', text: k.kind === 'section' ? 'No station yet' : `${k.names.length} of 2 stations` };
}

const RANK: Record<string, number> = { plan: 0, profile: 1, section: 2 };
/** The list on a page: plans, profiles, then sections, each in station order; one not said yet comes last. */
export function inOrder(list: ScanSketch[]): ScanSketch[] {
  const first = (k: ScanSketch) => k.names.map((n) => n.label).sort(natural)[0] ?? '\uffff';
  return [...list].sort((a, b) => (RANK[a.kind ?? ''] ?? 3) - (RANK[b.kind ?? ''] ?? 3) || natural(first(a), first(b)) || (a.id < b.id ? -1 : 1));
}

/** The station after this one: A9, A10. */
export const bump = (n: string): string => (/\d+$/.test(n) ? n.replace(/\d+$/, (d) => String(+d + 1).padStart(d.length, '0')) : '');

/** The next station in order that is not on the sketch: on from the last one named. '' when none can be told, or every
 *  surveyed one is on it. */
export function nextName(names: string[], surveyed: string[]): string {
  const last = names[names.length - 1];
  if (!last) return '';
  const has = new Set(names.map(key));
  let n = bump(last);
  for (let i = 0; n && has.has(key(n)) && i < 999; i++) n = bump(n);
  const stem = key(last).replace(/\d+$/, '');
  const run = surveyed.filter((s) => key(s).replace(/\d+$/, '') === stem);
  if (!run.length || run.some((s) => key(s) === key(n))) return n;
  return [...run].sort(natural).find((s) => !has.has(key(s))) ?? '';
}

export interface Offer {
  name: string;
  /** What to say beside it, or ''. */
  note: string;
}

/** The names to offer for a spot: what is typed or guessed first, then for a plan or profile the stations likely near
 *  it (nearest first), then the surveyed ones that start with what was typed. A section is never guessed at. */
export function offers(o: {
  typed: string;
  /** Nothing typed yet: the text is only a guess, so every near station is offered. */
  guess: boolean;
  kind: SketchKind;
  at: [number, number];
  near: [string, number, number][];
  surveyed: string[];
  on: string[];
  /** Stations that have a section already. */
  sections: string[];
}): Offer[] {
  const q = o.typed.trim();
  const fits = (n: string) => key(n) !== key(q) && (o.guess || key(n).startsWith(key(q)));
  const names = q ? [o.surveyed.find((s) => key(s) === key(q)) ?? q] : [];
  if (o.kind !== 'section') {
    const by = o.near.filter(([n]) => fits(n)).sort((a, b) => Math.hypot(a[1] - o.at[0], a[2] - o.at[1]) - Math.hypot(b[1] - o.at[0], b[2] - o.at[1]));
    names.push(...by.map(([n]) => n));
    if (q && !o.guess) names.push(...o.surveyed.filter((n) => fits(n) && !names.includes(n)).sort(natural));
  }
  const known = new Set(o.surveyed.map(key));
  const on = new Set((o.kind === 'section' ? o.sections : o.on).map(key));
  return names.slice(0, 5).map((name) => ({ name, note: on.has(key(name)) ? (o.kind === 'section' ? 'has a section' : 'moves it here') : known.has(key(name)) ? '' : 'not surveyed yet' }));
}

/** The names being waited for in the whole cave, and the sketches that wait for each. */
export function waitingFor(list: ScanSketch[]): { name: string; ids: string[] }[] {
  const out = new Map<string, { name: string; ids: string[] }>();
  for (const k of list) {
    for (const n of k.names) {
      if (n.known || !n.label) continue;
      const w = out.get(key(n.label)) ?? { name: n.label, ids: [] };
      w.ids.push(k.id);
      out.set(key(n.label), w);
    }
  }
  return [...out.values()].sort((a, b) => natural(a.name, b.name));
}

/** A step across the page, seen with the page turned `n` quarters clockwise. */
export function quarter(x: number, y: number, n: number): [number, number] {
  const q = ((n % 4) + 4) % 4;
  return q === 1 ? [-y || 0, x] : q === 2 ? [-x || 0, -y || 0] : q === 3 ? [y, -x || 0] : [x, y];
}

/** A wall is straight out from the station: the nearest of left, right, up and down as the page is looked at (`turn` quarters). */
export function snapWall(from: { x: number; y: number }, x: number, y: number, turn = 0): { x: number; y: number; side: 'left' | 'right' | 'up' | 'down' } {
  const [dx, dy] = quarter(x - from.x, y - from.y, turn);
  const wide = Math.abs(dx) >= Math.abs(dy);
  const [ux, uy] = quarter(wide ? dx : 0, wide ? 0 : dy, -turn);
  return { x: from.x + ux, y: from.y + uy, side: wide ? (dx < 0 ? 'left' : 'right') : dy < 0 ? 'up' : 'down' };
}

/** The wall's end after its station moved from `was` to `x`, `y`: still straight out from it. */
export function slideWall<W extends { x: number; y: number }>(wall: W, was: { x: number; y: number }, x: number, y: number): W {
  return Math.abs(wall.x - was.x) >= Math.abs(wall.y - was.y) ? { ...wall, y } : { ...wall, x };
}

export function area(o: [number, number][]): number {
  return Math.abs(o.reduce((s, p, i) => s + p[0] * o[(i + 1) % o.length][1] - o[(i + 1) % o.length][0] * p[1], 0)) / 2;
}

export function boxOf(o: [number, number][]): [number, number, number, number] {
  const [x, y] = [o.map((p) => p[0]), o.map((p) => p[1])];
  return [Math.min(...x), Math.min(...y), Math.max(...x), Math.max(...y)];
}
