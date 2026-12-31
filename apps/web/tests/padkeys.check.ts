// The iPad's own pads (src/lib/pad-keys.ts) and the Pencil rule (src/lib/pencil.ts).
import assert from 'node:assert/strict';
import { lettersOf, swapLetter, typeKey } from '../src/lib/pad-keys.ts';
import { PENCIL_MS, pencilInUse, sawPointer } from '../src/lib/pencil.ts';

let bad = 0;
const is = (got: unknown, want: unknown, m: string) => { if (JSON.stringify(got) !== JSON.stringify(want)) { bad++; console.log('FAIL', m, got, want); } };

is(typeKey('30', '4', true), '4', 'the first digit starts the number again');
is(typeKey('4', '2', false), '42', 'the next one goes after it');
is(typeKey('4', '.', false), '4.', 'a point after a digit');
is(typeKey('4.5', '.', false), '4.5', 'one point only');
is(typeKey('30', '.', true), '0.', 'a point first is nought point');
is(typeKey('-', '.', false), '-0.', 'also after a minus');
is(typeKey('2.5/1', '.', false), '2.5/1.', 'the second of two readings has its own point');
is(typeKey('30', 'del', true), '', 'delete on a cell just entered clears it');
is(typeKey('30', 'del', false), '3', 'delete takes the last one');
is(typeKey('12', '\u00b1', true), '-12', 'the sign turns and keeps the number');
is(typeKey('4', 'P', true), 'P', 'P is open passage');
is(typeKey('2.5/', 'P', false), '2.5/P', 'open past a ledge');
is(typeKey('P', '7', false), '7', 'a number replaces P');
is(typeKey('2.5', '/', true), '2.5/', 'a ledge goes after the near reading');
is(typeKey('5', 'ok', false), '5', 'enter changes nothing');

is(lettersOf([]), ['A', 'B', 'C', 'D'], 'a cave with no survey');
is(lettersOf(['F1', 'F2', 'B1', '12', 'f3']), ['A', 'B', 'C', 'F'], 'the letters in use, filled up');
is(lettersOf(['Z1', 'Y1', 'X1', 'W1', 'W2', 'V1']), ['V', 'W', 'X', 'Y'], 'four at most');

is(pencilInUse(5), false, 'no Pencil yet: a finger draws');
sawPointer({ pointerType: 'touch', timeStamp: 10 });
is(pencilInUse(11), false, 'a finger is not a Pencil');
sawPointer({ pointerType: 'pen', timeStamp: 100 });
is(pencilInUse(100 + PENCIL_MS - 1), true, 'the Pencil draws and a finger moves the page');
is(pencilInUse(100 + PENCIL_MS), false, 'put down for a while, a finger draws again');

if (bad) process.exit(1);
assert.deepEqual(swapLetter(['A', 'B', 'C', 'D'], 1, 'M'), ['A', 'M', 'C', 'D']);
assert.deepEqual(swapLetter(['A', 'B', 'C', 'D'], 0, 'D'), ['D', 'B', 'C', 'A'], 'a letter already there changes places');
console.log('pad keys: ok');
