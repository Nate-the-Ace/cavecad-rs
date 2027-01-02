// The iPad: while a Pencil is in use it does the drawing and one finger moves the page, so a resting hand draws nothing.
// Put down for a while, a finger draws again: a Pencil is never needed.

/** This long after the Pencil last touched the screen, a finger draws again. */
export const PENCIL_MS = 120_000;

let last = -Infinity;

/** The Pencil is in use at `now` (milliseconds, the clock of the events). */
export const pencilInUse = (now = performance.now()): boolean => now - last < PENCIL_MS;

/** A pointer came down or up. */
export function sawPointer(e: { pointerType: string; timeStamp: number }): void {
  if (e.pointerType === 'pen') last = e.timeStamp;
}

/** Watches the whole page; gives back the way to stop. */
export function watchPencil(on: Window): () => void {
  for (const t of ['pointerdown', 'pointerup'] as const) on.addEventListener(t, sawPointer, true);
  return () => {
    for (const t of ['pointerdown', 'pointerup'] as const) on.removeEventListener(t, sawPointer, true);
  };
}
