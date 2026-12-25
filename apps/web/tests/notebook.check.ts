import { angleText, lrudText, parseAngle, parseLrud, suggestNext, swipeEnd, swipeOffset, tripDateText, tripSummary, withSide } from '../src/lib/notebook.ts';

let bad = 0;
const ok = (c: boolean, m: string) => { if (!c) { bad++; console.log('FAIL', m); } };

ok(parseLrud('', 'metric')?.value === null && parseLrud('', 'metric')?.open === false, 'blank is not measured');
ok(parseLrud('P', 'metric')?.open === true && parseLrud('p', 'imperial')?.value === null, 'P is open passage, not zero');
ok(parseLrud('0', 'metric')?.value === 0, 'zero is a wall at the station');
ok(Math.abs((parseLrud('10', 'imperial')?.value ?? 0) - 3.048) < 1e-9, 'a bare number is in the display unit');
ok(Math.abs((parseLrud('30 cm', 'imperial')?.value ?? 0) - 0.3) < 1e-9, 'an explicit unit wins');
const ledge = parseLrud('2.5/10', 'metric');
ok(ledge?.value === 10 && ledge.near === 2.5 && !ledge.open, 'two readings: the far one is the dimension, the near one the ledge');
ok(parseLrud('0/8.3', 'metric')?.near === 0 && parseLrud('0/8.3', 'metric')?.value === 8.3, 'a ledge can start at the station');
ok(parseLrud('10 / 2.5', 'metric')?.near === 2.5, 'either order is read');
ok(parseLrud('4/4', 'metric')?.value === 4 && parseLrud('4/4', 'metric')?.near === undefined, 'two the same are one reading');
ok(Math.abs((parseLrud('2.5/10 ft', 'metric')?.near ?? 0) - 0.762) < 1e-9, 'a unit written once is both numbers');
ok(['1/2/3', '/5', '5/', '/P', 'P/P', '2/P/P', 'x/P', '-1/4'].every((t) => parseLrud(t, 'metric') === undefined), 'half a pair is refused');
const lp = parseLrud('2.5/P', 'metric');
ok(lp?.value === 2.5 && lp.open && lp.near === undefined, 'a ledge with open passage past it');
ok(parseLrud('p / 2.5', 'metric')?.open === true && parseLrud('0/P', 'metric')?.value === 0, 'either order, and from the station');
ok(lrudText(2.5, true, 'metric') === '2.5/P' && lrudText(10, true, 'metric', 2.5) === '2.5/10/P', 'the P shows beside the length');
ok(parseLrud('2.5/10/P', 'metric')?.near === 2.5 && parseLrud('2.5/10/P', 'metric')?.open === true, 'what a cell shows can be typed back');
ok(lrudText(10, false, 'metric', 2.5) === '2.5/10' && lrudText(8.3, false, 'metric', 0) === '0/8.3', 'a ledge shows near then far');
ok(withSide(withSide(null, 'left', 10, false, 2.5), 'left', 9, false).left_near === null, 'a single reading replaces both');
ok(parseLrud('abc', 'metric') === undefined && parseLrud('-2', 'metric') === undefined, 'junk and negatives are refused');
ok(lrudText(null, true, 'metric') === 'P' && lrudText(null, false, 'metric') === '' && lrudText(3.048, false, 'imperial') === '10', 'cells show what they hold');
ok(parseAngle('', 'compass') === null && parseAngle('--', 'clino') === null, 'blank is not read');
ok(parseAngle('360', 'compass') === 0 && parseAngle('45.5', 'compass') === 45.5 && parseAngle('361', 'compass') === undefined, 'compass is 0 to 360');
ok(parseAngle('-12', 'clino') === -12 && parseAngle('91', 'clino') === undefined && parseAngle('x', 'clino') === undefined, 'clino is -90 to 90');
ok(angleText(45) === '45' && angleText(45.04) === '45' && angleText(null) === '', 'angles show one decimal at most');
const l = withSide(null, 'left', 2, false);
ok(l.left === 2 && l.right === null && !l.left_open, 'a side replaces only itself');
ok(withSide(l, 'left', null, true).left_open === true, 'open replaces a value');

ok(suggestNext('A93', new Set()) === 'A94' && suggestNext('B9', new Set()) === 'B10' && suggestNext('12', new Set()) === '13', 'the next number');
ok(suggestNext('A93', new Set(['A94', 'A95'])) === 'A96', 'a taken name is skipped so a loop is never closed by accident');
ok(suggestNext('D07', new Set()) === 'D08' && suggestNext('C09', new Set()) === 'C10', 'zero padding is kept');
ok(suggestNext('ENT', new Set()) === '' && suggestNext('', new Set()) === '', 'no number, no suggestion');

ok(suggestNext('A7', new Set(), 'B') === 'B1', 'a prefix starts its own names at the tie-in');
ok(suggestNext('B3', new Set(), 'B') === 'B4', 'within the prefix the number goes on');
ok(suggestNext('A7', new Set(['B1', 'B2']), 'B') === 'B3', 'a prefixed name already taken is skipped');
ok(suggestNext('BX3', new Set(), 'B') === 'B1', 'a name that only starts with the prefix letters is not one of its stations');
ok(suggestNext('A7', new Set(), '') === 'A8' && suggestNext('A7', new Set(), ' ') === 'A8', 'no prefix, as before');

ok(tripDateText('2024-05-11') === '11 May 2024' && tripDateText('') === 'No date' && tripDateText('spring 1998') === 'spring 1998', 'a trip date reads as people write it');
ok(tripSummary({ date: '2024-05-11', declination: null, cavers: 3, instruments: '' }) === '11 May 2024 · Decl. — · 3 cavers · No instruments', 'the summary line');
ok(tripSummary({ date: '', declination: 3.14, cavers: 1, instruments: 'DistoX2' }) === 'No date · Decl. 3.1° · 1 caver · DistoX2', 'one caver, a declination, instruments');
ok(tripSummary({ date: '2024-05-11', declination: -2, cavers: 0, instruments: '' }).includes('No team'), 'no team');
ok(!swipeEnd(-59, false) && swipeEnd(-60, false) && swipeEnd(-200, false), 'a shot opens after 60 px left');
ok(swipeEnd(59, true) && !swipeEnd(60, true) && swipeEnd(-30, true), 'an open shot closes after 60 px back');
ok(swipeOffset(-30, false) === -30 && swipeOffset(-300, false) === -88 && swipeOffset(40, false) === 0 && swipeOffset(30, true) === -58 && swipeOffset(200, true) === 0, 'a row never slides past its Delete nor right of home');

if (bad) process.exit(1);
console.log('notebook ok');
