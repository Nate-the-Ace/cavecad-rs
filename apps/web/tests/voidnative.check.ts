// The void built by the desktop app (lib/void-native.ts): the bytes both ways, depth files sent once, and how a build ends.
import assert from 'node:assert/strict';
import { beginBody, buildNative, joinPassage, NewsReader, type VoidDoor } from '../src/lib/void-native.ts';
import type { VoidReply, VoidRequest } from '../src/lib/void.worker.ts';

const depth = (key: string, sha = 's') => ({ key, sha, bytes: new Uint8Array([1]) });
const ask = (run: number, d = [depth('a')]): VoidRequest => ({ type: 'begin', run, ops: '["é"]', depth: d, adjusted: true, filter: '{}', filtered: false, cell: 0.05, mode: 'surface' });

const body = beginBody(ask(3));
const n = new DataView(body.buffer).getUint32(0, true);
const text = new TextDecoder();
assert.deepEqual(JSON.parse(text.decode(body.slice(4, 4 + n))), { run: 3, adjusted: true, filter: '{}', filtered: false, cell: 0.05, mode: 'surface', depth: ['a'] });
assert.equal(text.decode(body.slice(4 + n)), '["é"]');

/** News as the app writes it (voidbuild.rs `frame`). */
function news(h: Record<string, unknown>, bytes = new Uint8Array(0)): ArrayBuffer {
  const b = new TextEncoder().encode(JSON.stringify({ progress: 0, finished: false, whole: '{}', shown: null, error: null, piece: null, ...h }));
  const out = new Uint8Array(4 + b.length + bytes.length);
  new DataView(out.buffer).setUint32(0, b.length, true);
  out.set(b, 4);
  out.set(bytes, 4 + b.length);
  return out.buffer;
}
/** Three buffers of `n` triangles, each number telling its buffer, triangle and place. */
const tris = (n: number, base: number) => [0, 1, 2].map((b) => Float32Array.from({ length: n * 9 }, (_, i) => base + b * 100 + i)) as [Float32Array, Float32Array, Float32Array];
const pack = (b: Float32Array[], hidden: number[] = []) => new Uint8Array([...b.flatMap((x) => [...new Uint8Array(x.buffer)]), ...hidden]);

const tube = tris(4, 0);
const extra = tris(1, 5000);
const joined = joinPassage(tube, new Uint8Array([0, 1, 1, 0]), extra);
assert.deepEqual([...joined[1]], [...tube[1].slice(0, 9), ...tube[1].slice(27), ...extra[1]]);
assert.deepEqual([...joinPassage(tube, new Uint8Array(4), tris(0, 0))[0]], [...tube[0]], 'nothing hidden');
assert.equal(joinPassage(tube, new Uint8Array([1, 1, 1, 1]), extra)[2].length, 9, 'all hidden');

const reader = new NewsReader();
assert.deepEqual(reader.read(news({ run: 3, progress: 0.5 })).map((r) => r.type), ['progress'], 'nothing new to draw');
assert.deepEqual(reader.read(news({ run: 3, error: 'no' })), [{ type: 'error', run: 3, message: 'no' }]);
const t = pack(tube);
const piece = (kind: string, all: Uint8Array, at: number, end: number, floats: number, finished = false) => news({ run: 3, finished, piece: { kind, at, total: all.length, floats, filled: 2, notes: '["é"]' } }, all.slice(at, end));
assert.equal(reader.read(piece('tube', t, 0, 101, 36)).length, 1);
assert.equal(reader.read(piece('tube', t, 101, t.length, 36)).length, 1, 'the tube alone is not drawn again');
const q = pack(extra, [0, 1, 1, 0]);
assert.equal(reader.read(piece('patches', q, 0, 50, 9)).length, 1);
const m = reader.read(piece('patches', q, 50, q.length, 9))[1];
assert.ok(m.type === 'mesh' && m.filled === 2 && m.notes === '["é"]');
assert.deepEqual([[...m.positions], [...m.normals], [...m.colors]], joined.map((x) => [...x]));
const none = reader.read(piece('patches', pack(tris(0, 0), [0, 0, 0, 0]), 0, 4, 0, true))[1];
assert.ok(none.type === 'mesh' && none.finished && none.positions.length === 36, 'later patches replace the earlier, on the same tube');

const log: string[] = [];
const door = (answers: (() => ArrayBuffer)[]): VoidDoor => ({
  depth: async (key) => void log.push(`depth ${key}`),
  begin: async () => void log.push('begin'),
  next: async () => {
    log.push('next');
    return answers.shift()!();
  },
});
const held = new Map<string, string>();
let got: VoidReply[] = [];
const take = (r: VoidReply) => void got.push(r);
const fail = () => {
  throw new Error('that build has ended');
};
await buildNative(door([() => news({ run: 1 }), () => news({ run: 1, finished: true })]), ask(1), held, () => true, take);
assert.deepEqual(log.splice(0), ['depth a', 'begin', 'next', 'next'], 'stops asking once it is finished');
assert.deepEqual(got.map((r) => r.type), ['progress', 'progress']);
await buildNative(door([() => news({ run: 2, finished: true })]), ask(2, [depth('b')]), held, () => true, take);
assert.deepEqual(log.splice(0), ['depth b', 'begin', 'next']);
await buildNative(door([() => news({ run: 3, finished: true })]), ask(3, [depth('a'), depth('b'), depth('b', 'new')]), held, () => true, take);
assert.deepEqual(log.splice(0), ['depth a', 'depth b', 'begin', 'next'], 'only what the app has not got, or was changed');

got = [];
let on = true;
await buildNative(door([() => ((on = false), fail())]), ask(4), held, () => on, take);
assert.equal(got.length, 0, 'a replaced build ends quietly');
await assert.rejects(buildNative(door([fail]), ask(5), held, () => true, take), 'otherwise the worker is asked');

// a newer request waits for the older one's hand-over, so its depth file cannot be forgotten by it
let now = 6;
let letGo = () => {};
const slow: VoidDoor = { depth: async (k) => void log.push(`depth ${k}`), begin: (b) => (log.push(`begin ${b.length > 0}`), new Promise<void>((r) => (letGo = r))), next: async () => news({ run: 7, finished: true }) };
log.length = 0;
const one = buildNative(slow, ask(6, []), new Map(), () => now === 6, take);
await new Promise((r) => setTimeout(r));
now = 7;
const two = buildNative(slow, ask(7, [depth('c')]), new Map(), () => now === 7, take);
await new Promise((r) => setTimeout(r));
assert.deepEqual(log, ['begin true']);
letGo();
await one;
await new Promise((r) => setTimeout(r));
assert.deepEqual(log, ['begin true', 'depth c', 'begin true']);
letGo();
await two;
console.log('voidnative: ok');
