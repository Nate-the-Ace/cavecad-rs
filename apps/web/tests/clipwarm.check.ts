// Checks lib/clip-warm.ts: each clip warmed once, one at a time; the newest KEEP_WARM keep their player, older ones and
// forgotten ones are let go; a stuck clip is given up.
import assert from 'node:assert/strict';
import { forgetWarm, giveBackWarm, KEEP_WARM, takeWarm, warmClips, type WarmPlayer } from '../src/lib/clip-warm';

const log: string[] = [];
let loading = 0;
let most = 0;
function fake(behaviour: (url: string) => 'meta' | 'error' | 'stuck'): () => WarmPlayer {
  return () => {
    let url = '';
    const v: WarmPlayer = {
      muted: false,
      preload: 'none',
      currentTime: 0,
      onloadedmetadata: null,
      onerror: null,
      get src() { return url; },
      set src(u: string) {
        assert.equal(v.muted, true);
        assert.equal(v.preload, 'auto');
        url = u;
        loading++;
        most = Math.max(most, loading);
        log.push(`load ${u}`);
        const b = behaviour(u);
        const end = (f: (() => void) | undefined) => setTimeout(() => { loading--; f?.(); }, 5);
        if (b === 'meta') end(() => v.onloadedmetadata?.(new Event('loadedmetadata')));
        if (b === 'error') end(() => v.onerror?.(new Event('error')));
        if (b === 'stuck') setTimeout(() => loading--, 30);
      },
      removeAttribute(name: string) { assert.equal(name, 'src'); log.push(`release ${url}`); },
      load() {},
    };
    return v;
  };
}

assert.equal(KEEP_WARM, 3);
await warmClips(['a', 'b', 'a'], fake((u) => (u === 'b' ? 'error' : 'meta')));
assert.deepEqual(log, ['load a', 'load b'], 'each once, in order, kept while among the newest');
assert.equal(most, 1, 'one clip at a time');

log.length = 0;
await warmClips(['a', 'b'], fake(() => 'meta'));
assert.deepEqual(log, [], 'warmed clips are not read again');

await warmClips(['c', 'd'], fake(() => 'meta'));
assert.deepEqual(log, ['load c', 'load d', 'release a'], 'past the newest three, the oldest player is let go');

log.length = 0;
forgetWarm('c');
assert.deepEqual(log, ['release c'], 'a forgotten clip lets its player go');
await warmClips(['c'], fake(() => 'meta'));
assert.deepEqual(log, ['release c', 'load c'], 'and is warmed again when asked');

log.length = 0;
await warmClips(['stuck'], fake(() => 'stuck'), 20);
assert.deepEqual(log, ['load stuck', 'release b'], 'a clip that never answers is given up (and held like the rest)');
log.length = 0;
const d = takeWarm('d');
assert.ok(d && d.src === 'd', 'the warm player is handed over with its clip');
assert.equal(takeWarm('d'), null, 'only once');
assert.equal(takeWarm('never'), null, 'nothing for a clip not warmed');
d!.muted = false;
d!.currentTime = 12;
giveBackWarm('d', d!);
assert.equal(d!.muted, true, 'given back muted');
assert.equal(d!.currentTime, 0, 'and back at the start');
assert.equal(takeWarm('d'), d, 'a player given back is handed over again');
giveBackWarm('d', d!);
assert.deepEqual(log, [], 'given back into its own place: nothing else let go');
log.length = 0;
forgetWarm('d');
assert.deepEqual(log, ['release d'], 'a revoked clip lets its player go');
const e = fake(() => 'meta')();
e.muted = true;
e.preload = 'auto';
e.src = 'gone';
log.length = 0;
giveBackWarm('gone', e);
assert.deepEqual(log, ['release gone'], 'a player for a clip no longer warmed is let go');
console.log('clipwarm: ok');
