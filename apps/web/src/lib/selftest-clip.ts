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

/** Records the frames shown while `video` plays for `ms` after play(); then pauses it. */
async function playFor(video: FrameVideo, ms: number): Promise<Stretch> {
  const shown: Shown[] = [];
  let on = true;
  const watch = () => video.requestVideoFrameCallback?.((now, meta) => {
    if (!on) return;
    shown.push({ at: now, media: meta.mediaTime, clock: video.currentTime });
    watch();
  });
  watch();
  const playedAt = performance.now();
  await video.play().catch(() => undefined);
  await wait(ms);
  on = false;
  video.pause();
  return summarise(shown, playedAt);
}

/** Runs the test on `video` (already in the full view with its overlays), reporting each line to `log`. */
export async function runClipSync(video: HTMLVideoElement, log: (line: string) => void): Promise<void> {
  const v = video as FrameVideo;
  if (!v.requestVideoFrameCallback) {
    log('clip-sync: this browser cannot report shown frames (requestVideoFrameCallback)');
    return;
  }
  const t0 = performance.now();
  if (v.readyState < 2) await new Promise<void>((done) => v.addEventListener('loadeddata', () => done(), { once: true }));
  log(`clip-sync: ready after ${Math.round(performance.now() - t0)} ms, ${v.videoWidth}x${v.videoHeight}, ${v.duration.toFixed(1)} s`);
  v.pause();
  v.currentTime = 0;
  for (let n = 1; n <= 3; n++) {
    log(stretchLine(n, await playFor(v, 4000)));
    await wait(1500); // paused, as a person would
  }
  log('clip-sync: done');
}
