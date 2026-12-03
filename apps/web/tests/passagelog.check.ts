// The passage's log lines (src/lib/passage-log.ts): said once per change, and again for a new cave.
import { passageLog } from '../src/lib/passage-log.ts';

let bad = 0;
const ok = (c: boolean, m: string) => { if (!c) { bad++; console.log('FAIL', m); } };

const lines: string[] = [];
const p = passageLog((level, _source, message) => lines.push(`${level}:${message}`));
const miss = 'A2: the drawn wall misses a measured wall point by 1.0 m';

p.report({ filled: 0, notes: [] });
ok(lines.length === 0, 'nothing to say says nothing');
p.report({ filled: 2, notes: [miss] });
ok(lines.length === 2 && lines[0].startsWith('info:2 unmeasured stations') && lines[1] === `warn:${miss}`, 'the first build is logged');
p.report({ filled: 2, notes: [miss] });
p.report({ filled: 2, notes: [miss] });
ok(lines.length === 2, 'rebuilds that change nothing are not logged again');
p.report({ filled: 1, notes: [miss] });
ok(lines.length === 3 && lines[2].startsWith('info:1 unmeasured station filled'), 'a new count is logged, the same notes are not');
p.report({ filled: 1, notes: [miss, 'B4: the drawn wall could not be used for this passage; the measured walls are used'] });
ok(lines.length === 5, 'changed notes are logged');
p.report({ filled: 0, notes: [] });
ok(lines.length === 5, 'a count dropping to none and notes clearing say nothing');
p.report({ filled: 1, notes: [miss] });
ok(lines.length === 7, 'they are logged again when they come back');
p.reset();
p.report({ filled: 1, notes: [miss] });
ok(lines.length === 9, 'another cave opened: its notes are logged even when they read the same');

if (bad) { console.log(`${bad} failed`); process.exit(1); }
console.log('passage log ok');
