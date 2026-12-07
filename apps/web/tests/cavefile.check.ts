import { readFileSync } from 'node:fs';
import { deflateRawSync, inflateRawSync } from 'node:zlib';
import { EXT, pack, unpack } from '../src/lib/cavefile.ts';
import { isCaveFile, salvageCaveDb, setCaveDb, type Codec, type Sqlite3 } from '../src/lib/cavedb.ts';
import { unzip } from '../src/lib/unzip.ts';
import { damageLikeARealFailure, randomFrom } from '../src/lib/practice-damage.ts';
import { opPages, pageSizeOf } from '../src/lib/sqlite-leaves.ts';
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

// a large cave saves: 200,000 ops is past what one function call takes as arguments in every browser
{
  const many = 200_000;
  const ops = Array.from({ length: many }, (_, i) => [i + 1, '7', String(i + 1), '1', 'set', 'StationLabel', '0000000000000000000000000000000A', 1, '{"v":{"Text":"x"}}', hash(1), null]);
  const big = { ...image, users: [], actors: [], txns: [['7', '1', '', '', 'map', null, null, null, many, null]], ops, checkpoints: [], quarantine: [], head: many };
  let saved: Uint8Array | null = null;
  try {
    saved = await pack({ name: 'big', image: JSON.stringify(big) });
  } catch (e) {
    ok(false, `a cave of ${many} ops is saved (${e instanceof Error ? e.message : String(e)})`);
  }
  const bigBack = saved ? await unpack(saved) : null;
  const read = bigBack && !('error' in bigBack) ? (JSON.parse(bigBack.image) as { head: number; ops: unknown[] }) : null;
  ok(!!read && read.ops.length === many && read.head === many, 'a large cave reads back whole, numbered to its last op');
}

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

// a database damaged inside (the container still unpacks: it has a length, not a checksum) is refused with a reason,
// never opened as a smaller or an empty cave
{
  const big = { ...image, users: [], actors: [], txns: [['7', '1', '', '', 'map', null, null, null, 4000, null]], ops: Array.from({ length: 4000 }, (_, i) => [i + 1, '7', String(i + 1), '1', 'set', 'StationLabel', '0000000000000000000000000000000A', 1, `{"v":{"Text":"station ${i}"}}`, hash(1), null]), checkpoints: [], quarantine: [], head: 4000 };
  const good = codec.unpack(await pack({ name: 'd', image: JSON.stringify(big) }));
  const pageSize = (good[16] << 8) | good[17] || 65536;
  let refused = 0, opened = 0, short = 0, unreadable = 0, garbled = 0, unsaid = 0, fewest = 4000;
  // every page, one at a time, overwritten with junk (the first keeps its 100-byte file header)
  for (let page = 0; page * pageSize < good.length; page++) {
    const hurt = good.slice();
    for (let k = page === 0 ? 100 : 0; k < pageSize; k++) hurt[page * pageSize + k] = (k * 31 + page) & 255;
    const r = await unpack(codec.pack(hurt));
    if (r && 'error' in r) {
      refused++;
      // what recovery can still read out of it: everything but the rows on the damaged page itself
      const got = await salvageCaveDb(codec.pack(hurt));
      if ('error' in got) unreadable++;
      else {
        const ops = (JSON.parse(got.image) as { ops: (string | number)[][] }).ops;
        const whole = ops.every((o) => o[8] === `{"v":{"Text":"station ${Number(o[0]) - 1}"}}`);
        if (!whole) garbled++;
        fewest = Math.min(fewest, ops.length);
        if (ops.length < 4000 && !got.short.includes('cave_ops')) unsaid++;
      }
    } else if (r) {
      opened++;
      if ((JSON.parse(r.image) as { ops: unknown[] }).ops.length !== 4000) short++;
    }
  }
  ok(refused > 0 && short === 0, `a damaged page is refused (${refused} refused, ${opened} unaffected), and no cave opens with ops missing (${short})`);
  ok(unreadable === 0, `every damaged file can still be read for recovery (${unreadable} could not)`);
  ok(fewest >= 4000 - 400, `recovery reads all but the damaged page's rows (at worst ${fewest} of 4000)`);
  ok(garbled === 0 && unsaid === 0, `what it reads is the rows as written, and it says when rows are missing (${garbled} garbled, ${unsaid} unsaid)`);
}

// the worst damage: the page that says what tables there are is gone, so SQLite cannot open the file at all. The rows
// are still on their pages, a long one (a drawn line, spread over several pages) included.
{
  const long = `{"v":{"Text":"${'wall '.repeat(5000)}"}}`;
  const rows = Array.from({ length: 300 }, (_, i) => [i + 1, BIG, String(i + 1), '1', 'set', 'StationLabel', '0000000000000000000000000000000A', 1, i === 150 ? long : `{"v":{"Text":"s${i}"}}`, hash(i % 90), i % 2 ? 1700000000000 : null]);
  const file = { ...image, users: [], actors: [], txns: [[BIG, '1', '', '', 'map', null, null, null, 300, null]], ops: rows, checkpoints: [], quarantine: [], head: 300 };
  const plain = codec.unpack(await pack({ name: 'Deep', image: JSON.stringify(file) })).slice();
  const size = (plain[16] << 8) | plain[17] || 65536;
  for (let k = 100; k < size; k++) plain[k] = 0xee;
  const closed = await unpack(codec.pack(plain));
  ok(!!closed && 'error' in closed, 'a file whose first page is gone does not open');
  const got = await salvageCaveDb(codec.pack(plain));
  ok(!('error' in got), 'but recovery still reads it');
  if (!('error' in got)) {
    const back = (JSON.parse(got.image) as { ops: (string | number | null)[][] }).ops;
    ok(back.length === 300 && JSON.stringify(back) === JSON.stringify(rows), 'every op comes back exactly as written: the largest u64, a row over several pages, nulls');
    ok(got.short.includes('cave_ops'), 'and it says the table could not be read as a table');
  }
}

// the practice cave's damage: random, realistic, in the newest part of the log, and never more than recovery can read
{
  const big = { ...image, users: [], actors: [], txns: [['7', '1', '', '', 'map', null, null, null, 4000, null]], ops: Array.from({ length: 4000 }, (_, i) => [i + 1, '7', String(i + 1), '1', 'set', 'StationLabel', '0000000000000000000000000000000A', 1, `{"v":{"Text":"station ${i}"}}`, hash(1), null]), checkpoints: [], quarantine: [], head: 4000 };
  const good = codec.unpack(await pack({ name: 'p', image: JSON.stringify(big) }));
  const size = pageSizeOf(good);
  const pages = opPages(good);
  ok(pages.length > 10 && pages[pages.length - 1].last === 4000, 'the pages of the log are found, the newest last');
  const newest = new Set(pages.slice(-2).map((p) => p.page));
  const said = new Set<string>();
  let outside = 0, unchanged = 0, unread = 0, fewest = 4000, refused = 0;
  for (let seed = 1; seed <= 60; seed++) {
    const hurt = good.slice();
    said.add(damageLikeARealFailure(hurt, randomFrom(seed)).replace(/\d+/g, 'n'));
    let changed = 0;
    for (let i = 0; i < hurt.length; i++) if (hurt[i] !== good[i]) { changed++; if (!newest.has(Math.floor(i / size))) outside++; }
    if (!changed) unchanged++;
    const again = good.slice();
    damageLikeARealFailure(again, randomFrom(seed));
    ok(again.every((b, i) => b === hurt[i]), `seed ${seed} damages the same way every time`);
    const r = await unpack(codec.pack(hurt));
    if (r && 'error' in r) refused++;
    const got = await salvageCaveDb(codec.pack(hurt));
    if ('error' in got) unread++;
    else fewest = Math.min(fewest, (JSON.parse(got.image) as { ops: unknown[] }).ops.length);
  }
  ok(outside === 0, `the damage stays on the newest pages of the log (${outside} bytes elsewhere)`);
  // (a lost sector that held only unused space changes nothing: the practice cave draws again until the check finds damage)
  ok(unchanged <= 10, `most draws change the file (${unchanged} of 60 did not)`);
  ok(said.size >= 4, `the kinds of damage vary: ${[...said].join(' | ')}`);
  ok(refused > 20, `it is real damage: the file is refused as it is (${refused} of 60)`);
  ok(unread === 0 && fewest >= 4000 - 200, `and recovery still reads all but what was hit (at worst ${fewest} of 4000, ${unread} unreadable)`);
}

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

// ---- a file from a newer CaveCAD keeps what this version does not read (spec D4) ---------------------------------
{
  // an ordinary file of this version needs nothing carried
  ok(!!back && !('error' in back) && back.carry === null && back.caveId === 'cave-1', 'a file of this version is rebuilt from its tables, and says which cave it is');

  // what a newer version may add without locking older ones out: a table, a nullable column, rows this version leaves out,
  // a newer layout number
  const newer = new sq.oo1.DB(':memory:');
  const from = codec.unpack(bytes);
  const at = sq.wasm.allocFromTypedArray(from);
  sq.capi.sqlite3_deserialize(newer.pointer!, 'main', at, from.length, from.length, sq.capi.SQLITE_DESERIALIZE_FREEONCLOSE | sq.capi.SQLITE_DESERIALIZE_RESIZEABLE);
  newer.exec(`
    CREATE TABLE milestones (id TEXT PRIMARY KEY, label TEXT NOT NULL) STRICT;
    INSERT INTO milestones VALUES ('m1', 'Published 2027');
    ALTER TABLE txns ADD COLUMN mood TEXT;
    UPDATE txns SET mood = 'careful' WHERE label = 'draw-line';
    INSERT INTO asset_checks VALUES ('scans/p1.png', 12, 'abc');
    PRAGMA user_version = 3;
  `);
  const newerFile = codec.pack(sq.capi.sqlite3_js_db_export(newer));
  newer.close();

  const opened = await unpack(newerFile);
  ok(!!opened && !('error' in opened) && opened.carry !== null, 'a file holding more than this version reads is carried whole');
  if (opened && !('error' in opened)) {
    ok(JSON.stringify(JSON.parse(opened.image)) === imageText, 'and what this version does read is the same');
    // this version edits it: one more transaction and op, a renamed person
    const edited = JSON.parse(opened.image) as typeof image;
    edited.txns.push(['7', '11', '', '', 'map', null, null, null, 1, null]);
    edited.ops.push([4, '7', '11', '11', 'set', 'StationLabel', '0000000000000000000000000000000A', 1, '{"v":{"Text":"y"}}', hash(4), null]);
    edited.users[0][2] = 'Samantha';
    edited.head = 4;
    const saved = await pack({ name: 'Truitt', image: JSON.stringify(edited), carry: opened.carry });
    const after = new sq.oo1.DB(':memory:');
    const plain = codec.unpack(saved);
    const ptr = sq.wasm.allocFromTypedArray(plain);
    sq.capi.sqlite3_deserialize(after.pointer!, 'main', ptr, plain.length, plain.length, sq.capi.SQLITE_DESERIALIZE_FREEONCLOSE | sq.capi.SQLITE_DESERIALIZE_RESIZEABLE);
    ok(after.selectValue("SELECT label FROM milestones WHERE id = 'm1'") === 'Published 2027', 'a table this version does not know is still there');
    ok(after.selectValue("SELECT mood FROM txns WHERE label = 'draw-line'") === 'careful', 'a column this version does not know keeps its values');
    ok(after.selectValue("SELECT sha256 FROM asset_checks WHERE path = 'scans/p1.png'") === 'abc', 'the asset checks are kept');
    ok(Number(after.selectValue('PRAGMA user_version')) === 3, 'the newer layout number is kept');
    ok(Number(after.selectValue('SELECT count(*) FROM cave_ops')) === 4 && Number(after.selectValue('SELECT count(*) FROM quarantine')) === 1, 'the new op is added, nothing is doubled');
    ok(after.selectValue("SELECT name FROM users WHERE user_id = 'u-1'") === 'Samantha', 'a row this version changed is updated');
    after.close();
    const again = await unpack(saved);
    ok(!!again && !('error' in again) && JSON.stringify(JSON.parse(again.image)) === JSON.stringify(edited) && again.carry !== null, 'it reads back with the edit, still carried');
    // saved without the carry (what this version did before), the newer data would be gone: the check above is not vacuous
    const lost = await unpack(await pack({ name: 'Truitt', image: JSON.stringify(edited) }));
    ok(!!lost && !('error' in lost) && lost.carry === null, 'without the carry the file is this version only');
  }
}

if (bad) process.exit(1);
console.log('cavefile ok');
