// The Scans panel's view state and actions its contextual tab shares with the panel (spec 2026-12-23-panel-tabs).
// The panel works out what is on show (the trip that keeps the page, how many sketches it holds, the counts) and
// writes it here; the tab reads it and calls the same actions the panel's bar did.
import { changed } from './cave.svelte';
import { engine } from './engine';
import { align, scans, trimming } from './scans.svelte';

/** Most sketches one page may hold. */
export const MAX_PIECES = 50;

/** The path naming sketch `n` on page `path`: the plain path for the first. */
export const piecePath = (path: string, n: number): string => (n > 1 ? `${path}|#${n}` : path);

/** What the Scans panel shows, shared with its tab. */
export const scansView = $state({
  /** The trip the page on show keeps its matches, outlines and looks on ('' in a cave with no trips). */
  keep: '',
  /** Which sketch on the page is being trimmed and placed (1 = the first). */
  piece: 1,
  /** How many sketches the page holds in this view (at least the one being worked on). */
  pieces: 1,
  /** Every station in the cave, for choosing the Cross Section a sketch belongs to. */
  stations: [] as { id: string; station: string }[],
  /** The tree hides pages marked complete. */
  hideDone: false,
  /** Pages marked complete, of those shown. */
  done: 0,
  /** Pages read from a folder on this computer that the cave does not keep yet. */
  localOnly: 0,
  /** The survey moved under the page on show since it was matched. */
  drifted: false,
});

/** A page is on show and there is a trip to keep its matches and outlines on. */
export const workable = (): boolean => scans.selected !== '' && scansView.keep !== '';

/** The page and sketch the matches and outline belong to. */
export const here = (): string => piecePath(scans.selected, scansView.piece);

/** Stops tracing an outline, dropping the corners traced. */
export function stopTrim(): void {
  trimming.on = false;
  trimming.draft = [];
}

/** Trim to outline on or off (matching stops while tracing). */
export function toggleTrim(): void {
  trimming.on = !trimming.on;
  trimming.draft = [];
  if (trimming.on) align.on = false;
}

/** Align under map on or off (tracing stops while matching). */
export function toggleAlign(): void {
  align.on = !align.on;
  if (align.on) stopTrim();
}

/** Turns to sketch `v` on the page (`new`: one more), dropping whatever was half done. */
export function setPiece(v: string): void {
  scansView.piece = v === 'new' ? scansView.pieces + 1 : +v;
  align.pending = null;
  trimming.draft = [];
}

/** Turns matching on to move or add matches on a page the survey moved under. */
export function checkMatches(): void {
  align.on = true;
  stopTrim();
}

/** The selected page's matches are still right: they remember the survey as it is now. */
export function keepMatches(): void {
  if (!workable()) return;
  const r = engine.scanKeepMatches(scansView.keep, align.view, here());
  scans.message = r.startsWith('error') ? r.replace(/^error: /, '') : '';
  changed();
}
