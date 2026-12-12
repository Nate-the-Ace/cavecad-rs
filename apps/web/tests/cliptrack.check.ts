// A clip's direction track (lib/clip-track.ts): its path, making and reading it, the direction at a time, the range in
// words, and placing samples on the clip's own time. Run: npm run test:cliptrack
import { TRACK_VERSION, alignToClip, directionOn, isTrackPath, makeTrack, parseTrack, rangeText, setDirectionOn, stripLabels, trackAt, trackPathOf, trackRange, trueHeading } from '../src/lib/clip-track.ts';

let bad = 0;
const ok = (c: boolean, m: string) => {
  if (!c) {
    bad++;
    console.log('FAIL', m);
  }
};
const near = (a: number | null, b: number) => a !== null && Math.abs(a - b) < 1e-6;
const ID = '01J9Z8Q4V6W2X3Y4Z5A6B7C8D9';
const SHA = 'ab'.repeat(32);

// paths
ok(trackPathOf(`images/${ID}.mov`) === `images/${ID}.track.json` && trackPathOf(`images/${ID}-cdcdcdcd.mp4`) === `images/${ID}-cdcdcdcd.track.json`, 'the track sits beside its clip');
ok(isTrackPath(`images/${ID}.track.json`) && isTrackPath(`images/${ID}-cdcdcdcd.track.json`), 'a track key');
ok(!isTrackPath(`images/${ID}.json`) && !isTrackPath(`Trip 1/${ID}.track.json`) && !isTrackPath('images/notes.track.json'), 'anything else is not a track');

// making and reading
const tr = makeTrack(SHA, [[1.004, 230.04, 5.04], [0, 216, -3], [2, 262, 12], [Number.NaN, 1, 1], [3, null, null]])!;
ok(tr.version === TRACK_VERSION && tr.clip_sha === SHA, 'a track names its version and its clip');
ok(JSON.stringify(tr.samples) === '[[0,216,-3],[1,230,5],[2,262,12]]', `sorted, rounded, unusable samples dropped (got ${JSON.stringify(tr.samples)})`);
ok(makeTrack(SHA, [[0, 1, 1]]) === null, 'one sample is not a track');
ok(JSON.stringify(parseTrack(JSON.stringify(tr), SHA)) === JSON.stringify(tr), 'read back as written');
ok(parseTrack(JSON.stringify(tr), 'cd'.repeat(32)) === null, 'a track of another clip (a retake) is not used');
ok(parseTrack(JSON.stringify({ ...tr, version: 2 }), SHA) === null && parseTrack('nope', SHA) === null && parseTrack(JSON.stringify({ ...tr, samples: [[0, 'x', 1], [1, 2, 3]] }), SHA) === null, 'a newer, broken or malformed file is refused');

// the direction at a time
ok(near(trackAt(tr, 0.5).heading, 223) && near(trackAt(tr, 0.5).tilt, 1), 'between samples: interpolated');
ok(near(trackAt(tr, -1).heading, 216) && near(trackAt(tr, 9).heading, 262), 'outside the samples: the end values');
const north = makeTrack(SHA, [[0, 350, 0], [1, 10, 0]])!;
ok(near(trackAt(north, 0.5).heading, 0), 'a pan through north goes the short way round');
ok(near(trueHeading(358, 4), 2) && trueHeading(null, 4) === null && near(trueHeading(10, null), 10), 'true heading: magnetic plus the declination');

// range in words
ok(rangeText(tr, null) === 'Direction 216°–262° magnetic over the clip · tilt −3° to +12°', `magnetic (got ${rangeText(tr, null)})`);
ok(rangeText(makeTrack(SHA, [[0, 212, -3], [1, 258, 12]])!, 4.2) === 'Direction 216°–262° true over the clip · tilt −3° to +12°', 'true, with the declination');
const r = trackRange(north, 0)!;
ok(r.from === 350 && r.to === 10, `a pan through north reads 350°–10° (got ${r.from}–${r.to})`);
ok(rangeText(makeTrack(SHA, [[0, null, -80], [1, null, -85]])!, 4) === 'No heading · tilt −85° to −80°', 'a pitch: tilt only');

// samples onto the clip's time: the clip ended at endAt and lasted `seconds`
// the clip ran from 106 s to 130 s on the recorder's clock: 100 s and 131 s fall outside it, 117 s is 11 s in
const al = alignToClip([{ at: 100, heading: 1, tilt: 2 }, { at: 117, heading: 3, tilt: 4 }, { at: 131, heading: 5, tilt: 6 }], 130, 24);
ok(JSON.stringify(al) === '[[11,3,4]]', `only samples inside the clip, on its time (got ${JSON.stringify(al)})`);

// the compass strip's labels
const labels = stripLabels(231, 120).map((l) => l.label).join(' ');
ok(labels.includes('SW') && labels.includes('W') && labels.includes('240'), `the strip around 231° (got ${labels})`);

// the Direction switch, remembered on this device (on by default)
const mem = new Map<string, string>();
const st = { getItem: (k: string) => mem.get(k) ?? null, setItem: (k: string, v: string) => void mem.set(k, v), removeItem: (k: string) => void mem.delete(k) };
ok(directionOn(st) === true && directionOn(null) === true, 'on by default');
setDirectionOn(st, false);
ok(directionOn(st) === false, 'the last choice is kept');

import { sweepOf } from '../src/lib/clip-track.ts';
ok(JSON.stringify(sweepOf([216, 231, 262, 250])) === '[216,262]', 'a sweep: lowest to highest, following the turns');
ok(JSON.stringify(sweepOf([350, 10, 20])) === '[350,380]', 'through north: 350° on to 20° (380)');
ok(sweepOf([null, null]) === null && sweepOf([5]) === null, 'no sweep from nothing or one value');

// An overlay that appears on a clip already playing (its depth file or track loaded after autoplay began) starts
// following it at once: the play event it would have waited for has already gone by.
import { followIfPlaying } from '../src/lib/clip-track.ts';
{
  let started = 0;
  const start = () => { started++; };
  followIfPlaying({ paused: false, ended: false }, start);
  ok(started === 1, 'a clip already playing: the overlay starts following now');
  followIfPlaying({ paused: true, ended: false }, start);
  ok(started === 1, 'a paused clip: it waits for play');
  followIfPlaying({ paused: false, ended: true }, start);
  ok(started === 1, 'an ended clip: nothing to follow');
}

// The heading and tilt values read over anything, the depth tint included: white text over a dark edge.
import { drawDirection } from '../src/lib/clip-overlay.ts';
{
  const said: { text: string; fill: string; kind: 'fill' | 'stroke' }[] = [];
  const st: Record<string, unknown> = { fillStyle: '', strokeStyle: '' };
  const stack: Record<string, unknown>[] = [];
  const g = new Proxy(st, {
    get(t, k: string) {
      if (k === 'save') return () => stack.push({ ...t });
      if (k === 'restore') return () => Object.assign(t, stack.pop());
      if (k === 'fillText') return (text: string) => said.push({ text, fill: String(t.fillStyle), kind: 'fill' });
      if (k === 'strokeText') return (text: string) => said.push({ text, fill: String(t.strokeStyle), kind: 'stroke' });
      if (k in t) return t[k];
      return () => {};
    },
    set(t, k: string, v) { t[k] = v; return true; },
  }) as unknown as CanvasRenderingContext2D;
  drawDirection(g, 360, 640, 329, -12);
  const heading = said.filter((x) => x.text === '329° true');
  const tilt = said.filter((x) => x.text === '−12°');
  ok(heading.some((x) => x.kind === 'fill' && x.fill === '#fff') && heading.some((x) => x.kind === 'stroke'), 'heading value: white, with a dark edge');
  ok(tilt.some((x) => x.kind === 'fill' && x.fill === '#fff') && tilt.some((x) => x.kind === 'stroke'), 'tilt value: white, with a dark edge');
}

if (bad) process.exit(1);
console.log('cliptrack ok');
