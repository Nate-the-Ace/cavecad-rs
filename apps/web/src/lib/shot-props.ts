// The settings of a leg or splay that are not its readings or its plain switches (spec 2026-12-14-survey-drawn-registry):
// its instrument Class (in Flags: for a splay it decides which splay layer draws it), and read-only Kind (leg or splay),
// Decl. (the declination its bearing was reduced with: its own, or its trip's) and Sweep (which sweep a splay was taken
// in). Engine-free (the engine comes in as `ShotIO`), so the rules are testable without the browser build.
import type { Prop, Subject } from './properties';

/** The engine call Class writes through (lib/engine.ts). */
export interface ShotIO {
  setShotClass(id: string, cls: string): string;
}

/** What these settings read from a shot subject (lib/engine.ts `ShotDetail`). */
export interface ShotData {
  splay: boolean;
  class: string;
  declination: number | null;
  applied_declination: number | null;
  sweep: { first: string; index: number; count: number; at: string } | null;
}

/** Class choices: none, then the four an instrument gives. */
export const CLASS_CHOICES: [string, string][] = [['', 'None'], ['feature', 'Feature'], ['ridge', 'Ridge'], ['generic', 'Generic'], ['backsight', 'Backsight']];

/** Class, Kind, Decl., Sweep, in that order. */
export function shotProps<S extends Subject>(io: ShotIO, data: (s: S) => ShotData): Prop<S>[] {
  const isShot = (s: S) => s.type === 'shot';
  const readOnly = () => 'error: this is read only';
  return [
    {
      id: 'shot.class',
      label: 'Class',
      group: 'Flags',
      control: 'select',
      options: () => CLASS_CHOICES,
      applies: isShot,
      read: (s) => data(s).class,
      write: (s, v) => io.setShotClass(s.id, String(v ?? '')),
    },
    { id: 'shot.kind', label: 'Kind', group: 'Info', control: 'info', applies: isShot, read: (s) => (data(s).splay ? 'Splay' : 'Leg'), write: readOnly },
    {
      id: 'shot.declination',
      label: 'Decl.',
      group: 'Info',
      control: 'info',
      applies: isShot,
      read: (s) => {
        const d = data(s);
        if (d.applied_declination === null) return null;
        const a = d.applied_declination;
        return `${a >= 0 ? '+' : ''}${a.toFixed(1)}° (${d.declination !== null ? 'own' : 'trip'})`;
      },
      write: readOnly,
    },
    {
      id: 'shot.sweep',
      label: 'Sweep',
      group: 'Info',
      control: 'info',
      applies: (s) => isShot(s) && data(s).splay && data(s).sweep !== null,
      read: (s) => {
        const w = data(s).sweep;
        return w ? `${w.index} of ${w.count} at ${w.at}` : null;
      },
      write: readOnly,
    },
  ];
}
