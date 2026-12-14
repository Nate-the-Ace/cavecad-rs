// A trip's and a trip member's settings as registry properties (spec 2026-12-14-trips-scans-registry decisions 2, 3 and
// 10 to 18): a trip's Name (one trip), Date, Instruments, Decl., Team, Prefix and Start station (one trip), read-only
// Unit, Tape, Decl. from, Order (one trip), Shots and Length (totals for several); a member's Role and read-only Caver,
// Trips and Other roles. Engine-free (the engine comes in as `TripSettingsIO`), checked in tests/trip-props.check.ts.
// The Notebook's header and the Trip sheet write through these same properties (lib/property-defs.ts `writeById`).
// Not to be confused with lib/trip-prop.ts: the one Trip a shot, a drawing or a photo belongs to.
import type { Prop, Subject, TeamPerson, Value } from './properties';

/** The engine calls the trip and member settings write through (lib/engine.ts), and the Survey's follow. */
export interface TripSettingsIO {
  setTripField(trip: string, field: 'name' | 'date' | 'instruments', text: string): string;
  setDeclination(trip: string, degrees: number): string;
  tripTeam(trip: string): TeamPerson[];
  addCaver(trip: string, caver: string): string;
  addMember(trip: string, name: string): string;
  removeMember(trip: string, caver: string): string;
  setRole(trip: string, caver: string, role: string): string;
  setPrefix(trip: string, prefix: string): string;
  setStart(trip: string, station: string): string;
  prefixClashes(trip: string, prefix: string): string[];
  nextPrefix(trip: string): string;
  /** The Survey on the open trip takes up a new prefix or start at once (lib/survey.svelte.ts `syncToTrip`). */
  follow(trip: string): void;
}

/** What a trip's settings read (lib/engine.ts `tripDetail`). */
export interface TripData {
  name: string;
  date: string;
  instruments: string;
  declination: number | null;
  /** `file`, `user`, `igrf` or ''. */
  source: string;
  unit: 'ft' | 'm';
  tape: 'slope' | 'horizontal';
  prefix: string;
  start: string | null;
  index: number;
  count: number;
  shots: number;
  splays: number;
  /** Metres. */
  length: number;
  bearings: number;
}

/** What a member's settings read: the person on one trip, and the caver across the cave. */
export interface MemberData {
  trip: string;
  caver: string;
  name: string;
  role: string;
  tripName: string;
  tripDate: string;
  /** Trips the caver was on in this cave. */
  trips: number;
  /** Every role the caver had on a trip. */
  roles: string[];
}

/** The five roles (crates/cave-team `ROLES`) and how they read. */
export const ROLE_LABELS: [string, string][] = [
  ['instruments', 'Instruments'],
  ['book', 'Book'],
  ['sketch', 'Sketch'],
  ['point', 'Point'],
  ['photographer', 'Photographer'],
];
/** A role as it reads: one of the five by its label, anything else as typed. */
export const roleLabel = (role: string): string => ROLE_LABELS.find(([k]) => k === role)?.[1] ?? role;

/** A member's pick id: trip and caver (a team only written on an older trip has no member records yet: decision 6). */
export const memberId = (trip: string, caver: string): string => `${trip}\t${caver}`;
/** A member pick id back into trip and caver, or null. */
export function parseMemberId(id: string): { trip: string; caver: string } | null {
  const [trip, caver, ...rest] = id.split('\t');
  return trip && caver && !rest.length ? { trip, caver } : null;
}

const SOURCE: Record<string, string> = { file: 'file', user: 'typed', igrf: 'IGRF' };
const degrees = (d: number): string => `${d > 0 ? '+' : d < 0 ? '−' : ''}${Math.round(Math.abs(d) * 100) / 100}°`;
const readOnly = (): string => 'error: this is read only';

/** A trip's settings, in the order they show. `length` writes metres in the View tab's unit; `stations` are the cave's ([id, label]). */
export function tripProps<S extends Subject>(io: TripSettingsIO, data: (s: S) => TripData, length: (m: number) => string, stations: () => [string, string][]): Prop<S>[] {
  const isTrip = (s: S) => s.type === 'trip';
  const followed = (s: S, r: string): string => {
    if (r === 'ok') io.follow(s.id);
    return r;
  };
  const info = (id: string, label: string, read: (d: TripData) => string, extra: Partial<Prop<S>> = {}): Prop<S> => ({ id, label, group: 'Info', control: 'info', applies: isTrip, read: (s) => read(data(s)), write: readOnly, ...extra });
  const bearings = (subs: S[]) => subs.reduce((n, s) => n + data(s).bearings, 0);
  return [
    { id: 'trip.name', label: 'Name', group: 'Name', control: 'text', one: true, applies: isTrip, read: (s) => data(s).name, write: (s, v) => io.setTripField(s.id, 'name', String(v ?? '')) },
    {
      id: 'trip.date',
      label: 'Date',
      group: 'Trip',
      control: 'date',
      applies: isTrip,
      read: (s) => data(s).date,
      write: (s, v) => io.setTripField(s.id, 'date', String(v ?? '')),
      hint: (subs) => {
        const none = subs.filter((s) => !data(s).date).length;
        if (!none) return null;
        return { text: `${subs.length === 1 ? 'No date' : `${none} of ${subs.length} have no date`}: the date sets the magnetic declination and goes into Compass, Walls and Survex exports.` };
      },
    },
    { id: 'trip.instruments', label: 'Instruments', group: 'Trip', control: 'text', applies: isTrip, read: (s) => data(s).instruments, write: (s, v) => io.setTripField(s.id, 'instruments', String(v ?? '')) },
    {
      id: 'trip.declination',
      label: 'Decl.',
      group: 'Trip',
      control: 'angle',
      applies: isTrip,
      read: (s) => data(s).declination,
      // none reads as 0: typing 0 on a trip with none writes nothing
      write: (s, v: Value) => (typeof v === 'number' && Number.isFinite(v) ? ((data(s).declination ?? 0) === v ? 'ok' : io.setDeclination(s.id, v)) : 'error: a declination is degrees east (type 0 for none)'),
      warn: (subs) => `Changing it turns every bearing of ${subs.length === 1 ? 'this trip' : `these ${subs.length} trips`} (${bearings(subs)} shots). Undo turns them back.`,
      done: (subs, v) => {
        const d = Number(v);
        const moved = subs.filter((s) => (data(s).declination ?? 0) !== d);
        const n = bearings(moved);
        if (!n) return '';
        if (moved.length === 1) return `Turned ${n} bearing${n === 1 ? '' : 's'} by ${degrees(d - (data(moved[0]).declination ?? 0))}. Undo turns them back.`;
        return `Turned ${n} bearings on ${moved.length} trips. Undo turns them back.`;
      },
    },
    {
      id: 'trip.team',
      label: 'Team',
      group: 'Team',
      control: 'team',
      applies: isTrip,
      read: (s) => io.tripTeam(s.id).map((m) => m.caver).sort().join(),
      write: () => 'error: add or take off people with the chips',
      team: {
        list: (s) => io.tripTeam(s.id),
        // a caver id only for someone with a record; a written-only person (no record yet) comes by name alone
        add: (s, who) => (who.caver ? io.addCaver(s.id, who.caver) : io.addMember(s.id, who.name ?? '')),
        remove: (s, caver) => io.removeMember(s.id, caver),
      },
    },
    {
      id: 'trip.prefix',
      label: 'Prefix',
      group: 'Start',
      control: 'text',
      one: true,
      applies: isTrip,
      read: (s) => data(s).prefix,
      write: (s, v) => followed(s, io.setPrefix(s.id, String(v ?? ''))),
      // warned, not refused: a team may carry on another's line (decision 16)
      hint: (subs) => {
        if (subs.length !== 1) return null;
        const s = subs[0];
        const p = data(s).prefix;
        const clash = p ? io.prefixClashes(s.id, p) : [];
        if (!clash.length) return null;
        const free = io.nextPrefix(s.id);
        return {
          text: `${clash.join(', ')} already ${clash.length === 1 ? 'uses' : 'use'} ${p}: both would name stations ${p}1, ${p}2, …`,
          fix: free ? { label: `Use ${free}`, run: () => followed(s, io.setPrefix(s.id, free)) } : undefined,
        };
      },
    },
    {
      id: 'trip.start',
      label: 'Start station',
      group: 'Start',
      control: 'select',
      one: true,
      options: () => [['', 'Not set'], ...stations()],
      applies: isTrip,
      read: (s) => data(s).start ?? '',
      write: (s, v) => followed(s, io.setStart(s.id, String(v ?? ''))),
    },
    info('trip.unit', 'Unit', (d) => (d.unit === 'ft' ? 'feet' : 'metres')),
    info('trip.tape', 'Tape', (d) => d.tape),
    info('trip.decl_source', 'Decl. from', (d) => SOURCE[d.source] ?? '—'),
    info('trip.order', 'Order', (d) => `${d.index + 1} of ${d.count}`, { one: true }),
    info('trip.shots', 'Shots', (d) => String(d.shots), { total: (subs) => `${subs.reduce((n, s) => n + data(s).shots, 0)} in all` }),
    info('trip.length', 'Length', (d) => length(d.length), { total: (subs) => `${length(subs.reduce((n, s) => n + data(s).length, 0))} in all` }),
  ];
}

/** A member's settings: Role (the five offered as you type; anything typed is kept, "photo" as photographer by the engine), read-only Caver, Trips and Other roles. */
export function memberProps<S extends Subject>(io: Pick<TripSettingsIO, 'setRole'>, data: (s: S) => MemberData): Prop<S>[] {
  const isMember = (s: S) => s.type === 'member';
  return [
    {
      id: 'member.role',
      label: 'Role',
      group: 'Team',
      control: 'text',
      options: () => ROLE_LABELS.map(([, l]): [string, string] => [l, l]),
      applies: isMember,
      read: (s) => roleLabel(data(s).role),
      write: (s, v) => io.setRole(data(s).trip, data(s).caver, String(v ?? '').trim()),
    },
    { id: 'member.caver', label: 'Caver', group: 'Info', control: 'info', one: true, applies: isMember, read: (s) => data(s).name, write: readOnly },
    { id: 'member.trips', label: 'Trips', group: 'Info', control: 'info', one: true, applies: isMember, read: (s) => `${data(s).trips} in this cave`, write: readOnly },
    {
      id: 'member.roles',
      label: 'Other roles',
      group: 'Info',
      control: 'info',
      one: true,
      applies: isMember,
      read: (s) => {
        const rest = data(s).roles.filter((r) => r !== data(s).role).map(roleLabel);
        return rest.length ? rest.join(', ') : '—';
      },
      write: readOnly,
    },
  ];
}
