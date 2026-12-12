// What other devices hold of a cave's package files, and which clips this device has freed (spec Part A "Video clips",
// "Space on a phone"). Kept on this device only, never in the cave: learnt from the handoff.json of every sync file
// brought in. Browser-free (the storage is handed in, as local-pages.ts does with `readRoot`), so it runs under node.
import { isClip, type Handoff, type HandoffFile } from './handoff.ts';
import type { KeyValueStorage } from './local-pages.ts';

/** For each other device (by the name its sync files give), the package files it holds: path to SHA-256. */
export type Holdings = Record<string, Record<string, string>>;

/** A file this device freed, with where it still is. */
export interface Freed {
  sha256: string;
  size: number;
  /** The device that holds it (`Nathan's Mac`). */
  on: string;
}

/** The files this device freed, by package path. */
export type FreedMap = Record<string, Freed>;

/** A clip this device may free: it keeps it, and another device holds it byte for byte. */
export interface FreeableClip {
  path: string;
  size: number;
  sha256: string;
  on: string;
}

const holdingsKey = (caveId: string): string => `cavecad.sync.holdings:${caveId}`;
const freedKey = (caveId: string): string => `cavecad.sync.freed:${caveId}`;

function read<T extends object>(storage: KeyValueStorage | null, key: string): T {
  if (!storage) return {} as T;
  try {
    const v = JSON.parse(storage.getItem(key) ?? '{}') as unknown;
    return v && typeof v === 'object' && !Array.isArray(v) ? (v as T) : ({} as T);
  } catch {
    return {} as T;
  }
}

function write(storage: KeyValueStorage | null, key: string, value: object): boolean {
  if (!storage) return false;
  try {
    storage.setItem(key, JSON.stringify(value));
    return true;
  } catch {
    return false;
  }
}

/** What other devices hold of cave `caveId`, as this device last heard. */
export const readHoldings = (storage: KeyValueStorage | null, caveId: string): Holdings => read<Holdings>(storage, holdingsKey(caveId));
/** Keeps what other devices hold of cave `caveId`. False when nothing was kept. */
export const writeHoldings = (storage: KeyValueStorage | null, caveId: string, h: Holdings): boolean => write(storage, holdingsKey(caveId), h);
/** The files of cave `caveId` this device freed. */
export const readFreed = (storage: KeyValueStorage | null, caveId: string): FreedMap => read<FreedMap>(storage, freedKey(caveId));
/** Keeps the files of cave `caveId` this device freed. False when nothing was kept. */
export const writeFreed = (storage: KeyValueStorage | null, caveId: string, f: FreedMap): boolean => write(storage, freedKey(caveId), f);

/**
 * A sync file came in: what its device holds now. A sync file carries the whole package, so its list replaces what was
 * known of that device; a file it freed is one it no longer holds. A sync file with no device name teaches nothing.
 */
export function noteHoldings(h: Holdings, m: Pick<Handoff, 'from_device' | 'files'>): Holdings {
  if (!m.from_device) return h;
  const held: Record<string, string> = {};
  for (const f of m.files) if (!f.freed) held[f.path] = f.sha256;
  return { ...h, [m.from_device]: held };
}

/** For each other device, when this device last heard from it (a sync file of it came in), in milliseconds since 1970. */
export type Heard = Record<string, number>;

const heardKey = (caveId: string): string => `cavecad.sync.heard:${caveId}`;
/** When this device last heard from each other device about cave `caveId`. */
export const readHeard = (storage: KeyValueStorage | null, caveId: string): Heard => read<Heard>(storage, heardKey(caveId));
/** Keeps when this device last heard from each other device. False when nothing was kept. */
export const writeHeard = (storage: KeyValueStorage | null, caveId: string, h: Heard): boolean => write(storage, heardKey(caveId), h);
/** A sync file of `device` came in at `now`: it is heard from then (a sync file with no device name teaches nothing). */
export const noteHeard = (h: Heard, device: string, now: number): Heard => (device ? { ...h, [device]: now } : h);

/**
 * True for a device that never frees a clip, so a clip it holds stays there: a desktop or laptop (`Nathan's Mac`). A
 * phone or tablet may free its clips too, and a device with no name (`another device`) may be one, so neither counts.
 */
export function keepsForGood(device: string): boolean {
  return /'s (Mac|Windows PC|Linux PC|Chromebook)$/.test(device);
}

/**
 * The clips this device keeps (package paths, with their hash) that another device holds byte for byte: the only ones it
 * may offer to free. A clip never synced anywhere, one whose hash differs, or one already freed is never offered. `self`
 * is this device's own name, which is never "another device". The holder must be a device that never frees
 * (`keepsForGood`: two phones that each hold a clip would otherwise each free it, each counting on the other), and what
 * this device heard from it must be newer than this device's own last change to that clip (`addedAt`, when known).
 */
export function freeableClips(kept: { path: string; size: number; sha?: string; addedAt?: number }[], h: Holdings, freed: FreedMap, self: string, heard: Heard = {}): FreeableClip[] {
  const out: FreeableClip[] = [];
  for (const k of kept) {
    if (!isClip(k.path) || !k.sha || freed[k.path]) continue;
    const on = Object.keys(h)
      .sort()
      .find((d) => d !== self && keepsForGood(d) && h[d][k.path] === k.sha && (heard[d] ?? 0) >= (k.addedAt ?? 0));
    if (on) out.push({ path: k.path, size: k.size, sha256: k.sha, on });
  }
  return out;
}

const mb = (bytes: number): string => `${Math.max(1, Math.round(bytes / (1024 * 1024)))} MB`;

/** The offer for Settings > Cave: `Free 230 MB of clips already on another device`, or '' when there is nothing to free. */
export function freeOffer(clips: FreeableClip[]): string {
  if (!clips.length) return '';
  return `Free ${mb(clips.reduce((n, c) => n + c.size, 0))} of clips already on another device`;
}

/** What is asked before freeing: how much, and where the clips stay. */
export function freeQuestion(clips: FreeableClip[]): string {
  const where = [...new Set(clips.map((c) => c.on))].sort();
  return `Free ${mb(clips.reduce((n, c) => n + c.size, 0))} on this phone? ${clips.length} clip${clips.length === 1 ? '' : 's'} stay${clips.length === 1 ? 's' : ''} on ${where.join(' and ')}, and ${clips.length === 1 ? 'it shows' : 'they show'} where ${clips.length === 1 ? 'it is' : 'they are'} here. Syncing does not bring ${clips.length === 1 ? 'it' : 'them'} back unless you choose Keep on this phone again.`;
}

/** The freed list once these clips are freed. */
export function markFreed(f: FreedMap, clips: FreeableClip[]): FreedMap {
  const next = { ...f };
  for (const c of clips) next[c.path] = { sha256: c.sha256, size: c.size, on: c.on };
  return next;
}

/** Keep on this phone again: the freed mark goes (one clip, or all), so the next sync that carries it brings it back. */
export function keepAgain(f: FreedMap, path?: string): FreedMap {
  if (path === undefined) return {};
  const next = { ...f };
  delete next[path];
  return next;
}

/** Where a freed clip is, for its place in the Photos view (`On Nathan's Mac`), or '' when it is not freed. */
export function freedLabel(f: FreedMap, path: string): string {
  const on = f[path]?.on;
  return on ? `On ${on}` : '';
}

/** The manifest entries of the files this device freed: listed as `freed`, so the receiver neither expects them nor says they are missing. */
export function freedEntries(f: FreedMap): HandoffFile[] {
  return Object.entries(f).map(([path, x]) => ({ path, size: x.size, sha256: x.sha256, freed: true as const }));
}
