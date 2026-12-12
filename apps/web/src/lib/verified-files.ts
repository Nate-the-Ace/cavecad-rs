// Which picture files this device has already checked against the size and SHA-256 the cave recorded, so a clip of up
// to 100 MB is not read in full again on every start. Device-local only (this browser's storage): never written into
// the cave, its sync files or its operations. A file is remembered as checked only when it matched; a mismatch is
// never remembered, so a changed file is caught on every check. A check older than VERIFIED_DAYS is done again.
// Browser-free (the store and the hash are passed in): npm run test:verified.

/** The part of `localStorage` used here (passed in, so this runs in node). */
export interface VerifiedStore {
  getItem(key: string): string | null;
  setItem(key: string, value: string): void;
}

/** Where the checks are kept in the store. */
export const VERIFIED_KEY = 'cavecad.verified';
/** How long a check stands before the file is read and hashed again. */
export const VERIFIED_DAYS = 7;
/** At most this many files are remembered (the oldest checks go first). */
export const VERIFIED_MAX = 4000;

const DAY_MS = 24 * 60 * 60 * 1000;

/** What a check is remembered by: where the bytes were read (`from`: this device's page store for a cave, a folder, the
 *  server's copy), the file's path in the cave, and the size and SHA-256 the cave expects. */
export function verifiedKey(from: string, path: string, size: number, sha: string): string {
  return `${from}\n${path}\n${size}\n${sha}`;
}

function load(store: VerifiedStore | null): Record<string, number> {
  try {
    const v = JSON.parse(store?.getItem(VERIFIED_KEY) ?? '{}');
    return v && typeof v === 'object' && !Array.isArray(v) ? v : {};
  } catch {
    return {};
  }
}

function save(store: VerifiedStore | null, all: Record<string, number>, now: number): void {
  const fresh = Object.entries(all)
    .filter(([, at]) => typeof at === 'number' && now - at < VERIFIED_DAYS * DAY_MS && at <= now)
    .sort((a, b) => b[1] - a[1])
    .slice(0, VERIFIED_MAX);
  try {
    store?.setItem(VERIFIED_KEY, JSON.stringify(Object.fromEntries(fresh)));
  } catch {
    /* storage full or blocked: the file is simply checked again next time */
  }
}

/** True when this file was checked and matched within the last VERIFIED_DAYS. */
export function recentlyVerified(store: VerifiedStore | null, key: string, now: number): boolean {
  const at = load(store)[key];
  return typeof at === 'number' && at <= now && now - at < VERIFIED_DAYS * DAY_MS;
}

/** Remembers that this file matched, now. */
export function rememberVerified(store: VerifiedStore | null, key: string, now: number): void {
  const all = load(store);
  all[key] = now;
  save(store, all, now);
}

/** Forgets a check (the file no longer matches). */
export function forgetVerified(store: VerifiedStore | null, key: string, now: number): void {
  const all = load(store);
  if (!(key in all)) return;
  delete all[key];
  save(store, all, now);
}

/**
 * Checks a picture against the size and SHA-256 the cave recorded: 'ok' or 'changed'. A wrong size is 'changed' without
 * reading it; a file that matched within VERIFIED_DAYS is 'ok' without reading it again; otherwise it is hashed, and
 * remembered only when it matches.
 */
export async function checkPicture(
  store: VerifiedStore | null,
  from: string,
  path: string,
  blob: Blob,
  size: number,
  sha: string,
  hash: (b: Blob) => Promise<string>,
  now: () => number = Date.now,
): Promise<'ok' | 'changed'> {
  const key = verifiedKey(from, path, size, sha);
  if (blob.size !== size) {
    forgetVerified(store, key, now());
    return 'changed';
  }
  if (recentlyVerified(store, key, now())) return 'ok';
  if ((await hash(blob)) === sha) {
    rememberVerified(store, key, now());
    return 'ok';
  }
  forgetVerified(store, key, now());
  return 'changed';
}
