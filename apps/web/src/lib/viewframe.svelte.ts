// The viewframe picked on a sheet, AutoCAD style: click a frame to pick it (move it, drag its grips to
// resize it, set its scale in the ribbon), double-click inside to work inside it (drag pans its map,
// the wheel zooms it), double-click outside or Escape to go back to the paper. A locked frame keeps its
// scale and view: it can still be moved or resized, but its map cannot be panned or zoomed.
import { changed, setPick, clearPick, cave } from './cave.svelte';
import { engine, type SheetDef, type Viewframe } from './engine';
import { currentSheet } from './sheet-export';

/** Which frame is picked and whether its map has the focus. */
export const vf = $state({ sheet: '', frame: '', inside: false });

/** Picks a frame (the ribbon shows its tab); empty ids let go. */
export function pickFrame(sheet: string, frame: string) {
  vf.sheet = sheet;
  vf.frame = frame;
  vf.inside = false;
  if (frame) setPick('viewframe', `${sheet}|${frame}`);
  else if (cave.pick.kind === 'viewframe') clearPick();
}

/** The picked sheet and frame as stored, or null. */
export function pickedFrame(): { def: SheetDef; f: Viewframe } | null {
  if (!vf.sheet || !vf.frame) return null;
  const def = engine.sheetsList().find((d) => d.id === vf.sheet);
  const f = def?.frames.find((q) => q.id === vf.frame);
  return def && f ? { def, f } : null;
}

/** Changes the picked frame and stores the sheet as one undoable edit. */
export function editFrame(change: (f: Viewframe, def: SheetDef) => void | false): string {
  const p = pickedFrame();
  if (!p) return 'error: no viewframe picked';
  if (change(p.f, p.def) === false) return 'ok';
  if (p.def.auto) p.def.auto.edited = true; // a hand-changed sheet is kept when its grid is made again
  const r = engine.sheetPut(p.def);
  if (r !== 'ok') engine.log('warn', 'sheet', r);
  changed();
  return r;
}

/** The scale of a frame as people read it: 1:N on paper. */
export function scaleRatio(feetPerInch: number): string {
  return `1:${Math.round(feetPerInch * 12)}`;
}

/** Adds a viewframe to a stored sheet: a window in its free space beside the title block, aimed at the station
 * nearest the first frame's middle at twice its detail. One undo step in Sheets. Returns the new frame's id, or
 * `error: ...`. */
export function addViewframe(sheetId: string): string {
  const def = engine.sheetsList().find((d) => d.id === sheetId);
  const r = engine.sheetRender(sheetId);
  if (!def || !r) return 'error: no such sheet';
  const base = def.frames[0];
  const id = `frame-${def.frames.length + 1}-${Math.random().toString(36).slice(2, 7)}`;
  // aim it at the station nearest the main frame's middle, so it shows passage, not rock
  const { scene } = currentSheet();
  const from = base ? base.center : [0, 0];
  let aim: [number, number] = [from[0], from[1]];
  let best = Infinity;
  for (const st of scene.stations) {
    const d = (st.at[0] - from[0]) ** 2 + (st.at[1] - from[1]) ** 2;
    if (d < best) {
      best = d;
      aim = [st.at[0], st.at[1]];
    }
  }
  def.frames.push({ id, rect: [r.w * 0.55, r.h * 0.14, r.w * 0.96, r.h * 0.56], center: aim, feet_per_inch: base ? base.feet_per_inch / 2 : 25, twist: 0, locked: false, hidden: [], clip: [], shows: '', label: `Detail ${def.frames.length}` });
  const res = engine.sheetPut(def);
  if (res !== 'ok') return res;
  changed();
  return id;
}
