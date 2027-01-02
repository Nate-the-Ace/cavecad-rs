// The iPad's in-cave properties window (components/PadProps.svelte): which settings it shows first, and where it stands.
// Pure, for tests/padprops.check.ts.

/** The few settings changed often, by what is picked (property registry ids); a kind not here shows all it has. */
export const FEW: Record<string, string[]> = {
  station: ['note', 'station.status'],
  shot: ['shot.distance', 'shot.azimuth', 'shot.inclination', 'note'],
  drawn: ['draw.kind', 'symbol.kind', 'symbol.size', 'symbol.turn', 'draw.flip', 'text.words', 'note'],
};

type Pair = [number, number];
const share = (v: number): number => Math.min(1, Math.max(0, v));

/** Where the window's corner goes: `at` is its share of the free room each way, so it is always whole and in reach. */
export const placeAt = (at: Pair, room: Pair, size: Pair): Pair => [0, 1].map((i) => Math.round(at[i] * Math.max(0, room[i] - size[i]))) as Pair;

/** The share of the free room a corner dragged to `corner` stands at. */
export const along = (corner: Pair, room: Pair, size: Pair): Pair => [0, 1].map((i) => (room[i] > size[i] ? share(corner[i] / (room[i] - size[i])) : 0)) as Pair;

/** What was kept of it; bottom left and open when nothing readable was. */
export function readPlace(text: string | null): { at: Pair; folded: boolean } {
  try {
    const k = JSON.parse(text ?? '') as { at?: unknown; folded?: unknown };
    if (Array.isArray(k.at) && k.at.length === 2 && k.at.every((n) => Number.isFinite(n))) return { at: [share(k.at[0]), share(k.at[1])], folded: k.folded === true };
  } catch {
    /* nothing kept yet */
  }
  return { at: [0, 1], folded: false };
}
