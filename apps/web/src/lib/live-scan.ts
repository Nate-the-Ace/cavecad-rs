// The sketch being dragged on the Scans page, put into a drawing panel's placed scans: nothing is written until it is let go.
import type { ScanPlacement, ScanSketch, SketchSpot } from './engine';
import { piecePath } from './scan-ref';

export interface Live { sketch: ScanSketch; spot: SketchSpot | null }

/** `placed` with the dragged sketch where it stands now. Every other placement stays the same object, so a view can keep what it worked out for it. */
export function liveScans(placed: ScanPlacement[], view: string, live: Live | null): ScanPlacement[] {
  if (!live) return placed;
  const { sketch: k, spot } = live;
  const mine = (p: ScanPlacement) => (k.older ? view === k.older.view && p.trip === k.older.trip && piecePath(p.path, p.piece) === k.older.path : p.sketch === k.id);
  const at = placed.findIndex(mine);
  if (at < 0 && spot?.view !== view) return placed;
  const out = placed.slice();
  if (spot?.view !== view) {
    out.splice(at, 1);
    return out;
  }
  const was = placed[at] ?? { trip: '', path: k.page, piece: 999, sketch: k.id, trim: k.outline.length ? k.outline : null, look: k.look };
  const next = { ...was, matrix: spot.matrix, warp: spot.bend, used: spot.stations.length, rms: spot.rms, mode: k.fit, stations: spot.stations } as ScanPlacement;
  if (at < 0) out.push(next);
  else out[at] = next;
  return out;
}
