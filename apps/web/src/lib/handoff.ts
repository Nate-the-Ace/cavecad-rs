// Syncing a cave between devices with one file (spec docs/superpowers/specs/2026-12-11-photos-handoff-big-design.md,
// Part B, "handoff"). This file is the part with no browser in it: the `handoff.json` manifest, the sync file's name, where
// each package file is kept in this browser's page store (local-pages.ts decides a key's kind by its shape), reading a
// sync file's parts out of a zip, the plan for bringing its files in (add, skip the same, keep both) and the one line that
// says what came in. The work (zip, shelf, merge, store) is handoff-flow.ts.

import { cleanPath, mergeAction, scanPathOfKey, scanStoreKey, storeKind } from './local-pages.ts';

/**
 * Which shelf cave a sync file of cave id `caveId` goes into: among the listed caves (a backup kept of a damaged original
 * never counts) with that id, the one open now, else the newest (`updated`). Null when none has it.
 */
export function chooseCaveRecord<R extends { id: string; updated: number; backupOf?: string }>(records: R[], caveIdOf: (r: R) => string, caveId: string, currentId: string): R | null {
  if (!caveId) return null;
  const matches = records.filter((r) => !r.backupOf && caveIdOf(r) === caveId);
  return matches.find((r) => r.id === currentId) ?? matches.sort((a, b) => b.updated - a.updated)[0] ?? null;
}

/** The manifest version this app writes and reads. */
export const HANDOFF_VERSION = 1;
/** The manifest's file name in a sync file, beside the cave file. */
export const HANDOFF_FILE = 'handoff.json';
/** What the engine says when a sync file of another cave is merged (cave-wasm `filelog::NOT_THIS_CAVE`). */
export const NOT_THIS_CAVE = 'that copy is a different cave';

/** One file a sync file carries, as its manifest lists it (`path` from the cave's folder: `images/…`, `scans/…`, `lidar/…`, `audio/…`). */
export interface HandoffFile {
  path: string;
  size: number;
  /** SHA-256 of the bytes, lowercase hex. */
  sha256: string;
  /**
   * The sending device freed this file (a clip it knows another device holds): it is listed so the receiver knows it is
   * the cave's, but not sent, and the receiver neither expects it nor says it is missing.
   */
  freed?: true;
}

/** A sync file's `handoff.json`. */
export interface Handoff {
  handoff: number;
  cave_id: string;
  cave_name: string;
  from_device: string;
  files: HandoffFile[];
}

/** The manifest's text. */
export function buildHandoff(o: { caveId: string; caveName: string; fromDevice: string; files: HandoffFile[] }): string {
  const m: Handoff = { handoff: HANDOFF_VERSION, cave_id: o.caveId, cave_name: o.caveName, from_device: o.fromDevice, files: o.files.map((f) => ({ path: f.path, size: f.size, sha256: f.sha256, ...(f.freed ? { freed: true as const } : {}) })) };
  return JSON.stringify(m, null, 1);
}

const UNREADABLE = 'Its handoff.json could not be read, so its files were not brought in.';

/** Reads a manifest, or says (as a sentence for the result line) why it is not used. */
export function parseHandoff(text: string): Handoff | { error: string } {
  let v: unknown;
  try {
    v = JSON.parse(text);
  } catch {
    return { error: UNREADABLE };
  }
  if (!v || typeof v !== 'object') return { error: UNREADABLE };
  const o = v as Record<string, unknown>;
  if (typeof o.handoff === 'number' && o.handoff > HANDOFF_VERSION) return { error: 'Its handoff.json is from a newer CaveCAD, so its files were not brought in.' };
  if (o.handoff !== HANDOFF_VERSION || typeof o.cave_id !== 'string' || !Array.isArray(o.files)) return { error: UNREADABLE };
  const files: HandoffFile[] = [];
  for (const f of o.files) {
    if (!f || typeof f !== 'object') return { error: UNREADABLE };
    const { path, size, sha256, freed } = f as Record<string, unknown>;
    const clean = typeof path === 'string' && !path.split(/[\\/]/).includes('..') ? cleanPath(path) : null;
    if (!clean || typeof size !== 'number' || typeof sha256 !== 'string' || !/^[0-9a-f]{64}$/.test(sha256)) return { error: UNREADABLE };
    if (freed !== undefined && freed !== true) return { error: UNREADABLE };
    files.push({ path: clean, size, sha256, ...(freed ? { freed: true as const } : {}) });
  }
  return { handoff: HANDOFF_VERSION, cave_id: o.cave_id, cave_name: typeof o.cave_name === 'string' ? o.cave_name : '', from_device: typeof o.from_device === 'string' ? o.from_device : '', files };
}

/** A name made safe for a file: no characters a file system refuses, one space at a time. */
const safe = (s: string, or: string): string => s.replace(/[\\/:*?"<>|]+/g, ' ').replace(/\s+/g, ' ').trim() || or;

/** The sync file's name: `<Cave name> sync (from <device>).zip`. */
export function handoffName(caveName: string, device: string): string {
  return `${safe(caveName, 'cave')} sync (from ${safe(device, 'another device')}).zip`;
}

/** The names `lib/me.svelte.ts` gives a device before the person has a name of their own (its `deviceName`): not a person. */
const DEVICE_GUESSES = ['Laptop', 'iPad', 'Phone'];

/** The person's name from `me.name`, or '' while it is still only the guess at the device. */
export function personOf(meName: string): string {
  const name = meName.trim();
  return DEVICE_GUESSES.includes(name) ? '' : name;
}

/** What kind of device this is, from what the browser says (iPadOS calls itself a Mac with touch). */
export function deviceKind(userAgent: string, platform: string, maxTouchPoints: number): string {
  if (/iPhone|iPod/.test(userAgent)) return 'iPhone';
  if (/iPad/.test(userAgent) || (/Mac/.test(platform) && maxTouchPoints > 1)) return 'iPad';
  if (/Android/.test(userAgent)) return 'Android';
  if (/Mac/.test(platform) || /Macintosh/.test(userAgent)) return 'Mac';
  if (/Win/.test(platform) || /Windows/.test(userAgent)) return 'Windows PC';
  if (/CrOS/.test(userAgent)) return 'Chromebook';
  if (/Linux/.test(platform) || /Linux/.test(userAgent)) return 'Linux PC';
  return 'device';
}

/** The device's name in sync file names and result lines: `Ana's iPhone`; with no person's name, `another device`. */
export function deviceLabel(person: string, kind: string): string {
  const name = person.trim();
  return name ? `${name}'s ${kind}` : 'another device';
}

/** Where an incoming scan page goes when this device keeps a different file at its path: `name (from <device>).ext` (`<device> n` from the second). */
export function fromDeviceName(path: string, device: string, n = 1): string {
  const slash = path.lastIndexOf('/');
  const dot = path.lastIndexOf('.');
  const mark = ` (from ${safe(device, 'another device')}${n > 1 ? ` ${n}` : ''})`;
  return dot > slash + 1 ? `${path.slice(0, dot)}${mark}${path.slice(dot)}` : `${path}${mark}`;
}

/** The package folders whose files are kept at their own path, with the kinds a key there may have (`storeKind`): a clip's direction track and depth file sit beside it in `images/`. */
const KINDS_OF_FOLDER: Record<string, string[]> = { images: ['photo', 'track', 'depth'], lidar: ['lidar'], audio: ['audio'] };

/**
 * The page-store key of a package file: a scan page by `scanStoreKey` (its path inside `scans/`, under the reserved
 * `/scans/` prefix when that path would read as another kind's key), a photo or clip (and a clip's track and depth file),
 * LiDAR shot or voice note at its own path when the path has that kind's shape (`storeKind`). Null for anything else (an `images/` file that is not a photo
 * key, a surface file, a path that climbs out).
 */
export function storePathOf(packagePath: string): string | null {
  if (packagePath.split(/[\\/]/).includes('..')) return null;
  const p = cleanPath(packagePath);
  if (!p) return null;
  const slash = p.indexOf('/');
  if (slash < 0) return null;
  const top = p.slice(0, slash).toLowerCase();
  const rest = p.slice(slash + 1);
  if (top === 'scans') return scanStoreKey(rest);
  const kinds = KINDS_OF_FOLDER[top];
  if (!kinds) return null;
  const key = `${top}/${rest}`;
  return kinds.includes(storeKind(key)) ? key : null;
}

/** The package path of a page-store key (the inverse of `storePathOf`): `scans/<page path>`, or the photo, LiDAR or voice-note key itself. */
export function packagePathOf(key: string): string {
  const scan = scanPathOfKey(key);
  return scan === null ? key : `scans/${scan}`;
}

/** One package file read out of a sync file, at its package path. */
export interface CopyFile {
  path: string;
  data: Uint8Array;
  /** Its bytes failed the zip's CRC-32 check: never written, listed as unproven. */
  damaged?: boolean;
}

/** What a sync file holds: the cave file, its manifest's text when it has one, and the package files beside them. */
export interface CopyParts {
  cave: Uint8Array;
  /** The cave file's name in the zip. */
  caveEntry: string;
  manifest: string | null;
  files: CopyFile[];
}

const dirOf = (name: string): string => (name.includes('/') ? name.slice(0, name.lastIndexOf('/') + 1) : '');
const depth = (name: string): number => name.split('/').length;

/**
 * The parts of a sync file, from the files of its zip. Its folder is where its `handoff.json` is, else where its
 * shallowest `.cavecad` is (a Project export keeps everything in one folder named after the cave; a packed cave file has
 * it at the top). Only the package files `storePathOf` takes in that folder are kept; anything else (a DXF, notes, a path
 * that climbs out) is left out. A sentence when there is no cave file.
 */
export function readPackage(entries: { name: string; data: Uint8Array; crcOk?: boolean }[]): CopyParts | { error: string } {
  const manifest = entries.filter((e) => e.name === HANDOFF_FILE || e.name.endsWith(`/${HANDOFF_FILE}`)).sort((a, b) => depth(a.name) - depth(b.name))[0];
  const root = manifest ? dirOf(manifest.name) : null;
  const cave = entries.filter((e) => e.name.toLowerCase().endsWith('.cavecad') && e.data.length > 0 && (root === null || dirOf(e.name) === root)).sort((a, b) => depth(a.name) - depth(b.name))[0];
  if (!cave) return { error: 'There is no CaveCAD file in it.' };
  const base = root ?? dirOf(cave.name);
  const files: CopyFile[] = [];
  for (const e of entries) {
    if (e === cave || e === manifest || !e.name.startsWith(base)) continue;
    const at = storePathOf(e.name.slice(base.length));
    if (at !== null) files.push({ path: packagePathOf(at), data: e.data, ...(e.crcOk === false ? { damaged: true } : {}) });
  }
  return { cave: cave.data, caveEntry: cave.name, manifest: manifest ? new TextDecoder().decode(manifest.data) : null, files };
}

/** A clip: a station photo whose file is a video (`images/<photo id>.mp4` or `.mov`; spec Part A, "Video clips"). */
export const isClip = (path: string): boolean => /^images\/[^/]+\.(mp4|mov)$/i.test(path);

/** A file of the sync file, proven by its own bytes (size and SHA-256 worked out here). */
export interface Incoming {
  path: string;
  size: number;
  sha256: string;
  /** Failed the zip's CRC-32 check: always unproven. */
  damaged?: boolean;
}

/** One file to write: the sync file's file `from`, kept at `to`. */
export interface FileStep {
  from: string;
  to: string;
}

/** What bringing a sync file's files in does. */
export interface FilePlan {
  /** Files to write: at their own path, or (a scan page) renamed `name (from <device>).ext` beside a different kept file. */
  write: FileStep[];
  /** Already kept here byte for byte: nothing to do. */
  same: string[];
  /** Listed in the manifest but not in the sync file. */
  missing: string[];
  /** In the sync file, but another size or hash than listed, or not listed at all: not proven, so not written. */
  unproven: string[];
  /**
   * A photo, LiDAR shot or voice note this device keeps different bytes for under the same id: this device's is kept and
   * the incoming one is named. (Renamed, it would no longer be a key of its kind, so nothing could show or play it.)
   */
  conflicting: string[];
  /** Freed on this device (a clip kept on another device): a sync never brings it back until the person asks. */
  stayFreed: string[];
}

/**
 * The plan for a sync file's files against what this device keeps (package paths). With a manifest (`listed`), only a
 * file that is in the sync file exactly as listed is proven; with none (`null`), each file stands for itself. A proven
 * file at a path not kept here is added; the same bytes are skipped; a different scan page is kept beside the kept one,
 * renamed after the device, and whatever points at the kept one is left alone (the person chooses which to use). A file
 * the sender freed is listed but neither expected nor missing; one this device freed (`freedHere`) stays freed.
 */
export function planFiles(kept: { path: string; size: number; sha?: string }[], incoming: Incoming[], listed: HandoffFile[] | null, device: string, freedHere: ReadonlySet<string> = new Set()): FilePlan {
  const plan: FilePlan = { write: [], same: [], missing: [], unproven: [], conflicting: [], stayFreed: [] };
  const have = new Map(kept.map((k) => [k.path, { size: k.size, sha: k.sha }] as const));
  for (const f of incoming) if (f.damaged) plan.unproven.push(f.path); // the zip says its bytes are damaged
  const sound = incoming.filter((f) => !f.damaged);
  let proven: Incoming[] = sound;
  if (listed) {
    const inFile = new Map(incoming.map((f) => [f.path, f] as const));
    const named = new Set(listed.map((l) => l.path));
    proven = [];
    for (const l of listed) {
      if (l.freed) continue; // the sender freed it: not sent, not expected
      const f = inFile.get(l.path);
      if (!f) plan.missing.push(l.path);
      else if (f.damaged) continue; // unproven already
      else if (f.size !== l.size || f.sha256 !== l.sha256) plan.unproven.push(l.path);
      else proven.push(f);
    }
    for (const f of sound) if (!named.has(f.path)) plan.unproven.push(f.path);
  }
  for (const f of proven) {
    if (freedHere.has(f.path)) {
      plan.stayFreed.push(f.path);
      continue;
    }
    const mine = { size: f.size, sha: f.sha256 };
    for (let n = 0; ; n++) {
      const to = n === 0 ? f.path : fromDeviceName(f.path, device, n);
      const action = mergeAction(have.get(to), mine);
      if (action === 'same') {
        plan.same.push(f.path);
        break;
      }
      if (action === 'add') {
        plan.write.push({ from: f.path, to });
        have.set(to, mine);
        break;
      }
      if (!f.path.startsWith('scans/')) {
        plan.conflicting.push(f.path);
        break;
      }
    }
  }
  return plan;
}

/** A list in words: `a`, `a and b`, `a, b and c`. */
export function joinAnd(parts: string[]): string {
  return parts.length <= 1 ? parts.join('') : `${parts.slice(0, -1).join(', ')} and ${parts[parts.length - 1]}`;
}

const count = (k: number, one: string): string => `${k} ${one}${k === 1 ? '' : 's'}`;

/**
 * Package files counted by kind, in words: `3 photos`, `1 clip`, `2 voice notes`, `12 scan pages`. A clip's direction
 * track and depth file are part of the clip and not counted apart. Old CaveCAD Capture shots (`lidar/`) are carried
 * silently: not counted.
 */
export function fileWords(paths: string[]): string[] {
  let photos = 0;
  let clips = 0;
  let notes = 0;
  let scans = 0;
  for (const p of paths) {
    const top = p.split('/')[0];
    if (top === 'images' && ['track', 'depth'].includes(storeKind(p))) continue;
    if (isClip(p)) clips++;
    else if (top === 'images') photos++;
    else if (top === 'audio') notes++;
    else if (top === 'lidar') continue;
    else scans++;
  }
  return [
    ...(photos ? [count(photos, 'photo')] : []),
    ...(clips ? [count(clips, 'clip')] : []),
    ...(notes ? [count(notes, 'voice note')] : []),
    ...(scans ? [count(scans, 'scan page')] : []),
  ];
}

/** A problem a merge can leave, as the engine's `check_issues` door gives it (`cave_doc::validate`). Ids are text. */
export type CaveIssue =
  | { kind: 'duplicateLabel'; label: string; stations: string[] }
  | { kind: 'danglingReference'; entity: string; entityKind: string; field: string; target: string }
  | { kind: 'missingRequired'; entity: string; entityKind: string; field: string };

/** How an object of a kind (`cave_doc::Kind`) is called in a sentence. */
const KIND_WORDS: Record<string, string> = { Trip: 'trip', Station: 'station', Shot: 'shot', Feature: 'drawn line', Symbol: 'symbol', Text: 'text', Scan: 'scan page', ScanTrim: 'scan placement', Pattern: 'pattern', Photo: 'photo', VoiceNote: 'voice note' };

/**
 * What a sync left for the person to look at, in plain words: stations that share a name (two teams each made `A8`),
 * and things that point at something another device deleted. Other issues are the Check tools' business.
 */
export function issueSentences(issues: CaveIssue[]): string[] {
  const out: string[] = [];
  const dup = issues.flatMap((i) => (i.kind === 'duplicateLabel' ? [i] : []));
  if (dup.length === 1) out.push(`${dup[0].stations.length} stations share a name: ${dup[0].label}.`);
  else if (dup.length > 1) out.push(`Stations share names: ${joinAnd(dup.slice(0, 5).map((d) => `${d.label} (${d.stations.length})`))}${dup.length > 5 ? ' and more' : ''}.`);
  const by = new Map<string, number>();
  // old CaveCAD Capture shots (LidarShot) are carried silently: nothing is said about them
  for (const i of issues) if (i.kind === 'danglingReference' && i.entityKind !== 'LidarShot') by.set(i.entityKind, (by.get(i.entityKind) ?? 0) + 1);
  if (by.size) {
    const total = [...by.values()].reduce((a, b) => a + b, 0);
    const words = [...by].map(([k, n]) => count(n, KIND_WORDS[k] ?? k.toLowerCase()));
    out.push(`${joinAnd(words)} ${total === 1 ? 'points' : 'point'} at something deleted on another device.`);
  }
  return out;
}

const some = (paths: string[]): string => `${paths.slice(0, 3).join(', ')}${paths.length > 3 ? '…' : ''}`;

/** What a sync did, for its one line. */
export interface SyncSummary {
  /** Ops that were new to this cave. */
  changes: number;
  /** Package paths written. */
  written: string[];
  /** The sending device's name ('' when the sync file does not say). */
  from: string;
  /** The cave's name when it was added to the shelf as a new cave, else ''. */
  newCave: string;
  /** When a different cave with this name was already here (so the new one got its own name), that name, else ''. */
  sameNameAs?: string;
  missing: string[];
  unproven: string[];
  conflicting: string[];
  /** Files that did not fit in this device's store, and why (in words). */
  notKept: string[];
  notKeptWhy: string;
  /** Why the sync file's manifest was not used, or ''. */
  note: string;
  /** What the cave holds after the sync that a person should look at (`engine.checkIssues()`). */
  issues: CaveIssue[];
  /** A last sentence (on the phone: where the sync file can be deleted), or ''. */
  tail: string;
  /** A same-name cave added as its own (`sameNameAs`): its shelf id and the shelf id of yours, for "Bring it into <name>…". */
  bringIn?: { copyId: string; into: string };
}

/**
 * The one line that says what came in: `Synced: 42 new changes and 3 photos from Nathan's iPhone`, `Already in sync`, or
 * `Added <cave> to your caves with …` for a cave new to this device; then what was skipped, by name, and what the
 * merge left to look at (shared station names, references to deleted things).
 */
export function resultLine(s: SyncSummary): string {
  const parts = [...(s.changes ? [count(s.changes, 'new change')] : []), ...fileWords(s.written)];
  const from = s.from ? ` from ${s.from}` : '';
  const line = s.newCave && s.sameNameAs
    ? `This is a different ${s.sameNameAs} than yours (it was not synced before the trip), so it was added as its own cave: ${s.newCave}`
    : s.newCave ? `Added ${s.newCave} to your caves${parts.length ? ` with ${joinAnd(parts)}` : ''}${from}` : parts.length ? `Synced: ${joinAnd(parts)}${from}` : 'Already in sync';
  const more: string[] = [];
  if (s.note) more.push(s.note);
  if (s.missing.length) more.push(`Not in the sync file, so skipped: ${some(s.missing)}.`);
  if (s.unproven.length) more.push(`Not as the sync file lists ${s.unproven.length === 1 ? 'it' : 'them'}, so skipped: ${some(s.unproven)}.`);
  if (s.conflicting.length) more.push(`A different file is already kept here under the same name, so this device's was kept: ${some(s.conflicting)}.`);
  if (s.notKept.length) more.push(`${s.notKeptWhy ? `${s.notKeptWhy} ` : ''}Not kept: ${some(s.notKept)}.`);
  more.push(...issueSentences(s.issues));
  if (s.tail) more.push(s.tail);
  if (s.newCave && s.sameNameAs) return more.length ? `${line}. ${more.join(' ')}` : `${line}.`;
  return more.length ? `${line}. ${more.join(' ')}` : line;
}

/**
 * The name a cave new to this device is added under. A cave on the shelf already has that name but is a different cave
 * (another cave id: it was not synced before the trip): never merged, it is added as `<name> (from <device>)` (`… 2`, `… 3`
 * when that is taken too), so the two are never confused. `clash` says when that happened.
 */
export function ownCaveName(name: string, from: string, taken: string[]): { name: string; clash: boolean } {
  const key = (n: string) => n.trim().toLowerCase();
  const have = new Set(taken.map(key));
  if (!have.has(key(name))) return { name, clash: false };
  const device = from.trim() || 'another device';
  for (let n = 1; ; n++) {
    const next = `${name} (from ${device}${n > 1 ? ` ${n}` : ''})`;
    if (!have.has(key(next))) return { name: next, clash: true };
  }
}

/**
 * A phone's own cave brought into the cave it now gets (spec 2026-12-11, "On their phone"): the shelf id of the cave whose
 * cave id is among the incoming cave's bring-in records (`foldIds`), to replace after asking; null when there is none. A cave
 * in the shelf's Trash is never one.
 */
export function replaceTarget(foldIds: string[], shelf: { id: string; caveId: string; trashedAt?: number }[], except = ''): string | null {
  const held = new Set(foldIds.filter(Boolean));
  return shelf.find((r) => r.id !== except && !r.trashedAt && r.caveId && held.has(r.caveId))?.id ?? null;
}

/**
 * A sync file of cave `caveId` with no listed cave and no live bring-in here: the copy of it in the shelf's Trash (kept from
 * an earlier sync of it, or known by its cave id), which comes back with the new changes instead of a second copy; null
 * when there is none. Backups are never it.
 */
export function trashedCopyOf(caveId: string, records: readonly { id: string; source?: string; caveId?: string; trashedAt?: number; backupOf?: string }[]): string | null {
  if (!caveId) return null;
  return records.find((r) => r.trashedAt && !r.backupOf && (r.caveId === caveId || r.source === `sync:${caveId}`))?.id ?? null;
}

/**
 * Whether the phone's own copy may go to the Trash once the cave that came replaced it: only when the open cave now holds
 * every change of it (`holdsAll`), every file of it was kept with the cave (`notKept` empty) and the bring-in reported no
 * `problem`. Else why it is kept (said as "Your own <name> is kept: <why>.").
 */
export function mayTrashOwn(s: { holdsAll: boolean; notKept: string[]; problem: string }): { trash: true } | { trash: false; why: string } {
  if (s.problem) return { trash: false, why: s.problem.replace(/\.$/, '') };
  if (!s.holdsAll) return { trash: false, why: 'not every change of it is in the cave that came' };
  if (s.notKept.length) return { trash: false, why: `${s.notKept.length === 1 ? 'a file' : 'files'} of it could not be kept with the cave that came (${some(s.notKept)})` };
  return { trash: true };
}

/**
 * Where a sync file goes: into the shelf cave that is the same cave (`ownId`, a listed one: never a backup or a cave in the
 * Trash) as a normal sync, even when that cave was brought into another elsewhere (the Replace question is what moves a
 * phone off it); else, when this device knows the cave was brought into `foldedInto` and that cave is listed here, into
 * it (`bringInAgain`); else it is a cave new to this device.
 */
export function syncRoute(ownId: string | null, foldedInto: string | null, listedIds: string[]): { to: 'merge'; id: string } | { to: 'folded'; id: string } | { to: 'new' } {
  if (ownId) return { to: 'merge', id: ownId };
  if (foldedInto && listedIds.includes(foldedInto)) return { to: 'folded', id: foldedInto };
  return { to: 'new' };
}

/** One object a sync's applied ops touched, as the engine's `merge_image_report` door lists it. */
export interface Touched {
  id: string;
  /** `cave_doc::Kind` by its Rust name: `Station`, `Trip`, `Shot`, `Photo`, `VoiceNote`, `Feature`, … */
  kind: string;
  change: 'new' | 'changed' | 'removed';
  /** A station's label or a trip's name, else ''. */
  name: string;
}

/** The kinds a sync's Details list names, in order: the title, the engine kinds it gathers, and whether names are shown. */
const DETAIL_GROUPS: { title: string; kinds: string[]; named: boolean }[] = [
  { title: 'Stations', kinds: ['Station'], named: true },
  { title: 'Trips', kinds: ['Trip'], named: true },
  { title: 'Shots', kinds: ['Shot'], named: false },
  { title: 'Photos and clips', kinds: ['Photo'], named: false },
  { title: 'Voice notes', kinds: ['VoiceNote'], named: false },
  { title: 'Sketches', kinds: ['Feature', 'Symbol', 'Text'], named: false },
];

/** Names in a list, the first `max` and then `and N more`. */
export function capNames(names: string[], max = 5): string {
  return names.length <= max ? names.join(', ') : `${names.slice(0, max).join(', ')} and ${names.length - max} more`;
}

/**
 * A sync's Details: what came in, one line per kind (`Stations: 2 new (A9, A10), 1 changed (A2)`; names for stations and
 * trips, capped), the files written, then the files skipped and the clashes, all from what the merge applied and the file
 * plan (nothing is stored). `Nothing new.` when there is nothing to list.
 */
export function syncDetails(touched: Touched[], s: Pick<SyncSummary, 'written' | 'missing' | 'unproven' | 'conflicting' | 'notKept' | 'notKeptWhy' | 'issues'>): string[] {
  const out: string[] = [];
  for (const g of DETAIL_GROUPS) {
    const mine = touched.filter((t) => g.kinds.includes(t.kind));
    const parts = (['new', 'changed', 'removed'] as const).flatMap((change) => {
      const of = mine.filter((t) => t.change === change);
      if (!of.length) return [];
      const names = g.named ? of.map((t) => t.name).filter(Boolean) : [];
      return [`${of.length} ${change}${names.length ? ` (${capNames(names)})` : ''}`];
    });
    if (parts.length) out.push(`${g.title}: ${parts.join(', ')}`);
  }
  const files = fileWords(s.written);
  if (files.length) out.push(`Files: ${joinAnd(files)}`);
  if (s.missing.length) out.push(`Skipped, not in the sync file: ${capNames(s.missing)}`);
  if (s.unproven.length) out.push(`Skipped, not as the sync file lists them: ${capNames(s.unproven)}`);
  if (s.conflicting.length) out.push(`Kept this device's file, skipped the one with the same name: ${capNames(s.conflicting)}`);
  if (s.notKept.length) out.push(`Not kept: ${capNames(s.notKept)}${s.notKeptWhy ? `. ${s.notKeptWhy}` : ''}`);
  out.push(...issueSentences(s.issues));
  return out.length ? out : ['Nothing new.'];
}

/** SHA-256 of the bytes, lowercase hex. */
export async function sha256Hex(bytes: Uint8Array): Promise<string> {
  const d = await crypto.subtle.digest('SHA-256', bytes.slice());
  return Array.from(new Uint8Array(d), (b) => b.toString(16).padStart(2, '0')).join('');
}
