// Going into a cave, its little picture on the Cave Shelf grows into the drawing; coming out, the drawing shrinks back into
// its picture (spec docs/superpowers/specs/2026-12-31-app-motion-design.md). A stand-in flies over the page: the survey
// as the shelf draws it, laid exactly on the live Map at one end and on the picture at the other.
import type { CaveSummary } from './engine';
import { mapCommands } from './map-commands';
import { FLIGHT_MS, still } from './motion';
import { after, fitted, placeOf, put, sizeOf, undone, type Box, type Place, type Pt2 } from './flight-math';
import { drawCave } from './shelf-view';

const EASE = 'cubic-bezier(.65,0,.35,1)';
const matrix = (m: Place) => `matrix(${m.a},${m.b},${-m.b},${m.a},${m.e},${m.f})`;
const inset = (b: Box, page: Box) => `inset(${b.top - page.top}px ${page.left + page.width - b.left - b.width}px ${page.top + page.height - b.top - b.height}px ${b.left - page.left}px)`;

/** Where the live Map draws the survey now; null when it shows it another way than the picture does (a pit seen from the side). */
function onMap(s: CaveSummary, seenFromAbove: boolean): Place | null {
  if (!seenFromAbove || !mapCommands.where) return null;
  const all = s.trips.flatMap((t) => t.lines ?? []);
  let p: number[] | null = null, q: number[] | null = null;
  let far = 0;
  for (const l of all) {
    p ??= l.slice(0, 3);
    const d = Math.hypot(l[3] - p[0], l[4] - p[1]);
    if (d > far) [far, q] = [d, l.slice(3, 6)];
  }
  const P = p && mapCommands.where(p), Q = q && mapCommands.where(q);
  return p && q && P && Q ? placeOf([p[0], -p[1]], [q[0], -q[1]], P, Q) : null;
}

/**
 * Flies the cave `s` between its picture on the shelf (`picture`, page pixels) and the room of the drawing (`room`):
 * `into` the cave or back out of it. `live` lays it on what the Map shows. Resolves when it has landed.
 */
export async function fly(s: CaveSummary | null, picture: Box, room: Box, into: boolean, live = true): Promise<void> {
  const pic = s && drawCave(s, null, 62, 62);
  if (!s || !pic || still() || !(picture.width > 0) || !(room.width > 0)) return;
  const view = pic.box.split(' ').map(Number) as [number, number, number, number];
  const small = fitted(view, picture);
  const large = (live ? onMap(s, pic.above) : null) ?? fitted(view, room);
  // drawn once, at its large size; the small end is that picture shrunk
  const lines = pic.rest.replace(/([ML])(-?[\d.e-]+) (-?[\d.e-]+)/g, (_, c: string, x: string, y: string) => c + put(large, [Number(x), Number(y)] as Pt2).map((n) => n.toFixed(1)).join(' '));
  const shrunk = after(small, undone(large));
  const page: Box = { left: 0, top: 0, width: innerWidth, height: innerHeight };
  const el = document.createElement('div');
  el.setAttribute('aria-hidden', 'true');
  el.style.cssText = 'position:fixed;inset:0;z-index:58;pointer-events:none;background:var(--panel-2);color:var(--text)';
  const path = (width: number, name: string) => `<path class="${name}" d="${lines}" stroke-width="${width}"/>`;
  el.innerHTML = `<svg width="${page.width}" height="${page.height}" fill="none" stroke="currentColor" stroke-linecap="round" stroke-linejoin="round" style="position:absolute;inset:0;overflow:visible;transform-origin:0 0;will-change:transform">${path(1.3 / sizeOf(shrunk), 'thick')}${path(1.6, 'thin')}</svg>`;
  document.body.append(el);
  const how = { duration: FLIGHT_MS, easing: EASE, fill: 'both' as const, direction: into ? ('normal' as const) : ('reverse' as const) };
  const run = (n: Element, frames: Keyframe[]) => n.animate(frames, how);
  const box = run(el, [{ clipPath: inset(picture, page) }, { clipPath: inset(room, page) }]);
  run(el.querySelector('svg')!, [{ transform: matrix(shrunk) }, { transform: 'matrix(1,0,0,1,0,0)' }]);
  run(el.querySelector('.thick')!, [{ opacity: 1 }, { opacity: 0, offset: 0.5 }, { opacity: 0 }]);
  run(el.querySelector('.thin')!, [{ opacity: 0 }, { opacity: 1, offset: 0.5 }, { opacity: 1 }]);
  await box.finished.catch(() => undefined);
  // into the cave it lets the live Map through; back on the shelf it lies on its own picture
  const gone = el.animate([{ opacity: 1 }, { opacity: 0 }], { duration: into ? 160 : 60, fill: 'forwards' });
  void gone.finished.catch(() => undefined).then(() => el.remove());
}

/** Hides the live drawing while its picture flies (`.flying` in app.css), whatever happens on the way. */
export async function flying<T>(job: () => Promise<T>): Promise<T> {
  document.documentElement.classList.add('flying');
  try {
    return await job();
  } finally {
    document.documentElement.classList.remove('flying');
  }
}

/** A plain page behind the shelf while it opens a cave, so the shelf gives way to the growing picture and not to a finished
 *  workspace; what it returns fades it out. */
export function blank(): () => void {
  if (still()) return () => {};
  const el = document.createElement('div');
  el.setAttribute('aria-hidden', 'true');
  el.style.cssText = 'position:fixed;inset:0;z-index:39;pointer-events:none;background:var(--panel)';
  document.body.append(el);
  let gone = false;
  return () => {
    if (gone) return;
    gone = true;
    const fade = el.animate([{ opacity: 1 }, { opacity: 0 }], { duration: FLIGHT_MS, easing: 'ease-in', fill: 'forwards' });
    void fade.finished.catch(() => undefined).then(() => el.remove());
  };
}

/** Waits for `ready` a few frames (a view just put on the page is still being made); what it gave, or null. */
export async function soon<T>(ready: () => T | null | undefined | false, tries = 40): Promise<T | null> {
  for (let i = 0; i < tries; i++) {
    const got = ready();
    if (got) return got;
    await frames(1);
  }
  return null;
}

/** The next frame, `n` times over: a view just put on the page has drawn itself by then. */
export async function frames(n: number): Promise<void> {
  for (let i = 0; i < n; i++) await new Promise((r) => requestAnimationFrame(r));
}
