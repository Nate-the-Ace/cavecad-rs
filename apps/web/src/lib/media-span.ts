// A clip's trim span, poster frame and corrected direction, without the engine (spec 2026-12-14-media-registry,
// decisions 1, 2 and 4). The engine keeps the same rules (crates/cave-photo `settings.rs`); these are what the views need
// between edits: where playback goes, where a dragged handle may go, how a time reads, and the direction a clip shows
// once a person's heading and tilt correction is added (its whole track turns by the same amount). Nothing invents a
// bearing: a missing heading stays missing.
import type { ClipTrack, TrackSample } from './clip-track';

/** The part of a clip that plays, [in, out] seconds. */
export type Span = [number, number];
/** The shortest span the trim handles leave (crates/cave-photo `MIN_SPAN`). */
export const MIN_SPAN = 0.1;

const norm = (v: number) => ((v % 360) + 360) % 360;
const clampTilt = (v: number) => Math.max(-90, Math.min(90, v));

/** True when `t` is inside the span (a still has none: everything is). */
export const inSpan = (t: number, span: Span | null): boolean => !span || (t >= span[0] - 1e-6 && t <= span[1] + 1e-6);

/** Where playback goes at time `t`: to In when before it, back to In (a loop) once it reaches Out, else stays. */
export function nextTime(t: number, span: Span): number {
  return t < span[0] - 0.05 || t >= span[1] ? span[0] : t;
}

/** A trim handle dragged to `t` seconds: the new span, within the clip and at least MIN_SPAN wide. */
export function dragTrim(span: Span, which: 'in' | 'out', t: number, seconds: number): Span {
  const x = Math.max(0, Math.min(seconds, t));
  return which === 'in' ? [Math.min(x, span[1] - MIN_SPAN), span[1]] : [span[0], Math.max(x, span[0] + MIN_SPAN)];
}

/** The poster frame for a span: the one set, pulled into the span, else the middle (crates/cave-photo `poster_of`). */
export function posterIn(span: Span, poster: number | null): number {
  return poster === null ? (span[0] + span[1]) / 2 : Math.max(span[0], Math.min(span[1], poster));
}

/** A time in a clip as `m:ss.s`. */
export function clipTimeText(t: number): string {
  const s = Math.round(Math.max(0, t) * 10) / 10;
  const m = Math.floor(s / 60);
  return `${m}:${(s - m * 60).toFixed(1).padStart(4, '0')}`;
}

/** A typed clip time (`1:02.5`, `62.5`, `0:07`) in seconds, or null. */
export function parseClipTime(text: string): number | null {
  const m = text.trim().match(/^(?:(\d+):)?(\d+(?:\.\d+)?)$/);
  if (!m) return null;
  const sec = Number(m[2]);
  if (m[1] !== undefined && sec >= 60) return null;
  return Number(m[1] ?? 0) * 60 + sec;
}

/** A length as `m:ss`. */
export function lengthText(seconds: number): string {
  const s = Math.round(seconds);
  return `${Math.floor(s / 60)}:${String(s % 60).padStart(2, '0')}`;
}

/** A turn kept above -180, up to 180 degrees. */
export function wrapTurn(deg: number): number {
  const d = norm(deg + 180) - 180;
  return d === -180 ? 180 : d;
}

/** The turn that makes a heading shown as `now` read `want`: the difference, the short way round. */
export const turnToShow = (now: number, want: number): number => wrapTurn(want - now);

/** A direction sample (heading magnetic or true, tilt) with a person's correction: turned, tilt within ±90; missing stays missing. */
export function turnedAim(a: { heading: number | null; tilt: number | null }, turn: number, tiltTurn: number): { heading: number | null; tilt: number | null } {
  return { heading: a.heading === null ? null : norm(a.heading + turn), tilt: a.tilt === null ? null : clampTilt(a.tilt + tiltTurn) };
}

/** What a photo's Heading and Tilt are shown from (the engine's `PhotoInfo` has all of these). */
export interface AimFacts {
  shown_heading: number | null;
  shown_tilt: number | null;
  declination: number | null;
  heading_turn: number;
  tilt_turn: number;
  span: Span | null;
}
/** A clip's track read at a time (lib/clip-track.ts `trackAt` bound to one track), or null when it has none. */
export type TrackAt = (t: number) => { heading: number | null; tilt: number | null };

/** The heading a photo's Heading field shows (true): a clip's at its trim In from its track, turned; else the engine's. */
export function shownHeadingAt(p: AimFacts, at: TrackAt | null): number | null {
  if (!p.span || !at) return p.shown_heading;
  const a = turnedAim(at(p.span[0]), p.heading_turn, p.tilt_turn);
  return a.heading === null ? null : norm(a.heading + (p.declination ?? 0));
}

/** The tilt a photo's Tilt field shows: a clip's at its trim In from its track, corrected; else the engine's. */
export function shownTiltAt(p: AimFacts, at: TrackAt | null): number | null {
  if (!p.span || !at) return p.shown_tilt;
  return turnedAim(at(p.span[0]), p.heading_turn, p.tilt_turn).tilt;
}

/** A clip's track as people see it: the samples inside its trim span (all of them when fewer than two are inside: the
 *  ends hold), each turned by the heading and tilt correction. The track itself when nothing changes. */
export function shownTrack(track: ClipTrack, p: { span: Span | null; heading_turn: number; tilt_turn: number }): ClipTrack {
  const inside = p.span ? track.samples.filter(([t]) => inSpan(t, p.span)) : track.samples;
  const kept = inside.length >= 2 ? inside : track.samples;
  if (!p.heading_turn && !p.tilt_turn && kept === track.samples) return track;
  return {
    ...track,
    samples: kept.map(([t, h, a]): TrackSample => {
      const x = turnedAim({ heading: h, tilt: a }, p.heading_turn, p.tilt_turn);
      return [t, x.heading, x.tilt];
    }),
  };
}

/** The magnetic heading a photo is shown with (its true heading less the declination), or null. */
export const correctedMagnetic = (p: { shown_heading: number | null; declination: number | null }): number | null =>
  p.shown_heading === null ? null : norm(p.shown_heading - (p.declination ?? 0));
