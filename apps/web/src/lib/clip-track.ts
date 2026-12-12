// A clip's direction track (spec "Video clips", direction track): heading (magnetic) and tilt sampled about 10 times a
// second while the clip records, kept beside the clip as `images/<photo id>.track.json`, a package file the sync carries.
// Nothing is baked into the video; the playback overlay, the sheet's range line and the Map draw from this. This file
// has no browser in it: the format, its path, making and reading it, the direction at a time, the range in words, the
// compass strip's labels and the device's Direction switch.

/** The format's version. */
export const TRACK_VERSION = 1;
/** One sample: seconds from the clip's start, heading (degrees magnetic, or null), tilt (degrees, or null). */
export type TrackSample = [number, number | null, number | null];
/** A track as stored: its version, the SHA-256 of the clip it was recorded with, and its samples in time order. */
export interface ClipTrack {
  version: number;
  clip_sha: string;
  samples: TrackSample[];
}
/** A sample as a recorder took it: `at` on the recorder's own clock (seconds). */
export interface TimedSample {
  at: number;
  heading: number | null;
  tilt: number | null;
}

const TRACK_PATH = /^images\/[0-7][0-9A-HJKMNP-TV-Z]{25}(-[0-9a-f]{8})?\.track\.json$/;
/** True for a track's package path and store key: `images/<photo id>.track.json` (or with `-<8 hex>` after a retake). */
export const isTrackPath = (path: string): boolean => TRACK_PATH.test(path);
/** The track beside a clip: the clip's path with `.track.json` in place of its extension. */
export const trackPathOf = (clipPath: string): string => clipPath.replace(/\.[^./]+$/, '.track.json');

const norm = (v: number) => ((v % 360) + 360) % 360;
const r1 = (v: number) => Math.round(v * 10) / 10 + 0;
/** The shortest turn from a to b, degrees (-180..180]. */
const turn = (a: number, b: number) => {
  const d = ((((b - a) % 360) + 540) % 360) - 180;
  return d === -180 ? 180 : d;
};

/** A track for the clip with SHA-256 `clipSha`: samples in time order, rounded, unusable ones dropped (at most 1200). Null with fewer than two. */
export function makeTrack(clipSha: string, raw: TrackSample[]): ClipTrack | null {
  const samples = raw
    .filter(([t]) => Number.isFinite(t) && t >= 0)
    .map(([t, h, a]): TrackSample => [Math.round(t * 100) / 100, h !== null && Number.isFinite(h) ? r1(norm(h)) : null, a !== null && Number.isFinite(a) ? r1(Math.max(-90, Math.min(90, a))) : null])
    .filter(([, h, a]) => h !== null || a !== null)
    .sort((x, y) => x[0] - y[0])
    .slice(0, 1200);
  return samples.length >= 2 ? { version: TRACK_VERSION, clip_sha: clipSha, samples } : null;
}

/** Reads a track file: null when it is not one, is another version, is malformed, or belongs to another clip. */
export function parseTrack(text: string, clipSha: string): ClipTrack | null {
  try {
    const v = JSON.parse(text) as Partial<ClipTrack>;
    if (v.version !== TRACK_VERSION || v.clip_sha !== clipSha || !Array.isArray(v.samples) || v.samples.length < 2) return null;
    const num = (x: unknown) => x === null || (typeof x === 'number' && Number.isFinite(x));
    const fine = v.samples.every((s) => Array.isArray(s) && s.length === 3 && typeof s[0] === 'number' && num(s[1]) && num(s[2]));
    return fine ? (v as ClipTrack) : null;
  } catch {
    return null;
  }
}

/** Heading (magnetic) and tilt at `t` seconds: interpolated between samples (heading the short way round), the end values outside them. */
export function trackAt(track: ClipTrack, t: number): { heading: number | null; tilt: number | null } {
  const s = track.samples;
  const last = s[s.length - 1];
  if (t <= s[0][0]) return { heading: s[0][1], tilt: s[0][2] };
  if (t >= last[0]) return { heading: last[1], tilt: last[2] };
  let i = 1;
  while (s[i][0] < t) i++;
  const [t0, h0, a0] = s[i - 1];
  const [t1, h1, a1] = s[i];
  const k = t1 > t0 ? (t - t0) / (t1 - t0) : 0;
  const heading = h0 === null || h1 === null ? (h0 ?? h1) : norm(h0 + turn(h0, h1) * k);
  const tilt = a0 === null || a1 === null ? (a0 ?? a1) : a0 + (a1 - a0) * k;
  return { heading, tilt };
}

/** A true heading: magnetic plus the declination at the station (none known: as measured). */
export const trueHeading = (magnetic: number | null, declination: number | null): number | null => (magnetic === null ? null : norm(magnetic + (declination ?? 0)));

/** The headings swept (true when a declination is given), following the turns, and the tilts, over the whole clip. */
export function trackRange(track: ClipTrack, declination: number | null): { from: number | null; to: number | null; tiltMin: number | null; tiltMax: number | null } {
  let acc: number | null = null;
  let prev = 0;
  let lo = 0;
  let hi = 0;
  const tilts: number[] = [];
  for (const [, h, a] of track.samples) {
    if (a !== null) tilts.push(a);
    if (h === null) continue;
    if (acc === null) {
      acc = lo = hi = h;
    } else {
      acc += turn(prev, h);
      lo = Math.min(lo, acc);
      hi = Math.max(hi, acc);
    }
    prev = h;
  }
  const d = declination ?? 0;
  return {
    from: acc === null ? null : Math.round(norm(lo + d)),
    to: acc === null ? null : Math.round(norm(hi + d)),
    tiltMin: tilts.length ? Math.round(Math.min(...tilts)) : null,
    tiltMax: tilts.length ? Math.round(Math.max(...tilts)) : null,
  };
}

const signed = (v: number) => `${v > 0 ? '+' : v < 0 ? '−' : ''}${Math.abs(v)}°`;
/** The range in words: `Direction 216°–262° true over the clip · tilt −3° to +12°` (magnetic when no declination is known). */
export function rangeText(track: ClipTrack, declination: number | null): string {
  const r = trackRange(track, declination);
  const head = r.from === null ? 'No heading' : `Direction ${r.from}°–${r.to}° ${declination ? 'true' : 'magnetic'} over the clip`;
  return r.tiltMin === null ? head : `${head} · tilt ${signed(r.tiltMin)} to ${signed(r.tiltMax!)}`;
}

/**
 * Samples a recorder took (on its own clock) placed on the clip's time. The clip ended at `endAt` and lasted `seconds`,
 * so it started at `endAt - seconds`. Only samples inside the clip are kept.
 */
export function alignToClip(samples: TimedSample[], endAt: number, seconds: number): TrackSample[] {
  const start = endAt - seconds;
  return samples.map((s): TrackSample => [s.at - start, s.heading, s.tilt]).filter(([t]) => t >= 0 && t <= seconds);
}

const NAMES: Record<number, string> = { 0: 'N', 45: 'NE', 90: 'E', 135: 'SE', 180: 'S', 225: 'SW', 270: 'W', 315: 'NW' };
/** The compass strip's labels within `span` degrees around `center` (true): every 15°, compass points at the eighths, numbers at other 30s. `offset` is degrees from the centre. */
export function stripLabels(center: number, span = 120): { deg: number; offset: number; label: string }[] {
  const out: { deg: number; offset: number; label: string }[] = [];
  const first = Math.ceil((center - span / 2) / 15) * 15;
  for (let d = first; d <= center + span / 2; d += 15) {
    const deg = norm(d);
    const label = NAMES[deg] ?? (deg % 30 === 0 ? String(deg) : '');
    out.push({ deg, offset: d - center, label });
  }
  return out;
}

/** The part of `localStorage` the Direction switch uses (passed in, so this runs in node). */
export interface SwitchStorage {
  getItem(key: string): string | null;
  setItem(key: string, value: string): void;
}
const DIRECTION_KEY = 'cavecad.clipDirection';
/** Whether the direction overlay is shown on this device (on unless the person turned it off). */
export function directionOn(storage: SwitchStorage | null): boolean {
  try {
    return storage?.getItem(DIRECTION_KEY) !== '0';
  } catch {
    return true;
  }
}
/** Remembers the person's choice for the direction overlay on this device. */
export function setDirectionOn(storage: SwitchStorage | null, on: boolean): void {
  try {
    storage?.setItem(DIRECTION_KEY, on ? '1' : '0');
  } catch {
    /* not remembered */
  }
}

/** The extent of a sweep of angles (degrees, nulls skipped), following the turns: `[low, high]` with high ≥ low (may pass 360). Null with fewer than two. */
export function sweepOf(values: (number | null)[]): [number, number] | null {
  const v = values.filter((x): x is number => x !== null);
  if (v.length < 2) return null;
  let acc = v[0];
  let lo = acc;
  let hi = acc;
  for (let i = 1; i < v.length; i++) {
    acc += turn(v[i - 1], v[i]);
    lo = Math.min(lo, acc);
    hi = Math.max(hi, acc);
  }
  const base = Math.round(norm(lo));
  return [base, base + Math.round(hi - lo)];
}

/**
 * Starts an overlay following a clip that is already playing. An overlay can appear after playback began (its depth
 * file or direction track loads after the clip autoplays), and then the `play` event it waits for has already gone by.
 */
export function followIfPlaying(video: { paused: boolean; ended: boolean }, start: () => void): void {
  if (!video.paused && !video.ended) start();
}
