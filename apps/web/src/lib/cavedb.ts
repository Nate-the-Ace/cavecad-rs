// The cave file: an operation log in SQLite (crates/cave-oplog has the layout and the rules, spec
// docs/superpowers/specs/2026-11-29-free-tier-and-oplog-design.md). SQLite runs here (sqlite-wasm); the rows are
// made and read by the Rust engine, so the browser and the desktop app write exactly what the native store reads.
//
// Kept free of the engine and of the browser so it runs under node for tests: the app hands in the codec
// (cavedb-browser.ts) and the SQLite loader.

import type sqlite3InitModule from '@sqlite.org/sqlite-wasm';

export type Sqlite3 = Awaited<ReturnType<typeof sqlite3InitModule>>;

/** What the Rust engine does with rows (cave-wasm `oplog_*`). Ops are JSON text as `syncSnapshot` gives. */
export interface Codec {
  schema(): string;
  formatVersion(): number;
  /** Ops as a JSON array of `[actor, clock, kind, field, target_id, payload]` (actor and clock as text); `error: ...` on failure. */
  encode(ops: string): string;
  /** The reverse; `error: ...` on failure. */
  decode(rows: string): string;
  /** A SQLite database as the compressed `.cavecad` container. */
  pack(sqlite: Uint8Array): Uint8Array;
  /** The database inside a `.cavecad` (container or bare); throws with the reason when damaged or too new. */
  unpack(bytes: Uint8Array): Uint8Array;
}

let codec: Codec | null = null;
let loader: (() => Promise<Sqlite3>) | null = null;
let loaded: Promise<Sqlite3> | null = null;

/** Where the app says how rows are made (the engine) and where SQLite comes from. */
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

/** actor and clock are u64 in the engine, kept as the same bits in SQLite's signed integer. */
const toSigned = (u: string): string => BigInt.asIntN(64, BigInt(u)).toString();
const toUnsigned = (s: string): string => BigInt.asUintN(64, BigInt(s)).toString();

export interface FileMeta {
  /** The cave's own id (the same in every copy of the cave). */
  caveId: string;
  name: string;
  /** The app version that wrote it (the generator rules). */
  generator: string;
}

/** The bytes of a cave file holding `ops` (JSON text) and these settings. */
export async function writeCaveDb(meta: FileMeta, ops: string): Promise<Uint8Array> {
  const s = await sqlite();
  const c = codec!;
  const rows = c.encode(ops);
  if (rows.startsWith('error:')) throw new Error(rows.replace(/^error: /, ''));
  const list = JSON.parse(rows) as [string, string, string, string, string, string][];
  const db = new s.oo1.DB(':memory:');
  try {
    db.exec(c.schema());
    db.exec('BEGIN');
    for (const [k, v] of [['format_version', String(c.formatVersion())], ['cave_id', meta.caveId], ['name', meta.name], ['generator', meta.generator]]) {
      db.exec({ sql: 'INSERT OR REPLACE INTO meta (key, value) VALUES (?, ?)', bind: [k, v] });
    }
    const st = db.prepare('INSERT OR IGNORE INTO cave_ops (cave_id, n, actor, clock, kind, field, target_id, payload) VALUES (?,?,?,?,?,?,?,?)');
    try {
      let n = 0;
      for (const [actor, clock, kind, field, target, payload] of list) {
        n++;
        st.bind([meta.caveId, n, toSigned(actor), toSigned(clock), kind, field, target, payload]).stepReset();
      }
    } finally {
      st.finalize();
    }
    db.exec('COMMIT');
    return c.pack(s.capi.sqlite3_js_db_export(db));
  } finally {
    db.close();
  }
}

/** Reads a cave file (compressed or bare): its ops (JSON text) and settings, or why not. */
export async function readCaveDb(bytes: Uint8Array): Promise<{ ops: string; meta: FileMeta } | { error: string }> {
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
    const p = s.wasm.allocFromTypedArray(plain);
    const rc = s.capi.sqlite3_deserialize(db.pointer!, 'main', p, plain.length, plain.length, s.capi.SQLITE_DESERIALIZE_FREEONCLOSE | s.capi.SQLITE_DESERIALIZE_RESIZEABLE);
    if (rc !== 0) return { error: 'This is not a CaveCAD file.' };
    let m: Record<string, string>;
    try {
      m = Object.fromEntries(db.selectArrays('SELECT key, value FROM meta') as [string, string][]);
    } catch {
      return { error: 'This is not a CaveCAD file.' };
    }
    const found = Number(m.format_version);
    if (!Number.isFinite(found) || !m.cave_id) return { error: 'This is not a CaveCAD file.' };
    if (found > c.formatVersion()) return { error: 'This file was saved by a newer CaveCAD. Update the app to open it.' };
    // the snapshot cache (if the writer made one) is folded state; rows after it are replayed on top
    const snap = db.selectArray('SELECT up_to, payload FROM cave_snapshot WHERE cave_id = ?', [m.cave_id]) as [number, string] | undefined;
    const rows = db.selectArrays('SELECT CAST(actor AS TEXT), CAST(clock AS TEXT), kind, field, target_id, payload FROM cave_ops WHERE cave_id = ? AND n > ? ORDER BY n', [m.cave_id, snap ? snap[0] : 0]) as [string, string, string, string, string, string][];
    const decoded = c.decode(JSON.stringify(rows.map(([a, k, ...rest]) => [toUnsigned(a), toUnsigned(k), ...rest])));
    if (decoded.startsWith('error:')) return { error: decoded.replace(/^error: /, '') };
    let ops = decoded;
    if (snap) {
      const base = JSON.parse(snap[1]) as unknown[];
      ops = JSON.stringify([...base, ...(JSON.parse(decoded) as unknown[])]);
    }
    return { ops, meta: { caveId: m.cave_id, name: m.name ?? '', generator: m.generator ?? '' } };
  } finally {
    db.close();
  }
}
