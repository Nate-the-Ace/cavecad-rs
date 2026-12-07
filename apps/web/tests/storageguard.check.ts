import { COPIES, COPY_NAME, GENERATION_MS, NO_ROOM, acquireCave, ensurePersistent, generationDue, isQuotaError, isStale, longMoves, COPY_OLD_MS, NUDGE_AFTER_MS, NUDGE_QUIET_MS, copyNudgeDue, outsideCopyNeeded, RECHECK_MS, recheckDue, replacedCopy, roomFor, type StorageEnv } from '../src/lib/storage-guard.ts';

let bad = 0;
const ok = (c: boolean, m: string) => { if (!c) { bad++; console.log('FAIL', m); } };

// persistence: asked once when not yet granted, and the room is read
let asked = 0;
const env: StorageEnv = { storage: { persisted: async () => false, persist: async () => { asked++; return true; }, estimate: async () => ({ quota: 1000, usage: 100 }) } };
const st = await ensurePersistent(env);
ok(st.persisted === true && asked === 1 && st.quota === 1000 && st.usage === 100, 'persistence is requested and the room read');
ok((await ensurePersistent({ storage: { persisted: async () => true, persist: async () => { asked++; return true; } } })).persisted === true && asked === 1, 'already persistent: not asked again');
const none = await ensurePersistent({});
ok(none.persisted === null && none.quota === null, 'no storage API: unknown, not an error');
ok((await ensurePersistent({ storage: { estimate: async () => { throw new Error('no'); } } })).quota === null, 'a failing estimate is unknown');

// room
ok(roomFor(st, 100) === 'ok' && roomFor(st, 800) === 'low' && roomFor(none, 1) === 'unknown', 'a save that would take storage past 80% is flagged');

// quota errors by name
ok(isQuotaError(Object.assign(new Error('x'), { name: 'QuotaExceededError' })) && isQuotaError({ code: 22 }) && isQuotaError({ name: 'NS_ERROR_DOM_QUOTA_REACHED' }) && isQuotaError(new Error('The quota has been exceeded.')), 'full-storage errors are recognised');
ok(!isQuotaError(new Error('network')) && !isQuotaError(null) && !isQuotaError('text'), 'other errors are not');
ok(NO_ROOM.includes('Save a copy'), 'the sentence says what to do');

// the lock: the second tab does not get the cave until the first lets go
const held = new Set<string>();
const waiting: (() => void)[] = [];
const locks: StorageEnv['locks'] = {
  request: async (name, opts, cb) => {
    if (held.has(name)) return cb(null);
    held.add(name);
    try { return await cb({ name }); } finally { held.delete(name); void waiting; }
  },
};
const a = await acquireCave({ locks }, 'cave-1');
ok(a.held, 'the first tab gets the cave');
const b = await acquireCave({ locks }, 'cave-1');
ok(!b.held, 'a second tab does not');
const other = await acquireCave({ locks }, 'cave-2');
ok(other.held, 'a different cave is not affected');
if (a.held) a.release();
await new Promise((r) => setTimeout(r, 10));
const c = await acquireCave({ locks }, 'cave-1');
ok(c.held, 'once the first tab lets go, another can take it');
ok((await acquireCave({}, 'x')).held, 'no Web Locks: let through (the merge on save protects the cave)');

// a stale tab
ok(isStale({ git: 'a', builtAt: '1' }, { git: 'b', builtAt: '2' }) && !isStale({ git: 'a', builtAt: '1' }, { git: 'a', builtAt: '1' }) && !isStale(null, { git: 'a' }) && !isStale({ git: 'a' }, null), 'a page from an older build is noticed');

// earlier copies of a cave move down at most once in a while, so the oldest is never seconds old
{
  const t = 1_800_000_000_000;
  ok(generationDue(undefined, t) && generationDue(null, t) && generationDue('x', t), 'the first save keeps a copy at once');
  ok(!generationDue(t - 1200, t) && !generationDue(t - GENERATION_MS + 1, t), 'a save a moment later does not push the copies down');
  ok(generationDue(t - GENERATION_MS, t), 'after the interval they move');
  ok(generationDue(t + 60_000, t), 'a time in the future (the clock was set back) does not freeze them');
}

// the long copies: yesterday's, last week's, last month's
{
  const t = 1_800_000_000_000;
  const H = 60 * 60 * 1000, D = 24 * H;
  const m = (s: Parameters<typeof longMoves>[0]) => { const r = longMoves(s, t); return `${+r.day}${+r.week}${+r.month}`; };
  ok(m(undefined) === '111' && m(null) === '111' && m({}) === '111', 'a cave with no long copies yet starts all three');
  ok(m({ day: t - H, week: t - H, month: t - H }) === '000', 'nothing moves within the day');
  ok(m({ day: t - D, week: t - 2 * D, month: t - 2 * D }) === '100', 'after a day the day copy is replaced, and only it');
  ok(m({ day: t - D, week: t - 7 * D, month: t - 8 * D }) === '110', "after a week the day copy it replaces becomes the week's");
  ok(m({ day: t - D, week: t - 7 * D, month: t - 30 * D }) === '111', "and after a month the week's becomes the month's");
  ok(m({ day: t - H, week: t - 40 * D, month: t - 40 * D }) === '000', 'a week or month copy never moves without the day copy: there is nothing new to put in its place');
  ok(m({ day: t + D, week: t - H, month: t - H }) === '100', 'a time in the future (the clock was set back) does not freeze them');

  // what a save does with the copy it replaces
  const r = (sound: boolean, moved: unknown, s: Parameters<typeof replacedCopy>[2]) => replacedCopy(sound, moved, s, t);
  const first = r(true, undefined, undefined);
  ok(first.moves && first.long.day && !first.setAside, 'a sound save moves down when a copy is due');
  ok(!r(true, t - 1000, {}).moves && !r(true, t - 1000, {}).long.day, 'and not a moment later (the long copies only move with it)');
  const hurt = r(false, undefined, undefined);
  ok(!hurt.moves && !hurt.long.day && !hurt.long.week && !hurt.long.month, 'a damaged save NEVER moves down: it cannot push a good copy out');
  ok(hurt.setAside, 'it is set aside instead, for Repair to look in');
  ok(!r(false, undefined, { hurt: t - 1000 }).setAside && r(false, undefined, { hurt: t - GENERATION_MS }).setAside, 'at most once in a while (a damaged cave being edited is not copied at every save)');
  ok(recheckDue(undefined, t) && !recheckDue(t - D, t) && recheckDue(t - RECHECK_MS, t) && recheckDue(t + D, t), 'a kept cave is checked again after a week at rest');
  ok(COPIES.includes('hurt') && COPIES.every((c) => COPY_NAME[c]) && !!COPY_NAME.newest, 'every copy has a name to be said by');
}

// a cave with no copy outside the browser
{
  const t = 1_800_000_000_000;
  const D = 24 * 60 * 60 * 1000;
  const rec = (o: Partial<Parameters<typeof outsideCopyNeeded>[0]>) => outsideCopyNeeded({ hasFolder: false, onServer: false, updated: t - 1000, ...o }, t);
  ok(rec({}) === 'never', 'a cave only in the browser, never copied out, is said to be');
  ok(rec({ hasFolder: true }) === null && rec({ onServer: true }) === null, 'a project folder or the server is a copy elsewhere: nothing to say');
  ok(rec({ copiedOutAt: t - 500 }) === null, 'a copy taken after the last change is enough');
  ok(rec({ copiedOutAt: t - 2 * D }) === null, 'a copy a little behind the cave is not nagged about');
  ok(rec({ copiedOutAt: t - COPY_OLD_MS }) === 'old', 'a copy a week old, with the cave changed since, is');
  ok(rec({ copiedOutAt: t - 30 * D, updated: t - 40 * D }) === null, 'an old copy of a cave that has not changed since is still the cave');
  ok(rec({ copiedOutAt: t + D }) === 'never' && rec({ copiedOutAt: 'x' }) === 'never', 'a time that cannot be used counts as never');

  ok(!copyNudgeDue(t - 60_000, undefined, t), 'a cave just started is not reminded about');
  ok(copyNudgeDue(t - NUDGE_AFTER_MS, undefined, t) && copyNudgeDue(undefined, undefined, t), 'one kept a while is (and one from before the time was noted)');
  ok(!copyNudgeDue(t - D, t - D, t) && copyNudgeDue(t - 30 * D, t - NUDGE_QUIET_MS, t), '"Not now" keeps it quiet for two weeks, then it comes back');
  ok(copyNudgeDue(t - D, t + D, t), 'a put-off time in the future (the clock was set back) does not silence it for ever');
}

if (bad) process.exit(1);
console.log('storageguard ok');
