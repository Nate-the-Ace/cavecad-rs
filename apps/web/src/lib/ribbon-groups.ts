// What the desktop ribbon's tab for picked things holds (spec 2026-12-13-ribbon-registry): every picked station, leg,
// splay, drawn object, photo, clip, voice note, viewframe, section grid, sheet and the rock halo, one or many in any mix,
// gets one layout: a What group, the registry groups they share, an
// Actions group, and Command when lines are among them. This file decides the title, the What group's name and which
// actions apply, from plain facts about the pick. It needs no engine, so `tests/ribbon-groups.check.ts` can run it.

/** One picked drawn object, as far as the tab cares. */
export interface DrawnFacts {
  /** Its draw kind (`wall`, `callout`, `fill-custom` ...). */
  kind: string;
  /** What a person calls that kind (`Wall`, `Leader`). */
  label: string;
  /** A symbol, a text or a leader (anything stamped, with no line pattern of its own). */
  symbol: boolean;
  /** An area. */
  fill: boolean;
  /** An area filled with one of the caver's own fills. */
  customFill: boolean;
  /** A leader (callout). */
  leader: boolean;
  /** Drawn on the Map (Station swap works only there). */
  map: boolean;
  /** Edit pattern… / Make a pattern… has something to open for it. */
  pattern: boolean;
  /** One Map line that starts where two passages overlap: Other level can move it onto the other one. */
  otherLevel: boolean;
}

/** What is picked: counts of survey things, the drawn objects, stills, clips and voice notes, and anything else (scans, measurements ...). */
export interface PickFacts {
  stations: number;
  legs: number;
  splays: number;
  drawn: DrawnFacts[];
  photos: number;
  clips: number;
  voices: number;
  /** Trips, trip members, scan pages and placed scans picked (each only among its own kind but scans). */
  trips: number;
  members: number;
  pages: number;
  scans: number;
  /** One scan page is picked and it is linked to a trip (Align under map and Trim to outline can open on it). */
  pageLinked: boolean;
  others: number;
  /** Map viewframes and section cells (a cell is a frame that shows a cross section). */
  frames: number;
  cells: number;
  /** Section grids, stored sheets, the rock halo. */
  grids: number;
  sheets: number;
  halo: number;
  /** Layers picked in the Layers panel (only among their own kind). */
  layers?: number;
}

/** An action the Actions group can show. */
export type ActionId = 'section' | 'undo-stations' | 'refit' | 'station-swap' | 'other-level' | 'join' | 'edit-pattern' | 'reset-style' | 'add-arrow' | 'remove-arrow' | 'view' | 'transcribe' | 'open-page' | 'trip-scans' | 'delete-trip' | 'undo-notebook' | 'cavers' | 'take-off' | 'align' | 'trim' | 'undo-scans' | 'focus-inside' | 'delete-frames' | 'pick-stations' | 'regenerate' | 'delete-grid' | 'add-viewframe' | 'delete-sheet' | 'undo-sheets' | 'undo-settings' | 'undo-layers' | 'done';

const total = (f: PickFacts): number => f.stations + f.legs + f.splays + f.drawn.length + f.photos + f.clips + f.voices + f.trips + f.members + f.pages + f.scans + f.others + f.frames + f.cells + f.grids + f.sheets + f.halo + (f.layers ?? 0);
/** The kinds picked on their own, with what one and several are called in the title and the What group. */
const OWN: { key: 'trips' | 'members' | 'pages' | 'scans' | 'layers'; one: string; many: string; what: string; whats: string }[] = [
  { key: 'trips', one: 'Trip', many: 'Trips', what: 'Trip', whats: 'Trips' },
  { key: 'members', one: 'Team member', many: 'Team members', what: 'Member', whats: 'Members' },
  { key: 'pages', one: 'Scan page', many: 'Scan pages', what: 'Page', whats: 'Pages' },
  { key: 'scans', one: 'Scan', many: 'Scans', what: 'Scan', whats: 'Scans' },
  { key: 'layers', one: 'Layer', many: 'Layers', what: 'Layer', whats: 'Layers' },
];
/** The own kind that makes up the whole pick, if one does. */
const ownKind = (f: PickFacts) => OWN.find((k) => (f[k.key] ?? 0) > 0 && f[k.key] === total(f));
/** The name of one picked photo, clip or voice note, or ''. */
const mediaName = (f: PickFacts): string => (f.photos ? 'Photo' : f.clips ? 'Clip' : f.voices ? 'Voice note' : '');
/** The name of one picked viewframe, cell, grid, sheet or the halo, or ''. */
const paperName = (f: PickFacts): string => (f.frames ? 'Viewframe' : f.cells ? 'Section cell' : f.grids ? 'Section grid' : f.sheets ? 'Sheet' : f.halo ? 'Rock halo' : '');

/** The contextual tab's name: the kind for one thing (`Station`, `Edit Wall`), `Edit Wall (2)` for several alike lines, else `Selection (n)`. */
export function tabTitle(f: PickFacts): string {
  const n = total(f);
  if (n === 1) {
    if (f.stations) return 'Station';
    if (f.legs) return 'Leg';
    if (f.splays) return 'Splay';
    if (f.drawn.length) return `Edit ${f.drawn[0].label}`;
    if (mediaName(f)) return mediaName(f);
    if (paperName(f)) return paperName(f);
    if (ownKind(f)) return ownKind(f)!.one;
  }
  if (n > 1 && ownKind(f)) return `${ownKind(f)!.many} (${n})`;
  if (n > 1 && f.drawn.length === n && f.drawn.every((d) => d.kind === f.drawn[0].kind)) return `Edit ${f.drawn[0].label} (${n})`;
  if (n > 1 && f.frames + f.cells === n) return `Viewframes (${n})`;
  if (n > 1 && f.grids === n) return `Section grids (${n})`;
  if (n > 1 && f.sheets === n) return `Sheets (${n})`;
  return `Selection (${n})`;
}

/** The first group's name: the kind for one thing, `Selection` for several. */
export function whatName(f: PickFacts): string {
  const own = ownKind(f);
  if (own) return total(f) === 1 ? own.what : own.whats;
  if (total(f) !== 1) return 'Selection';
  if (f.stations) return 'Station';
  if (f.legs) return 'Leg';
  if (f.splays) return 'Splay';
  return f.drawn[0]?.label ?? (mediaName(f) || paperName(f) || 'Selection');
}

/** The actions that apply to the pick, in the order the Actions group shows them. */
export function actionsFor(f: PickFacts): ActionId[] {
  const one = total(f) === 1;
  const d = f.drawn;
  const out: ActionId[] = [];
  if (one && f.stations === 1) out.push('section');
  if (f.stations + f.legs + f.splays > 0) out.push('undo-stations');
  if (one && d.length === 1 && !d[0].symbol) out.push('refit');
  if (d.some((x) => x.map)) out.push('station-swap');
  if (one && d.length === 1 && d[0].otherLevel) out.push('other-level');
  if (d.length > 1 && d.every((x) => !x.symbol && !x.fill)) out.push('join');
  if (one && d.length === 1 && !d[0].symbol && d[0].pattern) out.push('edit-pattern');
  if (d.some((x) => !x.customFill)) out.push('reset-style');
  if (one && d.length === 1 && d[0].leader) out.push('add-arrow', 'remove-arrow');
  if (one && f.photos + f.clips === 1) out.push('view');
  if (one && f.voices === 1) out.push('transcribe');
  if (one && f.trips === 1) out.push('open-page');
  if (f.trips) out.push('trip-scans');
  if (one && f.trips === 1) out.push('delete-trip');
  if (one && f.members === 1) out.push('cavers');
  if (f.members) out.push('take-off');
  if (f.trips || f.members) out.push('undo-notebook');
  if (f.pages) out.push('align', 'trim');
  if (f.pages || f.scans) out.push('undo-scans');
  // spec 2026-12-14-sheets-frames-registry decisions 17 and 23
  const paper = f.frames + f.cells;
  if (one && f.frames === 1) out.push('focus-inside');
  if (paper > 0 && paper === total(f)) out.push('delete-frames');
  if (one && f.grids === 1) out.push('pick-stations');
  if (f.grids > 0 && f.grids === total(f)) out.push('regenerate', 'delete-grid');
  if (one && f.sheets === 1) out.push('add-viewframe');
  if (f.sheets > 0 && f.sheets === total(f)) out.push('delete-sheet');
  if (paper + f.grids + f.sheets > 0) out.push('undo-sheets');
  if (f.halo) out.push('undo-settings');
  if (f.layers) out.push('undo-layers');
  out.push('done');
  return out;
}
