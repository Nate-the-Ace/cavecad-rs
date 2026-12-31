// Danger marks (spec docs/superpowers/specs/2026-12-23-phone-cave-mode-design.md, decision 22): a `sym-danger` symbol
// any phone can place. What it is (the hazard) is the symbol's text, so it is drawn beside it; the typed note is the
// symbol's note. Both travel with the ordinary sync. A Danger this phone has not seen before, that it did not place
// itself, raises a red alert (repeated on meeting again after being apart, since the sync brings it then).
import { engine } from './engine';
import { cave, changed } from './cave.svelte';
import { DANGER } from './cave-mode';

/** What a Danger can be. */
export const HAZARDS = ['Loose rock', 'Unstable floor', 'Bad air', 'Drop', 'Flooding', 'Other'] as const;

export interface DangerMark {
  id: string;
  hazard: string;
  note: string;
  /** The nearest station, by name ('' when the survey has none). */
  near: string;
}

const SEEN_KEY = 'cavecad.dangersSeen';

function loadSeen(): Set<string> {
  try {
    return new Set(JSON.parse(localStorage.getItem(SEEN_KEY) ?? '[]') as string[]);
  } catch {
    return new Set();
  }
}
const seen = loadSeen();
function keepSeen(): void {
  try {
    localStorage.setItem(SEEN_KEY, JSON.stringify([...seen].slice(-500)));
  } catch {
    /* alerts may repeat after a restart */
  }
}

export const danger = $state({
  /** The Danger just placed here, waiting for its hazard and note ('' when none). */
  asking: '',
  /** Dangers that arrived from other phones, not yet dismissed. */
  alerts: [] as DangerMark[],
});

/** Every Danger in the cave (map view). */
export function dangers(): DangerMark[] {
  try {
    const marks = engine.mapLines(cave.adjusted).filter((l) => l.kind === DANGER);
    if (!marks.length) return [];
    const stations = engine.scene(cave.adjusted).stations;
    const near = (p: number[] | undefined): string => {
      if (!p) return '';
      let best = '';
      let bd = Infinity;
      for (const st of stations) {
        const d = Math.hypot(st.at[0] - p[0], st.at[1] - p[1], st.at[2] - (p[2] ?? st.at[2]));
        if (d < bd) [bd, best] = [d, st.label];
      }
      return best;
    };
    return marks.map((l) => ({ id: l.id, hazard: l.text ?? '', note: engine.lineInfo(l.id)?.note ?? '', near: near(l.points[0]) }));
  } catch {
    return [];
  }
}

/** A Danger placed on this phone: no alert here; ask what it is. */
export function placedHere(id: string): void {
  seen.add(id);
  keepSeen();
  danger.asking = id;
}

/** Saves what a Danger is and its note, as one step; what did not change is not written, so Undo right after placing
 * one takes the mark away, never an empty step. */
export function saveDanger(id: string, hazard: string, note: string): void {
  const was = engine.lineInfo(id);
  engine.editGroup(() => {
    if (hazard !== (was?.text ?? '')) engine.setLineText(id, hazard);
    if (note !== (was?.note ?? '')) engine.setLineNote(id, note);
  });
  changed();
}

/** Looks for Dangers this phone has not seen (from another phone, by the sync): each becomes an alert once. */
export function checkDangers(): void {
  const fresh = dangers().filter((d) => !seen.has(d.id));
  if (!fresh.length) return;
  for (const d of fresh) seen.add(d.id);
  keepSeen();
  danger.alerts = [...danger.alerts, ...fresh];
}

/** Every Danger already in the cave counts as seen (the pre-trip lists them instead of alerting). */
export function seeAll(): void {
  for (const d of dangers()) seen.add(d.id);
  keepSeen();
}

export function dismissAlert(id: string): void {
  danger.alerts = danger.alerts.filter((a) => a.id !== id);
}

/** A Danger at a station (a phone with no drawing roles marks at the standing station): then asks what it is. False
 * when the station is not on the map yet. */
export function markDangerAt(label: string): boolean {
  const st = engine.scene(cave.adjusted).stations.find((s) => s.label === label);
  if (!st) return false;
  const [x, y] = st.at;
  if (engine.addMapLine(DANGER, [[x, y], [x, y + 1]], null, false, cave.adjusted) !== 'ok') return false;
  changed();
  placedHere(engine.lastAddedId());
  return true;
}
