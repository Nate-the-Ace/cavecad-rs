// The Cave Shelf's owner partition: a kept cave may belong to a member (`owner`, their member id) or be free (no owner,
// or ''). The shelf shows and opens only the caves of the person signed in now, plus the free ones, so after a sign-out
// the next person on this browser does not see a member's caves. Nothing is deleted: a hidden cave stays where it is
// and comes back when its owner signs in again. This keeps caves out of sight; it is not encryption (docs/DESIGN.md).
// Pure, so it can be tested in node (tests/shelfowner.check.ts).

/** The part of a shelf record the partition reads. */
export interface Owned {
  id: string;
  /** The member it belongs to; absent or '' for a free cave. */
  owner?: string;
  /** Its room on the server ('' for none; absent when not known yet). */
  roomId?: string;
}

/** True when the person (`memberId`, '' for anonymous) may see this kept cave. */
export const visibleTo = (rec: Owned, memberId: string): boolean => !rec.owner || rec.owner === memberId;

/**
 * The records the member signing in on this browser adopts: unowned ones that carry a server room (a cave that was on
 * some account, kept before the shelf knew owners). Returned as new records owned by the member; the caller stores them.
 * A record without a room stays free. Idempotent: once adopted, a record is owned and never returned again.
 */
export function adopt<T extends Owned>(records: T[], memberId: string): T[] {
  if (!memberId) return [];
  return records.filter((r) => !r.owner && !!r.roomId).map((r) => ({ ...r, owner: memberId }));
}

/**
 * The owner of a cave stored on the shelf for the first time: the member signed in now, or '' (free) for anonymous.
 * The same for a cave made here (`local`) and one fetched from the server (`room`).
 */
export const ownerForNew = (memberId: string, _kind: 'local' | 'room'): string => memberId;
