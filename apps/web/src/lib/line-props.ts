// Two settings of drawn things (spec 2026-12-14-survey-drawn-registry): a symbol's Symbol (which catalogue symbol it is;
// place, size, rotation and label stay) and a line's or area's All stretches (Straight or Curved for every stretch at
// once; one stretch at a time stays on the grip bar). Engine-free (the engine comes in as `LineIO`).
import { MIXED, type Prop, type Subject } from './properties.ts';

/** The engine calls these write through (lib/engine.ts). */
export interface LineIO {
  setLineKind(id: string, kind: string): string;
  setLineStraight(id: string, flags: string): string;
}

/** What these settings read from a drawn subject (lib/engine.ts `lineInfo`). */
export interface LineData {
  kind: string;
  /** One `0` or `1` per fit point (`1`: the stretch leaving it is straight), or '' for all curved. */
  straight: string;
  /** How many fit points it has. */
  points: number;
  closed: boolean;
}

/** Whether every stretch of a line is straight, none is, or some are. Flags that do not fit the points count as none
 * (as `cave_geom::spline::straight_flags` reads them); an open line's last point leads nowhere. */
export function straightState(d: LineData): 'straight' | 'curved' | 'mixed' {
  const fits = d.straight.length === d.points && /^[01]*$/.test(d.straight);
  const used = (fits ? d.straight : '').slice(0, d.closed ? d.points : d.points - 1);
  if (!used.includes('1')) return 'curved';
  return used.includes('0') ? 'mixed' : 'straight';
}

/** All stretches: Straight or Curved, for plain lines and areas (`isStamp`: symbols, texts and leaders have no stretches to set). */
export function straightProp<S extends Subject>(io: LineIO, data: (s: S) => LineData, isStamp: (kind: string) => boolean): Prop<S> {
  return {
    id: 'draw.straight',
    label: 'All stretches',
    group: 'Line',
    control: 'select',
    look: 'segmented',
    options: () => [['straight', 'Straight'], ['curved', 'Curved']],
    applies: (s) => s.type === 'drawn' && !isStamp(data(s).kind),
    read: (s) => {
      const st = straightState(data(s));
      return st === 'mixed' ? MIXED : st;
    },
    write: (s, v) => io.setLineStraight(s.id, v === 'straight' ? '1'.repeat(data(s).points) : ''),
  };
}

/** Symbol: which catalogue symbol a placed symbol is (`choices` the catalogue's `sym-*` kinds with their names). */
export function symbolKindProp<S extends Subject>(io: LineIO, data: (s: S) => LineData, choices: () => [string, string][]): Prop<S> {
  return {
    id: 'symbol.kind',
    label: 'Symbol',
    group: 'Symbol',
    control: 'select',
    options: choices,
    applies: (s) => s.type === 'drawn' && data(s).kind.startsWith('sym-'),
    read: (s) => data(s).kind,
    write: (s, v) => (String(v ?? '').startsWith('sym-') ? io.setLineKind(s.id, String(v)) : 'error: a symbol can only become another symbol'),
  };
}
