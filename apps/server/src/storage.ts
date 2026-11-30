// How much each person's work takes up on the server, for the admins' Storage view (a pie chart and a per-person
// list) so a full disk can be traced to who and which cave. Read only.
//
// Who a byte belongs to:
//   scans and LiDAR captures: whoever uploaded the file. A file is kept once on disk however many caves use it (named
//     by its sha), so it counts once, for its first uploader;
//   a cave's history: the author of each edit; its snapshot: split evenly between the cave's owners.
// What no one owns (the database's own overhead, backups, the web app) is the remainder of the measured total.
import { readdirSync, statSync } from 'node:fs';
import { join } from 'node:path';
import type { Db } from './db.ts';

/** One cave's share of one person's storage. */
export type CaveUse = { caveId: string; name: string | null; bytes: number };

/** One person's storage, split by kind, with the caves it is in (biggest first). */
export type PersonUse = {
  memberId: string;
  name: string;
  colour: string;
  scans: number;
  scanCount: number;
  captures: number;
  captureCount: number;
  caveData: number;
  edits: number;
  total: number;
  caves: CaveUse[];
};

/** The whole report: everyone (biggest first), what is measured on disk, and the plan's limit when it is known. */
export type StorageReport = {
  people: PersonUse[];
  /** Bytes measured on disk under the given folders and files; 0 when none were given. */
  measured: number;
  /** Measured minus everyone's share: database overhead, backups, the web app. Never below 0. */
  system: number;
  /** The plan's disk limit in bytes, or null when the server was not told it. */
  limit: number | null;
};

/** Total size of a file, or of a folder and everything in it (links are not followed). Missing: 0. */
export function sizeOf(path: string): number {
  let st;
  try {
    st = statSync(path, { throwIfNoEntry: false });
  } catch {
    return 0;
  }
  if (!st) return 0;
  if (!st.isDirectory()) return st.isFile() ? st.size : 0;
  let sum = 0;
  for (const e of readdirSync(path, { withFileTypes: true })) {
    if (e.isSymbolicLink()) continue;
    sum += sizeOf(join(path, e.name));
  }
  return sum;
}

/** A cave's name from its label when the server can read it (open caves store plain JSON); null for a locked one. */
function labelName(locked: string | null): string | null {
  if (!locked) return null;
  try {
    const v = JSON.parse(locked) as { name?: unknown };
    return typeof v?.name === 'string' && v.name.trim() ? v.name.trim() : null;
  } catch {
    return null;
  }
}

/** Works out the report. `paths` are measured on disk for the total (the data folder, the web app); `limit` in bytes. */
export function storageReport(db: Db, opts: { paths?: string[]; limit?: number | null } = {}): StorageReport {
  const people = new Map<string, PersonUse>();
  for (const m of db.prepare('SELECT id, display_name, colour FROM members WHERE removed_at IS NULL ORDER BY created_at').all() as { id: string; display_name: string; colour: string }[]) {
    people.set(m.id, { memberId: m.id, name: m.display_name, colour: m.colour, scans: 0, scanCount: 0, captures: 0, captureCount: 0, caveData: 0, edits: 0, total: 0, caves: [] });
  }
  const names = new Map<string, string | null>();
  for (const r of db.prepare('SELECT cave_id, locked FROM cave_labels').all() as { cave_id: string; locked: string }[]) names.set(r.cave_id, labelName(r.locked));
  const perCave = new Map<string, Map<string, number>>();
  const person = (id: string): PersonUse => {
    let p = people.get(id);
    if (!p) {
      // someone who has left (or a row from before members had ids): still counted, so the totals add up
      p = { memberId: id, name: 'Former member', colour: '#888780', scans: 0, scanCount: 0, captures: 0, captureCount: 0, caveData: 0, edits: 0, total: 0, caves: [] };
      people.set(id, p);
    }
    return p;
  };
  const addCave = (memberId: string, caveId: string, bytes: number) => {
    let m = perCave.get(memberId);
    if (!m) perCave.set(memberId, (m = new Map()));
    m.set(caveId, (m.get(caveId) ?? 0) + bytes);
  };

  // files: once per sha, for the first uploader
  for (const [table, kind] of [['cave_scans', 'scans'], ['cave_captures', 'captures']] as const) {
    const seen = new Set<string>();
    for (const r of db.prepare(`SELECT cave_id, sha, size, added_by FROM ${table} ORDER BY added_at, cave_id`).all() as { cave_id: string; sha: string; size: number; added_by: string }[]) {
      if (seen.has(r.sha)) continue;
      seen.add(r.sha);
      const p = person(r.added_by);
      if (kind === 'scans') {
        p.scans += r.size;
        p.scanCount++;
      } else {
        p.captures += r.size;
        p.captureCount++;
      }
      addCave(r.added_by, r.cave_id, r.size);
    }
  }
  for (const r of db.prepare('SELECT cave_id, author_member, SUM(LENGTH(locked)) AS bytes, COUNT(*) AS n FROM history GROUP BY cave_id, author_member').all() as { cave_id: string; author_member: string; bytes: number; n: number }[]) {
    const p = person(r.author_member);
    p.caveData += r.bytes;
    p.edits += r.n;
    addCave(r.author_member, r.cave_id, r.bytes);
  }
  for (const s of db.prepare('SELECT cave_id, LENGTH(locked) AS bytes FROM snapshots').all() as { cave_id: string; bytes: number }[]) {
    const owners = (db.prepare('SELECT member_id FROM cave_owners WHERE cave_id = ?').all(s.cave_id) as { member_id: string }[]).map((o) => o.member_id);
    if (!owners.length) continue;
    const share = s.bytes / owners.length;
    for (const o of owners) {
      person(o).caveData += share;
      addCave(o, s.cave_id, share);
    }
  }

  for (const p of people.values()) {
    p.caveData = Math.round(p.caveData);
    p.total = p.scans + p.captures + p.caveData;
    p.caves = [...(perCave.get(p.memberId) ?? new Map()).entries()]
      .map(([caveId, bytes]) => ({ caveId, name: names.get(caveId) ?? null, bytes: Math.round(bytes) }))
      .sort((a, b) => b.bytes - a.bytes);
  }
  const list = [...people.values()].sort((a, b) => b.total - a.total || a.name.localeCompare(b.name));
  const measured = (opts.paths ?? []).reduce((sum, path) => sum + sizeOf(path), 0);
  const owned = list.reduce((sum, p) => sum + p.total, 0);
  return { people: list, measured, system: Math.max(0, measured - owned), limit: opts.limit ?? null };
}
