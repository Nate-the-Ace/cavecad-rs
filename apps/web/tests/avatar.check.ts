// node --experimental-strip-types tests/avatar.check.ts
import assert from 'node:assert/strict';
import { centreSquare, initials } from '../src/lib/avatar.ts';

assert.deepEqual(centreSquare(400, 300), [50, 0, 300], 'a wide photo keeps its middle');
assert.deepEqual(centreSquare(300, 400), [0, 50, 300], 'a tall photo keeps its middle');
assert.deepEqual(centreSquare(128, 128), [0, 0, 128]);
assert.equal(initials('Nathan Schonegg'), 'NS');
assert.equal(initials('  ana  '), 'A');
assert.equal(initials('Mary Ann de Vries'), 'MV');
assert.equal(initials(''), '?');
console.log('avatar: ok');
