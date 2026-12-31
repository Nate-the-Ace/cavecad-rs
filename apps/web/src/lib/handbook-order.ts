// The order the phone lists the Handbook in: the pages that matter in a cave first, then every other page in its own
// group (Nathan, 2026-12-12: every page, in-cave first). Pure, so tests/handbook-order.check.ts runs it without the app.

/** Pages for the cave itself, in the order a surveyor reaches for them. Ids missing from a catalog are skipped. */
export const IN_CAVE: readonly string[] = ['phone', 'survey', 'cavway-x1', 'notebook', 'stations', 'map', 'profile', 'section', 'photos', 'walls-from-clips', 'notes', 'cavers', 'caves'];

/** The name of the group the in-cave pages are listed under. */
export const IN_CAVE_GROUP = 'In the cave';

/** `groups` (a catalog's groups, reading order) with the in-cave pages taken out into one group at the top. */
export function inCaveFirst<P extends { id: string }>(groups: { name: string; pages: P[] }[]): { name: string; pages: P[] }[] {
  const all = groups.flatMap((g) => g.pages);
  const top = IN_CAVE.map((id) => all.find((p) => p.id === id)).filter((p): p is P => !!p);
  const rest = groups.map((g) => ({ name: g.name, pages: g.pages.filter((p) => !IN_CAVE.includes(p.id)) })).filter((g) => g.pages.length);
  return top.length ? [{ name: IN_CAVE_GROUP, pages: top }, ...rest] : rest;
}
