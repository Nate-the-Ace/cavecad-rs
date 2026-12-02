// The watch link's messages (docs/WATCH-LINK.md), as pure functions: what the watch is told about the survey, which
// haptic events a change makes, and what a watch command does. No Svelte and no engine here (the survey actions come
// in as `WatchActions`), so tests/watchlink.check.ts runs it against docs/watch-link/fixtures with plain node.
import type { LinkStatus, LogEntry, Snapshot } from './survey-types';
import type { Units } from './units';

/** The contract version; a message with another `v` is refused. */
export const WATCH_V = 1;

export type WallName = 'left' | 'right' | 'up' | 'down';
const WALLS: WallName[] = ['left', 'right', 'up', 'down'];

/** The latest thing written (or refused), for the watch's big display. */
export interface WatchShot {
  distance: number;
  azimuth: number;
  inclination: number;
  kind: 'leg' | 'splay' | 'refused';
  text: string;
}

/** Everything the watch shows (phone -> watch, kept as the latest application context). */
export interface WatchStatus {
  v: 1;
  type: 'status';
  seq: number;
  from: string;
  to: string;
  standing: { id: string | null; label: string } | null;
  waiting: number;
  last: WatchShot | null;
  splaysHere: number;
  walls: Record<WallName, number | null> | null;
  missing: WallName[];
  instruction: string;
  message: string;
  held: { count: number; text: string } | null;
  x1: { linked: boolean; battery: number | null };
  phoneBattery: number | null;
  shotsTrip: number | null;
  uploadsWaiting: number | null;
  laser: boolean | null;
  units: Units;
}

export type WatchEventKind = 'splay' | 'group' | 'leg' | 'refused' | 'link_lost';
/** A haptic for the watch (phone -> watch, only when reachable). */
export interface WatchEvent {
  v: 1;
  type: 'event';
  seq: number;
  kind: WatchEventKind;
  n?: number;
}

export const COMMANDS = ['undo', 'next_station', 'accept', 'discard', 'laser_on', 'laser_off', 'fire', 'photo'] as const;
export type CommandName = (typeof COMMANDS)[number];
export interface WatchCommand {
  v: 1;
  type: 'cmd';
  id: string;
  name: CommandName;
}
export interface WatchReply {
  v: 1;
  type: 'reply';
  id: string;
  ok: boolean;
  error?: string;
}
export interface WatchNote {
  v: 1;
  type: 'note';
  id: string;
  station: string;
  text: string;
  spokenAt: string;
}
export interface WatchBaro {
  v: 1;
  type: 'baro';
  station: string;
  metres: number;
}
export type WatchInbound = WatchCommand | WatchNote | WatchBaro;

/** What `buildStatus` needs besides the session's snapshot. */
export interface StatusInput {
  snap: Snapshot;
  seq: number;
  /** The standing station's id, looked up by the caller (null when it is not in the cave yet). */
  standingId: string | null;
  link: LinkStatus;
  laser: boolean | null;
  units: Units;
  phoneBattery: number | null;
}

const kindOf = (e: LogEntry): 'leg' | 'splay' => (e.kind === 'leg' || e.kind === 'back' ? 'leg' : 'splay');

/** The status for the watch, from the session's snapshot. */
export function buildStatus(i: StatusInput): WatchStatus {
  const s = i.snap;
  const newest = s.log.length ? s.log[s.log.length - 1] : null;
  let last: WatchShot | null = null;
  if (s.message && s.last) last = { distance: s.last.distance, azimuth: s.last.azimuth, inclination: s.last.inclination, kind: 'refused', text: s.message };
  else if (newest) last = { distance: newest.reading.distance, azimuth: newest.reading.azimuth, inclination: newest.reading.inclination, kind: kindOf(newest), text: newest.label };
  const w = s.standing_walls;
  const walls = w ? { left: w.left, right: w.right, up: w.up, down: w.down } : null;
  return {
    v: WATCH_V,
    type: 'status',
    seq: i.seq,
    from: s.state.from,
    to: s.state.to,
    standing: s.standing ? { id: i.standingId, label: s.standing } : null,
    waiting: s.waiting,
    last,
    splaysHere: s.standing ? s.log.filter((e) => e.kind === 'splay' && e.label === `splay at ${s.standing}`).length : 0,
    walls,
    missing: walls ? WALLS.filter((k) => walls[k] === null) : [],
    instruction: s.instruction,
    message: s.message,
    held: !s.auto && s.held.length ? { count: s.held.length, text: s.held[0].text } : null,
    x1: { linked: i.link === 'connected', battery: null },
    phoneBattery: i.phoneBattery,
    shotsTrip: newest ? newest.n : 0,
    uploadsWaiting: null,
    laser: i.laser,
    units: i.units,
  };
}

/** The haptic events between two snapshots, numbered from `seq`. The first snapshot (prev null) makes none. */
export function eventsBetween(prev: Snapshot | null, next: Snapshot, prevLink: LinkStatus, nextLink: LinkStatus, seq: number): WatchEvent[] {
  const out: WatchEvent[] = [];
  const add = (kind: WatchEventKind, n?: number) => out.push(n === undefined ? { v: WATCH_V, type: 'event', seq: seq + out.length, kind } : { v: WATCH_V, type: 'event', seq: seq + out.length, kind, n });
  if (prev) {
    const seen = prev.log.length ? prev.log[prev.log.length - 1].n : 0;
    // One shot haptic per change: a leg wins over splays (a step can write a leg, a backsight and several splays).
    const fresh = next.log.filter((e) => e.n > seen);
    if (fresh.length) add(fresh.some((e) => kindOf(e) === 'leg') ? 'leg' : 'splay');
    // A first shot always waits alone (waiting 1) before it settles; only two agreeing frontsights are worth a buzz.
    if (next.waiting >= 2 && next.waiting > prev.waiting) add('group', next.waiting);
    const a = prev.last;
    const b = next.last;
    const newReading = !!b && (!a || a.distance !== b.distance || a.azimuth !== b.azimuth || a.inclination !== b.inclination);
    if (next.message && (next.message !== prev.message || newReading)) add('refused');
  }
  if (prevLink === 'connected' && nextLink !== 'connected') add('link_lost');
  return out;
}

/** The survey actions a watch command can reach (the same ones the phone's own buttons call). */
export interface WatchActions {
  /** Takes back the last thing written; false when there was nothing to take back. */
  undo(): boolean;
  nextStation(): void;
  accept(): void;
  discard(): void;
  laser(on: boolean): void;
  fire(): void;
  /** An X1 is linked and can be driven from here. */
  canLaser(): boolean;
}

/** Runs one watch command and says how it went. */
export function runCommand(c: WatchCommand, a: WatchActions): WatchReply {
  const ok = (): WatchReply => ({ v: WATCH_V, type: 'reply', id: c.id, ok: true });
  const no = (error: string): WatchReply => ({ v: WATCH_V, type: 'reply', id: c.id, ok: false, error });
  switch (c.name) {
    case 'undo':
      return a.undo() ? ok() : no('Nothing to undo');
    case 'next_station':
      return (a.nextStation(), ok());
    case 'accept':
      return (a.accept(), ok());
    case 'discard':
      return (a.discard(), ok());
    case 'laser_on':
    case 'laser_off':
    case 'fire':
      if (!a.canLaser()) return no('No X1 linked');
      if (c.name === 'fire') a.fire();
      else a.laser(c.name === 'laser_on');
      return ok();
    case 'photo':
      return no('Photo comes in a later version');
    default: {
      const _never: never = c.name;
      return no('Unknown command');
    }
  }
}

const str = (x: unknown): x is string => typeof x === 'string';

/** A message from the watch, checked; `{error}` for a wrong version or anything malformed. */
export function parseInbound(text: string): WatchInbound | { error: 'version' | 'bad message' } {
  let m: Record<string, unknown>;
  try {
    m = JSON.parse(text);
  } catch {
    return { error: 'bad message' };
  }
  if (!m || typeof m !== 'object' || Array.isArray(m)) return { error: 'bad message' };
  if (m.v !== WATCH_V) return { error: 'version' };
  if (m.type === 'cmd' && str(m.id) && (COMMANDS as readonly unknown[]).includes(m.name)) return m as unknown as WatchCommand;
  if (m.type === 'note' && str(m.id) && str(m.station) && str(m.text) && str(m.spokenAt)) return m as unknown as WatchNote;
  if (m.type === 'baro' && str(m.station) && typeof m.metres === 'number') return m as unknown as WatchBaro;
  return { error: 'bad message' };
}
