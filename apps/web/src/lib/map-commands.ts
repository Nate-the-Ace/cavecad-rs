// What a shortcut can ask of the Map's 3D view. The view fills these in when it is made (components/Viewport3D.svelte),
// so a function run from the keyboard reaches it without holding the view itself.

/** The Map view's commands; a missing one means no Map is on screen. */
export const mapCommands: {
  fit?: () => void;
  look?: (dir: [number, number, number]) => void;
  /** Turns the Map so north is up, where it is and as large as it is. */
  faceNorth?: () => void;
  /** Frames a box ([x0, y0, z0, x1, y1, z1], metres), looking from `from` when given; `animate` glides there. */
  frame?: (box: number[], opts?: { animate?: boolean; from?: [number, number, number] }) => void;
  /** A stretch of passage to draw a wall along, as a box for `frame` (lib/drawing-section.ts); null with no cave. */
  drawingSection?: () => number[] | null;
  /** Re-reads the scene after what shows changed (the Map tab's Show list). */
  refresh?: () => void;
  /** Where a point of the cave's little picture (`TripSummary.lines`: decimetres from the stations' lowest corner) is on
   *  the page (pixels), as the Map shows it now; null when it is not on it. */
  where?: (p: number[]) => [number, number] | null;
  /** The Map's room on the page. */
  room?: () => DOMRect;
  /** Closes in on a station, by its name; nothing when the Map is already that close. */
  closeIn?: (station: string) => void;
  /** Moves the Map so this station is in the middle, as large as it is. False when the Map has no such station yet. */
  follow?: (station: string) => boolean;
  /** Draws a leg out from one station to the other, over the survey's own line. False when it is not on the Map yet. */
  drawLeg?: (from: string, to: string) => boolean;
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
