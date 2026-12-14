// What the desktop ribbon's tab for picked things holds (spec 2026-12-13-ribbon-registry): every picked station, leg,
// splay and drawn object, one or many in any mix, gets one layout: a What group, the registry groups they share, an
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
}

/** What is picked: counts of survey things and the drawn objects, and anything else (photos, voice notes ...). */
export interface PickFacts {
  stations: number;
  legs: number;
  splays: number;
  drawn: DrawnFacts[];
  others: number;
}

/** An action the Actions group can show. */
export type ActionId = 'section' | 'undo-stations' | 'refit' | 'station-swap' | 'join' | 'edit-pattern' | 'reset-style' | 'add-arrow' | 'remove-arrow' | 'done';

const total = (f: PickFacts): number => f.stations + f.legs + f.splays + f.drawn.length + f.others;

/** The contextual tab's name: the kind for one thing (`Station`, `Edit Wall`), `Edit Wall (2)` for several alike lines, else `Selection (n)`. */
export function tabTitle(f: PickFacts): string {
  const n = total(f);
  if (n === 1) {
    if (f.stations) return 'Station';
    if (f.legs) return 'Survey leg';
    if (f.splays) return 'Splay';
    if (f.drawn.length) return `Edit ${f.drawn[0].label}`;
  }
  if (n > 1 && f.drawn.length === n && f.drawn.every((d) => d.kind === f.drawn[0].kind)) return `Edit ${f.drawn[0].label} (${n})`;
  return `Selection (${n})`;
}

/** The first group's name: the kind for one thing, `Selection` for several. */
export function whatName(f: PickFacts): string {
  if (total(f) !== 1) return 'Selection';
  if (f.stations) return 'Station';
  if (f.legs) return 'Survey leg';
  if (f.splays) return 'Splay';
  return f.drawn[0]?.label ?? 'Selection';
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
  if (d.length > 1 && d.every((x) => !x.symbol && !x.fill)) out.push('join');
  if (one && d.length === 1 && !d[0].symbol && d[0].pattern) out.push('edit-pattern');
  if (d.some((x) => !x.customFill)) out.push('reset-style');
  if (one && d.length === 1 && d[0].leader) out.push('add-arrow', 'remove-arrow');
  out.push('done');
  return out;
}
