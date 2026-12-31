// When devices on a trip sync by themselves, and what a station's card lists.
import assert from 'node:assert/strict';
import { autoSyncDue, STEP_MS } from '../src/lib/auto-sync.ts';
const at = (o: object) => autoSyncDue({ syncing: false, drawing: false, behind: true, since: STEP_MS, ...o });
assert.equal(at({}), true);
assert.equal(at({ behind: false }), false, 'nothing new, no sync');
assert.equal(at({ syncing: true }), false, 'one at a time');
assert.equal(at({ drawing: true }), false, 'never under a line being drawn');
assert.equal(at({ since: STEP_MS - 1 }), false, 'not again at once');
console.log('auto sync: ok');
