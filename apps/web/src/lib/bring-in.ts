/**
 * Bringing one cave into another, the parts that need no browser: which shelf cave a cave brought in went into (kept on
 * this device), and what the window and the result lines say. Spec: Part B "Bringing one cave into another".
 */
import type { KeyValueStorage } from './local-pages.ts';

/** Where a cave brought in went, on this device. */
export interface Folded {
  into: string;
  name: string;
  from: string;
}

const foldedKey = (caveId: string): string => `cavecad.folded:${caveId}`;

/** The shelf cave the cave `caveId` was brought into, or null. */
export function readFolded(store: KeyValueStorage | null, caveId: string): Folded | null {
  try {
    const v = store?.getItem(foldedKey(caveId));
    if (!v) return null;
    const f = JSON.parse(v) as Folded;
    return typeof f?.into === 'string' && f.into ? f : null;
  } catch {
    return null;
  }
}

/** Keeps where the cave `caveId` was brought into. False when nothing was kept. */
export function writeFolded(store: KeyValueStorage | null, caveId: string, f: Folded): boolean {
  try {
    store?.setItem(foldedKey(caveId), JSON.stringify(f));
    return !!store;
  } catch {
    return false;
  }
}

const n = (k: number, one: string, many = `${one}s`): string => `${k} ${k === 1 ? one : many}`;

/** The result line after a bring-in. `renamed` is the first and last new name; zero counts are left out. */
export function broughtInLine(o: {
  theirName: string;
  yourName: string;
  stations: number;
  tied: number;
  renamed: string[];
  renamedCount: number;
  trips: number;
  photos: number;
  clips: number;
  notes: number;
  from: string;
}): string {
  const parts: string[] = [];
  if (o.stations) {
    const how = [
      o.tied ? `${o.tied} tied` : '',
      !o.renamedCount ? '' : o.renamed.length ? `${o.renamedCount} renamed ${o.renamed[0] === o.renamed[o.renamed.length - 1] ? o.renamed[0] : `${o.renamed[0]} to ${o.renamed[o.renamed.length - 1]}`}` : `${o.renamedCount} renamed`,
    ]
      .filter(Boolean)
      .join(', ');
    parts.push(how ? `${n(o.stations, 'station')} (${how})` : n(o.stations, 'station'));
  }
  if (o.trips) parts.push(n(o.trips, 'trip'));
  if (o.photos) parts.push(n(o.photos, 'photo'));
  if (o.clips) parts.push(n(o.clips, 'clip'));
  if (o.notes) parts.push(n(o.notes, 'voice note'));
  const what = parts.length ? `: ${parts.join(', ')}` : '';
  return `Brought ${o.theirName} into ${o.yourName}${what}. ${o.from} gets this cave at its next sync.`;
}

/** A shelf record as far as the folded index cares: a cave in the Trash or kept only as a backup is no target. */
export interface FoldTarget {
  id: string;
  trashedAt?: number;
  backupOf?: string;
}

const isLive = (records: readonly FoldTarget[], id: string): boolean => records.some((r) => r.id === id && !r.trashedAt && !r.backupOf);

/** Where the cave `caveId` was brought into, when that is still a listed shelf cave (not in the Trash, not a backup); else null. */
export function liveFolded(store: KeyValueStorage | null, caveId: string, records: readonly FoldTarget[]): Folded | null {
  const f = readFolded(store, caveId);
  return f && isLive(records, f.into) ? f : null;
}

/**
 * The ids in `foldIds` (the caves a kept cave holds) this device has no live index entry for, each to go into `shelfId`.
 * An entry whose cave is no longer listed (forgotten, in the Trash, a backup) counts as absent and is replaced.
 */
export function foldedToLearn(foldIds: string[], shelfId: string, name: string, store: KeyValueStorage | null, records: readonly FoldTarget[]): { id: string; folded: Folded }[] {
  const seen = new Set<string>();
  const out: { id: string; folded: Folded }[] = [];
  for (const id of foldIds) {
    if (!id || seen.has(id) || liveFolded(store, id, records)) continue;
    seen.add(id);
    out.push({ id, folded: { into: shelfId, name, from: '' } });
  }
  return out;
}

/**
 * Which changes a cave holds, whatever order its file lists them in: a SHA-256 of its ops' stamps (actor and logical
 * clock, unique per op), sorted. `opsJson` is `engine.imageOps(image)`. '' when it cannot be read.
 */
export async function headOfOps(opsJson: string): Promise<string> {
  let ops: unknown;
  try {
    ops = JSON.parse(opsJson);
  } catch {
    return '';
  }
  if (!Array.isArray(ops)) return '';
  const stamps = ops.map((o) => JSON.stringify((o as { stamp?: unknown })?.stamp ?? o)).sort();
  const digest = await crypto.subtle.digest('SHA-256', new TextEncoder().encode(`${stamps.length}\n${stamps.join('\n')}`));
  return [...new Uint8Array(digest)].map((b) => b.toString(16).padStart(2, '0')).join('');
}

/** Forgets where the cave `caveId` was brought into (Undo bring-in). */
export function forgetFolded(store: KeyValueStorage | null, caveId: string): void {
  try {
    store?.removeItem(foldedKey(caveId));
  } catch {
    /* nothing kept */
  }
}

/**
 * A cave a sync added beside a different cave of the same name, as this device knows it (`ShelfRecord.copyOf`): the name
 * the two share and where it came from, with `ownCaveName`'s number (`Ana's iPhone 2`). Never written into the cave.
 */
export interface CopyOf {
  base: string;
  from: string;
}

/** What `ownCaveName` made of `base` (`<base> (from <device>[ n])`) as a `CopyOf`; null when `named` is not that. */
export function copyOfName(base: string, named: string): CopyOf | null {
  const head = `${base} (from `;
  if (!named.startsWith(head) || !named.endsWith(')')) return null;
  const from = named.slice(head.length, -1);
  return from ? { base, from } : null;
}

/** The name a shelf record is shown under: `<base> (from <device>)` for a copy a sync added beside a same-name cave. */
export const shownName = (rec: { name: string; copyOf?: CopyOf }): string => (rec.copyOf ? `${rec.copyOf.base} (from ${rec.copyOf.from})` : rec.name);

/** The shelf records whose Undo bring-in would bring back the copy `copyId` (its deletion forever ends their Undo). */
export const undoesOf = (records: readonly { id: string; bringInUndo?: { copyId: string } }[], copyId: string): string[] =>
  records.filter((r) => r.bringInUndo?.copyId === copyId).map((r) => r.id);

/** What Undo bring-in says: their copy is back on the shelf only when it is (`copyBack`). */
export const undoneLine = (theirName: string, yourName: string, copyBack: boolean): string =>
  `Undid the bring-in of ${theirName}: ${yourName} is as it was, and ${copyBack ? `${theirName} is back on the shelf.` : `${theirName} was deleted forever, so it is not back on the shelf.`}`;

/** The result line when a later sync file of a cave brought in went into yours. */
export const againLine = (from: string, theirName: string, yourName: string, changes: number): string =>
  `${from} sent more of its own ${theirName} (${n(changes, 'change')}); it went into ${yourName}.`;

/** What the phone asks when the cave it gets holds the phone's own copy. */
export const replaceQuestion = (name: string, from: string): string =>
  `Replace your ${name} with the one from ${from}? Everything of yours is in it.`;

/** The longest prefix for clashing station names (`cave_team::MAX_PREFIX`). */
const MAX_PREFIX = 8;

/** The prefix for clashing station names: 1 to 8 letters, upper-cased. */
export function checkBringInPrefix(p: string): { ok: true; prefix: string } | { ok: false; why: string } {
  const prefix = p.trim().toUpperCase();
  if (!prefix) return { ok: false, why: 'Type a prefix of one or more letters.' };
  if (!/^[A-Z]+$/.test(prefix)) return { ok: false, why: 'A prefix is letters only (A to Z).' };
  if (prefix.length > MAX_PREFIX) return { ok: false, why: `A prefix is at most ${MAX_PREFIX} letters.` };
  return { ok: true, prefix };
}
