// Where the cave lands on a sheet's paper: the transforms the Sheet panel both draws with (`lib/sheet-draw.ts`) and
// hit-tests with (`lib/sheet-hit.ts`), so a click lands on what is drawn. Engine-free (types only).

import type { PlacedFrame, SheetPlan } from './engine';

const FT_PER_M = 1 / 0.3048;

/** Where the cave sits on the sheet: its middle at the middle of the map box. Metres to inches from the paper's lower left. */
export function mapTransform(plan: SheetPlan, bounds: [number, number, number, number, number, number] | null): (x: number, y: number) => [number, number] {
  const k = FT_PER_M / plan.feet_per_inch; // inches of paper per metre of cave
  const cx = bounds ? (bounds[0] + bounds[3]) / 2 : 0;
  const cy = bounds ? (bounds[1] + bounds[4]) / 2 : 0;
  const mx = (plan.map[0] + plan.map[2]) / 2;
  const my = (plan.map[1] + plan.map[3]) / 2;
  return (x, y) => [mx + (x - cx) * k, my + (y - cy) * k];
}

/** Where a map point (metres) lands on the paper (inches from the lower left) through a viewframe: its centre at the middle of
 *  the frame's box, turned by the frame's twist (degrees counter-clockwise), `k` inches of paper per metre. */
export function frameTransform(f: PlacedFrame): (x: number, y: number) => [number, number] {
  const mx = (f.rect[0] + f.rect[2]) / 2;
  const my = (f.rect[1] + f.rect[3]) / 2;
  const t = (f.twist * Math.PI) / 180;
  const c = Math.cos(t);
  const sn = Math.sin(t);
  return (x, y) => {
    const dx = x - f.center[0];
    const dy = y - f.center[1];
    return [mx + f.k * (c * dx - sn * dy), my + f.k * (sn * dx + c * dy)];
  };
}
