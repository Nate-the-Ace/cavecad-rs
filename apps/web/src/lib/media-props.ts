// The settings of photos, clips and voice notes added by putting media on the registry (spec
// 2026-12-14-media-registry): Trip and Time (one property each for photos and voice notes, so a mixed pick changes them
// together), a photo's Heading and Tilt (a correction kept as a turn; "Type one…" for one with no reading), a clip's
// In, Out, Poster and Mute, and the read-only Length and Depth. Several picked: Time shifts all by minutes and Heading and
// Tilt turn all by degrees, so their differences are kept. Engine-free (the engine comes in as `MediaIO`).
import type { Prop, Subject, Value } from './properties';
import { lengthText, shownHeadingAt, shownTiltAt, turnToShow, type Span, type TrackAt } from './media-span';
import { fromLocalInput, shiftIso, tripNote, type TripDay } from './media-time';

/** The engine calls the media settings write through (lib/engine.ts). */
export interface MediaIO {
  photoSetTrip(ids: string[], trip: string): string;
  noteSetTrip(ids: string[], trip: string): string;
  photoSetTaken(id: string, iso: string): string;
  noteSetRecorded(id: string, iso: string): string;
  photoTurnHeading(ids: string[], delta: number): string;
  photoSetHeadingTurn(id: string, turn: number | null): string;
  photoSetHeadingGiven(id: string, magnetic: number | null): string;
  photoTurnTilt(ids: string[], delta: number): string;
  photoSetTiltTurn(id: string, turn: number | null): string;
  photoSetTiltGiven(id: string, tilt: number | null): string;
  photoSetTrim(id: string, start: number | null, end: number | null): string;
  photoSetPoster(id: string, at: number | null): string;
  photoSetMute(ids: string[], on: boolean): string;
}

/** What the media settings read from a photo or voice-note subject (a voice note has no aim and no clip parts). */
export interface MediaData {
  trip: string | null;
  /** When it was taken or recorded (ISO 8601 with its offset), or ''. */
  time: string;
  /** A clip's or a voice note's length in seconds; null for a still. */
  seconds: number | null;
  /** A photo that is a clip. */
  clip: boolean;
  heading: number | null;
  heading_given: number | null;
  heading_turn: number;
  tilt: number | null;
  tilt_given: number | null;
  tilt_turn: number;
  shown_heading: number | null;
  shown_tilt: number | null;
  declination: number | null;
  trim_in: number | null;
  trim_out: number | null;
  poster_at: number | null;
  span: Span | null;
  mute: boolean;
  /** The clip's depth as loaded (`lidar` measured, `estimated`), or null. */
  depth: 'lidar' | 'estimated' | null;
}

/** The aim and clip parts of something that has neither (a voice note). */
export const NO_CLIP = {
  heading: null,
  heading_given: null,
  heading_turn: 0,
  tilt: null,
  tilt_given: null,
  tilt_turn: 0,
  shown_heading: null,
  shown_tilt: null,
  declination: null,
  trim_in: null,
  trim_out: null,
  poster_at: null,
  span: null,
  mute: false,
} satisfies Omit<MediaData, 'trip' | 'time' | 'seconds' | 'clip' | 'depth'>;

const isMedia = (s: Subject): boolean => s.type === 'photo' || s.type === 'voice';
const num = (v: Value): number | null => (typeof v === 'number' && Number.isFinite(v) ? v : null);
const round1 = (v: number | null): number | null => (v === null ? null : Math.round(v * 10) / 10);

/** Which trip a photo or voice note was on: a choice of the cave's trips ('' for none). */
export function mediaTripProp<S extends Subject>(io: MediaIO, data: (s: S) => MediaData, trips: () => TripDay[]): Prop<S> {
  return {
    id: 'media.trip',
    label: 'Trip',
    group: 'Trip',
    control: 'select',
    options: () => [['', 'No trip'], ...trips().map((t): [string, string] => [t.id, t.name || t.date || 'Trip'])],
    applies: isMedia,
    read: (s) => data(s).trip ?? '',
    write: (s, v) => (s.type === 'photo' ? io.photoSetTrip([s.id], String(v ?? '')) : io.noteSetTrip([s.id], String(v ?? ''))),
  };
}

/** When a photo was taken or a voice note recorded: typed in its own zone; several picked, shifted all by minutes. */
export function mediaTimeProp<S extends Subject>(io: MediaIO, data: (s: S) => MediaData, trips: () => TripDay[], device: () => number): Prop<S> {
  const put = (s: S, iso: string) => (s.type === 'photo' ? io.photoSetTaken(s.id, iso) : io.noteSetRecorded(s.id, iso));
  const moveTrip = (s: S, trip: string) => (s.type === 'photo' ? io.photoSetTrip([s.id], trip) : io.noteSetTrip([s.id], trip));
  return {
    id: 'media.time',
    label: 'Time',
    group: 'Trip',
    control: 'datetime',
    several: 'Shift all by',
    applies: isMedia,
    read: (s) => data(s).time || null,
    write: (s, v) => {
      if (v === null || v === '') return put(s, '');
      const iso = fromLocalInput(String(v), data(s).time, device());
      return iso === null ? 'error: not a date and time' : put(s, iso);
    },
    shift: (s, minutes) => (data(s).time ? put(s, shiftIso(data(s).time, minutes, device())) : 'ok'),
    hint: (subjects) => {
      const note = tripNote(subjects.map((s) => ({ id: s.id, time: data(s).time, trip: data(s).trip })), trips(), device());
      if (!note) return null;
      const text = subjects.length === 1 ? "Not on its trip's date" : `${note.ids.length} of ${subjects.length} are no longer on their trip's date`;
      const to = note.moveTo;
      if (!to) return { text };
      return {
        text,
        fix: {
          label: `Move to ${to.name || to.date}`,
          run: () => {
            let r = 'ok';
            for (const s of subjects) {
              if (!note.ids.includes(s.id)) continue;
              const x = moveTrip(s, to.id);
              if (x !== 'ok') r = x;
            }
            return r;
          },
        },
      };
    },
  };
}

/** A photo's Heading (true): a correction of the reading; typed for one with no reading after Type one…; several picked, turned all by. */
export function photoHeadingProp<S extends Subject>(io: MediaIO, data: (s: S) => MediaData, track: (id: string) => TrackAt | null): Prop<S> {
  const shown = (s: S) => shownHeadingAt(data(s), track(s.id));
  return {
    id: 'photo.heading',
    label: 'Heading',
    group: 'Aim',
    control: 'angle',
    several: 'Turn all by',
    applies: (s) => s.type === 'photo',
    read: (s) => round1(shown(s)),
    write: (s, v) => {
      const d = data(s);
      const want = num(v);
      if (d.heading !== null) {
        if (want === null) return io.photoSetHeadingTurn(s.id, null);
        const now = shown(s);
        return now === null ? 'error: no heading to turn' : io.photoTurnHeading([s.id], turnToShow(now, want));
      }
      return io.photoSetHeadingGiven(s.id, want === null ? null : want - (d.declination ?? 0));
    },
    shift: (s, delta) => io.photoTurnHeading([s.id], delta),
    gate: { text: 'no bearing', press: 'Type one…', when: (s) => data(s).heading === null && data(s).heading_given === null },
  };
}

/** A photo's Tilt: a correction of the reading; typed for one with none after Type one…; several picked, tilted all by. */
export function photoTiltProp<S extends Subject>(io: MediaIO, data: (s: S) => MediaData, track: (id: string) => TrackAt | null): Prop<S> {
  const shown = (s: S) => shownTiltAt(data(s), track(s.id));
  const clamp = (v: number) => Math.max(-90, Math.min(90, v));
  return {
    id: 'photo.tilt',
    label: 'Tilt',
    group: 'Aim',
    control: 'angle',
    several: 'Tilt all by',
    applies: (s) => s.type === 'photo',
    read: (s) => round1(shown(s)),
    write: (s, v) => {
      const d = data(s);
      const want = num(v);
      if (d.tilt !== null) {
        if (want === null) return io.photoSetTiltTurn(s.id, null);
        const now = shown(s);
        return now === null ? 'error: no tilt to correct' : io.photoTurnTilt([s.id], clamp(want) - now);
      }
      return io.photoSetTiltGiven(s.id, want === null ? null : clamp(want));
    },
    shift: (s, delta) => io.photoTurnTilt([s.id], delta),
    gate: { text: 'not measured', press: 'Type one…', when: (s) => data(s).tilt === null && data(s).tilt_given === null },
  };
}

/** A clip's In, Out and Poster (times in the clip; emptied: the clip's own end, or the middle) and Mute. */
export function clipProps<S extends Subject>(io: MediaIO, data: (s: S) => MediaData): Prop<S>[] {
  const isClip = (s: S) => s.type === 'photo' && data(s).clip;
  return [
    { id: 'clip.in', label: 'In', group: 'Clip', control: 'cliptime', applies: isClip, read: (s) => data(s).span?.[0] ?? null, write: (s, v) => io.photoSetTrim(s.id, num(v), data(s).trim_out) },
    { id: 'clip.out', label: 'Out', group: 'Clip', control: 'cliptime', applies: isClip, read: (s) => data(s).span?.[1] ?? null, write: (s, v) => io.photoSetTrim(s.id, data(s).trim_in, num(v)) },
    { id: 'clip.poster', label: 'Poster', group: 'Clip', control: 'cliptime', applies: isClip, read: (s) => data(s).poster_at, write: (s, v) => io.photoSetPoster(s.id, num(v)) },
    { id: 'clip.mute', label: 'Mute', group: 'Clip', control: 'toggle', look: 'button', face: 'mute', applies: isClip, read: (s) => data(s).mute, write: (s, v) => io.photoSetMute([s.id], !!v) },
  ];
}

/** Read-only facts: a clip's or note's Length, and a clip's Depth (Measured by LiDAR, or Estimated). */
export function mediaInfoProps<S extends Subject>(data: (s: S) => MediaData): Prop<S>[] {
  const readOnly = () => 'error: this is read only';
  return [
    {
      id: 'media.length',
      label: 'Length',
      group: 'Info',
      control: 'info',
      applies: (s) => (s.type === 'photo' && data(s).clip) || s.type === 'voice',
      read: (s) => {
        const n = data(s).seconds;
        return n === null ? null : lengthText(n);
      },
      write: readOnly,
    },
    {
      id: 'clip.depth',
      label: 'Depth',
      group: 'Info',
      control: 'info',
      applies: (s) => s.type === 'photo' && data(s).depth !== null,
      read: (s) => (data(s).depth === 'lidar' ? 'Measured' : 'Estimated'),
      write: readOnly,
    },
  ];
}
