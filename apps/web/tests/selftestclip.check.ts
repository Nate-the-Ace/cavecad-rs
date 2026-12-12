// The clip self-test's summary (lib/selftest-clip.ts). Run: npm run test:selftestclip
import { summarise, stretchLine } from '../src/lib/selftest-clip.ts';

let bad = 0;
const ok = (c: boolean, m: string) => { if (!c) { bad++; console.log('FAIL', m); } };

// 30 fps for a second, picture 40 ms behind the sound, one 120 ms stall in the middle
const shown = [] as { at: number; media: number; clock: number }[];
let at = 1000;
for (let i = 0; i < 30; i++) {
  at += i === 15 ? 120 : 33.3;
  const media = i / 30;
  shown.push({ at, media, clock: media + 0.04 });
}
const s = summarise(shown, 950);
ok(Math.round(s.startMs) === 83, `start: first frame after play (${s.startMs})`);
ok(s.frames === 30 && s.stalls === 1 && Math.round(s.worstGapMs) === 120, `one stall of 120 ms (${s.stalls}, ${s.worstGapMs})`);
ok(Math.round(s.avMedianMs) === 40 && Math.round(s.avWorstMs) === 40, `picture 40 ms behind the sound (${s.avMedianMs})`);
ok(stretchLine(2, s).startsWith('clip-sync stretch 2: start 83 ms, 30 frames, 1 stalls'), stretchLine(2, s));
const none = summarise([], 0);
ok(none.frames === 0 && !Number.isFinite(none.startMs) && stretchLine(1, none).includes('start none'), 'no frames shown: said plainly');

if (bad) process.exit(1);
console.log('selftestclip ok');
