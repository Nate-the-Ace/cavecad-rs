import assert from 'node:assert/strict';
import { readFolded, writeFolded, forgetFolded, foldedToLearn, headOfOps, liveFolded, broughtInLine, againLine, replaceQuestion, checkBringInPrefix, undoesOf, undoneLine, copyOfName, shownName } from '../src/lib/bring-in.ts';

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
assert.equal(
  broughtInLine({ theirName: 'X', yourName: 'Y', stations: 4, tied: 0, renamed: [], renamedCount: 2, trips: 0, photos: 0, clips: 0, notes: 0, from: 'Phone' }),
  'Brought X into Y: 4 stations (2 renamed). Phone gets this cave at its next sync.',
);
// one station renamed: its new name once, not "C2 to C2"
assert.equal(
  broughtInLine({ theirName: 'X', yourName: 'Y', stations: 4, tied: 1, renamed: ['C2', 'C2'], renamedCount: 1, trips: 1, photos: 0, clips: 0, notes: 0, from: 'Phone' }),
  'Brought X into Y: 4 stations (1 tied, 1 renamed C2), 1 trip. Phone gets this cave at its next sync.',
);
assert.equal(
  broughtInLine({ theirName: 'X', yourName: 'Y', stations: 0, tied: 0, renamed: [], renamedCount: 0, trips: 0, photos: 0, clips: 0, notes: 0, from: 'Phone' }),
  'Brought X into Y. Phone gets this cave at its next sync.',
);
// learning the folded index: only ids not yet indexed, once each
const recs = [{ id: 'shelf-a' }, { id: 'shelf-z' }];
assert.deepEqual(foldedToLearn(['b', 'c', 'c', ''], 'shelf-z', 'Pitfall Cave', store, recs), [{ id: 'c', folded: { into: 'shelf-z', name: 'Pitfall Cave', from: '' } }]);
assert.deepEqual(foldedToLearn([], 'shelf-z', 'P', store, recs), []);
assert.deepEqual(foldedToLearn(['q'], 'shelf-z', 'P', null, recs), [{ id: 'q', folded: { into: 'shelf-z', name: 'P', from: '' } }]);
// an entry pointing at a cave no longer kept, in the Trash or kept only as a backup counts as absent: replaced when learning
assert.deepEqual(foldedToLearn(['b'], 'shelf-z', 'P', store, [{ id: 'shelf-z' }]), [{ id: 'b', folded: { into: 'shelf-z', name: 'P', from: '' } }]);
assert.deepEqual(foldedToLearn(['b'], 'shelf-z', 'P', store, [{ id: 'shelf-a', trashedAt: 5 }, { id: 'shelf-z' }]).length, 1);
assert.deepEqual(foldedToLearn(['b'], 'shelf-z', 'P', store, [{ id: 'shelf-a', backupOf: 'x' }, { id: 'shelf-z' }]).length, 1);
// ... and ignored when routing
assert.deepEqual(liveFolded(store, 'b', recs), { into: 'shelf-a', name: 'Pitfall Cave', from: "Ana's iPhone" });
assert.equal(liveFolded(store, 'b', [{ id: 'shelf-z' }]), null);
assert.equal(liveFolded(store, 'b', [{ id: 'shelf-a', trashedAt: 1 }]), null);
assert.equal(liveFolded(store, 'nope', recs), null);
forgetFolded(store, 'b');
assert.equal(readFolded(store, 'b'), null);
assert.equal(againLine("Ana's iPhone", 'Pitfall Cave', 'Pitfall Cave', 3), "Ana's iPhone sent more of its own Pitfall Cave (3 changes); it went into Pitfall Cave.");
assert.equal(replaceQuestion('Pitfall Cave', "Nathan's Mac"), "Replace your Pitfall Cave with the one from Nathan's Mac? Everything of yours is in it.");
assert.deepEqual(checkBringInPrefix(' n '), { ok: true, prefix: 'N' });
assert.equal(checkBringInPrefix('').ok, false);
assert.equal(checkBringInPrefix('N2').ok, false);
assert.equal(checkBringInPrefix('ABCDEFGHI').ok, false);
// the head of a cave: which changes it holds, whatever order its file lists them in
const a1 = { stamp: { actor: 'a', clock: 1 }, action: { x: 1 } };
const b2 = { stamp: { actor: 'b', clock: 2 }, action: { y: 2 } };
const h1 = await headOfOps(JSON.stringify([a1, b2]));
assert.equal(h1, await headOfOps(JSON.stringify([b2, a1])));
assert.notEqual(h1, await headOfOps(JSON.stringify([a1])));
assert.match(h1, /^[0-9a-f]{64}$/);
assert.equal(await headOfOps('not json'), '');
// Delete forever of a trashed copy ends the Undo bring-in that would bring it back; Undo then never claims it is back
assert.deepEqual(undoesOf([{ id: 'a', bringInUndo: { copyId: 'c' } }, { id: 'b' }, { id: 'd', bringInUndo: { copyId: 'x' } }], 'c'), ['a']);
assert.equal(undoneLine('P (from T)', 'P', true), 'Undid the bring-in of P (from T): P is as it was, and P (from T) is back on the shelf.');
assert.equal(undoneLine('P (from T)', 'P', false), 'Undid the bring-in of P (from T): P is as it was, and P (from T) was deleted forever, so it is not back on the shelf.');
// a copy a sync added beside a same-name cave is shown under its own name on this device only (the cave keeps its name)
assert.deepEqual(copyOfName('Pitfall Cave', "Pitfall Cave (from Ana's iPhone 2)"), { base: 'Pitfall Cave', from: "Ana's iPhone 2" });
assert.equal(copyOfName('Pitfall Cave', 'Pitfall Cave'), null);
assert.equal(copyOfName('Pitfall Cave', 'Other (from X)'), null);
assert.equal(shownName({ name: 'Pitfall Cave', copyOf: { base: 'Pitfall Cave', from: "Ana's iPhone 2" } }), "Pitfall Cave (from Ana's iPhone 2)");
assert.equal(shownName({ name: 'Pitfall Cave' }), 'Pitfall Cave');
console.log('bringin: all checks passed');
