// The stations as rows: the status each one shows, and the checklist file. The rows themselves come from the engine (derived from the survey every time);
// only the team's mark on a row is stored.

import { formatLength, type Units } from './units.ts';

export interface StationRow {
  id: string;
  station: string;
  kinds: string[];
  trips: number[];
  degree: number;
  notes: { text: string; trip: number }[];
  note_text: string;
  lead_notes: { text: string; trip: number }[];
  z: number | null;
  loops: { percent: number | null; error: number }[];
  flags: string[];
  status: string;
  team: string;
  who: string;
  suggest: string;
}

/** The kinds of place, in the order badges are listed, with the words people see. */
export const KINDS: { key: string; label: string; hint: string }[] = [
  { key: 'lead', label: 'Lead', hint: 'A note at the station says LEAD' },
  { key: 'openEnd', label: 'Open end', hint: 'The survey line stops here and nobody wrote it off' },
  { key: 'junction', label: 'Junction', hint: 'Three or more legs meet here' },
  { key: 'control', label: 'Control', hint: 'A fixed station, or where the survey starts' },
  { key: 'loop', label: 'Loop', hint: 'The station lies on a closed loop' },
  { key: 'noted', label: 'Noted', hint: 'There is a note written at it' },
  { key: 'flagged', label: 'Flagged', hint: 'A shot here could not be used' },
];

/** The marks a team can put on a station. */
export const STATUSES = ['open', 'assigned', 'pushed', 'closed', 'not a lead'];

/** The status a row shows: its mark, or "open" for an unmarked lead. */
export function effectiveStatus(row: Pick<StationRow, 'status' | 'kinds'>): string {
  if (row.status) return row.status;
  return row.kinds.includes('lead') ? 'open' : '';
}

const cell = (v: unknown): string => {
  const s = v === undefined || v === null ? '' : String(v);
  return /[",\n\r]/.test(s) ? `"${s.replace(/"/g, '""')}"` : s;
};

/** The checklist's file name, from the cave's file name ("Pitfall Cave.cavecad" -> "Pitfall Cave-stations.csv"). */
export const checklistName = (fileName: string): string => fileName.replace(/\.[^.]+$/, '') + '-stations.csv';

/**
 * The rows as CSV for a trip planner's checklist. Elevation only, never a position: a cave's
 * location does not leave the cave. The elevation is in the display unit.
 */
export function checklistCsv(rows: StationRow[], units: Units): string {
  const label = (k: string) => KINDS.find((x) => x.key === k)?.label ?? k;
  const lines = [['Station', 'Kinds', 'Trips', `Elevation (${units === 'imperial' ? 'ft' : 'm'})`, 'Status', 'Note', 'Team notes', 'Assigned'].join(',')];
  for (const r of rows) {
    lines.push(
      [
        cell(r.station),
        cell(r.kinds.map(label).join('; ')),
        cell(r.trips.map((t) => t + 1).join(' ')), // people count trips from 1
        cell(r.z === null ? '' : formatLength(r.z, units, 1).replace(/ (m|ft)$/, '')),
        cell(effectiveStatus(r)),
        cell(r.note_text),
        cell(r.team),
        cell(r.who),
      ].join(','),
    );
  }
  return lines.join('\n') + '\n';
}
