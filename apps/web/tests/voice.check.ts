// Voice notes without a browser (lib/voice-files.ts): which files are recordings, where a note's sound is kept, the clock
// and the words lists show, groups and counts, which type the recorder writes, what a press of the Note button does, the
// level meter and the 16 kHz samples for the on-device transcript.
// Run: npm run test:voice
import { MAX_NOTE_BYTES, MAX_NOTE_SECONDS, MIN_HOLD_MS, clock, downsample, groupNotes, isNotePath, joinPcm, levelOf, noteBy, noteCounts, noteExt, noteFileName, noteMeta, noteMime, noteProblem, noteTitle, parseHoldToTalk, pressAction, recorderType, shortNotePath } from '../src/lib/voice-files.ts';

let bad = 0;
const ok = (c: boolean, m: string) => {
  if (!c) {
    bad++;
    console.log('FAIL', m);
  }
};
const ID = '01J9Z8Q4V6W2X3Y4Z5A6B7C83K';

// files
ok(noteExt('Memo 12.M4A') === 'm4a' && noteExt('a.mp3') === 'mp3' && noteExt('a.webm') === 'webm', 'recording extensions, any case');
ok(noteExt('blob', 'audio/webm;codecs=opus') === 'webm' && noteExt('blob', 'audio/mp4') === 'm4a', 'a recording with no extension goes by its type');
ok(noteExt('notes.txt') === null && noteExt('scan.pdf', 'application/pdf') === null, 'anything else is not a recording');
ok(isNotePath(`audio/${ID}.m4a`) && isNotePath(`audio/${ID}-cdcdcdcd.WEBM`), 'a note path: audio/ + note id (+ a Re-record mark) + recording extension');
ok(!isNotePath('audio/interview.m4a') && !isNotePath(`images/${ID}.m4a`) && !isNotePath(`audio/../${ID}.m4a`), 'any other audio file or an unsafe path is not a note path');
ok(noteFileName(`audio/${ID}.m4a`) === `${ID}.m4a`, 'the name inside audio/');
ok(noteMime(`audio/${ID}.m4a`) === 'audio/mp4' && noteMime(`audio/${ID}.webm`) === 'audio/webm', 'the type a player is told');
ok(MAX_NOTE_BYTES === 25 * 1024 * 1024 && MAX_NOTE_SECONDS === 300, '25 MB, and a recording stops at 5 minutes');
ok(noteProblem('a.m4a', 26 * 1024 * 1024).includes('25 MB') && noteProblem('a.txt', 3).includes('not a recording') && noteProblem('a.m4a', 3) === '', 'what cannot be added says why');

// words
ok(clock(41.3) === '0:41' && clock(59.6) === '0:59' && clock(300) === '5:00' && clock(null) === '', 'the clock: minutes and seconds gone by');
ok(shortNotePath(`audio/${ID}.m4a`) === 'audio/…3K.m4a', 'a missing recording is named short');
const N = { id: 'n1', trip: 't1', title: '', seconds: 41.3, recorded_at: '2026-12-13T15:00:00Z' };
ok(noteTitle(N) === 'Voice note' && noteTitle({ ...N, title: ' Bat roost ' }) === 'Bat roost', 'a note with no title reads Voice note');
ok(noteMeta(N, 'en-US') === '0:41 · Dec 13', `the meta line (got ${noteMeta(N, 'en-US')})`);
ok(noteMeta({ ...N, seconds: null, recorded_at: '' }, 'en-US') === '', 'what is unknown is left out');
ok(noteBy(N) === '' && noteBy({ by_name: 'Dana Lee' }) === 'by Dana Lee', 'the note-by slot names who recorded it, or nothing');
ok(noteMeta({ ...N, by_name: 'Dana Lee' }, 'en-US') === '0:41 · Dec 13 · by Dana Lee', 'the meta line ends with who recorded it');

// counts and groups
const L = [
  { station: 'S4', station_label: 'A4', waiting: false },
  { station: 'S4', station_label: 'A4', waiting: false },
  { station: null, station_label: 'B9', waiting: true },
  { station: 'S2', station_label: 'A2', waiting: false },
];
ok(JSON.stringify(noteCounts(L)) === '{"S4":2,"S2":1}', 'counts per station; waiting notes have none');
ok(groupNotes(L).map((g) => g.title).join('|') === 'A4 · 2 notes|Waiting for B9 · 1 note|A2 · 1 note', 'groups in the order given, titled with their counts');

// the recorder
ok(JSON.stringify(recorderType((t) => t === 'audio/mp4' || t === 'audio/webm')) === '{"mime":"audio/mp4","ext":"m4a"}', 'iPhone: m4a');
ok(JSON.stringify(recorderType((t) => t.startsWith('audio/webm'))) === '{"mime":"audio/webm;codecs=opus","ext":"webm"}', 'Android: WebM with Opus');
ok(recorderType(() => false) === null, 'nothing it can record: no recorder');
ok(pressAction(false, 'click', false) === 'start' && pressAction(false, 'click', true) === 'stop', 'tap to start, tap to stop');
ok(pressAction(false, 'down', false) === 'none' && pressAction(false, 'up', true) === 'none', 'in tap mode the press itself does nothing');
ok(pressAction(true, 'down', false) === 'start' && pressAction(true, 'up', true) === 'stop' && pressAction(true, 'click', true) === 'none', 'hold to talk: down starts, up stops');
ok(MIN_HOLD_MS === 600, 'a hold shorter than this is not a note');
ok(parseHoldToTalk('on') && !parseHoldToTalk(null) && !parseHoldToTalk('off'), 'hold to talk is off unless turned on');
ok(levelOf(new Float32Array(128)) === 0 && levelOf(new Float32Array(128).fill(1)) === 1, 'the level meter: silence 0, full scale 1');
const d = downsample(new Float32Array([0.25, 0.25, 0.25, -0.25, -0.25, -0.25]), 48000);
ok(d.length === 2 && d[0] === 8192 && d[1] === -8192, `48 kHz to 16 kHz, averaged (got ${[...d]})`);
ok(downsample(new Float32Array(48000).fill(1), 48000).length === 16000, 'one second is 16000 samples');
ok(downsample(new Float32Array([2, -2]), 16000).join() === '32767,-32767', 'clipped to 16 bits');
ok(joinPcm([new Int16Array([1, 2]), new Int16Array([3])]).join() === '1,2,3', 'the parts joined in order');

import { VOICE_MARK_DY, onVoiceMark, voiceMarkDx } from '../src/lib/viewport/voice-mark.ts';
ok(voiceMarkDx(false) === 12 && voiceMarkDx(true) === 40, 'the microphone sits where the camera would, or right of it');
ok(onVoiceMark(112, 100 + VOICE_MARK_DY, 100, 100, false), 'a click on the microphone mark hits it');
ok(onVoiceMark(140, 100 + VOICE_MARK_DY, 100, 100, true) && !onVoiceMark(112, 100 + VOICE_MARK_DY, 100, 100, true), 'beside a camera mark, the camera place is not the microphone');
ok(!onVoiceMark(100, 100, 100, 100, false), 'a click on the station itself is not the mark');

import { clipTranscriptSlot, setClipTranscriber } from '../src/lib/photo-files.ts';
const CLIP = { id: 'c1', seconds: 24 };
ok(clipTranscriptSlot(CLIP) === '', 'no transcriber (a browser, the desktop): nothing about a transcript');
setClipTranscriber((p) => (p.id === 'c1' ? 'a lead on the right' : ''));
ok(clipTranscriptSlot(CLIP) === 'a lead on the right', 'a phone that transcribes offers the words heard in the clip');
setClipTranscriber(null);
ok(clipTranscriptSlot(CLIP) === '', 'and nothing again once it is taken away');

// Adding or re-recording a note never undoes: the recording is kept first, then the entry is made. An undo after an
// await could take back another edit in the same panel's history (a Bluetooth shot recorded in the notebook meanwhile).
{
  const { readFileSync } = await import('node:fs');
  const src = readFileSync(new URL('../src/lib/voice.svelte.ts', import.meta.url), 'utf8');
  ok(!/engine\.undo\(/.test(src), 'voice.svelte.ts never calls engine.undo');
  const add = src.slice(src.indexOf('async function keepNotes'), src.indexOf('export async function saveRecording'));
  const again = src.slice(src.indexOf('export async function rerecordNote'));
  ok(add.indexOf('keepRecording(') > -1 && add.indexOf('keepRecording(') < add.indexOf('engine.noteAdd('), 'a new note: the recording is kept before the entry is added');
  ok(again.indexOf('keepRecording(') > -1 && again.indexOf('keepRecording(') < again.indexOf('engine.noteRerecord('), 'a Re-record: the new recording is kept before the entry changes');
}

if (bad) process.exit(1);
console.log('voice ok');
