// The cave void build, run apart from the page so it never waits on it: by the desktop app itself, on several cores
// (lib/void-native.ts), else in a worker with its own engine (lib/void.worker.ts). This
// side hands it the open cave (its ops) and the clips' depth files, keeps the numbers for the Map's status and
// the Cave Shelf, and passes each finished passage (the void's patches with the tube elsewhere) to the Map to draw.
import { engine, type PassageBuffers, type VoidStats } from './engine';
import { phone } from './phone.svelte';
import { depthBytes } from './photos.svelte';
import { voidDoor, voidStopNative } from './desktop';
import { buildNative } from './void-native';
import type { VoidReply, VoidRequest } from './void.worker';

export const voidState = $state({
  building: false,
  /** Share done, 0..1. */
  progress: 0,
  whole: null as VoidStats | null,
  /** Only when a filter hides part of the cave. */
  shown: null as VoidStats | null,
});

/** The cell size near clips: 10 cm on the phone, 5 cm elsewhere (20 cm away from clips, in the engine). */
export const voidCell = (): number => (phone.on ? 0.1 : 0.05);

let worker: Worker | null = null;
/** The build that counts. From the clock, so a page loaded again never numbers one below what the app has already built. */
let run = Date.now();
/** The app builds it (until it says it cannot: then the worker does, for as long as this page is open). */
let native = true;
const held = new Map<string, string>();
let draw: ((b: PassageBuffers) => void) | null = null;

function take(m: VoidReply): void {
  if (m.run !== run) return; // an older build
  if (m.type === 'progress') {
    voidState.progress = m.progress;
    voidState.whole = JSON.parse(m.whole) as VoidStats;
    voidState.shown = m.shown ? (JSON.parse(m.shown) as VoidStats) : null;
    if (m.finished) voidState.building = false;
  } else if (m.type === 'mesh') {
    draw?.({ positions: m.positions, normals: m.normals, colors: m.colors, filled: m.filled, notes: JSON.parse(m.notes) as string[] });
  } else {
    voidState.building = false;
    engine.log('warn', 'void', `The cave void could not be built: ${m.message}`);
  }
}

function theWorker(): Worker {
  if (worker) return worker;
  worker = new Worker(new URL('./void.worker.ts', import.meta.url), { type: 'module' });
  worker.onmessage = (e: MessageEvent<VoidReply>) => take(e.data);
  return worker;
}

function send(r: VoidRequest): void {
  const door = native ? voidDoor() : null;
  if (!door) return theWorker().postMessage(r);
  buildNative(door, r, held, () => run === r.run, take).catch((e) => {
    native = false;
    if (!String(e).includes('unsupported')) engine.log('warn', 'void', `The app could not build the cave void, so the page does: ${String(e)}`);
    theWorker().postMessage(r);
  });
}

/**
 * Builds the open cave's void: the whole cave, and the shown part when `filter` hides a trip. `onDraw`
 * gets the passage to draw each time patches finish (never, when no clip changed it: the plain tube is right); `mode` is the 3D colour.
 */
export function buildVoid(adjusted: boolean, filter: string, mode: string, onDraw: (b: PassageBuffers) => void): void {
  if (phone.on) return; // never on the phone (Nathan, 2026-12-23): no void volume, no 3D passage
  run += 1;
  draw = onDraw;
  const filtered = !!(JSON.parse(filter || '{}') as { hidden_trips?: string[] }).hidden_trips?.length;
  voidState.building = true;
  voidState.progress = 0;
  const depth = [...depthBytes].map(([key, d]) => ({ key, bytes: d.bytes, sha: d.sha }));
  send({ type: 'begin', run, ops: engine.syncSnapshot(), depth, adjusted, filter, filtered, cell: voidCell(), mode });
}

/** Stops any build in progress (the cave closed, or the Passage switched to the survey tube). */
export function stopVoid(): void {
  run += 1;
  draw = null;
  voidState.building = false;
  if (native) void voidStopNative();
}

if (import.meta.env.DEV) (window as unknown as { __void: typeof voidState }).__void = voidState;
