// The cave void, built in a worker with its own engine so the page never waits on it (Nathan, 2026-12-20: the build
// lagged the app). The page sends the open cave (its ops) and the clips' depth files; this engine rebuilds the cave,
// runs the build as fast as it can (pausing briefly so a newer request can arrive), and sends back progress, the
// numbers, and the finished passage (the void's patches with the tube elsewhere) to draw.
import init, { start, sync_load, depth_load, depth_drop, void_begin, void_step, void_stats, void_mesh } from '../wasm/cave_wasm.js';

/** What the page asks for. */
export type VoidRequest = { type: 'begin'; run: number; ops: string; depth: { key: string; bytes: Uint8Array; sha: string }[]; adjusted: boolean; filter: string; filtered: boolean; cell: number; mode: string };

/** What the page gets back. */
export type VoidReply =
  | { type: 'progress'; run: number; progress: number; whole: string; shown: string | null; finished: boolean }
  | { type: 'mesh'; run: number; positions: Float32Array; normals: Float32Array; colors: Float32Array; filled: number; notes: string; finished: boolean }
  | { type: 'error'; run: number; message: string };

const ready = init().then(() => start());
let current = 0;
let lastOps = '';
const loaded = new Map<string, string>(); // depth key -> clip sha
let scope: 'all' | 'shown' = 'all';
let mode = 'surface';

const post = (m: VoidReply, transfer: Transferable[] = []) => (self as unknown as Worker).postMessage(m, transfer);
const pause = () => new Promise((r) => setTimeout(r, 0));

function sendMesh(run: number, finished: boolean) {
  const m = void_mesh(scope, mode);
  const out = { type: 'mesh' as const, run, positions: m.positions, normals: m.normals, colors: m.colors, filled: m.filled, notes: m.notes, finished };
  m.free();
  post(out, [out.positions.buffer, out.normals.buffer, out.colors.buffer]);
}

async function begin(r: VoidRequest) {
  if (r.ops !== lastOps) {
    const ok = sync_load(r.ops);
    if (ok !== 'ok') return post({ type: 'error', run: r.run, message: ok });
    lastOps = r.ops;
  }
  const keep = new Set(r.depth.map((d) => d.key));
  for (const k of [...loaded.keys()]) if (!keep.has(k)) (depth_drop(k), loaded.delete(k));
  for (const d of r.depth) if (loaded.get(d.key) !== d.sha) (depth_load(d.key, d.bytes, d.sha), loaded.set(d.key, d.sha));
  mode = r.mode;
  scope = r.filtered ? 'shown' : 'all';
  void_begin('all', r.adjusted, '{}', r.cell);
  if (r.filtered) void_begin('shown', r.adjusted, r.filter, r.cell);
  const scopes = r.filtered ? ['all', 'shown'] : ['all'];
  let drawnBefore = 0; // the page draws the plain tube itself until there are patches
  for (;;) {
    const t0 = performance.now();
    let done = 0;
    let total = 0;
    let drawn = 0;
    let finished = true;
    while (performance.now() - t0 < 30) {
      done = 0;
      total = 0;
      drawn = 0;
      finished = true;
      for (const s of scopes) {
        const x = JSON.parse(void_step(s, 1)) as { done: number; total: number; drawn: number; finished: boolean };
        done += x.done;
        total += x.total;
        drawn = x.drawn; // the last scope is the one drawn
        finished &&= x.finished;
      }
      if (finished) break;
    }
    post({ type: 'progress', run: r.run, progress: total ? done / total : 0, whole: void_stats('all'), shown: r.filtered ? void_stats('shown') : null, finished });
    if (drawn !== drawnBefore) {
      drawnBefore = drawn;
      sendMesh(r.run, finished);
    }
    if (finished) return;
    await pause(); // let a newer request in
    if (current !== r.run) return; // superseded
  }
}

self.onmessage = async (e: MessageEvent<VoidRequest>) => {
  const r = e.data;
  await ready;
  current = Math.max(current, r.run);
  try {
    await begin(r);
  } catch (err) {
    post({ type: 'error', run: r.run, message: String(err) });
  }
};
