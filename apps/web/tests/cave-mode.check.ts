// Phone cave mode's pure parts (lib/cave-mode.ts): the first new station's name, the roles text, the Check step's
// warnings, the holder guess and the Start at order.
// Run: npm run test:cavemode
import { parseAngle, SYNC_STOP_MS, syncDue, minutesSince, firstPicks, withPick, prefixOf, checks, doubled, firstNameProblem, guessHolder, joinDraws, nextName, parseDraws, startChoices, toggleDraw, viewsOf, type CrewMember } from '../src/lib/cave-mode.ts';

let failures = 0;
function check(what: string, ok: boolean) {
  if (!ok) failures += 1;
  console.log(`${ok ? 'ok  ' : 'FAIL'} ${what}`);
}

// the first new station (Nathan, 2026-12-23: X1 must never give X16)
const labels = ['A1', 'A2', 'A12', 'X1', 'X1.1', 'X1.5', 'B3', 'a20b', '7'];
check('one past the highest with the prefix', nextName('A', labels) === 'A13');
check('a prefix ending in a digit gets a dot', nextName('X1', labels) === 'X1.6');
check('X1 with nothing yet is X1.1', nextName('X1', ['A1']) === 'X1.1');
check('a new prefix starts at 1', nextName('Q', labels) === 'Q1');
check('no prefix counts plain numbers', nextName('', labels) === '8');
check('case is ignored', nextName('b', labels) === 'b4');
check('a taken first station is refused', firstNameProblem('a12', labels) === 'a12 is already in the survey');
check('a free one is fine', firstNameProblem('A13', labels) === '');
check('an empty one asks for a name', firstNameProblem('  ', labels) !== '');

check('a name numbers after its letters', prefixOf('D10') === 'D' && prefixOf('X1.6') === 'X1' && prefixOf('12') === '' && prefixOf('ENT') === 'ENT');
check('no prefix follows the start station', nextName(prefixOf('A12'), labels) === 'A13');

// roles text, as kept on the trip member
check('draws read in order, unknown dropped', parseDraws('Section, plan, sketch').join() === 'plan,section');
check('empty reads none', parseDraws('').length === 0 && parseDraws(null).length === 0);
check('joined in order', joinDraws(['section', 'plan']) === 'plan,section');
check('toggle on keeps order', toggleDraw(['section'], 'plan').join() === 'plan,section');
check('toggle off', toggleDraw(['plan', 'section'], 'plan').join() === 'section');
check('a phone with no draws follows the survey in Plan', viewsOf([]).join() === 'plan');

// the Check step: warnings only
const team: CrewMember[] = [
  { caver: 'n', name: 'Nathan', draws: ['plan'] },
  { caver: 'a', name: 'Ari', draws: ['profile', 'section'] },
];
const ok = checks({ x1: 'connected', team, holder: 'n', phones: [{ name: 'Ari', upToDate: true }], firstProblem: '' });
check('a full crew has nothing to warn about', ok.length === 0);
const w = checks({ x1: 'off', team: [team[0], { caver: 'b', name: 'Bea', draws: ['plan'] }], holder: '', phones: [{ name: 'Ari', upToDate: false }], firstProblem: '' }).map((x) => x.key);
check('no X1 warns', w.includes('x1'));
check('a missing role warns', w.includes('none-profile') && w.includes('none-section'));
check('a doubled role warns', w.includes('two-plan'));
check('no holder warns', w.includes('holder'));
check('a phone behind warns', w.includes('phone-Ari'));
check('doubled draws are found', [...doubled([team[0], { caver: 'b', name: 'Bea', draws: ['plan'] }])].join() === 'plan');

// who holds this phone: the signed-in name
check('holder by full name', guessHolder(team, 'nathan') === 'n');
check('holder by first name', guessHolder([{ caver: 'n', name: 'Nathan Schonegg', draws: [] }], 'Nathan') === 'n');
check('nobody signed in guesses nobody', guessHolder(team, '') === '');

// Start at: marked leads first
const rows = [
  { station: 'A1', kinds: [], status: '' },
  { station: 'A2', kinds: ['lead'], status: '' },
  { station: 'A3', kinds: ['lead'], status: 'closed' },
  { station: 'A4', kinds: [], status: 'open' },
];
const sc = startChoices(rows);
check('leads first, closed ones not', sc.leads.map((r) => r.station).join() === 'A2,A4');
check('the rest after', sc.others.map((r) => r.station).join() === 'A1,A3');

// the drawing menus: recent picks first
check('picks lead, each once, known only, five at most', firstPicks(['b', 'x', 'a', 'b', 'c', 'd', 'e', 'f'], ['a', 'b', 'c', 'd', 'e', 'f']).join() === 'b,a,c,d,e');
check('a pick moves to the front', withPick(['a', 'b', 'c'], 'c').join() === 'c,a,b');

// sync stops every 30 minutes
check('not due at 29 min', !syncDue(0, SYNC_STOP_MS - 60000));
check('due at 30 min', syncDue(0, SYNC_STOP_MS));
check('minutes since', minutesSince(0, 95 * 60000) === 95 && minutesSince(1000, 0) === 0);

// typed angles
check('compass reads', parseAngle('123.4', 0, 360) === 123.4 && parseAngle('12,5', 0, 360) === 12.5);
check('360 is north', parseAngle('360', 0, 360) === 0);
check('out of range is refused', parseAngle('361', 0, 360) === undefined && parseAngle('-91', -90, 90) === undefined);
check('clino may be negative', parseAngle('-12', -90, 90) === -12);
check('words are refused', parseAngle('abc', 0, 360) === undefined && parseAngle('', 0, 360) === undefined);

if (failures) {
  console.log(`${failures} failed`);
  process.exit(1);
}
console.log('all passed');
