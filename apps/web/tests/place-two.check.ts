/// <reference types="node" />
// One person trims and places scans while another types the survey: two real engines, the real room client and the
// real server code on this computer. Set OLD_WASM to a folder with an older engine build (cave_wasm.js and its .wasm)
// to also check a teammate whose app is not updated.
// Run with: npm run test:placetwo   (needs src/wasm, made by npm run dev or build)
import { createServer } from 'node:http';
import { generateKeyPairSync } from 'node:crypto';
import { readFileSync } from 'node:fs';
import { pathToFileURL } from 'node:url';
import { openDb } from '../../server/src/db.ts';
import { handleApi } from '../../server/src/api.ts';
import { makeDeviceKeys } from '../src/lib/room-crypto.ts';
import { RoomClient } from '../src/lib/room-client.ts';

let bad = 0;
let good = 0;
const ok = (c: boolean, m: string) => {
  if (c) good++;
  else bad++;
  console.log(c ? 'ok  ' : 'FAIL', m);
};
const sleep = (ms: number) => new Promise((r) => setTimeout(r, ms));
const until = async (f: () => boolean, ms = 8000) => {
  const t = Date.now();
  while (!f() && Date.now() - t < ms) await sleep(10);
  return f();
};

const HERE = new URL('../src/wasm/', import.meta.url);
const load = async (who: string, dir: URL = HERE) => {
  const m: any = await import(new URL(`cave_wasm.js?${who}`, dir).href);
  m.initSync({ module: readFileSync(new URL('cave_wasm_bg.wasm', dir)) });
  return m;
};
const [typist, scanner, third] = [await load('typist'), await load('scanner'), await load('third')];

const db = openDb(':memory:');
const whoIs = async () => ({ email: 'a@example.com', name: 'a', provider: null, subject: '' });
const server = createServer((q, s) => void handleApi({ db, adminEmail: 'a@example.com', passKey: generateKeyPairSync('ed25519').privateKey, publicUrl: 'http://127.0.0.1', mailer: { url: '', key: '' }, whoIs } as any, q, s));
await new Promise<void>((r) => server.listen(0, '127.0.0.1', r));
const base = `http://127.0.0.1:${(server.address() as any).port}`;
const device = async () => {
  const k = await makeDeviceKeys();
  const r = await fetch(base + '/api/devices', { method: 'POST', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify({ publicKey: k.publicKey }) });
  return { id: (await r.json()).device.id as string, privateKey: k.privateKey, publicKey: k.publicKey };
};
const kept = new Map<any, Map<string, any>>();
function client(e: any, dev: any, status: string[], more: object = {}) {
  const k = kept.get(e) ?? new Map();
  kept.set(e, k);
  const engine = { roomId: e.room_id, setRoomId: e.set_room_id, outbox: e.sync_outbox, apply: e.sync_apply, snapshot: e.sync_snapshot, load: e.sync_load };
  return new RoomClient({
    base, fetch, engine, device: dev,
    loadKeySeen: async () => null,
    saveKeySeen: async () => {},
    loadPending: async (c: string) => { const o = k.get('p' + c) ?? []; k.delete('p' + c); return o; },
    savePending: async (c: string, _w: string, l: any[]) => void (l.length ? k.set('p' + c, [...l]) : k.delete('p' + c)),
    loadSynced: async (c: string) => k.get('s' + c) ?? null,
    saveSynced: async (c: string, h: string) => void k.set('s' + c, h),
    saveQuarantine: async () => {},
    onStatus: (s: string) => status.push(s),
    ...more,
  } as any);
}

const trips = (e: any) => JSON.parse(e.notebook_trips());
const page = (e: any, trip: string) => JSON.parse(e.notebook_page(trip));
/** Types one shot the way the Notebook does: the row, then each reading. */
const shot = (e: any, trip: string, a: string, b: string, d: number, az: number, inc = 0): string => {
  const had = new Set(page(e, trip).rows.map((r: any) => r.shot));
  const r = e.notebook_add_shot(trip, a, b, false);
  if (r !== 'ok') throw new Error(`${a}-${b}: ${r}`);
  const id = page(e, trip).rows.find((q: any) => q.shot && !had.has(q.shot)).shot;
  for (const [f, v] of [['distance', d], ['az_fs', az], ['inc_fs', inc]]) e.notebook_set_reading(id, f, String(v));
  return id;
};
const list = (e: any) => JSON.parse(e.sketch_list(false)) as any[];
const one = (e: any, id: string) => list(e).find((k) => k.id === id);
const state = (e: any, id: string) => one(e, id)?.state.state;
const known = (e: any, id: string) => one(e, id)?.names.filter((n: any) => n.known).length;
const whole = (e: any) => JSON.stringify((JSON.parse(e.sync_snapshot()) as any[]).map((o) => JSON.stringify(o)).sort());
const same = (a: any, b: any) => whole(a) === whole(b) && a.sketch_list(false) === b.sketch_list(false);
const must = (r: string) => { if (r !== 'ok') throw new Error(r); };
/** Loops a sketch at `x` on a page and says it is a plan. */
const sketch = (e: any, p: string, x = 0): string => {
  const r: string = e.sketch_add(p, JSON.stringify([[x, 0], [x + 900, 0], [x + 900, 600], [x, 600]]), 1, 'plan', '');
  if (!r.startsWith('ok:')) throw new Error(r);
  return r.slice(3);
};
const pin = (e: any, k: string, n: string, x: number, y: number) => must(e.sketch_set_pin(k, n, x, y));

// --- a shared cave, both live
typist.new_cave('Two People Cave', 'Trip A', 'm');
const tripA = trips(typist)[0].id;
shot(typist, tripA, 'A1', 'A2', 10, 90);
shot(typist, tripA, 'A2', 'A3', 8, 45);
shot(typist, tripA, 'A3', 'A4', 12, 80);
const [d1, d2] = [await device(), await device()];
const s1: string[] = [];
let s2: string[] = [];
const c1 = client(typist, d1, s1);
await c1.open();
await until(() => s1.includes('synced'));
scanner.new_cave('x', 'x', 'm');
scanner.sync_load(typist.sync_snapshot());
scanner.set_room_id(typist.room_id());
scanner.sync_outbox();
let c2 = client(scanner, d2, s2);
await c2.open();
await until(() => s2.includes('synced'));
ok(whole(typist) === whole(scanner), 'both people have the same cave');

// --- placing scans ahead of the survey
const B = sketch(scanner, 'B/p1.png');
pin(scanner, B, 'B1', 100, 100);
pin(scanner, B, 'b2', 400, 100);
pin(scanner, B, 'B3', 400, 400);
ok(await until(() => one(typist, B)?.names.length === 3 && same(typist, scanner)), 'the typist sees the sketch and its three stations');
ok(state(typist, B) === 'waiting' && !one(scanner, B).spot, 'it waits: no station is surveyed yet');
const tripB = JSON.parse(JSON.stringify(typist.notebook_new_trip('Trip B')));
shot(typist, tripB, 'A2', 'B1', 5, 180);
ok(await until(() => known(scanner, B) === 1) && !one(scanner, B).spot, 'B1 typed: one of three known, still waiting');
const b12 = shot(typist, tripB, 'B1', 'B2', 9, 90);
ok(await until(() => state(scanner, B) === 'placed' && same(typist, scanner)), 'B2 typed: the sketch appears for the person placing scans');
shot(typist, tripB, 'B2', 'B3', 9, 180);
ok(await until(() => known(scanner, B) === 3 && same(typist, scanner)), 'B3 typed: all three stations are found');
const spot0 = JSON.stringify(one(scanner, B).spot);
typist.notebook_set_reading(b12, 'distance', '11');
ok(await until(() => JSON.stringify(one(scanner, B).spot) !== spot0 && same(typist, scanner)), 'a corrected distance moves the sketch on both screens');

// --- at the same moment
const [C, D] = [sketch(scanner, 'C/p1.png'), sketch(typist, 'D/p1.png')];
pin(scanner, C, 'A1', 1, 1);
pin(typist, D, 'A2', 2, 2);
ok(await until(() => list(typist).length === 3 && same(typist, scanner)) && known(typist, C) === 1 && known(scanner, D) === 1, 'two different sketches at once: both kept');
pin(scanner, C, 'A2', 50, 1);
pin(typist, C, 'A3', 50, 60);
ok(await until(() => one(typist, C).names.length === 3 && same(typist, scanner)), 'two people on one sketch: both stations kept');
pin(scanner, C, 'A1', 111, 1);
pin(typist, C, 'A1', 222, 2);
await sleep(1500);
ok(await until(() => same(typist, scanner)) && one(typist, C).names.filter((n: any) => n.label === 'A1').length === 1, 'both move the same point: one point, in the same spot for both');
pin(scanner, C, 'A4', 9, 9);
await until(() => same(typist, scanner));
const rows = page(typist, tripB).rows.length;
shot(typist, tripB, 'B3', 'B4', 4, 90);
await until(() => same(typist, scanner));
scanner.undo('place');
ok(await until(() => one(typist, C).names.length === 3 && same(typist, scanner)) && page(typist, tripB).rows.length > rows, 'Undo takes back only your own click, never the other person\'s shot');

// --- far ahead and offline, then back
c2.stop();
await sleep(100);
const ahead: string[] = [];
for (let i = 0; i < 40; i++) {
  const k = sketch(scanner, `E/${i}.png`);
  ahead.push(k);
  pin(scanner, k, `E${i + 1}`, 10, 10);
  pin(scanner, k, `E${i + 2}`, 300, 10);
}
const tripE = typist.notebook_new_trip('Trip E');
shot(typist, tripE, 'A4', 'E1', 3, 0);
for (let i = 1; i <= 20; i++) shot(typist, tripE, `E${i}`, `E${i + 1}`, 5 + (i % 4), (i * 37) % 360, (i % 5) * 4);
s2 = [];
c2 = client(scanner, d2, s2);
await c2.open();
await until(() => s2.includes('synced'));
const placed = (e: any) => list(e).filter((k) => ahead.includes(k.id) && k.state.state === 'placed').length;
ok(await until(() => list(typist).length === 43 && same(typist, scanner), 20000), 'all 40 sketches made offline arrive, and both copies are identical');
ok(placed(typist) === 20 && placed(scanner) === 20, `the 20 whose stations are typed are placed, the rest wait (${placed(typist)}, ${placed(scanner)})`);
for (let i = 21; i <= 40; i++) shot(typist, tripE, `E${i}`, `E${i + 1}`, 6, (i * 53) % 360);
ok(await until(() => placed(scanner) === 40 && same(typist, scanner), 20000), 'typing the rest places the other 20 as they arrive');
third.new_cave('x', 'x', 'm');
third.sync_load(typist.sync_snapshot());
ok(third.sketch_list(false) === typist.sketch_list(false), 'a third person opening the cave later sees the same');

// --- a survey taken away
typist.notebook_remove_trip(tripE);
ok(await until(() => placed(scanner) === 0 && same(typist, scanner)) && ahead.every((k) => one(scanner, k)), 'deleting the trip sends its sketches back to waiting: none is lost');
c1.stop();
c2.stop();
await sleep(100);

// --- any order, with repeats
{
  let r = 12345;
  const rnd = (n: number) => (r = (r * 1103515245 + 12345) & 0x7fffffff) % n;
  const RUNS = 100;
  let diff = 0;
  typist.new_cave('Base', 'T', 'm');
  const t0 = trips(typist)[0].id;
  const seed = typist.sync_snapshot();
  for (let run = 0; run < RUNS; run++) {
    for (const e of [typist, scanner, third]) {
      e.new_cave('x', 'x', 'm');
      e.sync_load(seed);
      e.sync_outbox();
    }
    const all: any[] = [];
    const made: string[] = [];
    let n = 1;
    for (let i = 0; i < 12; i++) {
      if (rnd(2)) {
        shot(typist, t0, `A${n}`, `A${n + 1}`, 3 + rnd(9), rnd(360), rnd(40) - 20);
        n++;
      }
      const e = rnd(3) ? scanner : typist;
      if (!made.length || !rnd(4)) {
        made.push(sketch(scanner, 'p.png', made.length * 1000));
        const o = scanner.sync_outbox();
        typist.sync_apply(o);
        all.push(...JSON.parse(o));
      }
      const k = made[rnd(made.length)];
      e.sketch_set_pin(k, `A${1 + rnd(12)}`, rnd(900), rnd(600));
      if (!rnd(5)) e.undo('place');
    }
    const [a, b] = [JSON.parse(typist.sync_outbox()), JSON.parse(scanner.sync_outbox())];
    all.push(...a, ...b);
    typist.sync_apply(JSON.stringify(b));
    scanner.sync_apply(JSON.stringify(a));
    const mix = [...all, ...all.filter(() => rnd(4) === 0)];
    for (let i = mix.length - 1; i > 0; i--) {
      const j = rnd(i + 1);
      [mix[i], mix[j]] = [mix[j], mix[i]];
    }
    third.sync_apply(JSON.stringify(mix));
    if (!same(typist, scanner) || !same(typist, third)) diff++;
  }
  ok(diff === 0, `three copies given the edits in different orders end identical (${RUNS - diff} of ${RUNS})`);
}

// --- a teammate whose app is not updated
if (process.env.OLD_WASM) {
  const dir = pathToFileURL(process.env.OLD_WASM.replace(/\/?$/, '/'));
  const [old, late] = [await load('old', dir), await load('late')];
  ok(typeof old.sketch_list !== 'function', 'the older engine really has no sketches');
  typist.new_cave('V', 'T', 'm');
  const t = trips(typist)[0].id;
  typist.sync_outbox();
  old.new_cave('x', 'x', 'm');
  old.sync_load(typist.sync_snapshot());
  const n = page(old, t).rows.length;
  shot(typist, t, 'A1', 'A2', 5, 5);
  const k = sketch(typist, 'p.png');
  pin(typist, k, 'A1', 1, 1);
  pin(typist, k, 'A2', 300, 1);
  old.sync_apply(typist.sync_outbox());
  ok(page(old, t).rows.length > n, 'it takes a survey shot sent together with a sketch');
  late.new_cave('x', 'x', 'm');
  late.sync_load(old.sync_snapshot());
  ok(late.sketch_list(false) === typist.sketch_list(false), 'it passes the sketch on whole');
  old.new_cave('x', 'x', 'm');
  ok(old.sync_load(typist.sync_snapshot()) === 'ok', 'it opens a cave that holds a sketch');
}
server.close();
console.log(`\n${good} passed, ${bad} failed`);
process.exit(bad ? 1 : 0);
