import { EXT, VERSION, pack, unpack } from '../src/lib/cavefile.ts';
import { isCaveFile, setCaveDb, type Codec, type Sqlite3 } from '../src/lib/cavedb.ts';
import { unzip } from '../src/lib/unzip.ts';
import { zip } from '../src/lib/zip.ts';
import { deflateRawSync, inflateRawSync } from 'node:zlib';
// the node build of sqlite-wasm is picked by the package's exports
import sqliteInit from '@sqlite.org/sqlite-wasm';

let bad = 0;
const ok = (c: boolean, m: string) => { if (!c) { bad++; console.log('FAIL', m); } };

// The engine's row codec is Rust (crates/cave-oplog, tested there). Here a stand-in with the same shape, so the SQL
// plumbing (schema, numbering, u64 as signed bits, snapshot, versions) is what is checked.
let formatVersion = 1;
const codec: Codec = {
  schema: () => `CREATE TABLE IF NOT EXISTS meta (key TEXT PRIMARY KEY, value TEXT NOT NULL);
CREATE TABLE IF NOT EXISTS cave_ops (cave_id TEXT NOT NULL, n INTEGER NOT NULL, actor INTEGER NOT NULL, clock INTEGER NOT NULL, kind TEXT NOT NULL, field TEXT NOT NULL DEFAULT '', target_id TEXT NOT NULL, payload TEXT NOT NULL, PRIMARY KEY (cave_id, n), UNIQUE (cave_id, actor, clock, kind, target_id, field));
CREATE TABLE IF NOT EXISTS cave_snapshot (cave_id TEXT PRIMARY KEY, up_to INTEGER NOT NULL, payload TEXT NOT NULL);`,
  formatVersion: () => formatVersion,
  encode: (ops) => JSON.stringify((JSON.parse(ops) as { a: string; c: string; id: string; p: string }[]).map((o) => [o.a, o.c, 'set', 'F', o.id, o.p])),
  decode: (rows) => JSON.stringify((JSON.parse(rows) as string[][]).map(([a, c, , , id, p]) => ({ a, c, id, p }))),
  // the container is Rust (crates/cave-oplog/src/container.rs); this stand-in has its magic and a real deflate
  pack: (db) => new Uint8Array([...new TextEncoder().encode('CAVECAD\0'), ...deflateRawSync(db)]),
  unpack: (b) => {
    if (b[0] === 0x53) return b; // a bare SQLite database
    try {
      return new Uint8Array(inflateRawSync(b.subarray(8)));
    } catch {
      throw new Error('the file is damaged');
    }
  },
};
setCaveDb(codec, async () => (await sqliteInit()) as Sqlite3);

const ops = [
  { a: '18446744073709551615', c: '1', id: 's1', p: '{"v":"café – notes"}' }, // the biggest actor a u64 holds
  { a: '1', c: '18446744073709551614', id: 's2', p: '{"v":2}' },
  { a: '1', c: '2', id: 's2', p: '{"v":3}' },
];
const cave = JSON.stringify(ops);
const png = new Uint8Array([137, 80, 78, 71, 0, 1, 2, 255, 254, 0, 0, 7]);
ok(EXT === '.cavecad', 'the extension');

// the file is a SQLite database holding the ops, and nothing else
const bytes = await pack({ name: 'Truitt', app: 'cavecad-rs test', cave, caveId: 'cave-1' });
ok(isCaveFile(bytes) && bytes[0] === 0x43, 'a CaveCAD file is the compressed container');
ok(bytes.length < 40_000, 'and it is small');
const back = await unpack(bytes);
ok(!!back && !('error' in back), 'it reads back');
if (back && !('error' in back)) {
  ok(back.cave === cave, 'the ops come back exactly, accents and the largest u64 included');
  ok(back.manifest.name === 'Truitt' && back.manifest.app === 'cavecad-rs test', 'the name and the generator that wrote it are kept');
  ok(back.scans.length === 0 && back.surface === null, 'no scans or surface inside the database');
}

// sending a cave as one file: the package zipped, the database inside it, scans beside it
const pkg = await pack({ name: 'Truitt', app: 't', cave, scans: [{ path: '2024 Scans/Team A/page 1.png', data: png }] });
ok(pkg[0] === 0x50 && pkg[1] === 0x4b, 'a package to send is a zip');
const inside = await unzip(pkg);
ok(!!inside && inside.some((f) => f.name === 'Truitt.cavecad' && isCaveFile(f.data)) && inside.some((f) => f.name === 'scans/2024 Scans/Team A/page 1.png'), 'the database and the scans are separate files in it');
const pkgBack = await unpack(pkg);
ok(!!pkgBack && !('error' in pkgBack) && pkgBack.cave === cave, 'the package reads back');
if (pkgBack && !('error' in pkgBack)) ok(pkgBack.scans.length === 1 && pkgBack.scans[0].path === '2024 Scans/Team A/page 1.png' && pkgBack.scans[0].data.join() === png.join() && pkgBack.manifest.scans.length === 1, 'a scan comes back byte for byte, under its own path');

// an older file (manifest.json + cave.json in a zip) is still read
const enc = new TextEncoder();
const legacy = zip([
  { name: 'manifest.json', data: enc.encode(JSON.stringify({ format: 'cavecad', version: VERSION, app: 'old', name: 'Old', savedAt: '', scans: [] })) },
  { name: 'cave.json', data: enc.encode(cave) },
]);
const oldBack = await unpack(legacy);
ok(!!oldBack && !('error' in oldBack) && oldBack.cave === cave && oldBack.manifest.name === 'Old', 'an older zip file still opens');

ok((await unpack(new Uint8Array([1, 2, 3, 4]))) === null, 'junk is not a CaveCAD file');
ok((await unpack(zip([{ name: 'readme.txt', data: enc.encode('hi') }]))) === null, 'a zip that is not a cave is not a CaveCAD file');

// a damaged container is refused with a reason, not a crash
const damaged = bytes.slice(0, bytes.length - 12);
const dm = await unpack(damaged);
ok(!!dm && 'error' in dm, 'a cut-short file is refused with a reason');

// some other SQLite database is refused, not crashed on
const sq = (await sqliteInit()) as Sqlite3;
const other = new sq.oo1.DB(':memory:');
other.exec('CREATE TABLE t (x)');
const otherBytes = sq.capi.sqlite3_js_db_export(other);
other.close();
const o = await unpack(otherBytes);
ok(!!o && 'error' in o, 'another SQLite database is refused with a reason');

// a file from a newer version is refused with a reason
formatVersion = 2;
const future = await pack({ name: 'x', app: 'later', cave });
formatVersion = 1;
const f = await unpack(future);
ok(!!f && 'error' in f && /newer/.test(f.error), 'a file from a newer version is refused with a reason');

// a snapshot cache in the file is read first and the rows after it replayed
{
  const withSnap = new sq.oo1.DB(':memory:');
  const ds = codec.unpack(await pack({ name: 'x', app: 't', cave }));
  const p = sq.wasm.allocFromTypedArray(ds);
  sq.capi.sqlite3_deserialize(withSnap.pointer!, 'main', p, ds.length, ds.length, sq.capi.SQLITE_DESERIALIZE_FREEONCLOSE | sq.capi.SQLITE_DESERIALIZE_RESIZEABLE);
  withSnap.exec({ sql: 'INSERT INTO cave_snapshot (cave_id, up_to, payload) SELECT value, 2, ? FROM meta WHERE key = ?', bind: [JSON.stringify([ops[0], ops[1]]), 'cave_id'] });
  const snapBytes = sq.capi.sqlite3_js_db_export(withSnap);
  withSnap.close();
  const r = await unpack(snapBytes);
  ok(!!r && !('error' in r) && (JSON.parse(r.cave) as unknown[]).length === 3, 'snapshot ops plus the rows after it');
}

// a zip made by another tool: deflated entries read too
const deflated = await (async () => {
  const raw = new TextEncoder().encode(cave.repeat(20));
  const cs = new Blob([raw]).stream().pipeThrough(new CompressionStream('deflate-raw'));
  const data = new Uint8Array(await new Response(cs).arrayBuffer());
  const stored = zip([{ name: 'a.txt', data: raw }]);
  // patch the stored zip's one entry into a deflated one: method 8, sizes, crc stay for the raw data
  const v = new DataView(stored.buffer);
  const name = 5;
  const out = new Uint8Array(stored.length - raw.length + data.length);
  out.set(stored.subarray(0, 30 + name), 0);
  out.set(data, 30 + name);
  const rest = stored.subarray(30 + name + raw.length);
  out.set(rest, 30 + name + data.length);
  const o = new DataView(out.buffer);
  o.setUint16(8, 8, true);
  o.setUint32(18, data.length, true);
  const cen = 30 + name + data.length;
  o.setUint16(cen + 10, 8, true);
  o.setUint32(cen + 20, data.length, true);
  o.setUint32(cen + 24, raw.length, true);
  const endAt = out.length - 22;
  o.setUint32(endAt + 16, cen, true);
  void v;
  return { zipped: out, raw };
})();
const got = await unzip(deflated.zipped);
ok(!!got && got.length === 1 && new TextDecoder().decode(got[0].data) === new TextDecoder().decode(deflated.raw), 'deflated entries are read');

// surface parts travel beside the database in a package
const sRec = '{"zone":16}', sPhoto = new Uint8Array([1, 2, 3]), sElev = new Uint8Array([4, 5]);
const withSurf = await unpack(await pack({ name: 's', app: 't', cave, surface: { record: sRec, photo: sPhoto, elevation: sElev } }));
ok(!!withSurf && !('error' in withSurf) && !!withSurf.surface && withSurf.surface.record === sRec && withSurf.surface.photo?.join() === '1,2,3' && withSurf.surface.elevation?.join() === '4,5', 'surface parts come back byte for byte');
if (withSurf && !('error' in withSurf)) {
  const paths = (withSurf.manifest.surface ?? []).map((e) => `${e.path}:${e.bytes}`).sort().join();
  ok(paths === 'surface/elevation.tif:2,surface/photo.jpg:3,surface/surface.json:11', 'manifest lists the surface parts with sizes');
}
const noSurfBack = await unpack(await pack({ name: 's', app: 't', cave }));
ok(!!noSurfBack && !('error' in noSurfBack) && noSurfBack.surface === null, 'a file without surface unpacks with surface null');

if (bad) process.exit(1);
console.log('cavefile ok');
