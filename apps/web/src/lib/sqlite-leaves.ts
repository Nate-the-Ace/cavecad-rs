// Reading rows straight off the pages of a SQLite database, without SQLite: the last resort when a cave file is so
// damaged that its tables cannot be walked (the schema page or the root of the operations table is gone). Every page that
// is a table leaf is decoded cell by cell, and the cells shaped like a row of `cave_ops` (or of `meta`) are handed back.
//
// This is safe for a cave file because its log is append-only and the file is written whole at every save: there are no
// deleted or outdated rows lying about in free pages. What is found here is still only a claim: the engine's recovery
// checks every row's hash and drops what does not match (`cave_oplog::recover`).
//
// Layout: https://www.sqlite.org/fileformat2.html (sections 1.6 "B-tree Pages" and 2.1 "Record Format").

/** A row of `cave_ops` as the engine's image has it: `[n, actor, clock, txn, kind, field, target_id, pv, payload, op_hash hex, recorded_at]`. */
export type OpRow = (string | number | null)[];

type Cell = string | number | bigint | Uint8Array | null;

const text = new TextDecoder('utf-8', { fatal: true });

/** A varint (1 to 9 bytes, big-endian, 7 bits each; the ninth byte gives 8). Returns the value and the offset after it. */
function varint(b: Uint8Array, at: number): [number, number] {
  let v = 0;
  for (let i = 0; i < 9; i++) {
    const x = b[at + i];
    if (x === undefined) throw new RangeError('varint past the end');
    if (i === 8) return [v * 256 + x, at + 9];
    v = v * 128 + (x & 0x7f);
    if (x < 0x80) return [v, at + i + 1];
  }
  throw new RangeError('varint');
}

/** A big-endian two's-complement integer of `len` bytes. */
function int(b: Uint8Array, at: number, len: number): number | bigint {
  if (at + len > b.length) throw new RangeError('integer past the end');
  let v = BigInt.asIntN(8, BigInt(b[at]));
  for (let i = 1; i < len; i++) v = (v << 8n) | BigInt(b[at + i]);
  return v >= BigInt(Number.MIN_SAFE_INTEGER) && v <= BigInt(Number.MAX_SAFE_INTEGER) ? Number(v) : v;
}

/** The values of a record (a row's stored form). */
function record(p: Uint8Array): Cell[] {
  const [headerLen, afterLen] = varint(p, 0);
  if (headerLen > p.length || headerLen < 1) throw new RangeError('record header');
  const types: number[] = [];
  for (let at = afterLen; at < headerLen; ) {
    const [t, next] = varint(p, at);
    types.push(t);
    at = next;
    if (types.length > 64) throw new RangeError('too many columns');
  }
  const out: Cell[] = [];
  let at = headerLen;
  for (const t of types) {
    if (t === 0) out.push(null);
    else if (t >= 1 && t <= 6) {
      const len = [0, 1, 2, 3, 4, 6, 8][t];
      out.push(int(p, at, len));
      at += len;
    } else if (t === 7) {
      if (at + 8 > p.length) throw new RangeError('float past the end');
      out.push(new DataView(p.buffer, p.byteOffset + at, 8).getFloat64(0));
      at += 8;
    } else if (t === 8) out.push(0);
    else if (t === 9) out.push(1);
    else if (t >= 12) {
      const len = (t - (t % 2 ? 13 : 12)) / 2;
      if (at + len > p.length) throw new RangeError('value past the end');
      const bytes = p.subarray(at, at + len);
      out.push(t % 2 ? text.decode(bytes) : bytes.slice());
      at += len;
    } else throw new RangeError('reserved serial type');
  }
  return out;
}

/** Every row found on the table-leaf pages of `db`: its rowid and its values. Damaged pages and cells are skipped. */
export function leafRows(db: Uint8Array): { rowid: number | bigint; values: Cell[]; page: number }[] {
  const rows: { rowid: number | bigint; values: Cell[]; page: number }[] = [];
  if (db.length < 512) return rows;
  let pageSize = (db[16] << 8) | db[17];
  if (pageSize === 1) pageSize = 65536;
  // a damaged header: the sizes SQLite may use, the one that divides the file first
  if (pageSize < 512 || pageSize & (pageSize - 1)) pageSize = [4096, 8192, 16384, 32768, 65536, 2048, 1024, 512].find((s) => db.length % s === 0) ?? 4096;
  const reserved = db[20] < pageSize - 480 ? db[20] : 0;
  const usable = pageSize - reserved;
  const pages = Math.floor(db.length / pageSize);
  const u32 = (at: number): number => ((db[at] << 24) | (db[at + 1] << 16) | (db[at + 2] << 8) | db[at + 3]) >>> 0;
  for (let page = 0; page < pages; page++) {
    const base = page * pageSize;
    const head = base + (page === 0 ? 100 : 0);
    if (db[head] !== 0x0d) continue; // a table leaf
    const cells = (db[head + 3] << 8) | db[head + 4];
    if (cells > usable / 4) continue;
    for (let c = 0; c < cells; c++) {
      try {
        const at = base + ((db[head + 8 + 2 * c] << 8) | db[head + 9 + 2 * c]);
        if (at <= head + 8 || at >= base + usable) continue;
        const [size, a1] = varint(db, at);
        const [rowidLow, a2] = varint(db, a1);
        // (a rowid is a signed 64-bit varint; cave files number from 1, so the plain value is the rowid)
        const rowid = rowidLow;
        if (size < 2 || size > 64 * 1024 * 1024) continue;
        // how much of the payload is on this page, and the chain of overflow pages for the rest
        const maxLocal = usable - 35;
        const minLocal = Math.floor(((usable - 12) * 32) / 255) - 23;
        const k = minLocal + ((size - minLocal) % (usable - 4));
        const local = size <= maxLocal ? size : k <= maxLocal ? k : minLocal;
        if (a2 + local > base + usable) continue;
        let payload: Uint8Array;
        if (local === size) payload = db.subarray(a2, a2 + size);
        else {
          payload = new Uint8Array(size);
          payload.set(db.subarray(a2, a2 + local), 0);
          let got = local;
          let next = u32(a2 + local);
          for (let hops = 0; got < size; hops++) {
            if (next < 1 || next > pages || hops > pages) throw new RangeError('overflow chain');
            const o = (next - 1) * pageSize;
            const take = Math.min(size - got, usable - 4);
            payload.set(db.subarray(o + 4, o + 4 + take), got);
            got += take;
            next = u32(o);
          }
        }
        rows.push({ rowid, values: record(payload), page });
      } catch {
        /* a damaged cell: the next one */
      }
    }
  }
  return rows;
}

const hex = (b: Uint8Array): string => Array.from(b, (x) => x.toString(16).padStart(2, '0')).join('');
const u64 = (v: number | bigint): string => BigInt.asUintN(64, BigInt(v)).toString();
const isInt = (v: Cell): v is number | bigint => typeof v === 'number' ? Number.isInteger(v) : typeof v === 'bigint';

/**
 * The rows of `cave_ops` found on the pages of a cave file's database. A row is taken for one when it has the
 * table's shape: no stored first column (the row's number is its rowid), three integers, three texts, an integer, a text
 * and a 32-byte hash (columns a newer version added after those are ignored).
 */
export function opsOnPages(db: Uint8Array): OpRow[] {
  const out: OpRow[] = [];
  for (const { rowid, values: v } of leafRows(db)) {
    // (a row whose own number was damaged is still a row: it is given back with number 0 and numbered again later)
    if (v.length < 11 || v[0] !== null) continue;
    const n = typeof rowid === 'number' && rowid >= 1 && rowid < 2 ** 40 ? rowid : 0;
    const [, actor, clock, txn, kind, field, target, pv, payload, hash, at] = v;
    if (!isInt(actor) || !isInt(clock) || !isInt(txn) || typeof pv !== 'number') continue;
    if (typeof kind !== 'string' || typeof field !== 'string' || typeof target !== 'string' || typeof payload !== 'string') continue;
    if (!(hash instanceof Uint8Array) || hash.length !== 32 || !/^[a-z]{1,24}$/.test(kind)) continue;
    out.push([n, u64(actor), u64(clock), u64(txn), kind, field, target, pv, payload, hex(hash), typeof at === 'number' ? at : null]);
  }
  return out;
}

/** The size of a database's pages, read from its header (4096 when the header does not say). */
export function pageSizeOf(db: Uint8Array): number {
  const size = (db[16] << 8) | db[17];
  return size === 1 ? 65536 : size >= 512 && !(size & (size - 1)) ? size : 4096;
}

/**
 * The pages (numbered from 0) that hold rows of `cave_ops`, newest rows last: each with the highest row number on it.
 * The last ones hold the changes written most recently.
 */
export function opPages(db: Uint8Array): { page: number; last: number }[] {
  const last = new Map<number, number>();
  for (const { rowid, values: v, page } of leafRows(db)) {
    if (typeof rowid !== 'number' || v.length < 11 || v[0] !== null || !(v[9] instanceof Uint8Array) || v[9].length !== 32) continue;
    last.set(page, Math.max(last.get(page) ?? 0, rowid));
  }
  return [...last.entries()].map(([page, n]) => ({ page, last: n })).sort((a, b) => a.last - b.last);
}

/** The `meta` table's rows found on the pages (a key in lower case and its text), for when the table cannot be read. */
export function metaOnPages(db: Uint8Array): Record<string, string> {
  const out: Record<string, string> = {};
  for (const { values: v } of leafRows(db)) {
    if (v.length === 2 && typeof v[0] === 'string' && typeof v[1] === 'string' && /^[a-z][a-z_]{1,40}$/.test(v[0])) out[v[0]] = v[1];
  }
  return out;
}
