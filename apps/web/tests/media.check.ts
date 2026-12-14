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

// ---- the registry props (lib/media-props.ts) with a stand-in engine ----
import { clipProps, mediaInfoProps, mediaTimeProp, photoHeadingProp, photoTiltProp, NO_CLIP, type MediaData } from '../src/lib/media-props.ts';
import { tripProp } from '../src/lib/trip-prop.ts';
import { commonProps, relative, sharedValue, shiftAll, type Subject } from '../src/lib/properties.ts';

type M = Subject<MediaData>;
const calls: string[] = [];
const io = {
  photoSetTrip: (ids: string[], t: string) => (calls.push(`trip ${ids}=${t}`), 'ok'),
  noteSetTrip: (ids: string[], t: string) => (calls.push(`ntrip ${ids}=${t}`), 'ok'),
  photoSetTaken: (id: string, iso: string) => (calls.push(`taken ${id}=${iso}`), 'ok'),
  noteSetRecorded: (id: string, iso: string) => (calls.push(`recorded ${id}=${iso}`), 'ok'),
  photoTurnHeading: (ids: string[], d: number) => (calls.push(`turn ${ids}=${d}`), 'ok'),
  photoSetHeadingTurn: (id: string, t: number | null) => (calls.push(`hturn ${id}=${t}`), 'ok'),
  photoSetHeadingGiven: (id: string, h: number | null) => (calls.push(`hgiven ${id}=${h}`), 'ok'),
  photoTurnTilt: (ids: string[], d: number) => (calls.push(`tilt ${ids}=${d}`), 'ok'),
  photoSetTiltTurn: (id: string, t: number | null) => (calls.push(`tturn ${id}=${t}`), 'ok'),
  photoSetTiltGiven: (id: string, t: number | null) => (calls.push(`tgiven ${id}=${t}`), 'ok'),
  photoSetTrim: (id: string, a: number | null, b: number | null) => (calls.push(`trim ${id}=${a},${b}`), 'ok'),
  photoSetPoster: (id: string, t: number | null) => (calls.push(`poster ${id}=${t}`), 'ok'),
  photoSetMute: (ids: string[], on: boolean) => (calls.push(`mute ${ids}=${on}`), 'ok'),
};
const data = (s: M) => s.data;
const pic = (id: string, o: Partial<MediaData> = {}): M => ({ type: 'photo', id, data: { ...NO_CLIP, trip: 't1', time: '2026-12-13T09:00:00-05:00', seconds: null, clip: false, depth: null, ...o } });
const vn = (id: string, o: Partial<MediaData> = {}): M => ({ type: 'voice', id, data: { ...NO_CLIP, trip: 't1', time: '2026-12-13T09:00:00-05:00', seconds: 18, clip: false, depth: null, ...o } });
const tripsP = () => [{ id: 't1', name: 'Trip 1', date: '2026-12-13' }, { id: 't2', name: 'Trip 2', date: '2026-12-14' }];
const timeP = mediaTimeProp<M>(io, data, tripsP, () => 0);
const tripP = tripProp<M>({ ...io, moveShotToTrip: () => 'ok', setLineTrip: () => 'ok' }, (s) => s.data.trip, tripsP);
const headP = photoHeadingProp<M>(io, data, () => null);
const tiltP = photoTiltProp<M>(io, data, () => null);
const [inP, outP, posterP, muteP] = clipProps<M>(io, data);
const [lenP, depthP] = mediaInfoProps<M>(data);

ok(commonProps([pic('p1'), vn('v1')], [timeP, tripP, headP]).map((p) => p.id).join() === 'media.time,trip', 'a photo and a voice note share Time and Trip, not Heading');
calls.length = 0;
timeP.write(pic('p1'), '2026-12-13T16:30');
ok(calls.join() === 'taken p1=2026-12-13T16:30:00-05:00', `a typed time is written in its own zone (got ${calls.join()})`);
calls.length = 0;
const picked3 = [pic('a', { time: '2026-12-13T09:00:00-05:00' }), pic('b', { time: '2026-12-13T09:08:00-05:00' }), vn('c', { time: '2026-12-13T09:29:00-05:00' })];
ok(relative(picked3, timeP) && !relative([picked3[0]], timeP), 'several picked: Shift all by');
ok(shiftAll(picked3, timeP, 65) === 'ok' && calls.join('|') === 'taken a=2026-12-13T10:05:00-05:00|taken b=2026-12-13T10:13:00-05:00|recorded c=2026-12-13T10:34:00-05:00', `each moved by the same minutes (got ${calls.join('|')})`);
const off = timeP.hint!([pic('x', { time: '2026-12-14T00:35:00-05:00' }), pic('y')]);
ok(!!off && off.text.includes('1 of 2') && off.fix?.label === 'Move to Trip 2', `off its trip's date: a note and Move to (got ${off?.text} / ${off?.fix?.label})`);
calls.length = 0;
off!.fix!.run();
ok(calls.join() === 'trip x=t2', 'Move to changes only the one off its date');
ok(timeP.hint!([pic('y')]) === null, 'on its date: no note');

calls.length = 0;
const withReading = pic('h', { heading: 200, shown_heading: 204, declination: 4 });
headP.write(withReading, 210);
ok(calls.join() === 'turn h=6', `a typed heading turns the reading by the difference (got ${calls.join()})`);
calls.length = 0;
headP.write(withReading, null);
ok(calls.join() === 'hturn h=null', 'emptied: the correction goes, the reading stays');
const pitch = pic('n', { heading: null, shown_heading: null, declination: 4 });
ok(headP.gate!.when(pitch) && !headP.gate!.when(withReading) && headP.gate!.press === 'Type one…', 'no reading: Type one… first');
calls.length = 0;
headP.write(pitch, 100);
ok(calls.join() === 'hgiven n=96', 'typed for a photo with no reading: given, magnetic');
calls.length = 0;
ok(shiftAll([withReading, pitch], headP, 5) === 'ok' && calls.join('|') === 'turn h=5|turn n=5', 'Turn all by turns each (the engine leaves one with nothing)');
ok(headP.several === 'Turn all by' && tiltP.several === 'Tilt all by', 'the relative words');
calls.length = 0;
tiltP.write(pic('t', { tilt: 5, shown_tilt: 5 }), 9);
ok(calls.join() === 'tilt t=4', 'a typed tilt corrects by the difference');

const clipS = pic('c1', { clip: true, seconds: 24, span: [2, 10], trim_in: 2, trim_out: 10, poster_at: 6, depth: 'lidar' });
ok(inP.applies(clipS) && !inP.applies(pic('s1')), 'trim settings only on a clip');
calls.length = 0;
inP.write(clipS, 3);
outP.write(clipS, null);
posterP.write(clipS, 7);
muteP.write(clipS, true);
ok(calls.join('|') === 'trim c1=3,10|trim c1=2,null|poster c1=7|mute c1=true', `In keeps Out, Out keeps In (got ${calls.join('|')})`);
ok(sharedValue([clipS], posterP).value === 6, 'the poster shown');
ok(lenP.read(clipS) === '0:24' && lenP.read(vn('v9')) === '0:18' && depthP.read(clipS) === 'Measured', 'Length and Depth read');
ok(!depthP.applies(vn('v9')) && lenP.write(clipS, 'x').startsWith('error'), 'read only');

// ---- transcript language (lib/voice-props.ts) ----
import { languageChoices, voiceLanguageProp } from '../src/lib/voice-props.ts';
const choices = languageChoices('en-US', ['en-US', 'fr-FR'], ['de-DE', 'fr-FR', ''], 'en');
ok(choices.map(([v]) => v).join() === ',en-US,fr-FR,de-DE', `the device's own, its languages, then used ones it lacks (got ${choices.map(([v]) => v).join()})`);
ok(choices[3][1].endsWith('(not on this device)') && !choices[2][1].includes('not on'), 'a language this device lacks says so');
const langCalls: string[] = [];
const langP = voiceLanguageProp<Subject<{ language: string }>>({ setNoteLanguage: (id, l) => (langCalls.push(`${id}=${l}`), 'ok') }, (s) => s.data, () => false, () => choices);
ok(!langP.applies({ type: 'voice', id: 'v', data: { language: '' } }) && langP.applies({ type: 'voice', id: 'v', data: { language: 'fr-FR' } }), 'shown where the device transcribes, or the note has a language');
langP.write({ type: 'voice', id: 'v', data: { language: '' } }, 'fr-FR');
ok(langCalls.join() === 'v=fr-FR', 'a change only sets the language (the text is not touched)');

if (bad) process.exit(1);
console.log('media ok');
