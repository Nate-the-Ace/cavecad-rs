// Groups of caves on the Cave Shelf: names a person gives to sort their own shelf. They are the person's, never the
// cave's: nothing is written in a cave file, and someone a cave is shared with keeps their own. A cave is named by its
// room on the server when it has one (the same on every device), else by its shelf id. Pure rules, checked in
// tests/cavegroups.check.ts; the store is cave-groups.svelte.ts.

/** Where the groups are kept in the browser. */
export const GROUPS_KEY = 'cavecad.cavegroups';

/** One group. The id is its identity: two groups may have one name, and a rename keeps the caves in it. */
export interface CaveGroup {
  id: string;
  name: string;
}

/** The groups in order, and which group each cave is in. */
export interface CaveGroups {
  groups: CaveGroup[];
  in: Record<string, string>;
}

/** What names a cave here: `room` ('' or absent for none) and its shelf id (absent for one only on the server). */
export interface CaveKeys {
  room?: string;
  id?: string;
}

const isText = (v: unknown): v is string => typeof v === 'string' && !!v;

/** Reads what was kept: anything that is not a group or a cave's place is left out, never an error. */
export function readGroups(value: unknown): CaveGroups {
  const v = (value && typeof value === 'object' ? value : {}) as { groups?: unknown; in?: unknown };
  const groups: CaveGroup[] = [];
  for (const g of Array.isArray(v.groups) ? (v.groups as Partial<CaveGroup>[]) : [])
    if (g && isText(g.id) && isText(g.name) && !groups.some((x) => x.id === g.id)) groups.push({ id: g.id, name: g.name });
  const places = v.in && typeof v.in === 'object' ? Object.entries(v.in as Record<string, unknown>) : [];
  return { groups, in: Object.fromEntries(places.filter((e): e is [string, string] => isText(e[1]))) };
}

/** The id of the group a cave is in, or '' (a group that is gone counts as none). */
export function groupOf(g: CaveGroups, cave: CaveKeys): string {
  const id = (cave.room && g.in[cave.room]) || (cave.id && g.in[cave.id]) || '';
  return g.groups.some((x) => x.id === id) ? id : '';
}

/** Puts a cave in a group ('' takes it out of any). */
export function putInGroup(g: CaveGroups, cave: CaveKeys, group: string): CaveGroups {
  const next = { ...g.in };
  if (cave.id) delete next[cave.id];
  if (cave.room) delete next[cave.room];
  const key = cave.room || cave.id;
  if (group && key) next[key] = group;
  return { ...g, in: next };
}

/** A name for a new group that none has yet: New group, New group 2, … */
export function freshName(g: CaveGroups): string {
  const taken = new Set(g.groups.map((x) => x.name.toLowerCase()));
  let name = 'New group';
  for (let i = 2; taken.has(name.toLowerCase()); i++) name = `New group ${i}`;
  return name;
}

/** Renames a group; an empty name changes nothing. */
export function renamed(g: CaveGroups, id: string, name: string): CaveGroups {
  const to = name.trim().slice(0, 60);
  return to ? { ...g, groups: g.groups.map((x) => (x.id === id ? { ...x, name: to } : x)) } : g;
}

/** Removes a group; caves that were in it are in none. */
export function without(g: CaveGroups, id: string): CaveGroups {
  return { groups: g.groups.filter((x) => x.id !== id), in: Object.fromEntries(Object.entries(g.in).filter(([, v]) => v !== id)) };
}
