// A self-test of clip playback on a device (simulator or phone), started by the link cavecad://selftest/clip-sync:
// the newest clip with depth plays in the real full view with Depth colour and Direction on, is paused and resumed
// three times, and what was measured is written to the app's diagnostic log (lib/native-bluetooth.ts `dlog`). Nothing
// here changes the cave. The summary maths is browser-free and checked in tests/selftestclip.check.ts.

/** One presented video frame: when it was shown (ms, performance clock), the clip time it shows, and the playback clock
 *  (`currentTime`, which follows the sound) at that moment. */
export interface Shown { at: number; media: number; clock: number }

/** What one stretch of playing measured. */
export interface Stretch {
  /** ms from play() to the first new frame shown. */
  startMs: number;
  /** Frames shown, and how many came more than 50 ms after the one before (a visible stall). */
  frames: number;
  stalls: number;
  /** The longest gap between shown frames, ms. */
  worstGapMs: number;
  /** Picture against sound: the playback clock minus the frame shown, ms (median and worst). Positive: picture behind. */
  avMedianMs: number;
  avWorstMs: number;
}

/** Sums up one stretch of playing from its shown frames (in order) and when play() was called. */
export function summarise(shown: Shown[], playedAt: number): Stretch {
  if (!shown.length) return { startMs: Infinity, frames: 0, stalls: 0, worstGapMs: 0, avMedianMs: 0, avWorstMs: 0 };
  let stalls = 0;
  let worst = 0;
  for (let i = 1; i < shown.length; i++) {
    const gap = shown[i].at - shown[i - 1].at;
    if (gap > 50) stalls++;
    if (gap > worst) worst = gap;
  }
  const av = shown.map((s) => (s.clock - s.media) * 1000).sort((a, b) => a - b);
  const mid = av[Math.floor(av.length / 2)];
  const far = av.reduce((m, x) => (Math.abs(x) > Math.abs(m) ? x : m), 0);
  return { startMs: shown[0].at - playedAt, frames: shown.length, stalls, worstGapMs: worst, avMedianMs: mid, avWorstMs: far };
}

/** One log line for a stretch. */
export function stretchLine(n: number, s: Stretch): string {
  const r = (x: number) => (Number.isFinite(x) ? Math.round(x) : 'none');
  return `clip-sync stretch ${n}: start ${r(s.startMs)} ms, ${s.frames} frames, ${s.stalls} stalls (worst gap ${r(s.worstGapMs)} ms), picture vs sound median ${r(s.avMedianMs)} ms, worst ${r(s.avWorstMs)} ms`;
}

/** Waits `ms`. */
const wait = (ms: number) => new Promise<void>((done) => setTimeout(done, ms));

type FrameVideo = HTMLVideoElement & { requestVideoFrameCallback?: (cb: (now: number, meta: { mediaTime: number }) => void) => number };

/** Records the frames shown for `ms` after `begin` (play, or nothing when the clip is already playing); then pauses.
 *  Also how far the playback clock moved, so a frozen picture over a running clock shows. */
async function record(video: FrameVideo, ms: number, begin: () => Promise<unknown>): Promise<Stretch & { clockMoved: number; seeks: number; pageFrames: number; worstPageGap: number }> {
  const shown: Shown[] = [];
  let on = true;
  // seeks made while it plays (a trim span looping back seeks), and how busy the page's own frames were
  let seeks = 0;
  const seeking = () => seeks++;
  video.addEventListener('seeking', seeking);
  let pageFrames = 0;
  let worstPageGap = 0;
  let lastPage = performance.now();
  const page = (now: number) => {
    if (!on) return;
    pageFrames++;
    worstPageGap = Math.max(worstPageGap, now - lastPage);
    lastPage = now;
    requestAnimationFrame(page);
  };
  requestAnimationFrame(page);
  const watch = () => video.requestVideoFrameCallback?.((now, meta) => {
    if (!on) return;
    shown.push({ at: now, media: meta.mediaTime, clock: video.currentTime });
    watch();
  });
  watch();
  const from = video.currentTime;
  const playedAt = performance.now();
  await begin().catch(() => undefined);
  await wait(ms);
  on = false;
  video.removeEventListener('seeking', seeking);
  const clockMoved = video.currentTime - from;
  video.pause();
  return { ...summarise(shown, playedAt), clockMoved, seeks, pageFrames, worstPageGap };
}

/** The shown player in the full view (it changes after a flip). */
const shownPlayer = () => document.querySelector<HTMLVideoElement>('.full .vwrap:not(.hidden) video');
/** Flips the full view one photo along (as the arrow keys do). */
function flip(dir: 'ArrowLeft' | 'ArrowRight') {
  document.querySelector('.full')?.dispatchEvent(new KeyboardEvent('keydown', { key: dir, bubbles: true }));
}

/** Runs the test the way a person uses a clip: opened (it plays by itself), paused and resumed twice, then flipped to the
 *  photo before it and back. Each stretch is reported to `log`, with how far the playback clock moved. */
export async function runClipSync(video: HTMLVideoElement, log: (line: string) => void, canFlip = false): Promise<void> {
  const v = video as FrameVideo;
  if (!v.requestVideoFrameCallback) {
    log('clip-sync: this browser cannot report shown frames (requestVideoFrameCallback)');
    return;
  }
  const t0 = performance.now();
  const line = (name: string, s: Stretch & { clockMoved: number; seeks: number; pageFrames: number; worstPageGap: number }) =>
    log(`${stretchLine(0, s).replace('stretch 0', name)}, clock moved ${s.clockMoved.toFixed(2)} s, ${s.seeks} seeks, page ${s.pageFrames} frames (worst gap ${Math.round(s.worstPageGap)} ms)`);
  line('opened', await record(v, 4000, async () => undefined));
  log(`clip-sync: (readyState ${v.readyState} ${Math.round(performance.now() - t0)} ms after opening)`);
  for (let n = 1; n <= 2; n++) {
    await wait(1500); // paused, as a person would
    line(`resume ${n}`, await record(v, 4000, () => v.play()));
  }
  if (canFlip) {
    flip('ArrowLeft');
    await wait(1200);
    flip('ArrowRight');
    await wait(50);
    const back = shownPlayer() as FrameVideo | null;
    if (!back) log('clip-sync: after the flip back no player is shown');
    else line(`flip back${back === v ? ' (same player)' : ' (new player)'}`, await record(back, 4000, async () => undefined));
  }
  log('clip-sync: done');
}
