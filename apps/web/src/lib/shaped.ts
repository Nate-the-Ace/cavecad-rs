// The line types whose marks have a side or a direction (cave-shape's SHAPES and its flowline), so "Flip side" means
// something for them: ticks, fans and glyphs go to the other side, a flowline's arrows point the other way. One list
// for the desktop line tab, the phone's settings strip (the property registry) and the right-click menu.

/** Line types with a side or direction to flip. Keep in step with `crates/cave-shape` (SHAPES plus `flowline`). */
export const SHAPED_KINDS: readonly string[] = ['ledge', 'dripline', 'pit', 'flowstone', 'rimstone', 'slope', 'glyphs', 'flowline'];

/** True for a line type that "Flip side" changes. */
export function isShapedKind(kind: string): boolean {
  return SHAPED_KINDS.includes(kind);
}
