// The person's groups of caves in this browser (cavecad.cavegroups), following the account like cavecad.styles
// (account-sync.svelte.ts sends this key). The pure rules are in cave-groups.ts.
import { freshName, GROUPS_KEY, putInGroup, readGroups, renamed, without, type CaveGroups, type CaveKeys } from './cave-groups';

function stored(): CaveGroups | null {
  try {
    const t = localStorage.getItem(GROUPS_KEY);
    return t === null ? null : readGroups(JSON.parse(t));
  } catch {
    return null;
  }
}

/** The groups, and the one a cave being started goes in ('' for none). */
export const caveGroups = $state<{ now: CaveGroups; startIn: string }>({ now: stored() ?? readGroups(null), startIn: '' });

function keep(next: CaveGroups) {
  caveGroups.now = next;
  try {
    localStorage.setItem(GROUPS_KEY, JSON.stringify(next));
  } catch {
    // private window: lasts until the page closes
  }
}

/** Adds an empty group and gives its id (its name is typed next). */
export function addGroup(): string {
  const id = crypto.randomUUID();
  keep({ ...caveGroups.now, groups: [...caveGroups.now.groups, { id, name: freshName(caveGroups.now) }] });
  return id;
}
/** Renames a group. */
export const renameGroup = (id: string, name: string) => keep(renamed(caveGroups.now, id, name));
/** Removes a group (the shelf offers it for an empty one). */
export const removeGroup = (id: string) => keep(without(caveGroups.now, id));
/** Puts a cave in a group, or in none (''). */
export const setGroup = (cave: CaveKeys, group: string) => keep(putInGroup(caveGroups.now, cave, group));

/** What this device sends the account: its groups, or null when it never had any (which clears nothing). */
export const groupsForAccount = (): CaveGroups | null => stored();
/** Takes the account's copy (another device's is newer). Null changes nothing here. */
export function groupsFromAccount(value: unknown): void {
  if (value !== null && value !== undefined) keep(readGroups(value));
}
