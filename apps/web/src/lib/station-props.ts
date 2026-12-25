// The settings of a station that are not its Note, walls or Benchmark (spec 2026-12-14-survey-drawn-registry): its Name
// (one station at a time; a name another station has is refused), its Lead mark (Status, Who has it, Team note: the
// Stations panel's columns, each written on its own so a change never writes back another field someone else set) and,
// read-only, where a fixed station is fixed. Engine-free (the engine comes in as `StationIO`), so the rules are testable.
import type { Prop, Subject } from './properties';
import { STATUSES } from './station-table.ts';

/** The engine calls the station settings write through (lib/engine.ts). */
export interface StationIO {
  renameStation(id: string, name: string): string;
  setStationStatus(id: string, status: string): string;
  setStationAssigned(id: string, who: string): string;
  setStationTeamNote(id: string, text: string): string;
}

/** What the station settings read from a station subject. */
export interface StationData {
  label: string;
  status: string;
  assigned: string;
  team_note: string;
  /** Kinds of place (`lead`, `junction`, ...). */
  kinds: string[];
  /** East, north, elevation in metres, for a fixed station only. */
  fixed: [number, number, number] | null;
}

/** The Status an unmarked lead reads (it counts as open, as the Stations panel shows it); choosing it clears the mark. */
export const UNMARKED_LEAD = '~lead';

/** Name, Status, Who has it, Team note, Fixed E, Fixed N, Fixed elev., in that order. `length` writes metres in the View tab's unit. */
export function stationProps<S extends Subject>(io: StationIO, data: (s: S) => StationData, length: (m: number) => string): Prop<S>[] {
  const isStation = (s: S) => s.type === 'station';
  const readOnly = () => 'error: this is read only';
  const fixed = (i: 0 | 1 | 2, id: string, label: string): Prop<S> => ({
    id,
    label,
    group: 'Info',
    control: 'info',
    applies: (s) => isStation(s) && data(s).fixed !== null,
    read: (s) => {
      const f = data(s).fixed;
      return f ? (i === 2 && f[2] > 0 ? '+' : '') + length(f[i]) : null;
    },
    write: readOnly,
  });
  return [
    {
      id: 'station.name',
      label: 'Name',
      group: 'Name',
      control: 'text',
      one: true,
      applies: isStation,
      read: (s) => data(s).label,
      write: (s, v) => io.renameStation(s.id, String(v ?? '')),
    },
    {
      id: 'station.status',
      label: 'Status',
      group: 'Lead',
      control: 'select',
      // "open (a lead)" is what an unmarked lead reads: offered only when every picked station is one
      options: (picked) => [
        ['', '—'],
        ...(picked?.length && picked.every((s) => isStation(s) && data(s).kinds.includes('lead')) ? [[UNMARKED_LEAD, 'open (a lead)'] as [string, string]] : []),
        ...STATUSES.map((x): [string, string] => [x, x]),
      ],
      applies: isStation,
      read: (s) => data(s).status || (data(s).kinds.includes('lead') ? UNMARKED_LEAD : ''),
      write: (s, v) => io.setStationStatus(s.id, v === UNMARKED_LEAD ? '' : String(v ?? '')),
    },
    {
      id: 'station.assigned',
      label: 'Who has it',
      group: 'Lead',
      control: 'text',
      applies: isStation,
      read: (s) => data(s).assigned,
      write: (s, v) => io.setStationAssigned(s.id, String(v ?? '')),
    },
    {
      id: 'station.team_note',
      label: 'Team note',
      group: 'Lead',
      control: 'text',
      applies: isStation,
      read: (s) => data(s).team_note,
      write: (s, v) => io.setStationTeamNote(s.id, String(v ?? '')),
    },
    fixed(0, 'station.fixed_e', 'Fixed E'),
    fixed(1, 'station.fixed_n', 'Fixed N'),
    fixed(2, 'station.fixed_z', 'Fixed elev.'),
  ];
}

/** A station's dimensions as the near readings need them (metres). */
export type NearWalls = Record<Edge, number | null> & Partial<Record<`${Edge}_near`, number | null>>;
type Edge = 'left' | 'right' | 'up' | 'down';
/** A near reading left or right is a ledge; up or down it is rock overhanging. */
const NEAR_LABEL: Record<Edge, string> = { left: 'Left ledge', right: 'Right ledge', up: 'Up overhang', down: 'Down overhang' };

/** The near reading of each side read twice (`2.5/10`), kept under All fields…: offered once the side has its full extent. */
export function nearProps<S extends Subject>(walls: (s: S) => NearWalls | null, edit: (s: S, patch: Record<string, number | null>) => string): Prop<S>[] {
  return (['left', 'right', 'up', 'down'] as const).map((edge) => ({
    id: `station.${edge}_near`,
    label: NEAR_LABEL[edge],
    group: 'Dimensions',
    control: 'length',
    min: 0,
    more: true,
    clears: true,
    applies: (s) => s.type === 'station' && !!walls(s)?.[edge],
    read: (s) => walls(s)?.[`${edge}_near`] ?? null,
    write: (s, v) => {
      const far = walls(s)?.[edge] ?? null;
      if (typeof v === 'number' && far !== null && v >= far) return 'error: The near reading must be shorter than the full dimension.';
      return edit(s, { [`${edge}_near`]: v as number | null });
    },
  }));
}
