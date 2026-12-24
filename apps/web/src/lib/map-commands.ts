// What a shortcut can ask of the Map's 3D view. The view fills these in when it is made (components/Viewport3D.svelte),
// so a function run from the keyboard reaches it without holding the view itself.

/** The Map view's commands; a missing one means no Map is on screen. */
export const mapCommands: {
  fit?: () => void;
  look?: (dir: [number, number, number]) => void;
  /** Frames a box ([x0, y0, z0, x1, y1, z1], metres), looking from `from` when given; `animate` glides there. */
  frame?: (box: number[], opts?: { animate?: boolean; from?: [number, number, number] }) => void;
  /** A stretch of passage to draw a wall along, as a box for `frame` (lib/drawing-section.ts); null with no cave. */
  drawingSection?: () => number[] | null;
  /** Locate entrance: this device's GPS as the entrance (the Map tab's button; `entrancePick.locating` while it runs). */
  locate?: () => void;
  /** Re-reads the scene after what shows changed (the Map tab's Show list). */
  refresh?: () => void;
} = {};

/** Where each named direction looks from (z is up, y is north). */
export const LOOK_FROM: Record<string, [number, number, number]> = {
  top: [0, 0, 1],
  bottom: [0, 0, -1],
  north: [0, 1, 0],
  south: [0, -1, 0],
  east: [1, 0, 0],
  west: [-1, 0, 0],
};
