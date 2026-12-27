// The server's one database file: members, invites, which drives each member uses, settings, and the caves
// themselves (since server caves, 2026-10-26): an open cave's history, snapshot and label are plain JSON text the
// server can read, entrance coordinates included. Caves locked during rooms step 1 stay base64 until converted.
import { DatabaseSync } from 'node:sqlite';

const SCHEMA = `
CREATE TABLE IF NOT EXISTS members (
  id TEXT PRIMARY KEY,
  email TEXT NOT NULL UNIQUE,
  display_name TEXT NOT NULL,
  colour TEXT NOT NULL,
  role TEXT NOT NULL CHECK (role IN ('admin', 'member')),
  provider TEXT,
  invited_by TEXT,
  created_at INTEGER NOT NULL,
  last_seen_at INTEGER,
  welcomed_at INTEGER,
  removed_at INTEGER,
  notice_version INTEGER NOT NULL DEFAULT 0
);
CREATE TABLE IF NOT EXISTS invites (
  id TEXT PRIMARY KEY,
  email TEXT NOT NULL,
  role TEXT NOT NULL CHECK (role IN ('admin', 'member')),
  token_hash TEXT NOT NULL UNIQUE,
  invited_by TEXT NOT NULL,
  created_at INTEGER NOT NULL,
  expires_at INTEGER NOT NULL,
  used_at INTEGER,
  cancelled_at INTEGER
);
CREATE TABLE IF NOT EXISTS drives (
  id TEXT PRIMARY KEY,
  member_id TEXT NOT NULL REFERENCES members(id),
  provider TEXT NOT NULL CHECK (provider IN ('gdrive', 'onedrive', 'dropbox', 'webdav')),
  account_label TEXT NOT NULL DEFAULT '',
  created_at INTEGER NOT NULL
);
CREATE TABLE IF NOT EXISTS settings (key TEXT PRIMARY KEY, value TEXT NOT NULL);
CREATE TABLE IF NOT EXISTS devices (
  id TEXT PRIMARY KEY,
  member_id TEXT NOT NULL REFERENCES members(id),
  public_key TEXT NOT NULL,
  created_at INTEGER NOT NULL,
  last_seen_at INTEGER,
  UNIQUE (member_id, public_key)
);
CREATE TABLE IF NOT EXISTS caves (
  id TEXT PRIMARY KEY,
  key_version INTEGER NOT NULL DEFAULT 1,
  created_at INTEGER NOT NULL,
  storage TEXT NOT NULL DEFAULT 'locked' CHECK (storage IN ('locked','open'))
);
CREATE TABLE IF NOT EXISTS cave_owners (
  cave_id TEXT NOT NULL REFERENCES caves(id),
  member_id TEXT NOT NULL REFERENCES members(id),
  PRIMARY KEY (cave_id, member_id)
);
CREATE TABLE IF NOT EXISTS rooms (
  id TEXT PRIMARY KEY,
  cave_id TEXT NOT NULL REFERENCES caves(id),
  name TEXT NOT NULL,
  kind TEXT NOT NULL CHECK (kind IN ('private', 'shared')),
  waiting_room INTEGER NOT NULL DEFAULT 0,
  editors_keep INTEGER NOT NULL DEFAULT 1,
  watchers_keep INTEGER NOT NULL DEFAULT 0,
  created_at INTEGER NOT NULL
);
CREATE TABLE IF NOT EXISTS wrapped_keys (
  cave_id TEXT NOT NULL REFERENCES caves(id),
  key_version INTEGER NOT NULL,
  device_id TEXT NOT NULL REFERENCES devices(id),
  wrapped TEXT NOT NULL,
  PRIMARY KEY (cave_id, key_version, device_id)
);
CREATE TABLE IF NOT EXISTS history (
  cave_id TEXT NOT NULL REFERENCES caves(id),
  number INTEGER NOT NULL,
  key_version INTEGER NOT NULL,
  locked TEXT NOT NULL,
  author_member TEXT NOT NULL,
  author_device TEXT NOT NULL,
  room_id TEXT NOT NULL,
  received_at INTEGER NOT NULL,
  PRIMARY KEY (cave_id, number)
);
CREATE TABLE IF NOT EXISTS snapshots (
  cave_id TEXT PRIMARY KEY REFERENCES caves(id),
  up_to INTEGER NOT NULL,
  key_version INTEGER NOT NULL,
  locked TEXT NOT NULL,
  created_at INTEGER NOT NULL
);
-- A cave's name and summary for its owners' cave lists: plain JSON for an open cave (the server can read it),
-- locked with the cave key for a cave still locked from rooms step 1 (key_version 0 means open).
CREATE TABLE IF NOT EXISTS cave_labels (
  cave_id TEXT PRIMARY KEY REFERENCES caves(id),
  key_version INTEGER NOT NULL,
  locked TEXT NOT NULL,
  updated_at INTEGER NOT NULL
);
-- A room's guests (owners are in every room and never listed here). The Private room has none.
CREATE TABLE IF NOT EXISTS room_guests (
  room_id TEXT NOT NULL REFERENCES rooms(id),
  member_id TEXT NOT NULL REFERENCES members(id),
  seat TEXT NOT NULL CHECK (seat IN ('editor','watcher')),
  added_at INTEGER NOT NULL,
  PRIMARY KEY (room_id, member_id)
);
-- Notes left in a cave's room for the others on the project (the room chat). Plain text: kept on the server, and
-- removed with the room or the cave. Only open caves have them (a locked cave's contents never reach the server).
CREATE TABLE IF NOT EXISTS room_notes (
  id INTEGER PRIMARY KEY AUTOINCREMENT,
  cave_id TEXT NOT NULL,
  room_id TEXT NOT NULL,
  member_id TEXT NOT NULL REFERENCES members(id),
  text TEXT NOT NULL,
  created_at INTEGER NOT NULL
);
CREATE INDEX IF NOT EXISTS room_notes_room ON room_notes (room_id, id);
-- Who has a cave open right now, one row per device, and where their pointer is (live presence; rows go stale in
-- seconds and are swept). Kept in the database, not in memory, so every server process sees the same people.
CREATE TABLE IF NOT EXISTS presence (
  cave_id TEXT NOT NULL,
  device_id TEXT NOT NULL,
  member_id TEXT NOT NULL,
  state TEXT,
  emote TEXT,
  seen INTEGER NOT NULL,
  PRIMARY KEY (cave_id, device_id)
);
-- People taken off every room of a cave, so their app stops syncing it instead of making it a new cave of theirs.
CREATE TABLE IF NOT EXISTS cave_gone (
  cave_id TEXT NOT NULL REFERENCES caves(id),
  member_id TEXT NOT NULL REFERENCES members(id),
  at INTEGER NOT NULL,
  PRIMARY KEY (cave_id, member_id)
);
-- Seats waiting for someone invited by email who is not a member yet: they become room_guests when that person joins
-- through their invite. Dropped when the invite is cancelled, the room removed, or the owner cancels the seat.
CREATE TABLE IF NOT EXISTS cave_scans (
  cave_id TEXT NOT NULL REFERENCES caves(id),
  path TEXT NOT NULL,
  sha TEXT NOT NULL,
  size INTEGER NOT NULL,
  type TEXT NOT NULL,
  added_by TEXT NOT NULL,
  added_at INTEGER NOT NULL,
  PRIMARY KEY (cave_id, path)
);
CREATE INDEX IF NOT EXISTS cave_scans_sha ON cave_scans (sha);
-- A cave's LiDAR shots (CaveCAD Capture's .cvcap files), one row per shot; the bytes are a file named by sha in the
-- captures folder. Retired 2026-12-12 (CaveCAD Capture removed): no route reads or writes it any more; the table and
-- its rows and files are kept so no data is lost (Storage still counts them); a deleted cave's go with it (old-captures.ts).
CREATE TABLE IF NOT EXISTS cave_captures (
  cave_id TEXT NOT NULL REFERENCES caves(id),
  shot_id TEXT NOT NULL,
  sha TEXT NOT NULL,
  size INTEGER NOT NULL,
  station_id TEXT NOT NULL,
  station_label TEXT NOT NULL,
  captured_at INTEGER NOT NULL,
  device TEXT NOT NULL,
  added_by TEXT NOT NULL,
  added_at INTEGER NOT NULL,
  PRIMARY KEY (cave_id, shot_id)
);
CREATE INDEX IF NOT EXISTS cave_captures_sha ON cave_captures (sha);
-- A member's own patterns (linetypes, fills, motifs), there in every cave they open.
CREATE TABLE IF NOT EXISTS member_patterns (
  member_id TEXT NOT NULL REFERENCES members(id),
  kind TEXT NOT NULL CHECK (kind IN ('motif','line','fill')),
  name TEXT NOT NULL,
  def TEXT NOT NULL,
  updated_at INTEGER NOT NULL,
  PRIMARY KEY (member_id, kind, name)
);
-- A member's settings that follow them to every device (saved panel layouts).
CREATE TABLE IF NOT EXISTS member_prefs (
  member_id TEXT NOT NULL REFERENCES members(id),
  key TEXT NOT NULL,
  value TEXT NOT NULL,
  updated_at INTEGER NOT NULL,
  PRIMARY KEY (member_id, key)
);
-- A snapshot of some patterns a member shared: anyone signed in with the code can add copies to their own library.
CREATE TABLE IF NOT EXISTS pattern_shares (
  code TEXT PRIMARY KEY,
  member_id TEXT NOT NULL REFERENCES members(id),
  items TEXT NOT NULL,
  created_at INTEGER NOT NULL
);
CREATE TABLE IF NOT EXISTS room_pending (
  room_id TEXT NOT NULL REFERENCES rooms(id),
  email TEXT NOT NULL,
  seat TEXT NOT NULL CHECK (seat IN ('editor','watcher')),
  invited_by TEXT NOT NULL,
  added_at INTEGER NOT NULL,
  PRIMARY KEY (room_id, email)
);
CREATE INDEX IF NOT EXISTS room_guests_member ON room_guests(member_id);
CREATE INDEX IF NOT EXISTS rooms_cave ON rooms(cave_id);
CREATE INDEX IF NOT EXISTS cave_owners_member ON cave_owners(member_id);
CREATE INDEX IF NOT EXISTS devices_member ON devices(member_id);
CREATE TABLE IF NOT EXISTS sessions (
  token_hash TEXT PRIMARY KEY,
  email TEXT NOT NULL,
  name TEXT NOT NULL DEFAULT '',
  provider TEXT,
  kind TEXT NOT NULL CHECK (kind IN ('web', 'desktop')),
  created_at INTEGER NOT NULL,
  expires_at INTEGER NOT NULL,
  revoked_at INTEGER
);
CREATE INDEX IF NOT EXISTS sessions_email ON sessions(email);
CREATE TABLE IF NOT EXISTS studio_sessions (
  token_hash TEXT PRIMARY KEY,
  email TEXT NOT NULL,
  name TEXT NOT NULL DEFAULT '',
  provider TEXT,
  created_at INTEGER NOT NULL,
  expires_at INTEGER NOT NULL,
  revoked_at INTEGER
);
CREATE INDEX IF NOT EXISTS studio_sessions_email ON studio_sessions(email);
CREATE TABLE IF NOT EXISTS email_codes (
  email TEXT PRIMARY KEY,
  code_hmac TEXT NOT NULL,
  expires_at INTEGER NOT NULL,
  tries_left INTEGER NOT NULL,
  used_at INTEGER
);
CREATE TABLE IF NOT EXISTS code_requests (email TEXT NOT NULL, ip TEXT NOT NULL, at INTEGER NOT NULL);
CREATE INDEX IF NOT EXISTS code_requests_at ON code_requests(at);
CREATE INDEX IF NOT EXISTS code_requests_email_at ON code_requests(email, at);
CREATE INDEX IF NOT EXISTS code_requests_ip_at ON code_requests(ip, at);
CREATE TABLE IF NOT EXISTS code_failures (email TEXT NOT NULL, at INTEGER NOT NULL);
CREATE INDEX IF NOT EXISTS code_failures_email_at ON code_failures(email, at);
CREATE TABLE IF NOT EXISTS handoffs (
  code_hash TEXT PRIMARY KEY,
  challenge TEXT NOT NULL,
  email TEXT NOT NULL,
  name TEXT NOT NULL DEFAULT '',
  provider TEXT,
  expires_at INTEGER NOT NULL,
  used_at INTEGER
);
CREATE TABLE IF NOT EXISTS invite_requests (
  id TEXT PRIMARY KEY,
  email TEXT NOT NULL,
  note TEXT NOT NULL DEFAULT '',
  ip TEXT NOT NULL,
  created_at INTEGER NOT NULL,
  state TEXT NOT NULL DEFAULT 'pending' CHECK (state IN ('pending', 'approved', 'dismissed'))
);
CREATE INDEX IF NOT EXISTS invite_requests_email_state ON invite_requests(email, state);
CREATE INDEX IF NOT EXISTS invite_requests_state ON invite_requests(state);
CREATE INDEX IF NOT EXISTS invite_requests_ip_at ON invite_requests(ip, created_at);
INSERT OR IGNORE INTO settings (key, value) VALUES ('signups', 'invite');
`;

export type Db = DatabaseSync;

/** Opens (and if needed creates) the database at `path`; `':memory:'` for tests. */
export function openDb(path: string): Db {
  const db = new DatabaseSync(path);
  db.exec('PRAGMA journal_mode = WAL; PRAGMA foreign_keys = ON;');
  db.exec(SCHEMA);
  // CREATE TABLE IF NOT EXISTS never adds a column to an older table.
  const cols = db.prepare('PRAGMA table_info(caves)').all() as { name: string }[];
  if (!cols.some((c) => c.name === 'storage')) {
    db.exec("ALTER TABLE caves ADD COLUMN storage TEXT NOT NULL DEFAULT 'locked' CHECK (storage IN ('locked','open'))");
  }
  // When an owner deleted the cave (null: not deleted). The row stays as a tombstone so the id is never made again.
  if (!cols.some((c) => c.name === 'deleted_at')) db.exec('ALTER TABLE caves ADD COLUMN deleted_at INTEGER');
  // The newest one-time notice each member has seen (0: none; see members.ts CURRENT_NOTICE).
  const memberCols = db.prepare('PRAGMA table_info(members)').all() as { name: string }[];
  if (!memberCols.some((c) => c.name === 'notice_version')) db.exec('ALTER TABLE members ADD COLUMN notice_version INTEGER NOT NULL DEFAULT 0');
  // A picture the member chose for themself, as a small image data URL (null: their initials are shown).
  if (!memberCols.some((c) => c.name === 'avatar')) db.exec('ALTER TABLE members ADD COLUMN avatar TEXT');
  // Which app a sign-in hand-off is for: a CaveStudio code never becomes a full CaveCAD session.
  const handoffCols = db.prepare('PRAGMA table_info(handoffs)').all() as { name: string }[];
  if (!handoffCols.some((c) => c.name === 'app')) db.exec("ALTER TABLE handoffs ADD COLUMN app TEXT NOT NULL DEFAULT 'cavecad'");
  // A raised hand in live presence: up until its person lowers it or a cave owner does (0: down; else when raised).
  const presenceCols = db.prepare('PRAGMA table_info(presence)').all() as { name: string }[];
  if (!presenceCols.some((c) => c.name === 'hand')) db.exec('ALTER TABLE presence ADD COLUMN hand INTEGER NOT NULL DEFAULT 0');
  return db;
}

/** One setting's value, or `undefined`. */
export function getSetting(db: Db, key: string): string | undefined {
  return (db.prepare('SELECT value FROM settings WHERE key = ?').get(key) as { value: string } | undefined)?.value;
}

/** Sets one setting. */
export function setSetting(db: Db, key: string, value: string): void {
  db.prepare('INSERT INTO settings (key, value) VALUES (?, ?) ON CONFLICT(key) DO UPDATE SET value = excluded.value').run(key, value);
}
