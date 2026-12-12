// Clean-up of CaveCAD Capture's kept LiDAR shots (retired 2026-12-12: no route reads or writes them any more). The
// rows in `cave_captures` and the files they name (`<captures folder>/<sha>`, plus half-sent `uploads/<cave>-<sha>.part`)
// are kept as they are, except that a deleted cave's go with it, as before: a file another cave still uses stays.
import { readdirSync, rmSync } from 'node:fs';
import { join } from 'node:path';
import type { Db } from './db.ts';

const SHA = /^[0-9a-f]{64}$/;

/** After a cave is deleted (its `cave_captures` rows already gone): deletes every kept file no row uses any more, and
 * the cave's unfinished uploads. Nothing kept yet (no folder) is fine. */
export function sweepCaptures(db: Db, dir: string, caveId?: string): void {
  let names: string[];
  try {
    names = readdirSync(dir);
  } catch {
    return; // nothing kept
  }
  for (const sha of names.filter((n) => SHA.test(n))) {
    if (db.prepare('SELECT 1 FROM cave_captures WHERE sha = ? LIMIT 1').get(sha)) continue;
    rmSync(join(dir, sha), { force: true });
  }
  if (!caveId) return;
  try {
    for (const n of readdirSync(join(dir, 'uploads'))) if (n.startsWith(`${caveId}-`) && n.endsWith('.part')) rmSync(join(dir, 'uploads', n), { force: true });
  } catch {
    // no uploads folder
  }
}
