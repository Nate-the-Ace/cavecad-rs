// The setting of a station photo that is not its Note (a photo's Note is its caption, see note-prop.ts): which station it
// is at. Engine-free (the engine comes in as `PhotoIO`), so the rule is testable without the browser build.
import type { Prop, Subject } from './properties';

/** The engine call the Station write goes through. */
export interface PhotoIO {
  photoMove(ids: string[], station: string): string;
}
/** What the Station reads from a photo subject. */
export interface PhotoData {
  station: string | null;
}

/** A photo's Station: a choice of the cave's stations; a change moves the photo there (and out of waiting for a label). */
export function photoStationProp<S extends Subject>(io: PhotoIO, data: (s: S) => PhotoData, stations: () => [string, string][]): Prop<S> {
  return {
    id: 'photo.station',
    label: 'Station',
    group: 'Photo',
    control: 'select',
    options: stations,
    applies: (s) => s.type === 'photo',
    read: (s) => data(s).station ?? '',
    write: (s, v) => (v ? io.photoMove([s.id], String(v)) : 'error: pick a station'),
  };
}
