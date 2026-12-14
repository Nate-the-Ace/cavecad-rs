// Media on the registry without a browser (spec 2026-12-14-media-registry): a clip's trim span and poster, the trim
// handles, clip times, a heading correction on stills and on a clip's track, typed times in the cave's own zone, shifts
// that keep spacing, and the note when a shift moves an item off its trip's date.
// Run: npm run test:media
import { MIN_SPAN, clipTimeText, dragTrim, inSpan, lengthText, nextTime, parseClipTime, posterIn, shownHeadingAt, shownTiltAt, shownTrack, turnToShow, turnedAim, wrapTurn } from '../src/lib/media-span.ts';
import { dateOf, fromLocalInput, isoAt, localInput, offsetOf, parseShift, shiftIso, tripNote } from '../src/lib/media-time.ts';

let bad = false;
const ok = (c: boolean, m: string) => {
  if (!c) {
    bad = true;
    console.error('FAIL:', m);
  }
};
const near = (a: number | null, b: number) => a !== null && Math.abs(a - b) < 1e-9;

// turns
ok(wrapTurn(190) === -170 && wrapTurn(-190) === 170 && wrapTurn(-180) === 180 && wrapTurn(540) === 180, 'a turn is kept within ±180');
ok(turnToShow(350, 10) === 20 && turnToShow(10, 350) === -20, 'the turn that shows a typed heading goes the short way');
const t1 = turnedAim({ heading: 350, tilt: 85 }, 20, 10);
ok(t1.heading === 10 && t1.tilt === 90, 'a turned aim wraps the heading and keeps the tilt within ±90');
const t2 = turnedAim({ heading: null, tilt: null }, 5, 5);
ok(t2.heading === null && t2.tilt === null, 'a missing reading stays missing: nothing invents a bearing');

// span and poster
ok(posterIn([2, 10], null) === 6, 'no poster set: the middle of the span');
ok(posterIn([9, 24], 8) === 9, 'a poster before the span is pulled to In');
ok(!inSpan(1, [2, 10]) && inSpan(2, [2, 10]) && inSpan(10, [2, 10]) && inSpan(99, null), 'in the span (a still has none)');
ok(nextTime(10, [2, 10]) === 2 && nextTime(1, [2, 10]) === 2 && nextTime(5, [2, 10]) === 5, 'playback loops within the span');
const d1 = dragTrim([2, 10], 'in', 9.99, 24);
ok(near(d1[0], 10 - MIN_SPAN) && d1[1] === 10, 'In cannot pass Out');
ok(dragTrim([2, 10], 'out', 30, 24).join() === '2,24' && dragTrim([2, 10], 'in', -3, 24).join() === '0,10', 'handles stay within the clip');

// clip times
ok(clipTimeText(62.5) === '1:02.5' && clipTimeText(59.96) === '1:00.0' && clipTimeText(0) === '0:00.0', 'm:ss.s');
ok(parseClipTime('1:02.5') === 62.5 && parseClipTime('62.5') === 62.5 && parseClipTime('0:07') === 7, 'typed clip times');
ok(parseClipTime('0:75') === null && parseClipTime('x') === null && parseClipTime('') === null, 'not a clip time');
ok(lengthText(41.26) === '0:41' && lengthText(62) === '1:02', 'a length in m:ss');

// what Heading and Tilt show
const still = { shown_heading: 216, shown_tilt: 5, declination: 4, heading_turn: 0, tilt_turn: 0, span: null };
ok(shownHeadingAt(still, null) === 216 && shownTiltAt(still, null) === 5, 'a still shows what the engine shows');
const at = (t: number) => ({ heading: t < 5 ? 200 : 250, tilt: 3 });
const clip = { shown_heading: 216, shown_tilt: 3, declination: 4, heading_turn: 12, tilt_turn: -1, span: [6, 20] as [number, number] };
ok(shownHeadingAt(clip, at) === 266, 'a clip shows its heading at the trim In: track + turn + declination');
ok(shownTiltAt(clip, at) === 2, 'and its tilt at the trim In, corrected');

// the track as shown
const track = { version: 1, clip_sha: 'x', samples: [[0, 200, 0], [5, 210, 1], [10, 220, 2], [15, 230, 3]] as [number, number | null, number | null][] };
const s1 = shownTrack(track, { span: [4, 12], heading_turn: 10, tilt_turn: 0 });
ok(JSON.stringify(s1.samples) === JSON.stringify([[5, 220, 1], [10, 230, 2]]), `the samples inside the span, turned (got ${JSON.stringify(s1.samples)})`);
ok(shownTrack(track, { span: null, heading_turn: 0, tilt_turn: 0 }) === track, 'nothing to change: the same track');
const s2 = shownTrack(track, { span: [1, 4], heading_turn: 0, tilt_turn: 0 });
ok(s2.samples.length === 4, 'fewer than two samples inside: the whole track is kept (its ends hold)');
const s3 = shownTrack({ ...track, samples: [[0, null, -80], [1, null, -82]] }, { span: null, heading_turn: 30, tilt_turn: 0 });
ok(s3.samples.every(([, h]) => h === null), 'a pitch track gets no heading from a turn');

// times in the cave's own zone
ok(offsetOf('2026-12-13T14:05:00-05:00') === -300 && offsetOf('2026-12-13T14:05:00+0530') === 330, 'the offset a time carries');
ok(offsetOf('2026-12-13T15:00:00Z') === null && offsetOf('') === null && offsetOf('2026-12-13') === null, 'UTC or no time: no cave offset');
ok(isoAt(Date.UTC(2026, 11, 13, 19, 5, 0), -300) === '2026-12-13T14:05:00-05:00', 'an instant written at an offset');
ok(localInput('2026-12-13T14:05:00-05:00', 60) === '2026-12-13T14:05', 'shown in its own zone, not the device’s');
ok(localInput('2026-12-13T15:00:00Z', -300) === '2026-12-13T10:00', 'no offset: the device’s zone');
ok(fromLocalInput('2026-12-13T16:30', '2026-12-13T14:05:00-05:00', 60) === '2026-12-13T16:30:00-05:00', 'typed in the zone of the time it replaces');
ok(fromLocalInput('2026-12-13T10:00', '', -300) === '2026-12-13T10:00:00-05:00', 'no time before: the device’s zone');
ok(fromLocalInput('nope', '', 0) === null, 'not a time');
ok(shiftIso('2026-12-13T23:30:00-05:00', 65, 0) === '2026-12-14T00:35:00-05:00', 'a shift crosses midnight in its own zone');
const three = ['2026-12-13T09:00:00-05:00', '2026-12-13T09:08:00-05:00', '2026-12-13T09:29:00-05:00'];
const moved = three.map((x) => shiftIso(x, 65, 0));
const gaps = (xs: string[]) => xs.slice(1).map((x, i) => Date.parse(x) - Date.parse(xs[i])).join();
ok(gaps(moved) === gaps(three) && moved[0] === '2026-12-13T10:05:00-05:00', 'Shift all by keeps their spacing');
ok(parseShift('+1 h 05 min') === 65 && parseShift('-20 min') === -20 && parseShift('−20 min') === -20, 'a typed shift');
ok(parseShift('+1:05') === 65 && parseShift('90') === 90 && parseShift('-2 h') === -120, 'other ways to type it');
ok(parseShift('soon') === null && parseShift('') === null, 'not a shift');
ok(dateOf('2026-12-14T00:35:00-05:00', 0) === '2026-12-14', 'the date in its own zone');

// off its trip's date
const trips = [{ id: 't1', name: 'Trip 1', date: '2026-12-13' }, { id: 't2', name: 'Trip 2', date: '2026-12-14' }];
const note = tripNote([{ id: 'a', time: '2026-12-14T00:35:00-05:00', trip: 't1' }, { id: 'b', time: '2026-12-13T20:00:00-05:00', trip: 't1' }, { id: 'c', time: '', trip: 't1' }], trips, 0);
ok(note !== null && note.ids.join() === 'a' && note.moveTo?.id === 't2', 'one item left its trip’s date; Trip 2 fits it');
ok(tripNote([{ id: 'b', time: '2026-12-13T20:00:00-05:00', trip: 't1' }], trips, 0) === null, 'on its date: no note');
ok(tripNote([{ id: 'a', time: '2026-12-20T10:00:00-05:00', trip: 't1' }], trips, 0)?.moveTo === null, 'no trip fits: no Move to');

if (bad) process.exit(1);
console.log('media ok');
