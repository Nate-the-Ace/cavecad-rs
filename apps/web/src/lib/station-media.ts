// What a station holds, for the phone's station card (components/PadProps.svelte). Pure, for tests/padprops.check.ts.
import { isClipInfo } from './photo-files.ts';

export interface Held {
  id: string;
  kind: 'photo' | 'clip' | 'note';
  /** How long a clip or voice note runs; null for a photo. */
  seconds: number | null;
}

/** A station's photos and clips, then its voice notes, in the order they were taken. */
export function heldAt(station: string, pictures: readonly { id: string; station: string | null; seconds: number | null; path: string }[], notes: readonly { id: string; station: string | null; seconds: number | null }[]): Held[] {
  return [
    ...pictures.filter((p) => p.station === station).map((p): Held => (isClipInfo(p) ? { id: p.id, kind: 'clip', seconds: p.seconds } : { id: p.id, kind: 'photo', seconds: null })),
    ...notes.filter((n) => n.station === station).map((n): Held => ({ id: n.id, kind: 'note', seconds: n.seconds })),
  ];
}

/** A length as 0:14. */
export const clock = (s: number): string => `${Math.floor(Math.round(s) / 60)}:${String(Math.round(s) % 60).padStart(2, '0')}`;
