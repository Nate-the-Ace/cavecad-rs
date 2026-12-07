// The change journal: the newest changes of a cave, kept apart from the cave's file.
//
// A cave is saved whole a moment after every edit, and earlier saves are kept as copies (shelf.svelte.ts). But the
// nearest good copy can be minutes old, and what was changed since then exists only in the newest save: if that save
// is damaged, those changes are gone. The journal closes that gap. At every save the changes added since the last one
// are also written here, as a small record of their own: a different record, written by a different transaction, so
// the failure that damages the cave's file rarely reaches it.
//
// An entry is a small cave image (cavedb.ts `Image`) holding only those changes, their edits and the cave's settings,
// so everything that reads a copy of the cave reads an entry too: Repair looks in the journal as it looks in a copy,
// and a cave opened from an earlier copy has the journal's changes put back as it opens. Nothing here is trusted: the
// engine checks every change's hash before it takes it.
//
// Kept free of the browser and of the engine so the rules run under node for tests; the records themselves are kept by
// the shelf (`journalAppend`).

type Row = (string | number | null)[];
interface Image {
  meta: Record<string, string>;
  users: Row[];
  actors: Row[];
  txns: Row[];
  ops: Row[];
  head: number;
}

/** How many of a cave's newest changes the journal holds. Older entries are dropped as newer ones come. */
export const JOURNAL_ROWS = 2000;

/** One journal entry: the changes numbered `from`..`to` of a cave, as a small image. */
export interface JournalTail {
  image: string;
  /** The number of the last change the cave had when this was written (its `head`). */
  to: number;
  /** How many changes the entry holds. */
  count: number;
}

/**
 * The changes of a cave image that the journal does not have yet: those numbered after `after` (the newest
 * `JOURNAL_ROWS` of them at most), with the edits they belong to. `after` is the `to` of the newest entry, or null when
 * the cave has none. A cave whose numbering is behind the journal's (an earlier copy was opened and worked on) starts
 * again from where it is: its newest few changes are written, so nothing made from now on is missed.
 * Null when there is nothing new.
 */
export function journalTail(imageJson: string, after: number | null): JournalTail | null {
  const img = JSON.parse(imageJson) as Image;
  let head = Number(img.head) || 0;
  for (const r of img.ops) head = Math.max(head, Number(r[0]) || 0);
  const from = after === null ? 0 : after > head ? Math.max(0, head - 50) : after;
  let rows = img.ops.filter((r) => Number(r[0]) > from);
  if (!rows.length) return null;
  if (rows.length > JOURNAL_ROWS) rows = rows.slice(-JOURNAL_ROWS);
  // the edits these changes belong to (an edit is named by who made it and the clock of its first change)
  const edits = new Set(rows.map((r) => `${r[1]}:${r[3]}`));
  const tail = {
    meta: img.meta,
    users: img.users,
    actors: img.actors,
    txns: img.txns.filter((t) => edits.has(`${t[0]}:${t[1]}`)),
    ops: rows,
    checkpoints: [],
    quarantine: [],
    snapshot: null,
    head,
  };
  return { image: JSON.stringify(tail), to: head, count: rows.length };
}

/** A journal entry's place among a cave's entries: `[cave, order, to, count]` (the key it is kept under). */
export type JournalKey = [string, number, number, number];

/**
 * Which entries to drop so the journal holds about `JOURNAL_ROWS` changes: the oldest ones, while what is left still
 * holds that many. The newest entry is never dropped. `keys` are a cave's entries, oldest first.
 */
export function journalDrop(keys: JournalKey[]): JournalKey[] {
  let held = keys.reduce((n, k) => n + k[3], 0);
  const drop: JournalKey[] = [];
  for (const k of keys.slice(0, -1)) {
    if (held - k[3] < JOURNAL_ROWS) break;
    held -= k[3];
    drop.push(k);
  }
  return drop;
}
