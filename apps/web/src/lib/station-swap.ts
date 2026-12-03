// Station swap: hangs selected Map lines on the stations of the other level. Shared by the desktop line tab
// (SelectionTools) and the phone's object settings strip (PhoneObjectSettings), so both do exactly the same.
import { engine } from './engine';

/** One selected Map line Station swap can move: `to` is the other level's leg ends, or null to go back to the level it starts on. */
export interface Swap {
  id: string;
  to: [string, string] | null;
}

/**
 * Which of these lines Station swap can move. A line that hops onto another level part way along goes back to the
 * level it starts on; a line drawn where two levels cross (it could hang on either) moves to the other.
 */
export function stationSwaps(ids: string[], adjusted: boolean): Swap[] {
  const hop = new Set(engine.hoppedLines(adjusted));
  const out: Swap[] = [];
  for (const id of ids) {
    if (engine.lineInfo(id)?.view !== 'map') continue;
    if (hop.has(id)) out.push({ id, to: null });
    else {
      const other = engine.mapLineLevel(id, adjusted)?.other;
      if (other) out.push({ id, to: other });
    }
  }
  return out;
}

/** Moves every line in `swaps` (one undo step in the Map). Answers '' when done, else why not, in words. */
export function applyStationSwap(swaps: Swap[], adjusted: boolean): string {
  const r = engine.editGroup(() => {
    for (const s of swaps) {
      const out = s.to ? engine.reanchorLine(s.id, s.to[0], s.to[1], adjusted) : engine.reattachLine(s.id, adjusted);
      if (out !== 'ok') return out;
    }
    return 'ok';
  });
  return r === 'ok' ? '' : r.replace(/^error: /, '');
}

/** The button's tooltip: what it will do, or why it is greyed out. */
export function stationSwapTitle(can: boolean): string {
  return can
    ? 'Station swap: hang the line on the stations of the other level. A line that hops onto another passage part way along goes back to the one it starts on; one drawn where two levels cross moves to the other (press again to move it back).'
    : 'Station swap: nothing to swap. This line hangs on one passage and no other level runs where it starts.';
}
