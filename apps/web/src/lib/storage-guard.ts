// Keeping a person's caves safe in the browser: asking for storage that is not cleared under pressure, noticing when it is
// nearly full, naming a full-storage error, making sure only one tab writes a cave, and noticing a tab left running an
// older build. Everything environmental is passed in (`StorageEnv`) so the rules run under node for tests.

export interface StorageEnv {
  storage?: {
    persist?: () => Promise<boolean>;
    persisted?: () => Promise<boolean>;
    estimate?: () => Promise<{ quota?: number; usage?: number }>;
  };
  locks?: {
    request: (name: string, options: { ifAvailable: boolean }, callback: (lock: unknown) => Promise<unknown>) => Promise<unknown>;
  };
}

/** What the browser says about the room it keeps for this site. `null`: it did not say. */
export interface StorageState {
  persisted: boolean | null;
  quota: number | null;
  usage: number | null;
}

/** Asks the browser to keep this site's storage (once is enough) and reads how much room there is. */
export async function ensurePersistent(env: StorageEnv): Promise<StorageState> {
  const s = env.storage;
  const out: StorageState = { persisted: null, quota: null, usage: null };
  if (!s) return out;
  try {
    out.persisted = (await s.persisted?.()) ?? null;
    if (out.persisted === false && s.persist) out.persisted = await s.persist();
  } catch {
    /* the browser would not say */
  }
  try {
    const e = await s.estimate?.();
    out.quota = e?.quota ?? null;
    out.usage = e?.usage ?? null;
  } catch {
    /* the browser would not say */
  }
  return out;
}

/** Whether `bytes` more would fit: `low` when it would take the site past 80% of its room. */
export function roomFor(state: StorageState, bytes: number): 'ok' | 'low' | 'unknown' {
  if (state.quota === null || state.usage === null || state.quota <= 0) return 'unknown';
  return state.usage + bytes > state.quota * 0.8 ? 'low' : 'ok';
}

/** True for the error a browser gives when storage is full (names and codes differ between browsers). */
export function isQuotaError(e: unknown): boolean {
  if (!e || typeof e !== 'object') return false;
  const x = e as { name?: string; code?: number; message?: string };
  return x.name === 'QuotaExceededError' || x.name === 'NS_ERROR_DOM_QUOTA_REACHED' || x.code === 22 || x.code === 1014 || /quota/i.test(x.message ?? '');
}

/** The sentence for a full browser. */
export const NO_ROOM = 'This browser has no room left to keep your caves. Save a copy of the cave to a file now (Save a copy), then free some space on this computer.';

export type CaveLock = { held: true; release: () => void } | { held: false };

/**
 * Takes the right to write one cave in this tab. Another tab with the same cave open already holds it: this one gets
 * `held: false` and must not save. The lock lasts until `release()` or the tab closes. Where the browser has no Web Locks, every tab is
 * let through (`held: true`) and the merge on save protects the cave instead.
 */
export async function acquireCave(env: StorageEnv, id: string): Promise<CaveLock> {
  const locks = env.locks;
  if (!locks) return { held: true, release: () => {} };
  return new Promise<CaveLock>((resolve) => {
    let release: () => void = () => {};
    const kept = new Promise<void>((r) => (release = r));
    locks
      .request(`cavecad-cave-${id}`, { ifAvailable: true }, (lock) => {
        if (!lock) {
          resolve({ held: false });
          return Promise.resolve();
        }
        resolve({ held: true, release });
        return kept; // the lock is held while this promise is pending
      })
      .catch(() => resolve({ held: true, release: () => {} }));
  });
}

/** True when the page's build is not the one the server has now (`git` and `builtAt` identify a build). */
export function isStale(loaded: { git?: string | null; builtAt?: string | null } | null, now: { git?: string | null; builtAt?: string | null } | null): boolean {
  if (!loaded || !now) return false;
  return (loaded.git ?? '') !== (now.git ?? '') || (loaded.builtAt ?? '') !== (now.builtAt ?? '');
}

/** How long an earlier copy of a cave is kept before the copies move down (shelf.svelte.ts keeps two). */
export const GENERATION_MS = 10 * 60 * 1000;

/**
 * Whether a cave's kept copies move down at this save: none has moved yet, or the last move is long enough ago. A time
 * that cannot be used (not a number, or in the future because the device's clock was set back) counts as due.
 */
export function generationDue(movedAt: unknown, now: number): boolean {
  return typeof movedAt !== 'number' || !(now - movedAt < GENERATION_MS) || movedAt > now;
}

/** The browser's own environment, for the app. */
export function browserEnv(): StorageEnv {
  return typeof navigator === 'undefined' ? {} : ({ storage: navigator.storage, locks: (navigator as unknown as { locks?: StorageEnv['locks'] }).locks } as StorageEnv);
}
