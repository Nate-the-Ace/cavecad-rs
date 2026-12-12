import assert from 'node:assert/strict';
import { readFolded, writeFolded, broughtInLine, againLine, replaceQuestion, checkBringInPrefix } from '../src/lib/bring-in.ts';

const mem = new Map<string, string>();
const store = { getItem: (k: string) => mem.get(k) ?? null, setItem: (k: string, v: string) => void mem.set(k, v), removeItem: (k: string) => void mem.delete(k) };
assert.equal(readFolded(store, 'b'), null);
writeFolded(store, 'b', { into: 'shelf-a', name: 'Pitfall Cave', from: "Ana's iPhone" });
assert.deepEqual(readFolded(store, 'b'), { into: 'shelf-a', name: 'Pitfall Cave', from: "Ana's iPhone" });
mem.set('cavecad.folded:x', '{broken');
assert.equal(readFolded(store, 'x'), null);

assert.equal(
  broughtInLine({ theirName: "Pitfall Cave (from Ana's iPhone)", yourName: 'Pitfall Cave', stations: 11, tied: 2, renamed: ['N2', 'N11'], renamedCount: 10, trips: 1, photos: 4, clips: 1, notes: 2, from: "Ana's iPhone" }),
  "Brought Pitfall Cave (from Ana's iPhone) into Pitfall Cave: 11 stations (2 tied, 10 renamed N2 to N11), 1 trip, 4 photos, 1 clip, 2 voice notes. Ana's iPhone gets this cave at its next sync.",
);
assert.equal(
  broughtInLine({ theirName: 'X', yourName: 'Y', stations: 0, tied: 0, renamed: [], renamedCount: 0, trips: 0, photos: 3, clips: 0, notes: 0, from: 'Phone' }),
  'Brought X into Y: 3 photos. Phone gets this cave at its next sync.',
);
assert.equal(againLine("Ana's iPhone", 'Pitfall Cave', 'Pitfall Cave', 3), "Ana's iPhone sent more of its own Pitfall Cave (3 changes); it went into Pitfall Cave.");
assert.equal(replaceQuestion('Pitfall Cave', "Nathan's Mac"), "Replace your Pitfall Cave with the one from Nathan's Mac? Everything of yours is in it.");
assert.deepEqual(checkBringInPrefix(' n '), { ok: true, prefix: 'N' });
assert.equal(checkBringInPrefix('').ok, false);
assert.equal(checkBringInPrefix('N2').ok, false);
assert.equal(checkBringInPrefix('ABCDEFGHI').ok, false);
console.log('bringin: all checks passed');
