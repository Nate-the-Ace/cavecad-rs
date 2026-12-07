import { GENERATION_MS, NO_ROOM, acquireCave, ensurePersistent, generationDue, isQuotaError, isStale, roomFor, type StorageEnv } from '../src/lib/storage-guard.ts';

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

if (bad) process.exit(1);
console.log('storageguard ok');
