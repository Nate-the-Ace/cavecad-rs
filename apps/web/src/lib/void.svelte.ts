// The cave void build, stepped a few milliseconds at a time so the page stays responsive (the engine does the work:
// crates/cave-void). One run at a time; a new run (an edit, a setting) replaces the old one, which lends its unchanged
// chunks. The Map redraws as parts finish; the numbers are kept here for the Map's status and the Cave Shelf.
import { engine, type VoidStats } from './engine';
import { phone } from './phone.svelte';

export const voidState = $state({
  building: false,
  /** Share done, 0..1. */
  progress: 0,
  whole: null as VoidStats | null,
  /** Only when a filter hides part of the cave. */
  shown: null as VoidStats | null,
  /** The longest single engine step and redraw of the last build, ms (for keeping the page responsive). */
  slowestStep: 0,
  slowestRedraw: 0,
});

let run = 0;
const FRAME_MS = 6;
/** The Map redraws at most this often while the void builds (and only when a patch has finished): each redraw sends
 * the whole passage to the GPU, which stalls the page for a moment. */
const REDRAW_MS = 5000;

/** The cell size near clips: 10 cm on the phone, 5 cm elsewhere (20 cm away from clips, in the engine). */
export const voidCell = (): number => (phone.on ? 0.1 : 0.05);

/**
 * Builds the open cave's void: the whole cave, and the shown part when `filter` hides some of it. `redraw` is called
 * (at most every second) while parts finish, and once at the end.
 */
export function buildVoid(adjusted: boolean, filter: string, redraw: () => void): void {
  const mine = ++run;
  const filtered = (JSON.parse(filter || '{}') as { hidden_trips?: string[] }).hidden_trips?.length ? true : false;
  engine.voidBegin('all', adjusted, '{}', voidCell());
  if (filtered) engine.voidBegin('shown', adjusted, filter, voidCell());
  const scopes: ('all' | 'shown')[] = filtered ? ['all', 'shown'] : ['all'];
  voidState.building = true;
  voidState.progress = 0;
  voidState.slowestStep = 0;
  voidState.slowestRedraw = 0;
  let lastDraw = 0;
  let drawnBefore = 0;
  const tick = () => {
    if (mine !== run) return; // a newer run took over
    const t0 = performance.now();
    let done = 0;
    let total = 0;
    let finished = true;
    let drawn = 0;
    while (performance.now() - t0 < FRAME_MS) {
      finished = true;
      done = 0;
      total = 0;
      drawn = 0;
      for (const s of scopes) {
        const t = performance.now();
        const r = engine.voidStep(s, 1);
        voidState.slowestStep = Math.max(voidState.slowestStep, performance.now() - t);
        done += r.done;
        total += r.total;
        drawn += r.drawn;
        finished &&= r.finished;
      }
      if (finished) break;
    }
    voidState.progress = total ? done / total : 0;
    voidState.whole = engine.voidStats('all');
    voidState.shown = filtered ? engine.voidStats('shown') : null;
    const now = performance.now();
    // a redraw sends the whole passage to the GPU: only when a patch changed it (and once at the end)
    if (finished || (drawn !== drawnBefore && now - lastDraw > REDRAW_MS)) {
      drawnBefore = drawn;
      lastDraw = now;
      redraw();
      voidState.slowestRedraw = Math.max(voidState.slowestRedraw, performance.now() - now);
    }
    if (finished) voidState.building = false;
    else setTimeout(tick, 0); // yield to the page, then go on (not tied to painting, so a quiet tab keeps building)
  };
  setTimeout(tick, 0);
}

/** Stops any build in progress (the cave closed, or the Passage switched to the survey tube). */
export function stopVoid(): void {
  run++;
  voidState.building = false;
}

if (import.meta.env.DEV) (window as unknown as { __void: typeof voidState }).__void = voidState;
