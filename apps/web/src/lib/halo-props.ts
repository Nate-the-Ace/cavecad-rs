// The rock halo as registry properties (spec 2026-12-14-sheets-frames-registry decisions 25 and 26): Show, Distance
// and Fade, kept in the cave so everyone sees the same halo, and the one-time copy-in of what this device kept
// before. Engine-free (the engine comes in as `HaloIO`).
import type { Prop, Subject } from './properties';

/** The halo as the cave keeps it. */
export interface HaloData {
  show: boolean;
  /** Metres. */
  reach: number;
  fade: number;
}
/** The engine call the halo writes through (lib/engine.ts). */
export interface HaloIO {
  setHalo(field: 'show' | 'reach' | 'fade', value: number): string;
}
/** The halo a cave has until one is set (`cave_draw::HALO_DEFAULT`). */
export const HALO_DEFAULT: HaloData = { show: true, reach: 6, fade: 0.5 };

/** How a fade reads. */
export const fadeWords = (v: number): string => (v < 0.35 ? 'holds, then drops' : v > 0.65 ? 'quick, long tail' : 'even');

/** Show, Distance, Fade. `length` writes metres in the View tab's unit. */
export function haloProps<S extends Subject>(io: HaloIO, length: (m: number) => string): Prop<S>[] {
  const hd = (s: S) => s.data as HaloData;
  const isHalo = (s: S) => s.type === 'halo';
  const off = (s: S) => (hd(s).show ? null : 'The halo is off: Show it to change this');
  return [
    { id: 'halo.show', label: 'Show', group: 'Halo', control: 'toggle', applies: isHalo, read: (s) => hd(s).show, write: (_s, v) => io.setHalo('show', v ? 1 : 0) },
    { id: 'halo.reach', label: 'Distance', group: 'Halo', control: 'range', min: 1, max: 60, step: 1, format: length, applies: isHalo, disabled: off, read: (s) => hd(s).reach, write: (_s, v) => io.setHalo('reach', Number(v)) },
    { id: 'halo.fade', label: 'Fade', group: 'Halo', control: 'range', min: 0, max: 1, step: 0.05, format: fadeWords, applies: isHalo, disabled: off, read: (s) => hd(s).fade, write: (_s, v) => io.setHalo('fade', Number(v)) },
  ];
}

/** The halo this device kept before it moved into the cave (options `halo`, `haloReach`, `haloFade`), when it
 * differs from the defaults; null when there is nothing to copy in. An unreadable value reads as the default. */
export function deviceHalo(o: Record<string, unknown>): HaloData | null {
  const num = (v: unknown, d: number) => (typeof v === 'number' && Number.isFinite(v) ? v : d);
  const h: HaloData = { show: typeof o.halo === 'boolean' ? o.halo : HALO_DEFAULT.show, reach: num(o.haloReach, HALO_DEFAULT.reach), fade: num(o.haloFade, HALO_DEFAULT.fade) };
  return h.show === HALO_DEFAULT.show && h.reach === HALO_DEFAULT.reach && h.fade === HALO_DEFAULT.fade ? null : h;
}
