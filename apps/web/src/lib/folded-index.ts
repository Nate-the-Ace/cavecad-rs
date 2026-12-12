// Every device learns where caves brought in went from the caves it keeps (Nathan, 2026-12-12): a cave's bring-in
// records name the caves it holds, so a later sync file of one of those caves goes into it (bringInAgain) instead of
// being added as "<name> (from …)". Its own module so the shelf's openers (caves.ts) and the sync (handoff-flow.ts) can
// both use it without importing each other. The rules are in bring-in.ts.
import { engine } from './engine';
import { imageOf, shelf } from './shelf.svelte';
import { foldedToLearn, writeFolded } from './bring-in';
import type { KeyValueStorage } from './local-pages';

/** This device's own storage (never in the cave), or null where there is none. */
export function deviceStore(): KeyValueStorage | null {
  try {
    return typeof localStorage === 'undefined' ? null : localStorage;
  } catch {
    return null;
  }
}

/** Indexes the caves the cave file `image` holds as brought into shelf cave `shelfId` (only ids not indexed yet). How many were new. */
export function learnFoldedFromImage(shelfId: string, name: string, image: string): number {
  let ids: string[];
  try {
    ids = engine.foldIdsOf(image);
  } catch {
    return 0;
  }
  const store = deviceStore();
  let n = 0;
  for (const l of foldedToLearn(ids, shelfId, name, store, shelf.records)) if (writeFolded(store, l.id, l.folded)) n++;
  return n;
}

/** As `learnFoldedFromImage`, for a cave kept on the shelf (its newest save). Never throws. */
export async function learnFoldedOf(shelfId: string): Promise<number> {
  const rec = shelf.records.find((r) => r.id === shelfId);
  if (!rec) return 0;
  const got = await imageOf(shelfId, true).catch(() => null);
  return got && 'image' in got ? learnFoldedFromImage(shelfId, rec.name, got.image) : 0;
}
