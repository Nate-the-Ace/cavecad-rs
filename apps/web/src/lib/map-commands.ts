// What a shortcut can ask of the Map's 3D view. The view fills these in when it is made (components/Viewport3D.svelte),
// so a function run from the keyboard reaches it without holding the view itself.

/** The Map view's commands; a missing one means no Map is on screen. */
export const mapCommands: { fit?: () => void; look?: (dir: [number, number, number]) => void } = {};

/** Where each named direction looks from (z is up, y is north). */
export const LOOK_FROM: Record<string, [number, number, number]> = {
  top: [0, 0, 1],
  bottom: [0, 0, -1],
  north: [0, 1, 0],
  south: [0, -1, 0],
  east: [1, 0, 0],
  west: [-1, 0, 0],
};
