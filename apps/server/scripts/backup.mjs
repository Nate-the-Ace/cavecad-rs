// Nightly copy of the CaveCAD database for hosts without systemd: run it from a cron job (cPanel > Cron Jobs).
// VACUUM INTO makes one self-contained file and is safe while the server runs. The copy is checked
// (integrity_check) before it is moved into place; the newest KEEP copies stay. Settings: DB_PATH, BACKUP_DIR,
// BACKUP_KEEP (14), read from the environment or the .env file beside this script.
import { DatabaseSync } from 'node:sqlite';
import { existsSync, mkdirSync, readdirSync, renameSync, rmSync } from 'node:fs';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

const here = dirname(fileURLToPath(import.meta.url));
try { process.loadEnvFile(process.env.ENV_FILE ?? join(here, '.env')); } catch (e) { if (e.code !== 'ENOENT') throw e; }
const env = process.env;
const db = resolve(here, env.DB_PATH ?? 'data/cavecad.sqlite');
const dir = resolve(here, env.BACKUP_DIR ?? join(dirname(db), 'backups'));
const keep = Number(env.BACKUP_KEEP ?? 14);
if (!existsSync(db)) { console.error(`cavecad-backup: no database at ${db}`); process.exit(1); }
mkdirSync(dir, { recursive: true, mode: 0o700 });
const out = join(dir, `cavecad-${new Date().toISOString().slice(0, 10)}.sqlite`);
const tmp = out + '.tmp';
rmSync(tmp, { force: true });
try {
  const src = new DatabaseSync(db, { readOnly: true });
  src.exec(`VACUUM INTO '${tmp.replaceAll("'", "''")}'`);
  src.close();
  const copy = new DatabaseSync(tmp, { readOnly: true });
  const check = copy.prepare('PRAGMA integrity_check').get();
  copy.close();
  if (check.integrity_check !== 'ok') throw new Error(`the copy failed its integrity check: ${JSON.stringify(check)}`);
  renameSync(tmp, out);
} catch (e) {
  rmSync(tmp, { force: true });
  console.error('cavecad-backup:', e.message);
  process.exit(1);
}
for (const f of readdirSync(dir).filter((n) => /^cavecad-\d{4}-\d\d-\d\d\.sqlite$/.test(n)).sort().reverse().slice(keep)) rmSync(join(dir, f));
console.log('cavecad-backup: wrote', out);
