// What a tap on the in-cave compass does (Nathan, 2026-12-31): north up first; once the view is square, a quarter turn
// clockwise a tap, all the way around.

const QUARTER = Math.PI / 2;
/** This close to square (radians, about a degree) counts as square. */
const SQUARE = 0.02;

/** How far a tap turns the view, in radians clockwise, from where north is on the screen (radians clockwise from up). */
export function compassTurn(north: number): number {
  const off = north - Math.round(north / QUARTER) * QUARTER;
  return Math.abs(off) < SQUARE ? QUARTER - off : -Math.atan2(Math.sin(north), Math.cos(north));
}
