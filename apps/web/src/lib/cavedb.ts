// The cave file: an operation log in SQLite (crates/cave-oplog has the layout and every rule; spec
// docs/superpowers/specs/2026-12-01-oplog-format-v2-design.md). SQLite runs here (sqlite-wasm); everything that is not plain
// SQL (hashes, transactions, checks, compression) is the Rust engine's, so the browser and the desktop app write exactly
// what the native store reads. This file only moves the engine's "image" (the file's tables as JSON) in and out of SQL.
//
// Kept free of the engine and of the browser so it runs under node for tests: the app hands in the codec
// (cavedb-browser.ts) and the SQLite loader.

import type sqlite3InitModule from '@sqlite.org/sqlite-wasm';
import { metaOnPages, opsOnPages } from './sqlite-leaves.ts';

export type Sqlite3 = Awaited<ReturnType<typeof sqlite3InitModule>>;

/** What the Rust engine provides to the file (cave-wasm `oplog_*`). */
export interface Codec {
  /** The schema SQL (every table, the pragmas, the triggers). */
  schema(): string;
  formatVersion(): number;
  /** A SQLite database as the compressed `.cavecad` container. */
  pack(sqlite: Uint8Array): Uint8Array;
  /** The database inside a `.cavecad` (container or bare); throws with the reason when damaged or too new. */
  unpack(bytes: Uint8Array): Uint8Array;
  /**
   * The file whole again when its self-repair trailer rebuilt damaged parts (crates/cave-shield); empty when there is
   * nothing to do. `unpack` mends as it reads: this is for writing the mended file back where the damaged one is kept.
   */
  heal?(bytes: Uint8Array): Uint8Array;
}

let codec: Codec | null = null;
let loader: (() => Promise<Sqlite3>) | null = null;
let loaded: Promise<Sqlite3> | null = null;

/** Where the app says how the file is packed (the engine) and where SQLite comes from. */
export function setCaveDb(c: Codec, load: () => Promise<Sqlite3>): void {
  codec = c;
  loader = load;
  loaded = null;
}

async function sqlite(): Promise<Sqlite3> {
  if (!loader || !codec) throw new Error('the cave file reader is not set up');
  loaded ??= loader();
  return loaded;
}

/** The SQLite database inside a cave file's bytes (the engine's unpacking; throws with the reason when it cannot). */
export function databaseOf(bytes: Uint8Array): Uint8Array {
  if (!codec) throw new Error('the cave file reader is not set up');
  return codec.unpack(bytes);
}

/** A SQLite database as a cave file's bytes (the engine's packing). */
export function caveFileOf(database: Uint8Array): Uint8Array {
  if (!codec) throw new Error('the cave file reader is not set up');
  return codec.pack(database);
}

/**
 * A kept cave file that has damage its own self-repair trailer could rebuild, as the whole file to keep in its place;
 * null when the file is as it was written (or is beyond what the trailer can do: then Repair is for it).
 */
export function healedFile(bytes: Uint8Array): Uint8Array | null {
  try {
    const healed = codec?.heal?.(bytes);
    return healed && healed.length ? healed : null;
  } catch {
    return null;
  }
}

const startsWith = (bytes: Uint8Array, magic: string): boolean => {
  if (bytes.length < magic.length) return false;
  for (let i = 0; i < magic.length; i++) if (bytes[i] !== magic.charCodeAt(i)) return false;
  return true;
};

/**
 * True for the bytes of a CaveCAD file: the compressed container (`CAVECAD\0`), or a bare SQLite database. A container
 * whose first bytes are damaged still counts when it ends in a self-repair trailer (the engine's unpacking mends it).
 */
export function isCaveFile(bytes: Uint8Array): boolean {
  return startsWith(bytes, 'CAVECAD\0') || startsWith(bytes, 'SQLite format 3\0') || (bytes.length > 72 && startsWith(bytes.subarray(bytes.length - 36), 'CAVEGRD\0'));
}

/** u64 values arrive as text and are kept as the same bits in SQLite's signed integer. */
const sg = (u: string | null): string | null => (u === null ? null : BigInt.asIntN(64, BigInt(u)).toString());
const us = (s: string | null): string | null => (s === null ? null : BigInt.asUintN(64, BigInt(s)).toString());
const unhex = (h: string): Uint8Array => Uint8Array.from(h.match(/../g) ?? [], (b) => parseInt(b, 16));
const hex = (b: Uint8Array): string => Array.from(b, (x) => x.toString(16).padStart(2, '0')).join('');

type Row = (string | number | null)[];
interface Image {
  meta: Record<string, string>;
  users: Row[];
  actors: Row[];
  txns: Row[];
  ops: Row[];
  checkpoints: Row[];
  quarantine: Row[];
  snapshot: (string | number)[] | null;
  head: number;
}

type Db = InstanceType<Sqlite3['oo1']['DB']>;

/** Loads a SQLite database's bytes into an open (empty) connection. False when SQLite will not take them. */
function loadInto(s: Sqlite3, db: Db, plain: Uint8Array): boolean {
  const p = s.wasm.allocFromTypedArray(plain);
  return s.capi.sqlite3_deserialize(db.pointer!, 'main', p, plain.length, plain.length, s.capi.SQLITE_DESERIALIZE_FREEONCLOSE | s.capi.SQLITE_DESERIALIZE_RESIZEABLE) === 0;
}

const thing = (r: Row): string => `${r[0]}\n${r[1]}\n${r[2]}`;
const THINGS = "SELECT type, name, sql FROM sqlite_master WHERE name NOT LIKE 'sqlite_%'";
let ours: Set<string> | null = null;

/** Every table, index and trigger this version's schema makes, as SQLite records them. */
function ownThings(s: Sqlite3, c: Codec): Set<string> {
  if (ours) return ours;
  const db = new s.oo1.DB(':memory:');
  try {
    db.exec(c.schema());
    ours = new Set((db.selectArrays(THINGS) as Row[]).map(thing));
    return ours;
  } finally {
    db.close();
  }
}

/**
 * True when the database holds something this version's image does not carry: a table, column, index or trigger a newer
 * CaveCAD added, a newer layout number, or rows in a table the image leaves out (`asset_checks`). Such a file is saved by
 * adding to its own database (`carry`), never by building a new one, so none of that is lost (spec D4).
 */
function holdsMore(s: Sqlite3, c: Codec, db: Db): boolean {
  const known = ownThings(s, c);
  if ((db.selectArrays(THINGS) as Row[]).some((r) => !known.has(thing(r)))) return true;
  if (Number(db.selectValue('PRAGMA user_version')) !== c.formatVersion()) return true;
  try {
    return Number(db.selectValue('SELECT count(*) FROM asset_checks')) > 0;
  } catch {
    return false; // no such table
  }
}

/**
 * The bytes of a cave file holding this image (the engine's `fileImage`). `carry` is the database the cave was opened from
 * when it held more than the image does (`readCaveDb` gives it): the image is then written into that database, so what a
 * newer CaveCAD put there stays as it was. Only for the cave that was opened from it.
 */
export async function writeCaveDb(imageJson: string, carry: Uint8Array | null = null): Promise<Uint8Array> {
  const s = await sqlite();
  const c = codec!;
  const img = JSON.parse(imageJson) as Image;
  const db = new s.oo1.DB(':memory:');
  try {
    let layout: number | null = null;
    if (carry) {
      if (!loadInto(s, db, carry)) throw new Error('the file this cave was opened from can no longer be read');
      layout = Number(db.selectValue('PRAGMA user_version'));
    }
    db.exec(c.schema()); // makes only what is missing
    if (layout !== null) db.exec(`PRAGMA user_version = ${Math.trunc(layout)}`); // a newer file keeps its own layout number
    db.exec('BEGIN');
    const run = (sql: string, rows: Row[], map: (r: Row) => unknown[]) => {
      if (!rows.length) return;
      const st = db.prepare(sql);
      try {
        for (const r of rows) st.bind(map(r) as never).stepReset();
      } finally {
        st.finalize();
      }
    };
    // Rows already in a carried database are updated in the columns this version knows and otherwise left alone; an op row
    // is never rewritten (the log is append-only), so one already there is skipped. In a new database nothing conflicts.
    const skip = carry ? ' ON CONFLICT DO NOTHING' : '';
    for (const [k, v] of Object.entries(img.meta)) db.exec({ sql: 'INSERT INTO meta (key, value) VALUES (?, ?) ON CONFLICT(key) DO UPDATE SET value = excluded.value', bind: [k, v] });
    run('INSERT INTO users (user_id, kind, name, guest_name, member_id) VALUES (?,?,?,?,?) ON CONFLICT(user_id) DO UPDATE SET kind = excluded.kind, name = excluded.name, guest_name = excluded.guest_name, member_id = excluded.member_id', img.users, (r) => r);
    run('INSERT INTO actors (actor, user_id, name, device, first_seen, seen_at) VALUES (?,?,?,?,?,?) ON CONFLICT(actor) DO UPDATE SET user_id = excluded.user_id, name = excluded.name, device = excluded.device, first_seen = excluded.first_seen, seen_at = excluded.seen_at', img.actors, (r) => [sg(r[0] as string), r[1], r[2], r[3], r[4], r[5]]);
    run('INSERT INTO txns (actor, txn, label, detail, scope, grp, undoes_actor, undoes_txn, n_ops, recorded_at) VALUES (?,?,?,?,?,?,?,?,?,?) ON CONFLICT(actor, txn) DO UPDATE SET label = excluded.label, detail = excluded.detail, scope = excluded.scope, grp = excluded.grp, undoes_actor = excluded.undoes_actor, undoes_txn = excluded.undoes_txn, n_ops = excluded.n_ops, recorded_at = excluded.recorded_at', img.txns, (r) => [sg(r[0] as string), sg(r[1] as string), r[2], r[3], r[4], sg(r[5] as string | null), sg(r[6] as string | null), sg(r[7] as string | null), r[8], r[9]]);
    run(`INSERT INTO cave_ops (n, actor, clock, txn, kind, field, target_id, pv, payload, op_hash, recorded_at) VALUES (?,?,?,?,?,?,?,?,?,?,?)${skip}`, img.ops, (r) => [r[0], sg(r[1] as string), sg(r[2] as string), sg(r[3] as string), r[4], r[5], r[6], r[7], r[8], unhex(r[9] as string), r[10]]);
    run(`INSERT INTO checkpoints (up_to_n, op_count, set_hash, created_at) VALUES (?,?,?,?)${skip}`, img.checkpoints, (r) => [r[0], r[1], unhex(r[2] as string), r[3]]);
    // quarantine only grows: the rows a carried database has are the first of the image's
    const kept = carry ? Number(db.selectValue('SELECT count(*) FROM quarantine')) : 0;
    run('INSERT INTO quarantine (reason, raw) VALUES (?,?)', img.quarantine.slice(kept), (r) => r);
    if (img.snapshot) db.exec({ sql: 'INSERT INTO cave_snapshot (id, up_to, payload, pruned_count, pruned_set_hash) VALUES (1,?,?,?,?) ON CONFLICT(id) DO UPDATE SET up_to = excluded.up_to, payload = excluded.payload, pruned_count = excluded.pruned_count, pruned_set_hash = excluded.pruned_set_hash', bind: [img.snapshot[0], img.snapshot[1], img.snapshot[2], unhex(img.snapshot[3] as string)] });
    // the numbering never goes back: a pruned row's number is not reused
    // (a loop, not Math.max(...rows): one argument per op overflows the call stack on a large cave)
    let head = img.head;
    for (const r of img.ops) head = Math.max(head, Number(r[0]));
    if (head > 0) db.exec({ sql: "INSERT OR REPLACE INTO sqlite_sequence (name, seq) VALUES ('cave_ops', ?)", bind: [head] });
    db.exec('COMMIT');
    return c.pack(s.capi.sqlite3_js_db_export(db));
  } finally {
    db.close();
  }
}

/** What reading a cave file gives: its tables, its name and id, and the database itself when a save must add to it. */
export interface CaveDbRead {
  /** The file's tables as the engine's image JSON. */
  image: string;
  name: string;
  /** `meta.cave_id`: two files are copies of one cave only when these are equal ('' when the file has none). */
  caveId: string;
  /** The database, when it holds more than the image carries (see `writeCaveDb`); otherwise null. */
  carry: Uint8Array | null;
}

/** Reads a cave file (compressed or bare), or says why not. */
export async function readCaveDb(bytes: Uint8Array): Promise<CaveDbRead | { error: string }> {
  const s = await sqlite();
  const c = codec!;
  let plain: Uint8Array;
  try {
    plain = c.unpack(bytes); // the container's compression, or the bare database as it is
  } catch (e) {
    return { error: e instanceof Error ? e.message : String(e) };
  }
  const db = new s.oo1.DB(':memory:');
  try {
    return await readTables(s, c, db, plain);
  } catch (e) {
    return { error: `This is not a readable CaveCAD file (${e instanceof Error ? e.message : String(e)}).` };
  } finally {
    db.close();
  }
}

/** What could still be read out of a damaged cave file: its tables as far as they go, and which of them came up short. */
export interface CaveDbSalvage {
  /** The tables as the engine's image JSON. Not a sound file: give it to the engine's `recoverImage`, not to `syncLoadImage`. */
  image: string;
  name: string;
  /** The tables that could not be read whole (`cave_ops` among them when changes are missing). */
  short: string[];
}

/**
 * Reads whatever a damaged cave file still holds, for recovery. Where `readCaveDb` refuses a damaged database, this goes
 * on: each table is read as far as it can be, and the operations are read from both ends and then one by one across the
 * damaged stretch, so only the rows on the damaged pages themselves are missing. Says why not only when the file cannot
 * be unpacked or is not a SQLite database at all.
 */
export async function salvageCaveDb(bytes: Uint8Array): Promise<CaveDbSalvage | { error: string }> {
  const s = await sqlite();
  const c = codec!;
  let plain: Uint8Array;
  try {
    plain = c.unpack(bytes);
  } catch (e) {
    return { error: e instanceof Error ? e.message : String(e) };
  }
  const db = new s.oo1.DB(':memory:');
  try {
    const short = new Set<string>();
    // rows read straight off the pages: what is left when a table cannot be walked at all (sqlite-leaves.ts)
    const onPages = opsOnPages(plain);
    const loaded = loadInto(s, db, plain);
    if (!loaded && !onPages.length) return { error: 'This is not a CaveCAD file.' };
    // SQLite's own check of the pages: a file that fails it is damaged in its structure even when every row still reads
    try {
      if ((db.selectArrays('PRAGMA quick_check(1)') as [string][])[0]?.[0] !== 'ok') short.add('file');
    } catch {
      short.add('file');
    }
    /** Rows of a query as far as they can be stepped through. */
    const upTo = (sql: string, bind: unknown[] = []): Row[] => {
      const rows: Row[] = [];
      let st;
      try {
        st = db.prepare(sql);
        if (bind.length) st.bind(bind as never);
        while (st.step()) rows.push(st.get([]) as Row);
      } catch {
        /* the damaged page: what came before it is kept */
      } finally {
        try {
          st?.finalize();
        } catch {
          /* already gone */
        }
      }
      return rows;
    };
    const all = (sql: string): Row[] => {
      const table = / FROM (\w+)/.exec(sql)![1];
      if (table === 'cave_ops') return ops(sql);
      try {
        return db.selectArrays(sql) as Row[];
      } catch {
        short.add(table);
        return upTo(sql);
      }
    };
    const ops = (sql: string): Row[] => {
      // A row is told by what it is (who made it, when, and its hash), never by its number: damage can leave rows with
      // no number or with another row's. Every distinct row found is kept; the engine numbers the ones that lost theirs.
      const found = new Map<string, Row>();
      const keep = (row: Row) => {
        const sig = `${row[1]}:${row[2]}:${row[9]}`;
        if (!found.has(sig)) found.set(sig, row);
      };
      /** Takes a row SQLite read (one whose numbers cannot be read as numbers is past using). */
      const add = (r0: Row) => {
        try {
          keep(asImage(r0));
        } catch {
          short.add('cave_ops');
        }
      };
      const asImage = (r0: Row): Row => [Number(r0[0]) > 0 ? r0[0] : 0, us(r0[1] as string), us(r0[2] as string), us(r0[3] as string), r0[4], r0[5], r0[6], r0[7], r0[8], (r0[9] as unknown) instanceof Uint8Array ? hex(r0[9] as unknown as Uint8Array) : '', r0[10]];
      let whole = false;
      try {
        for (const r0 of db.selectArrays(sql) as Row[]) add(r0);
        whole = true;
      } catch {
        /* walked below */
      }
      if (!whole) {
        // from the start until the damage, from the end back until the damage, then row by row across the stretch between
        // (a lookup by number reaches a row on a sound page beyond a damaged one)
        const fwd = upTo(sql);
        const back = upTo(sql.replace('ORDER BY n', 'ORDER BY n DESC'));
        for (const r0 of [...fwd, ...back]) add(r0);
        const from = Number(fwd[fwd.length - 1]?.[0] ?? 0) + 1;
        const to = Number(back[back.length - 1]?.[0] ?? 0) - 1;
        for (let n = from; n <= to && n - from < 200_000; n++) {
          const one = upTo(sql.replace('ORDER BY n', 'WHERE n = ?'), [n])[0];
          if (one) add(one);
        }
      }
      // and whatever the pages hold that the table did not give (a row read by SQLite is kept as SQLite read it)
      const before = found.size;
      for (const row of onPages) keep(row);
      if (!whole || found.size > before) short.add('cave_ops');
      opsDone = [...found.values()].sort((x, y) => Number(x[0]) - Number(y[0]));
      return [];
    };
    /** The operations as the image has them, when they had to be put together from pieces (then `ops` gives none). */
    let opsDone: Row[] | null = null;
    let meta: Record<string, string> = {};
    try {
      meta = Object.fromEntries(db.selectArrays('SELECT key, value FROM meta') as [string, string][]);
    } catch {
      short.add('meta');
      meta = { ...metaOnPages(plain), ...Object.fromEntries(upTo('SELECT key, value FROM meta') as [string, string][]) };
    }
    // enough for the engine to take the tables in; a recovered cave is written out as this version's file anyway
    meta.format_version ??= String(c.formatVersion());
    let head = 0;
    try {
      head = Number(db.selectValue("SELECT coalesce((SELECT seq FROM sqlite_sequence WHERE name = 'cave_ops'), 0)") ?? 0);
    } catch {
      /* the rows' own numbers will do */
    }
    const img = imageOf(meta, all, head);
    if (opsDone) img.ops = (opsDone as Row[]).filter((row) => typeof row[9] === 'string' && (row[9] as string).length === 64);
    for (const r of img.ops) img.head = Math.max(img.head, Number(r[0]));
    return { image: JSON.stringify(img), name: meta.name ?? '', short: [...short] };
  } catch (e) {
    return { error: `Nothing could be read from this file (${e instanceof Error ? e.message : String(e)}).` };
  } finally {
    db.close();
  }
}

/** The image of a cave file's tables, read with `all` (which decides what a table that cannot be read gives). */
function imageOf(meta: Record<string, string>, all: (sql: string) => Row[], head: number): Image {
  const blob = (v: unknown): string => (v instanceof Uint8Array ? hex(v) : '');
  return {
    meta,
    users: all('SELECT user_id, kind, name, guest_name, member_id FROM users'),
    actors: all('SELECT CAST(actor AS TEXT), user_id, name, device, first_seen, seen_at FROM actors').map((r) => [us(r[0] as string), ...r.slice(1)]),
    txns: all('SELECT CAST(actor AS TEXT), CAST(txn AS TEXT), label, detail, scope, CAST(grp AS TEXT), CAST(undoes_actor AS TEXT), CAST(undoes_txn AS TEXT), n_ops, recorded_at FROM txns').map((r) => [us(r[0] as string), us(r[1] as string), r[2], r[3], r[4], us(r[5] as string | null), us(r[6] as string | null), us(r[7] as string | null), r[8], r[9]]),
    ops: all('SELECT n, CAST(actor AS TEXT), CAST(clock AS TEXT), CAST(txn AS TEXT), kind, field, target_id, pv, payload, op_hash, recorded_at FROM cave_ops ORDER BY n').map((r) => [r[0], us(r[1] as string), us(r[2] as string), us(r[3] as string), r[4], r[5], r[6], r[7], r[8], blob(r[9]), r[10]]),
    checkpoints: all('SELECT up_to_n, op_count, set_hash, created_at FROM checkpoints ORDER BY up_to_n').map((r) => [r[0], r[1], blob(r[2]), r[3]]),
    quarantine: all('SELECT reason, raw FROM quarantine ORDER BY n'),
    snapshot: ((): (string | number)[] | null => {
      const r = all('SELECT up_to, payload, pruned_count, pruned_set_hash FROM cave_snapshot WHERE id = 1')[0];
      return r ? [r[0] as number, r[1] as string, r[2] as number, blob(r[3])] : null;
    })(),
    head,
  };
}

async function readTables(s: Sqlite3, c: Codec, db: Db, plain: Uint8Array): Promise<CaveDbRead | { error: string }> {
  {
    if (!loadInto(s, db, plain)) return { error: 'This is not a CaveCAD file.' };
    // (the bytes began as a cave file's do, or they would not have got here: what cannot be read now is damage)
    const DAMAGED = 'This cave file is damaged: it can no longer be opened as it is.';
    let tables: Set<string>;
    let meta: Record<string, string>;
    try {
      tables = new Set((db.selectArrays("SELECT name FROM sqlite_master WHERE type = 'table'") as [string][]).map((r) => r[0]));
    } catch {
      return { error: DAMAGED };
    }
    if (!tables.has('meta')) return { error: tables.size ? 'This is not a CaveCAD file.' : DAMAGED };
    try {
      meta = Object.fromEntries(db.selectArrays('SELECT key, value FROM meta') as [string, string][]);
    } catch {
      return { error: DAMAGED };
    }
    if (!(Number(meta.format_version) >= 2)) return { error: 'This cave was made by an earlier test version of CaveCAD and cannot be opened.' };
    // A damaged database must be refused, never read as a smaller cave: an error from here on reaches the caller (which
    // then falls back to the copy kept before), and SQLite's own check of the pages comes first because a damaged table
    // can also read short without any error.
    const sound = db.selectArrays('PRAGMA quick_check(1)') as [string][];
    if (sound[0]?.[0] !== 'ok') return { error: `This cave file is damaged (${sound[0]?.[0] ?? 'it cannot be checked'}).` };
    /** A table's rows; none only when the file has no such table (an older layout of this format). */
    const all = (sql: string): Row[] => (tables.has(/ FROM (\w+)/.exec(sql)![1]) ? (db.selectArrays(sql) as Row[]) : []);
    const img = imageOf(meta, all, tables.has('sqlite_sequence') ? Number(db.selectValue("SELECT coalesce((SELECT seq FROM sqlite_sequence WHERE name = 'cave_ops'), 0)") ?? 0) : 0);
    // (a copy: `plain` may be the caller's own bytes)
    return { image: JSON.stringify(img), name: meta.name ?? '', caveId: meta.cave_id ?? '', carry: holdsMore(s, c, db) ? plain.slice() : null };
  }
}
