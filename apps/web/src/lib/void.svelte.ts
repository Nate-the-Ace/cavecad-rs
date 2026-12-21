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
});

let run = 0;
const FRAME_MS = 12;
/** How often the Map redraws while the void builds (each redraw sends the whole surface to the GPU). */
const REDRAW_MS = 1000;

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
  let lastDraw = 0;
  const tick = () => {
    if (mine !== run) return; // a newer run took over
    const t0 = performance.now();
    let done = 0;
    let total = 0;
    let finished = true;
    while (performance.now() - t0 < FRAME_MS) {
      finished = true;
      done = 0;
      total = 0;
      for (const s of scopes) {
        const r = engine.voidStep(s, 2);
        done += r.done;
        total += r.total;
        finished &&= r.finished;
      }
      if (finished) break;
    }
    voidState.progress = total ? done / total : 0;
    voidState.whole = engine.voidStats('all');
    voidState.shown = filtered ? engine.voidStats('shown') : null;
    const now = performance.now();
    if (finished || now - lastDraw > REDRAW_MS) {
      lastDraw = now;
      redraw();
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
