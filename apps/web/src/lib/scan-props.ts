// A scan page's settings and a placement's fit and look as registry properties (spec 2026-12-14-trips-scans-registry
// decisions 4 and 21 to 28): Complete and Hidden (one engine call for all the picked pages), read-only Trips (worked
// out from the stations its spots are matched to, declutter item 14), Placed, Matches and Drift (one page); Fit (Rigid /
// Stretch / Rubber sheet) and the look (Clean paper, Strength, Opacity) belong to a placement, the trip it is kept on, view and
// page: a placed scan is one, a page resolves one (`placementFor`). Engine-free (the engine comes in as `ScanIO`),
// checked in tests/scan-props.check.ts.
import type { Prop, Subject } from './properties';
import type { ScanLook } from './engine';
import type { ScanRef } from './scan-ref';

export type FitMode = 'rigid' | 'warp' | 'rubber';

/** The engine calls the scan settings write through (lib/engine.ts; hiding through lib/scans.svelte.ts). */
export interface ScanIO {
  setComplete(paths: string[], complete: boolean): string;
  setHidden(paths: string[], hidden: boolean): string;
  setMode(trip: string, view: string, path: string, mode: FitMode): string;
  look(trip: string, view: string, path: string): ScanLook;
  setLook(trip: string, view: string, path: string, look: ScanLook): string;
}

/** A page placed in one view (its records kept on `ref.trip`): how it is drawn there, and its fit when it has matches. */
export interface Placement {
  ref: ScanRef;
  look: ScanLook;
  /** null: no matches yet (nothing to fit). */
  mode: FitMode | null;
  matches: number;
}

/** What a scan page's settings read. */
export interface ScanPageData {
  /** The page (its piece mark stripped). */
  path: string;
  complete: boolean;
  hidden: boolean;
  /** The trips it goes with: the trips of the stations its spots are matched to, in trip order (none: not placed). */
  trips: string[];
  /** The placement it resolves, or null (Not placed). */
  at: Placement | null;
  /** The most (metres) the survey has bent under a sketch on it since it was placed, or null. */
  drift: number | null;
}

/** What stands in for the trip where a page's sketches are meant all together: `path` is then the page. */
export const WHOLE_PAGE = 'page';

/** The placement a page's Fit and look act on: all of its sketches (each keeps its own; the first is what is read), or null with none on it. */
export function pagePlacement(path: string, sketches: { kind: string | null; view: string; look: ScanLook; fit: FitMode; names: unknown[]; spot: unknown }[]): Placement | null {
  const placed = sketches.filter((k) => k.kind && k.spot);
  if (!placed.length) return null;
  return { ref: { trip: WHOLE_PAGE, view: [...new Set(placed.map((k) => k.view))].join('\n'), path }, look: placed[0].look, mode: placed[0].fit, matches: placed.reduce((n, k) => n + k.names.length, 0) };
}

/** A page's trips in words: their names; "No trip" for a page that is placed but on no station a trip surveyed (spots
 * matched only to places, outside a Cross Section); "Not placed" for a page that is not placed. */
export function tripWords(trips: string[], name: (id: string) => string, placed = false): string {
  return trips.length ? trips.map(name).join(', ') : placed ? 'No trip' : 'Not placed';
}

/** A view in words: `map` is the Map, `profile:<run>` a Profile, `section:<station>` a Cross Section. */
export const viewWords = (view: string): string => (view === 'map' ? 'Map' : view.startsWith('profile:') ? 'Profile' : view.startsWith('section:') ? 'Cross Section' : view);

/** A placed scan in words: `p3.jpg (sketch 2) · under the Map`. */
export function scanWhat(r: ScanRef): string {
  const name = r.path.replace(/\|#(\d+)$/, ' (sketch $1)').split('/').pop() ?? r.path;
  const where = r.view === 'map' ? 'under the Map' : r.view.startsWith('profile:') ? 'in a Profile' : 'in a Cross Section';
  return `${name} · ${where}`;
}

const FIT: [string, string][] = [
  ['rigid', 'Rigid'],
  ['warp', 'Stretch'],
  ['rubber', 'Rubber sheet'],
];
const percent = (v: number): string => `${Math.round(v * 100)}%`;

/** Fit: how a placement's matches are fitted (only one with matches: the engine writes nothing otherwise). */
export function scanFitProp<S extends Subject>(io: ScanIO, place: (s: S) => Placement | null): Prop<S> {
  return {
    id: 'scan.fit',
    label: 'Fit',
    group: 'Fit',
    control: 'select',
    look: 'segmented',
    options: () => FIT,
    applies: (s) => place(s)?.mode != null,
    read: (s) => place(s)?.mode ?? null,
    write: (s, v) => {
      const p = place(s);
      return p ? io.setMode(p.ref.trip, p.ref.view, p.ref.path, String(v) as FitMode) : 'error: this page is not placed';
    },
    hint: (subs) => (subs.some((s) => place(s)?.mode === 'warp' && place(s)!.matches < 3) ? { text: 'Stretch needs three matches: it is fitted rigid until then.' } : null),
  };
}

/** Clean paper, Clean strength and Opacity of a placement (kept in the cave per trip, view and page). The look is read
 * from the engine at write time: several changes while the same things stay picked each build on the one before. */
export function scanLookProps<S extends Subject>(io: ScanIO, place: (s: S) => Placement | null): Prop<S>[] {
  const look = (id: string, label: string, control: 'toggle' | 'range', field: keyof ScanLook, extra: Partial<Prop<S>> = {}): Prop<S> => ({
    id,
    label,
    group: 'Scan',
    control,
    ...extra,
    applies: (s) => place(s) !== null,
    read: (s) => place(s)!.look[field],
    write: (s, v) => {
      const r = place(s)!.ref;
      const now = io.look(r.trip, r.view, r.path);
      return io.setLook(r.trip, r.view, r.path, { ...now, [field]: control === 'toggle' ? !!v : Number(v) });
    },
  });
  return [
    look('scan.clean', 'Clean paper', 'toggle', 'clean'),
    look('scan.strength', 'Clean strength', 'range', 'strength', { min: 0, max: 1, step: 0.05, format: percent }),
    look('scan.opacity', 'Opacity', 'range', 'opacity', { min: 0.05, max: 1, step: 0.05, format: percent }),
  ];
}

/** A scan page's own settings: Complete, Hidden; read-only Trips, Placed, Matches, Drift. `trips` are the cave's ([id, label]). */
export function scanPageProps<S extends Subject>(io: ScanIO, page: (s: S) => ScanPageData, trips: () => [string, string][], length: (m: number) => string): Prop<S>[] {
  const isPage = (s: S) => s.type === 'scanpage';
  const paths = (subs: S[]) => subs.map((s) => page(s).path);
  const readOnly = (): string => 'error: this is read only';
  const tripName = (id: string): string => trips().find(([t]) => t === id)?.[1] ?? 'that trip';
  return [
    { id: 'scanpage.complete', label: 'Complete', group: 'Page', control: 'toggle', applies: isPage, read: (s) => page(s).complete, write: (s, v) => io.setComplete([page(s).path], !!v), writeMany: (subs, v) => io.setComplete(paths(subs), !!v) },
    // a hidden page stays picked; nothing is deleted (the Hidden list shows it again)
    { id: 'scanpage.hidden', label: 'Hidden', group: 'Page', control: 'toggle', applies: isPage, read: (s) => page(s).hidden, write: (s, v) => io.setHidden([page(s).path], !!v), writeMany: (subs, v) => io.setHidden(paths(subs), !!v) },
    // worked out from the stations its spots are matched to, never stored: read only (declutter item 14)
    { id: 'scanpage.trips', label: 'Trips', group: 'Trip', control: 'info', applies: isPage, read: (s) => tripWords(page(s).trips, tripName, page(s).at !== null), write: readOnly },
    {
      id: 'scanpage.placed',
      label: 'Placed',
      group: 'Info',
      control: 'info',
      one: true,
      applies: isPage,
      read: (s) => {
        const d = page(s);
        return d.at ? [...new Set(d.at.ref.view.split('\n').map(viewWords))].join(', ') : 'Not placed';
      },
      write: readOnly,
    },
    { id: 'scanpage.matches', label: 'Matches', group: 'Info', control: 'info', one: true, applies: (s) => isPage(s) && page(s).at !== null, read: (s) => String(page(s).at!.matches), write: readOnly },
    {
      id: 'scanpage.drift',
      label: 'Drift',
      group: 'Info',
      control: 'info',
      one: true,
      applies: (s) => isPage(s) && page(s).at !== null,
      read: (s) => {
        const d = page(s).drift;
        return d === null ? '—' : length(d);
      },
      write: readOnly,
    },
  ];
}
