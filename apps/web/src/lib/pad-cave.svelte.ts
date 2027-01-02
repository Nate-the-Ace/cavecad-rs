// The iPad's in-cave screen (spec docs/superpowers/specs/2026-12-31-ipad-cave-switch-design.md), a test build of it: one
// switch turns the dock into a thin header, the Map and one survey strip, and back. The Map is the dock's own panel all
// along: it is lifted out of the dock (position fixed) and its box slides to the room the bars leave, so nothing is
// loaded again and the cave stays on screen the whole time.
import { tick } from 'svelte';
import { isDesktop } from './desktop';
import { showInstruments } from './features';
import { panelState, showPanel } from './workspace.svelte';

/** How the Map follows its box while it slides: drawn once at the larger size and uncovered, or redrawn every frame. */
export type SlideWay = 'once' | 'each';

/** What the in-cave screen shows, one at a time. */
export type PadView = 'map' | 'profile' | 'section';

/** The cave is entered in the app only, never on the website (Nathan, 2026-12-31); a developer's own page may. */
export const inCaveHere = showInstruments && (isDesktop() || import.meta.env.DEV);

export type PadMedia = 'photos' | 'videos' | 'notes';
export const padCave = $state({
  /** The in-cave bars are on the page. */
  on: false,
  /** The bars are in (or sliding in); false while they slide out. */
  open: false,
  /** The same screen for drawing out of a trip: no readings, no trip. */
  draw: false,
  /** The change is made at once, with no slide. */
  quick: false,
  /** The Map is sliding. */
  moving: false,
  view: 'map' as PadView,
  way: 'once' as SlideWay,
  /** Where north is on the Map's screen, radians clockwise from up (its compass). */
  north: 0,
  /** A station's Photos, Videos or Notes laid over the drawing in the cave ('' for none). */
  media: '' as '' | PadMedia,
  /** What the last slide measured, for the test. */
  measured: '',
});

/** How long the change takes, in milliseconds. */
export const SLIDE_MS = 450;

let map: { dock: HTMLElement; inner: HTMLElement } | null = null;
let slot: HTMLElement | null = null;

/** The Map panel's box and what it holds; returns what takes it back. */
export function offerMap(dock: HTMLElement, inner: HTMLElement): () => void {
  const mine = (map = { dock, inner });
  return () => {
    if (map !== mine) return;
    map = null;
    // the Map panel was closed: there is nothing to be in the cave with
    padCave.on = padCave.open = padCave.moving = false;
  };
}

/** The room the bars leave for the Map; it follows a turned iPad. Returns what takes it back. */
export function offerSlot(el: HTMLElement): () => void {
  slot = el;
  const ro = new ResizeObserver(() => {
    if (padCave.on && padCave.open && !padCave.moving && map) place(map.dock, el.getBoundingClientRect());
  });
  ro.observe(el);
  return () => {
    ro.disconnect();
    if (slot === el) slot = null;
  };
}

interface Box {
  left: number;
  top: number;
  width: number;
  height: number;
}

function place(el: HTMLElement, b: Box): void {
  el.style.left = `${b.left}px`;
  el.style.top = `${b.top}px`;
  el.style.width = `${b.width}px`;
  el.style.height = `${b.height}px`;
}

const mix = (a: number, b: number, k: number) => a + (b - a) * k;
const ease = (k: number) => (k < 0.5 ? 4 * k ** 3 : 1 - (2 - 2 * k) ** 3 / 2);
const frame = () => new Promise<number>((r) => requestAnimationFrame(r));

/**
 * A panel asked for while in the cave. The dock is out of sight there and the Map on screen is the dock's own, so bringing
 * another panel to the front would put the Map away and leave the drawing blank (Nathan, 2026-12-31). A station's photos,
 * videos and notes open over the drawing instead; anything else waits for nobody. True when that settled it.
 */
export function showInCave(id: string): boolean {
  if (!padCave.on) return false;
  if (id === 'photos' || id === 'videos' || id === 'notes') padCave.media = id;
  return true;
}

/** Puts the Map back in the dock at once and takes the bars away: the shelf covers the change. */
export function leaveCave(): void {
  if (!padCave.on) return;
  map?.dock.classList.remove('lifted');
  if (map) map.dock.style.cssText = map.inner.style.width = map.inner.style.height = '';
  padCave.on = padCave.open = padCave.moving = padCave.draw = false;
  padCave.media = '';
}

/** In the cave, or back out of it. `quick`: at once; `draw`: to draw, out of a trip. */
export async function switchCave(into: boolean, { quick = false, draw = false } = {}): Promise<void> {
  if (padCave.moving || into === padCave.on) return;
  padCave.quick = quick;
  if (into) padCave.draw = draw;
  if (into && !panelState.visible.map) {
    showPanel('map');
    await tick();
    await frame();
  }
  if (!map) return;
  const { dock, inner } = map;
  const home = dock.parentElement;
  if (!home) return;
  padCave.moving = true;
  padCave.media = '';
  padCave.view = 'map'; // the Map is what slides, both ways
  if (into) {
    padCave.on = true;
    await tick(); // the bars are on the page, still out of sight: the room they leave can be measured
  }
  const from = dock.getBoundingClientRect();
  const to = into ? slot?.getBoundingClientRect() : home.getBoundingClientRect();
  if (!to) {
    padCave.moving = padCave.on = false;
    return;
  }
  dock.classList.add('lifted');
  place(dock, from);
  if (padCave.way === 'once') {
    inner.style.width = `${Math.max(from.width, to.width)}px`;
    inner.style.height = `${Math.max(from.height, to.height)}px`;
  }
  const t0 = await frame();
  padCave.open = into;
  const gaps: number[] = [];
  for (let last = t0, now = t0; !quick && now - t0 < SLIDE_MS && padCave.on; last = now) {
    now = await frame();
    gaps.push(now - last);
    const k = ease(Math.min(1, (now - t0) / SLIDE_MS));
    place(dock, { left: mix(from.left, to.left, k), top: mix(from.top, to.top, k), width: mix(from.width, to.width, k), height: mix(from.height, to.height, k) });
  }
  inner.style.width = inner.style.height = '';
  if (!padCave.on) return; // left for the shelf meanwhile
  if (into) place(dock, slot?.getBoundingClientRect() ?? to);
  else {
    dock.classList.remove('lifted');
    dock.style.cssText = '';
    padCave.on = false;
  }
  // the Map takes its last size on the next frame, still keeping its scale
  gaps.push(-(await frame()) + (await frame()));
  padCave.moving = false;
  if (into && slot) place(dock, slot.getBoundingClientRect()); // the room may have changed in those last frames
  const total = gaps.reduce((a, b) => a + b, 0);
  padCave.measured = `${Math.round((gaps.length * 1000) / total)} fps, worst ${Math.round(Math.max(...gaps))} ms`;
}
