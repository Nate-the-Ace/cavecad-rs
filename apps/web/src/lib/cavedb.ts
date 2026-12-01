// The cave file: an operation log in SQLite (crates/cave-oplog has the layout and every rule; spec
// docs/superpowers/specs/2026-12-01-oplog-format-v2-design.md). SQLite runs here (sqlite-wasm); everything that is not plain
// SQL (hashes, transactions, checks, compression) is the Rust engine's, so the browser and the desktop app write exactly
// what the native store reads. This file only moves the engine's "image" (the file's tables as JSON) in and out of SQL.
//
// Kept free of the engine and of the browser so it runs under node for tests: the app hands in the codec
// (cavedb-browser.ts) and the SQLite loader.

import type sqlite3InitModule from '@sqlite.org/sqlite-wasm';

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

const startsWith = (bytes: Uint8Array, magic: string): boolean => {
  if (bytes.length < magic.length) return false;
  for (let i = 0; i < magic.length; i++) if (bytes[i] !== magic.charCodeAt(i)) return false;
  return true;
};

/** True for the bytes of a CaveCAD file: the compressed container (`CAVECAD\0`), or a bare SQLite database. */
export function isCaveFile(bytes: Uint8Array): boolean {
  return startsWith(bytes, 'CAVECAD\0') || startsWith(bytes, 'SQLite format 3\0');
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

/** The bytes of a cave file holding this image (the engine's `fileImage`). */
export async function writeCaveDb(imageJson: string): Promise<Uint8Array> {
  const s = await sqlite();
  const c = codec!;
  const img = JSON.parse(imageJson) as Image;
  const db = new s.oo1.DB(':memory:');
  try {
    db.exec(c.schema());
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
    for (const [k, v] of Object.entries(img.meta)) db.exec({ sql: 'INSERT OR REPLACE INTO meta (key, value) VALUES (?, ?)', bind: [k, v] });
    run('INSERT INTO users (user_id, kind, name, guest_name, member_id) VALUES (?,?,?,?,?)', img.users, (r) => r);
    run('INSERT INTO actors (actor, user_id, name, device, first_seen, seen_at) VALUES (?,?,?,?,?,?)', img.actors, (r) => [sg(r[0] as string), r[1], r[2], r[3], r[4], r[5]]);
    run('INSERT INTO txns (actor, txn, label, detail, scope, grp, undoes_actor, undoes_txn, n_ops, recorded_at) VALUES (?,?,?,?,?,?,?,?,?,?)', img.txns, (r) => [sg(r[0] as string), sg(r[1] as string), r[2], r[3], r[4], sg(r[5] as string | null), sg(r[6] as string | null), sg(r[7] as string | null), r[8], r[9]]);
    run('INSERT INTO cave_ops (n, actor, clock, txn, kind, field, target_id, pv, payload, op_hash, recorded_at) VALUES (?,?,?,?,?,?,?,?,?,?,?)', img.ops, (r) => [r[0], sg(r[1] as string), sg(r[2] as string), sg(r[3] as string), r[4], r[5], r[6], r[7], r[8], unhex(r[9] as string), r[10]]);
    run('INSERT INTO checkpoints (up_to_n, op_count, set_hash, created_at) VALUES (?,?,?,?)', img.checkpoints, (r) => [r[0], r[1], unhex(r[2] as string), r[3]]);
    run('INSERT INTO quarantine (reason, raw) VALUES (?,?)', img.quarantine, (r) => r);
    if (img.snapshot) db.exec({ sql: 'INSERT INTO cave_snapshot (id, up_to, payload, pruned_count, pruned_set_hash) VALUES (1,?,?,?,?)', bind: [img.snapshot[0], img.snapshot[1], img.snapshot[2], unhex(img.snapshot[3] as string)] });
    // the numbering never goes back: a pruned row's number is not reused
    if (img.head > 0) db.exec({ sql: "INSERT OR REPLACE INTO sqlite_sequence (name, seq) VALUES ('cave_ops', ?)", bind: [Math.max(img.head, ...img.ops.map((r) => Number(r[0])), 0)] });
    db.exec('COMMIT');
    return c.pack(s.capi.sqlite3_js_db_export(db));
  } finally {
    db.close();
  }
}

/** Reads a cave file (compressed or bare): its tables as the engine's image JSON, plus its name, or why not. */
export async function readCaveDb(bytes: Uint8Array): Promise<{ image: string; name: string } | { error: string }> {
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
    return await readTables(s, db, plain);
  } catch (e) {
    return { error: `This is not a readable CaveCAD file (${e instanceof Error ? e.message : String(e)}).` };
  } finally {
    db.close();
  }
}

async function readTables(s: Sqlite3, db: InstanceType<Sqlite3['oo1']['DB']>, plain: Uint8Array): Promise<{ image: string; name: string } | { error: string }> {
  {
    const p = s.wasm.allocFromTypedArray(plain);
    const rc = s.capi.sqlite3_deserialize(db.pointer!, 'main', p, plain.length, plain.length, s.capi.SQLITE_DESERIALIZE_FREEONCLOSE | s.capi.SQLITE_DESERIALIZE_RESIZEABLE);
    if (rc !== 0) return { error: 'This is not a CaveCAD file.' };
    const all = (sql: string): Row[] => {
      try {
        return db.selectArrays(sql) as Row[];
      } catch {
        return [];
      }
    };
    let meta: Record<string, string>;
    try {
      meta = Object.fromEntries(db.selectArrays('SELECT key, value FROM meta') as [string, string][]);
    } catch {
      return { error: 'This is not a CaveCAD file.' };
    }
    if (!(Number(meta.format_version) >= 2)) return { error: 'This cave was made by an earlier test version of CaveCAD and cannot be opened.' };
    const img: Image = {
      meta,
      users: all('SELECT user_id, kind, name, guest_name, member_id FROM users'),
      actors: all('SELECT CAST(actor AS TEXT), user_id, name, device, first_seen, seen_at FROM actors').map((r) => [us(r[0] as string), ...r.slice(1)]),
      txns: all('SELECT CAST(actor AS TEXT), CAST(txn AS TEXT), label, detail, scope, CAST(grp AS TEXT), CAST(undoes_actor AS TEXT), CAST(undoes_txn AS TEXT), n_ops, recorded_at FROM txns').map((r) => [us(r[0] as string), us(r[1] as string), r[2], r[3], r[4], us(r[5] as string | null), us(r[6] as string | null), us(r[7] as string | null), r[8], r[9]]),
      ops: all('SELECT n, CAST(actor AS TEXT), CAST(clock AS TEXT), CAST(txn AS TEXT), kind, field, target_id, pv, payload, op_hash, recorded_at FROM cave_ops ORDER BY n').map((r) => [r[0], us(r[1] as string), us(r[2] as string), us(r[3] as string), r[4], r[5], r[6], r[7], r[8], hex(r[9] as unknown as Uint8Array), r[10]]),
      checkpoints: all('SELECT up_to_n, op_count, set_hash, created_at FROM checkpoints ORDER BY up_to_n').map((r) => [r[0], r[1], hex(r[2] as unknown as Uint8Array), r[3]]),
      quarantine: all('SELECT reason, raw FROM quarantine ORDER BY n'),
      snapshot: ((): (string | number)[] | null => {
        const r = all('SELECT up_to, payload, pruned_count, pruned_set_hash FROM cave_snapshot WHERE id = 1')[0];
        return r ? [r[0] as number, r[1] as string, r[2] as number, hex(r[3] as unknown as Uint8Array)] : null;
      })(),
      head: ((): number => {
        try {
          return Number(db.selectValue("SELECT coalesce((SELECT seq FROM sqlite_sequence WHERE name = 'cave_ops'), 0)") ?? 0);
        } catch {
          return 0; // no row has ever been numbered
        }
      })(),
    };
    return { image: JSON.stringify(img), name: meta.name ?? '' };
  }
}
