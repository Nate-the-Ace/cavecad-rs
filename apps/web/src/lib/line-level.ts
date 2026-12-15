// A Map line drawn where two passages overlap hangs on one of them; it can be moved onto the other (spec
// 2026-12-14-survey-drawn-registry decision 17). One function for the Map's toast just after drawing (Viewport3D) and
// the picked line's Other level action (PickActions), so both do exactly the same thing.
import { engine } from './engine';
import { cave, changed } from './cave.svelte';

/** The leg (two station ids) of the other level a Map line could hang on, or null when there is none. */
export function otherLevel(id: string): [string, string] | null {
  try {
    return engine.mapLineLevel(id, cave.adjusted)?.other ?? null;
  } catch {
    return null;
  }
}

/** The action's tooltip: which leg the line would move to. */
export function otherLevelTitle(id: string): string {
  const o = otherLevel(id);
  if (!o) return 'This line hangs on the only passage there';
  const name = (s: string) => engine.stationDetail(s, cave.adjusted)?.label ?? '?';
  return `This line starts where two passages overlap. Move it to the other level, on the leg ${name(o[0])} → ${name(o[1])} (press again to move it back).`;
}

/** Moves the line onto the other level: one undo step in the Map's history. `ok` or `error: ...`. */
export function moveToOtherLevel(id: string): string {
  const o = otherLevel(id);
  if (!o) return 'error: this line has no other level to go to';
  const r = engine.reanchorLine(id, o[0], o[1], cave.adjusted);
  changed();
  return r;
}
