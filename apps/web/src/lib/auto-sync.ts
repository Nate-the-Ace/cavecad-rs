// When devices on a trip sync by themselves (lib/peer-link.svelte.ts). Pure, for tests/autosync.check.ts.

/** The least time between two syncs that begin by themselves. */
export const STEP_MS = 10_000;
/** A sync unanswered this long is given up on, so the next can begin. */
export const STUCK_MS = 60_000;

/** Whether a sync should begin now. `behind`: a device in reach holds something else. */
export const autoSyncDue = (i: { syncing: boolean; drawing: boolean; behind: boolean; since: number }): boolean => i.behind && !i.syncing && !i.drawing && i.since >= STEP_MS;
