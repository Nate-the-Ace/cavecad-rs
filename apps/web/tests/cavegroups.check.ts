// Run: npm run test:cavegroups
import assert from 'node:assert/strict';
import { freshName, groupOf, putInGroup, readGroups, renamed, without, type CaveGroups } from '../src/lib/cave-groups.ts';

const none = readGroups(null);
assert.deepEqual(none, { groups: [], in: {} });
assert.deepEqual(readGroups({ groups: [{ id: 'a', name: 'A' }, { id: 'a', name: 'again' }, { name: 'no id' }, 7, null], in: { c1: 'a', c2: 5 } }), { groups: [{ id: 'a', name: 'A' }], in: { c1: 'a' } });

let g: CaveGroups = { groups: [{ id: 'a', name: 'Kentucky' }, { id: 'b', name: 'New group' }], in: {} };
assert.equal(freshName(none), 'New group');
assert.equal(freshName(g), 'New group 2');

// a cave kept here is known by its shelf id, then by its room once it has one
g = putInGroup(g, { id: 'c1' }, 'a');
assert.equal(groupOf(g, { id: 'c1' }), 'a');
assert.equal(groupOf(g, { id: 'c1', room: 'r1' }), 'a', 'going onto the server does not lose its group');
g = putInGroup(g, { id: 'c1', room: 'r1' }, 'b');
assert.deepEqual(g.in, { r1: 'b' }, 'one place for a cave, under its room');
assert.equal(groupOf(g, { room: 'r1' }), 'b', 'another device finds it by the room');

g = renamed(g, 'b', '  Club  ');
assert.equal(g.groups[1].name, 'Club');
assert.equal(renamed(g, 'b', '   '), g, 'an empty name changes nothing');
assert.equal(groupOf(g, { room: 'r1' }), 'b', 'a rename keeps its caves');

assert.equal(groupOf(without(g, 'b'), { room: 'r1' }), '');
assert.equal(groupOf({ groups: [], in: { r1: 'gone' } }, { room: 'r1' }), '', 'a group that is gone is no group');
assert.deepEqual(putInGroup(g, { id: 'c1', room: 'r1' }, '').in, {});
console.log('cave groups: ok');
