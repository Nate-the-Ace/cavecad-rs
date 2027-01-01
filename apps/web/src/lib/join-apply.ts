// Join, applied to the cave: the selected lines that meet end to end become one line, as one undo step in the view
// they were drawn in. The geometry is lib/join.ts; this file finds the selected lines as their view shows them and
// hands the engine the plan. Shared by the ribbon's Join button and the Join function a shortcut runs.
import { cave, changed, selectIds, selectedIds, wireFilter } from './cave.svelte';
import { engine } from './engine';
import type { EraseLine } from './erase';
import { joinLines, type JoinResult } from './join';

type View = 'map' | 'profile' | 'section';
const VIEWS: View[] = ['map', 'profile', 'section'];

/** The lines a view shows, in its own metres (map: plan; profile: the band of the run on screen; section: the station on screen). */
function shown(view: View): EraseLine[] {
  const flat = (l: { id: string; kind: string; points: number[][]; widths: number[] | null; closed: boolean }): EraseLine => ({ id: l.id, kind: l.kind, points: l.points.map((p) => [p[0], p[1]]), widths: l.widths, closed: l.closed });
  if (view === 'map') return engine.mapLines(cave.adjusted, wireFilter()).map(flat);
  if (view === 'profile') return (engine.profileBand(cave.run, cave.adjusted, wireFilter())?.sketches ?? []).filter((l) => !l.clipped).map(flat);
  return (engine.sectionAt(cave.adjusted, cave.station, false)?.sketches ?? []).map(flat);
}

/** What Join would do to these lines (in the order they were picked), view by view. Lines of different views never join. */
export function planJoin(ids: string[]): { view: View; result: JoinResult }[] {
  const out: { view: View; result: JoinResult }[] = [];
  if (ids.length < 2) return out;
  const viewOf = new Map(ids.map((id) => [id, engine.lineInfo(id)?.view]));
  for (const view of VIEWS) {
    const mine = ids.filter((id) => viewOf.get(id) === view);
    if (mine.length < 2) continue;
    const lines = shown(view);
    const picked = mine.map((id) => lines.find((l) => l.id === id)).filter((l): l is EraseLine => !!l);
    const result = joinLines(picked);
    if (result.made.length) out.push({ view, result });
  }
  return out;
}

/**
 * Joins the selected lines that share an end. One undo step in each view that had lines to join. The joined lines
 * stay selected (with whatever was selected and did not join). Answers '' when done, else why not, in words.
 */
export function applyJoin(ids: string[] = selectedIds()): string {
  const plans = planJoin(ids);
  if (!plans.length) return ids.length < 2 ? 'Select two or more lines that meet end to end.' : 'None of the selected lines share an end.';
  const gone = new Set<string>();
  let lines = 0;
  for (const { view, result } of plans) {
    const target = view === 'profile' ? cave.run : view === 'section' ? cave.station : '';
    const r = engine.editGroup(() => {
      const done = engine.eraseLines(view, target, cave.adjusted, result.plan);
      if (!done.ok) return done.message;
      for (const m of result.made) {
        if (!m.closes) continue;
        const closed = engine.setLineClosed(m.keep, true);
        if (closed !== 'ok') return closed;
      }
      return 'ok';
    });
    if (r !== 'ok') return r.replace(/^error: /, '');
    for (const id of result.plan.remove) gone.add(id);
    lines += result.made.length;
  }
  selectIds(ids.filter((id) => !gone.has(id)));
  changed();
  engine.log('info', 'draw', `Joined ${gone.size + lines} lines into ${lines === 1 ? 'one' : lines}.`);
  return '';
}
