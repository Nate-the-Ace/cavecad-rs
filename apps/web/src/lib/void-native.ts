// The cave void built by the desktop app itself, on several cores (apps/desktop/src-tauri/src/voidbuild.rs), saying what
// the page's worker says. The page asks for the next news and gets it when there is some, so it never falls behind.
import type { VoidReply, VoidRequest } from './void.worker';

/** The app's side: `lib/desktop.ts` has the real one. */
export type VoidDoor = {
  depth(key: string, sha: string, bytes: Uint8Array): Promise<void>;
  begin(body: Uint8Array): Promise<void>;
  next(run: number): Promise<ArrayBuffer>;
};

/** A request as the app reads it: the length of the ask, the ask (JSON), then the cave's ops. */
export function beginBody(r: VoidRequest): Uint8Array {
  const text = new TextEncoder();
  const ask = text.encode(JSON.stringify({ run: r.run, adjusted: r.adjusted, filter: r.filter, filtered: r.filtered, cell: r.cell, mode: r.mode, depth: r.depth.map((d) => d.key) }));
  const ops = text.encode(r.ops);
  const out = new Uint8Array(4 + ask.length + ops.length);
  new DataView(out.buffer).setUint32(0, ask.length, true);
  out.set(ask, 4);
  out.set(ops, 4 + ask.length);
  return out;
}

type Piece = { kind: 'tube' | 'patches'; at: number; total: number; floats: number; filled: number; notes: string };
type Head = { run: number; progress: number; finished: boolean; whole: string | null; shown: string | null; error: string | null; piece: Piece | null };
type Buffers = [Float32Array, Float32Array, Float32Array];

/** The tube without its hidden triangles, then the patches: what the worker sends whole. `hidden`: a byte a triangle. */
export function joinPassage(tube: Buffers, hidden: Uint8Array, patches: Buffers): Buffers {
  let kept = 0;
  for (const h of hidden) kept += h ? 0 : 1;
  return tube.map((from, b) => {
    const out = new Float32Array(kept * 9 + patches[b].length);
    let to = 0;
    // run by run: neighbouring triangles are mostly kept or hidden together
    for (let t = 0; t < hidden.length; ) {
      let end = t + 1;
      while (end < hidden.length && hidden[end] === hidden[t]) end += 1;
      if (!hidden[t]) {
        out.set(from.subarray(t * 9, end * 9), to);
        to += (end - t) * 9;
      }
      t = end;
    }
    out.set(patches[b], to);
    return out;
  }) as Buffers;
}

/** Reads one build's news, in order, into what the worker would say. The passage comes in pieces (a large one would stop
 *  the page while it is taken in): the plain tube once, then the patches each time there are more. No passage at all means
 *  the clips changed nothing, and the plain tube the page draws already is right. */
export class NewsReader {
  private into: Uint8Array | null = null;
  private tube: { buffers: Buffers; filled: number; notes: string } | null = null;

  read(bytes: ArrayBuffer): VoidReply[] {
    const len = new DataView(bytes).getUint32(0, true);
    const h = JSON.parse(new TextDecoder().decode(new Uint8Array(bytes, 4, len))) as Head;
    if (h.error !== null) return [{ type: 'error', run: h.run, message: h.error }];
    const out: VoidReply[] = [{ type: 'progress', run: h.run, progress: h.progress, whole: h.whole ?? '{}', shown: h.shown, finished: h.finished }];
    const p = h.piece;
    if (!p) return out;
    if (p.at === 0) this.into = new Uint8Array(p.total);
    const into = this.into!;
    const part = new Uint8Array(bytes, 4 + len);
    into.set(part, p.at);
    if (p.at + part.length < p.total) return out;
    this.into = null;
    const buffers = [0, 1, 2].map((i) => new Float32Array(into.buffer, i * p.floats * 4, p.floats)) as Buffers;
    if (p.kind === 'tube') this.tube = { buffers, filled: p.filled, notes: p.notes };
    else if (this.tube) {
      const [positions, normals, colors] = joinPassage(this.tube.buffers, into.subarray(p.floats * 12), buffers);
      out.push({ type: 'mesh', run: h.run, positions, normals, colors, filled: this.tube.filled, notes: this.tube.notes, finished: h.finished });
    }
    return out;
  }
}

/** Hand-overs go one after another: the app forgets the depth files a request does not name, so an older request must never
 *  arrive among a newer one's files. */
let handing: Promise<void> = Promise.resolve();

/** Builds in the app. `held`: the depth files (key to clip hash) the app has already. Ends quietly when `current` turns
 *  false; throws when the app cannot build it, and the worker is to be asked instead. */
export async function buildNative(door: VoidDoor, r: VoidRequest, held: Map<string, string>, current: () => boolean, take: (m: VoidReply) => void): Promise<void> {
  try {
    const handed = handing.then(async () => {
      for (const d of r.depth) {
        if (!current()) return;
        if (held.get(d.key) === d.sha) continue;
        await door.depth(d.key, d.sha, d.bytes);
        held.set(d.key, d.sha);
      }
      if (!current()) return;
      const keys = new Set(r.depth.map((d) => d.key));
      for (const k of [...held.keys()]) if (!keys.has(k)) held.delete(k); // the app forgets these too
      await door.begin(beginBody(r));
    });
    handing = handed.catch(() => {});
    await handed;
    const reader = new NewsReader();
    while (current()) {
      const news = reader.read(await door.next(r.run));
      if (!current()) return;
      news.forEach(take);
      if (news.some((m) => m.type === 'error' || m.finished)) return;
    }
  } catch (e) {
    if (current()) throw e; // a build that was replaced ends in an error, which is no trouble
  }
}
