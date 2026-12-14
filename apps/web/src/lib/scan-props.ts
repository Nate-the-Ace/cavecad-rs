// A scan page's settings and a placement's fit and look as registry properties (spec 2026-12-14-trips-scans-registry
// decisions 4 and 21 to 28): Complete and Hidden (one engine call for all the picked pages), Trips (which trips a page
// goes with: a tick per trip), read-only Placed, Matches and Drift (one page); Fit (Rigid / Warp / Rubber) and the look
// (Clean paper, Strength, Opacity) belong to a placement, a trip, view and page: a placed scan is one, a page resolves
// one (`placementFor`). Engine-free (the engine comes in as `ScanIO`), checked in tests/scan-props.check.ts.
import type { Prop, Subject } from './properties';
import type { ScanLook } from './engine';
import type { ScanRef } from './scan-ref';

export type FitMode = 'rigid' | 'warp' | 'rubber';

/** The engine calls the scan settings write through (lib/engine.ts; hiding through lib/scans.svelte.ts). */
export interface ScanIO {
  setComplete(paths: string[], complete: boolean): string;
  setHidden(paths: string[], hidden: boolean): string;
  link(trip: string, path: string): string;
  unlink(trip: string, path: string): string;
  setMode(trip: string, view: string, path: string, mode: FitMode): string;
  look(trip: string, view: string, path: string): ScanLook;
  setLook(trip: string, view: string, path: string, look: ScanLook): string;
}

/** A page placed in one view for one trip: how it is drawn there, and its fit when it has matches. */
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
  /** The trips it is linked to. */
  trips: string[];
  /** The placement it resolves, or null (Not placed). */
  at: Placement | null;
  /** That placement's trip's name. */
  tripName: string;
  /** Metres the survey has bent under it since it was matched, or null. */
  drift: number | null;
}

/** The ONE placement a page's Fit and look act on (decision 22): the trip open in the Notebook when the page is linked
 * to it, else its only linked trip; in `view` (the Scans panel's); none when that is not placed there. */
export function placementFor(path: string, links: { trip: string; path: string }[], open: string, view: string, placed: (trip: string) => boolean): ScanRef | null {
  const trips = links.filter((l) => l.path === path).map((l) => l.trip);
  const trip = trips.includes(open) ? open : trips.length === 1 ? trips[0] : '';
  return trip && placed(trip) ? { trip, view, path } : null;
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
  ['warp', 'Warp'],
  ['rubber', 'Rubber'],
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
    hint: (subs) => (subs.some((s) => place(s)?.mode === 'warp' && place(s)!.matches < 3) ? { text: 'Warp needs three matches: it is fitted rigid until then.' } : null),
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

/** A scan page's own settings: Complete, Hidden, Trips; read-only Placed, Matches, Drift. `trips` are the cave's ([id, label]). */
export function scanPageProps<S extends Subject>(io: ScanIO, page: (s: S) => ScanPageData, trips: () => [string, string][], length: (m: number) => string): Prop<S>[] {
  const isPage = (s: S) => s.type === 'scanpage';
  const paths = (subs: S[]) => subs.map((s) => page(s).path);
  const readOnly = (): string => 'error: this is read only';
  const tripName = (id: string): string => trips().find(([t]) => t === id)?.[1] ?? 'that trip';
  return [
    { id: 'scanpage.complete', label: 'Complete', group: 'Page', control: 'toggle', applies: isPage, read: (s) => page(s).complete, write: (s, v) => io.setComplete([page(s).path], !!v), writeMany: (subs, v) => io.setComplete(paths(subs), !!v) },
    // a hidden page stays picked; nothing is deleted (the Hidden list shows it again)
    { id: 'scanpage.hidden', label: 'Hidden', group: 'Page', control: 'toggle', applies: isPage, read: (s) => page(s).hidden, write: (s, v) => io.setHidden([page(s).path], !!v), writeMany: (subs, v) => io.setHidden(paths(subs), !!v) },
    {
      id: 'scanpage.trips',
      label: 'Trips',
      group: 'Trip',
      control: 'multi',
      options: trips,
      applies: isPage,
      read: (s) => [...page(s).trips].sort().join(),
      write: () => 'error: tick the trips it goes with',
      has: (s, o) => page(s).trips.includes(o),
      // unlinking drops that trip's placements and outlines for the page in every view: no confirm, the words say it, Undo brings it back
      tick: (s, o, on) => (on ? io.link(o, page(s).path) : io.unlink(o, page(s).path)),
      done: (subs, v) => {
        const t = String(v);
        if (!t.startsWith('-')) return '';
        const off = subs.filter((s) => page(s).trips.includes(t.slice(1)));
        if (!off.length) return '';
        const one = off.length === 1;
        return `Took ${one ? (page(off[0]).path.split('/').pop() ?? '') : `${off.length} pages`} off ${tripName(t.slice(1))}: ${one ? 'its' : 'their'} matches and outlines for that trip went with ${one ? 'it' : 'them'}. Undo brings them back.`;
      },
    },
    {
      id: 'scanpage.placed',
      label: 'Placed',
      group: 'Info',
      control: 'info',
      one: true,
      applies: isPage,
      read: (s) => {
        const d = page(s);
        return d.at ? `${viewWords(d.at.ref.view)} · ${d.tripName}` : 'Not placed';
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
