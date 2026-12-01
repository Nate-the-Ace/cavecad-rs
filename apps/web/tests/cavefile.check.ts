import { readFileSync } from 'node:fs';
import { deflateRawSync, inflateRawSync } from 'node:zlib';
import { EXT, pack, unpack } from '../src/lib/cavefile.ts';
import { isCaveFile, setCaveDb, type Codec, type Sqlite3 } from '../src/lib/cavedb.ts';
import { unzip } from '../src/lib/unzip.ts';
import { zip } from '../src/lib/zip.ts';
// the node build of sqlite-wasm is picked by the package's exports
import sqliteInit from '@sqlite.org/sqlite-wasm';

let bad = 0;
const ok = (c: boolean, m: string) => { if (!c) { bad++; console.log('FAIL', m); } };

// The schema is the Rust one (crates/cave-oplog), read from its source so the two cannot drift. Everything else the engine
// does (hashes, transactions, checks) is tested in Rust; here the SQL plumbing is what is checked: the image goes into the
// tables and comes back the same, u64 values included, and the container wraps it.
const rust = readFileSync(new URL('../../../crates/cave-oplog/src/lib.rs', import.meta.url), 'utf8');
const schema = /pub const SCHEMA_SQL: &str = "([\s\S]*?)";\n/.exec(rust)![1];
const codec: Codec = {
  schema: () => schema,
  formatVersion: () => 2,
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

const hash = (n: number) => String(n).padStart(2, '0').repeat(32);
const BIG = '18446744073709551615'; // the largest u64 an actor can be
const image = {
  meta: { format_version: '2', min_reader: '2', min_writer: '2', cave_id: 'cave-1', name: 'Truitt', generator: 'cavecad-rs test' },
  users: [['u-1', 'guest', 'Sam', 'Sam', '']],
  actors: [[BIG, 'u-1', 'Sam', 'iPad', 1700000000000, 1700000000001]],
  txns: [[BIG, '5', 'draw-line', '', 'map', '5', null, null, 2, 1700000000000], ['7', '9', 'undo', '', 'map', null, BIG, '5', 1, null]],
  ops: [
    [1, BIG, '5', '5', 'create', '', '0000000000000000000000000000000A', 1, '{"k":"Station"}', hash(1), 1700000000000],
    [2, BIG, '6', '5', 'set', 'StationLabel', '0000000000000000000000000000000A', 1, '{"v":{"Text":"café – notes"}}', hash(2), 1700000000000],
    [3, '7', '9', '9', 'set', 'StationLabel', '0000000000000000000000000000000A', 1, '{"v":{"Text":"x"}}', hash(3), null],
  ],
  checkpoints: [[3, 3, hash(9), 1700000000000]],
  quarantine: [['a different change under the same stamp', '["raw"]']],
  snapshot: null,
  head: 3,
};
const imageText = JSON.stringify(image);
ok(EXT === '.cavecad', 'the extension');

// the file is a compressed container around a SQLite database
const bytes = await pack({ name: 'Truitt', image: imageText });
ok(isCaveFile(bytes) && bytes[0] === 0x43, 'a CaveCAD file is the compressed container');
const back = await unpack(bytes);
ok(!!back && !('error' in back), 'it reads back');
if (back && !('error' in back)) {
  ok(JSON.stringify(JSON.parse(back.image)) === imageText, 'the tables come back exactly: accents, the largest u64, nulls, hashes');
  ok(back.manifest.name === 'Truitt', 'the name is kept');
  ok(back.scans.length === 0 && back.surface === null, 'no scans or surface inside the database');
}

// numbering never goes back: a pruned row leaves its number used
const pruned = { ...image, ops: [image.ops[2]], head: 3 };
const prunedBack = await unpack(await pack({ name: 'p', image: JSON.stringify(pruned) }));
ok(!!prunedBack && !('error' in prunedBack) && (JSON.parse(prunedBack.image) as { head: number }).head === 3, 'the highest row number is kept');

// sending a cave as one file: the package zipped, the database inside it, scans beside it
const png = new Uint8Array([137, 80, 78, 71, 0, 1, 2, 255, 254, 0, 0, 7]);
const pkg = await pack({ name: 'Truitt', image: imageText, scans: [{ path: '2024 Scans/Team A/page 1.png', data: png }] });
ok(pkg[0] === 0x50 && pkg[1] === 0x4b, 'a package to send is a zip');
const inside = await unzip(pkg);
ok(!!inside && inside.some((f) => f.name === 'Truitt.cavecad' && isCaveFile(f.data)) && inside.some((f) => f.name === 'scans/2024 Scans/Team A/page 1.png'), 'the database and the scans are separate files in it');
const pkgBack = await unpack(pkg);
ok(!!pkgBack && !('error' in pkgBack) && JSON.stringify(JSON.parse(pkgBack.image)) === imageText, 'the package reads back');
if (pkgBack && !('error' in pkgBack)) ok(pkgBack.scans.length === 1 && pkgBack.scans[0].path === '2024 Scans/Team A/page 1.png' && pkgBack.scans[0].data.join() === png.join() && pkgBack.manifest.scans.length === 1, 'a scan comes back byte for byte, under its own path');

ok((await unpack(new Uint8Array([1, 2, 3, 4]))) === null, 'junk is not a CaveCAD file');
ok((await unpack(zip([{ name: 'readme.txt', data: new TextEncoder().encode('hi') }]))) === null, 'a zip that is not a cave is not a CaveCAD file');

// a damaged container is refused with a reason, not a crash
const dm = await unpack(bytes.slice(0, bytes.length - 12));
ok(!!dm && 'error' in dm, 'a cut-short file is refused with a reason');

// some other SQLite database is refused, not crashed on
const sq = (await sqliteInit()) as Sqlite3;
const other = new sq.oo1.DB(':memory:');
other.exec('CREATE TABLE t (x)');
const otherBytes = sq.capi.sqlite3_js_db_export(other);
other.close();
const o = await unpack(otherBytes);
ok(!!o && 'error' in o, 'another SQLite database is refused with a reason');

// a zip made by another tool: deflated entries read too
const deflated = await (async () => {
  const raw = new TextEncoder().encode(imageText.repeat(20));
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
const withSurf = await unpack(await pack({ name: 's', image: imageText, surface: { record: sRec, photo: sPhoto, elevation: sElev } }));
ok(!!withSurf && !('error' in withSurf) && !!withSurf.surface && withSurf.surface.record === sRec && withSurf.surface.photo?.join() === '1,2,3' && withSurf.surface.elevation?.join() === '4,5', 'surface parts come back byte for byte');
if (withSurf && !('error' in withSurf)) {
  const paths = (withSurf.manifest.surface ?? []).map((e) => `${e.path}:${e.bytes}`).sort().join();
  ok(paths === 'surface/elevation.tif:2,surface/photo.jpg:3,surface/surface.json:11', 'manifest lists the surface parts with sizes');
}
const noSurfBack = await unpack(await pack({ name: 's', image: imageText }));
ok(!!noSurfBack && !('error' in noSurfBack) && noSurfBack.surface === null, 'a file without surface unpacks with surface null');

if (bad) process.exit(1);
console.log('cavefile ok');
