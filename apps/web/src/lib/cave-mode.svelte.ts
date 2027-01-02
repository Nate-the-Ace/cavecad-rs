// Phone cave mode (spec docs/superpowers/specs/2026-12-23-phone-cave-mode-design.md): what this phone keeps about the
// trip it is on. Kept on the device, so a restart or a flat battery reopens in cave mode on the same trip. What each
// caver draws is NOT kept here: it is in the cave (the trip member's `MemberDraws`), so it reaches every phone.
import { engine } from './engine';
import { cave, changed } from './cave.svelte';
import { phone } from './phone.svelte';
import { seeAll } from './danger.svelte';
import { DRAW_VIEW, parseDraws, viewsOf, withPick, type CrewMember, type Draw } from './cave-mode';

const KEY = 'cavecad.caveMode';

export type ReadyStep = 'cave' | 'trip' | 'team' | 'phones' | 'check';
export const READY_STEPS: { id: ReadyStep; title: string }[] = [
  { id: 'cave', title: 'Cave' },
  { id: 'trip', title: 'Trip' },
  { id: 'team', title: 'Team' },
  { id: 'phones', title: 'Phones' },
  { id: 'check', title: 'Check' },
];

interface Kept {
  on: boolean;
  /** The cave's room id the trip is in (a trip in another cave is not carried on). */
  room: string;
  trip: string;
  /** The caver holding this phone (id), '' until chosen. */
  holder: string;
  /** This phone holds the X1: it makes the survey, gives roles and ends the trip (the primary phone). */
  primary: boolean;
  /** The view showing in cave mode. */
  view: Draw;
  /** The first new station typed or worked out at Start (used once, when the survey starts). */
  first: string;
  /** Line types and symbols this phone armed lately, newest first: they lead the drawing menus. */
  picks: string[];
}

const EMPTY: Kept = { on: false, room: '', trip: '', holder: '', primary: true, view: 'plan', first: '', picks: [] };

function load(): Kept {
  try {
    const v = JSON.parse(localStorage.getItem(KEY) ?? 'null');
    return v && typeof v === 'object' ? { ...EMPTY, ...v } : { ...EMPTY };
  } catch {
    return { ...EMPTY };
  }
}

export const caveMode = $state({ ...load(), ready: null as ReadyStep | null, fresh: false, from: '' });

function keep(): void {
  const { ready: _ready, fresh: _fresh, from: _from, ...kept } = caveMode;
  try {
    localStorage.setItem(KEY, JSON.stringify(kept));
  } catch {
    /* not remembered: a restart opens the ordinary screens */
  }
}

/** `fresh`: a new trip is chosen to begin with (made when the person goes on); every earlier one can be picked instead.
 *  `from`: the station a new trip starts at.
 *  Opens Get ready at its first step (or at Phones, when the trip is already set up on this phone). */
export function openReady(step: ReadyStep = 'cave', fresh = false, from = ''): void {
  caveMode.from = from;
  caveMode.fresh = fresh && caveMode.primary;
  if (caveMode.fresh) setKept({ first: '' }); // the last trip's, maybe in another cave
  caveMode.ready = step === 'trip' && !caveMode.primary ? 'cave' : step; // one who joins has no Trip step
}

export function closeReady(): void {
  caveMode.ready = null;
}

/** Changes what this phone keeps (holder, primary, trip, first station) and remembers it. */
export function setKept(patch: Partial<Kept>): void {
  Object.assign(caveMode, patch);
  keep();
}

/** The trip's team as the pre-trip shows it (members with their draws), '' trip gives none. */
export function crew(trip: string): CrewMember[] {
  if (!trip) return [];
  try {
    return engine.tripTeam(trip).map((m) => ({ caver: m.caver, name: m.name, draws: parseDraws(m.draws) }));
  } catch {
    return [];
  }
}

/** What this phone draws: its holder's draws on the trip. */
export function myDraws(): Draw[] {
  return crew(caveMode.trip).find((m) => m.caver === caveMode.holder)?.draws ?? [];
}

/** Shows one view (a role word in the top bar). */
export function showView(d: Draw): void {
  caveMode.view = d;
  phone.sketch = DRAW_VIEW[d];
  keep();
}

/** The trip the X1's device is on: a device getting ready to join takes it once the sync has brought it. One already on a
 *  trip is never moved. */
export function joinTrip(trip: string): void {
  if (caveMode.ready && !caveMode.primary && trip !== caveMode.trip && engine.notebookTrips().some((t) => t.id === trip)) setKept({ trip });
}

/** This device was set up for a trip of the open cave, so Get ready can open at its last step. */
export function wasReady(): boolean {
  return cave.hasCave && caveMode.room === engine.caveId() && engine.notebookTrips().some((t) => t.id === caveMode.trip);
}

/** Start survey: the trip becomes the survey's, and the phone goes into cave mode on the first of its views. An iPad has
 *  its own in-cave screen (`pad`, lib/pad-cave.svelte.ts), so it is never in the phone's. */
export function startCaveMode(room: string, pad = false): void {
  const views = viewsOf(myDraws());
  const view = views.includes(caveMode.view) ? caveMode.view : views[0];
  Object.assign(caveMode, { on: !pad, room, ready: null, view });
  seeAll(); // the Dangers already in the cave were listed at Check; only new ones alert
  cave.trip = caveMode.trip;
  phone.sketch = DRAW_VIEW[view];
  changed();
  keep();
}

/** End trip (held): back to the ordinary phone screens. The trip stays the open one. */
export function endCaveMode(): void {
  Object.assign(caveMode, { on: false, first: '' });
  keep();
}

/** A line type or symbol was chosen in the drawing bar: it leads the menus next time. */
export function notePick(key: string): void {
  caveMode.picks = withPick(caveMode.picks, key);
  keep();
}

// Dev-only handle for tests and debugging in the browser console.
if (import.meta.env.DEV) (window as unknown as { __caveMode: unknown }).__caveMode = { caveMode, setKept, showView };
