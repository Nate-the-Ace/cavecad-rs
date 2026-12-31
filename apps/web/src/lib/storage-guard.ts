import { Keeper } from './where.ts';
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
export const noRoom = (): string => `${Keeper()} has no room left to keep your caves. Save a copy of the cave to a file now (Save a copy), then free some space.`;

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

/**
 * The copies kept of a cave beside its newest save, nearest first. The first two move every `GENERATION_MS`; the long
 * ones are yesterday's, last week's and last month's, so damage noticed late still has a copy from before it. `hurt` is
 * a newest save that was found damaged when the next one replaced it: never trusted, but Repair looks in it.
 */
export const COPIES = ['prev', 'old', 'day', 'week', 'month', 'hurt'] as const;
export type Copy = (typeof COPIES)[number];

/** What each kept copy is called when Repair says where a change came back from. */
export const COPY_NAME: Record<Copy | 'newest', string> = {
  newest: 'The newest kept copy',
  prev: 'The copy kept before it',
  old: 'The copy from before that',
  day: "Yesterday's copy",
  week: "Last week's copy",
  month: "Last month's copy",
  hurt: 'A damaged save that was set aside',
};

const DAY_MS = 24 * 60 * 60 * 1000;

/** When each long copy was last replaced (kept beside the copies). */
export interface CopyStamps {
  day?: number;
  week?: number;
  month?: number;
  hurt?: number;
}

const due = (at: unknown, now: number, span: number): boolean => typeof at !== 'number' || !(now - at < span) || at > now;

/**
 * Which long copies move when a save pushes the short ones down. The day copy is replaced once a day; the copy it
 * replaces becomes the week copy once a week, and that one the month copy once a month. So a copy moves on only when
 * the place it goes to is old enough to give up. A time that cannot be used counts as due (as `generationDue`).
 */
export function longMoves(stamps: CopyStamps | null | undefined, now: number): { day: boolean; week: boolean; month: boolean } {
  const s = stamps && typeof stamps === 'object' ? stamps : {};
  const day = due(s.day, now, DAY_MS);
  const week = day && due(s.week, now, 7 * DAY_MS);
  const month = week && due(s.month, now, 30 * DAY_MS);
  return { day, week, month };
}

/**
 * What a save does with the copy it replaces. `sound` is whether that copy was read and checked just now. A sound one
 * moves down as an earlier copy when one is due. A damaged one is **never** moved down (it would push a good copy out):
 * it is set aside as `hurt`, at most once per generation, and the good copies stay where they are.
 */
export function replacedCopy(sound: boolean, movedAt: unknown, stamps: CopyStamps | null | undefined, now: number): { moves: boolean; long: { day: boolean; week: boolean; month: boolean }; setAside: boolean } {
  const none = { day: false, week: false, month: false };
  if (!sound) return { moves: false, long: none, setAside: generationDue(stamps?.hurt, now) };
  const moves = generationDue(movedAt, now);
  return { moves, long: moves ? longMoves(stamps, now) : none, setAside: false };
}

/** A copy of a cave taken out of the browser counts as recent for this long after the cave last changed it. */
export const COPY_OLD_MS = 7 * DAY_MS;
/** After "Not now", the reminder about a cave kept only in the browser stays quiet for this long. */
export const NUDGE_QUIET_MS = 14 * DAY_MS;
/** A cave is not reminded about until it has been kept this long (nobody wants it the minute they start). */
export const NUDGE_AFTER_MS = 20 * 60 * 1000;

/**
 * Whether a cave has no copy outside this browser to fall back on. Every earlier copy, the journal and the newest save
 * live in the same browser storage: cleared data or a dead disk takes them all, and only a copy somewhere else brings
 * the cave back. A cave with a project folder, or on the CaveCAD server, has one. Otherwise: `never` when no copy was
 * ever taken out (a downloaded file, Save a copy, Back up all caves), `old` when the last one is from before the cave's
 * latest changes and more than `COPY_OLD_MS` ago. Null when nothing needs saying.
 */
export function outsideCopyNeeded(rec: { hasFolder: boolean; onServer: boolean; copiedOutAt?: unknown; updated: number }, now: number): 'never' | 'old' | null {
  if (rec.hasFolder || rec.onServer) return null;
  const at = rec.copiedOutAt;
  if (typeof at !== 'number' || at > now) return 'never';
  return rec.updated > at && now - at >= COPY_OLD_MS ? 'old' : null;
}

/**
 * Whether to remind about it now, over the workspace: the cave has been kept a while (`keptSince`; a cave kept before
 * that was recorded counts as old enough) and the reminder was not put off recently.
 */
export function copyNudgeDue(keptSince: unknown, putOffAt: unknown, now: number): boolean {
  const oldEnough = typeof keptSince !== 'number' || keptSince > now || now - keptSince >= NUDGE_AFTER_MS;
  return oldEnough && due(putOffAt, now, NUDGE_QUIET_MS);
}

/** How long a kept cave that has not been saved again goes before its file is checked again. */
export const RECHECK_MS = 7 * DAY_MS;

/** Whether a kept cave's file is due for another check (never checked, long ago, or at a time that cannot be used). */
export function recheckDue(checkedAt: unknown, now: number): boolean {
  return due(checkedAt, now, RECHECK_MS);
}

/** The browser's own environment, for the app. */
export function browserEnv(): StorageEnv {
  return typeof navigator === 'undefined' ? {} : ({ storage: navigator.storage, locks: (navigator as unknown as { locks?: StorageEnv['locks'] }).locks } as StorageEnv);
}
