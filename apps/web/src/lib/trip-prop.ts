// Trip: ONE property for every kind of thing that belongs to a trip (spec 2026-12-14-survey-drawn-registry decision 13):
// shots, drawn lines, areas and symbols, photos, clips and voice notes, so a mixed pick moves trip together. Each goes
// through its own door: a shot is moved without moving the cave (lib/engine.ts `moveShotToTrip`), a drawn thing in its
// view's history, a photo or voice note in Photos or Notes. Only the cave's trips are offered; a shot or a drawn thing
// cannot be set back to no trip, a photo or a voice note can. Engine-free (the engine comes in as `TripIO`).
import type { Prop, Subject } from './properties';

/** The engine calls Trip writes through (lib/engine.ts). */
export interface TripIO {
  photoSetTrip(ids: string[], trip: string): string;
  noteSetTrip(ids: string[], trip: string): string;
  moveShotToTrip(id: string, trip: string): string;
  setLineTrip(id: string, trip: string): string;
}

/** A trip of the cave as Trip offers it. */
export interface TripPick {
  id: string;
  name: string;
  date: string;
}

/** How a trip reads in the list: `date · name`, or whichever it has. */
export const tripLabel = (t: TripPick): string => (t.date && t.name ? `${t.date} · ${t.name}` : t.name || t.date || 'Trip');

const KINDS = new Set(['shot', 'drawn', 'photo', 'voice']);

/** The Trip of anything that has one; `trip` reads its trip id (null for none). */
export function tripProp<S extends Subject>(io: TripIO, trip: (s: S) => string | null, trips: () => TripPick[]): Prop<S> {
  return {
    id: 'trip',
    label: 'Trip',
    group: 'Trip',
    control: 'select',
    // (none) only where it can be chosen (a photo or voice note) or is what a picked thing reads now
    options: (picked) => [
      ...(picked?.some((s) => s.type === 'photo' || s.type === 'voice' || !trip(s)) ? [['', '(none)'] as [string, string]] : []),
      ...trips().map((t): [string, string] => [t.id, tripLabel(t)]),
    ],
    applies: (s) => KINDS.has(s.type),
    read: (s) => trip(s) ?? '',
    write: (s, v) => {
      const to = String(v ?? '');
      if (s.type === 'photo') return io.photoSetTrip([s.id], to);
      if (s.type === 'voice') return io.noteSetTrip([s.id], to);
      if (!to) return s.type === 'shot' ? 'error: a shot always belongs to a trip' : 'error: a drawing keeps a trip once it has one';
      return s.type === 'shot' ? io.moveShotToTrip(s.id, to) : io.setLineTrip(s.id, to);
    },
  };
}
