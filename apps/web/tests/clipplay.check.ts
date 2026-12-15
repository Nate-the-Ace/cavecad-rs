// Playing a clip inside its trim span must not seek it (lib/clip-play.ts followSpan). WebKit's currentTime moves on
// between two reads in one frame; a check that read it twice saw a "difference" every frame and seeked the video back,
// so the picture stalled (14 Dec 2026: one seek per frame on the phone). Run: npm run test:clipplay
import { followSpan } from '../src/lib/clip-play.ts';

let bad = 0;
const ok = (c: boolean, m: string) => {
  if (!c) bad++;
  console.log(`${c ? 'ok  ' : 'FAIL'} ${m}`);
};

// one animation frame at a time, run by hand
let frames: ((t: number) => void)[] = [];
(globalThis as unknown as { requestAnimationFrame: (f: (t: number) => void) => number }).requestAnimationFrame = (f) => frames.push(f);
(globalThis as unknown as { cancelAnimationFrame: (n: number) => void }).cancelAnimationFrame = () => {};
const step = () => {
  const now = frames;
  frames = [];
  for (const f of now) f(0);
};

/** A playing video whose clock moves on a little at every read, as WebKit's does; counts the seeks. */
function liveVideo(start: number) {
  let clock = start;
  let seeks = 0;
  const handlers: Record<string, () => void> = {};
  const v = {
    paused: false,
    ended: false,
    muted: false,
    readyState: 4,
    get currentTime() {
      clock += 0.001;
      return clock;
    },
    set currentTime(t: number) {
      seeks++;
      clock = t;
    },
    addEventListener: (k: string, f: () => void) => (handlers[k] = f),
    removeEventListener: () => {},
  };
  return { v: v as unknown as HTMLVideoElement, seeks: () => seeks, time: () => clock };
}

const playing = liveVideo(5);
const stop = followSpan(playing.v, () => ({ span: [0, 17.6], poster: null, mute: false }));
for (let i = 0; i < 60; i++) step();
ok(playing.seeks() === 0, `inside its span a playing clip is never seeked (${playing.seeks()} seeks in 60 frames)`);
stop();

const atEnd = liveVideo(17.7);
const stop2 = followSpan(atEnd.v, () => ({ span: [0, 17.6], poster: null, mute: false }));
step();
ok(atEnd.seeks() >= 1 && atEnd.time() < 1, 'past Out it loops back to In');
stop2();

if (bad) process.exit(1);
console.log('clipplay ok');
