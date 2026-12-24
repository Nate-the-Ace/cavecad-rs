// Previous shot's stepping, pure (tests/shot-review.check.ts): which shot comes next when stepping through a trip.

/**
 * The shot one step from `at` in `all` (survey order): -1 back, +1 forward. From live (`at` '') back is the newest shot;
 * forward from the newest is live (''). Back from the first stays on the first. A shot no longer on the trip starts again
 * from the newest.
 */
export function reviewStep(all: readonly string[], at: string, dir: -1 | 1): string {
  if (!all.length) return '';
  if (!at) return dir < 0 ? all[all.length - 1] : '';
  const i = all.indexOf(at);
  if (i < 0) return dir < 0 ? all[all.length - 1] : '';
  const j = i + dir;
  if (j < 0) return all[0];
  return j >= all.length ? '' : all[j];
}

/** "Shot 32 of 35" for the shot shown, and how many arrived since looking back started. */
export function reviewBanner(all: readonly string[], at: string, had: number): { text: string; fresh: number } {
  const i = all.indexOf(at);
  return { text: i < 0 ? '' : `Shot ${i + 1} of ${all.length}`, fresh: Math.max(0, all.length - had) };
}

/** The fields of a shot whose change from another phone is flagged (spec decision 19): its ends, kind and note. */
export const FLAGGED_FIELDS = ['ShotFrom', 'ShotTo', 'ShotSplay', 'ShotNote'] as const;

/**
 * The shots a batch of ops from another phone changes (ids, each once, in order): a Set of a flagged field on a shot
 * this phone already has. A shot the batch makes (`exists` false) is new survey, not a change.
 */
export function changedShots(ops: string, exists: (id: string) => boolean): string[] {
  let list: unknown;
  try {
    list = JSON.parse(ops);
  } catch {
    return [];
  }
  if (!Array.isArray(list)) return [];
  const out: string[] = [];
  for (const op of list) {
    const set = (op as { action?: { Set?: { id?: unknown; field?: unknown } } } | null)?.action?.Set;
    if (!set || typeof set.id !== 'string' || typeof set.field !== 'string') continue;
    if (!(FLAGGED_FIELDS as readonly string[]).includes(set.field)) continue;
    if (!out.includes(set.id) && exists(set.id)) out.push(set.id);
  }
  return out;
}
