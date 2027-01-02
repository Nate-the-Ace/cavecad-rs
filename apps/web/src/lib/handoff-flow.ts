// Syncing a cave between devices with one file (spec 2026-12-11, Part B): writing the open cave as a sync file, and
// bringing one in. The rules are in handoff.ts (browser-free, checked by tests/handoff.check.ts); this file does the work:
// the zip, the shelf, the merge, the page store and the cave's folder.
import { ask } from './ask';
import { cave, changed } from './cave.svelte';
import { me } from './me.svelte';
import { engine } from './engine';
import { phone } from './phone.svelte';
import { caveIdOf, flush, homeOf, imageOf, listed, setCopyOf, shelf, shelfCaveWithId, storeOpenCave, trashCave, untrashCave } from './shelf.svelte';
import { openImageAsNew, openKept } from './caves';
import { adoptSurfaceParts, confirmDiscard, projectBase, projectZipEntries, setSyncRouter } from './files';
import { unpack, type Bundle } from './cavefile';
import { isCaveFile } from './cavedb';
import { unzip } from './unzip';
import { zip } from './zip';
import { deliverFile, downloadFile, isMobile, openPicker } from './deliver-file';
import { baseName, isDesktop, offerDeleteSyncFileNative, pickSyncFileNative, readAudioNative, readPhotoNative, readSyncFileNative, saveAsNative, typeOf, writePackageNative } from './desktop';
import { currentHome, homeAudioPath, homeImagesPath } from './cavefolder.svelte';
import { idbPages } from './local-pages-idb';
import { fetchPage, onServer, pages } from './cave-pages.svelte';
import { flushHeld } from './keep-file.svelte';
import { planAdd, storageMessage, type PageMeta } from './local-pages';
import {
  HANDOFF_FILE,
  buildHandoff,
  deviceKind,
  deviceLabel,
  fileWords,
  handoffName,
  joinAnd,
  mayTrashOwn,
  ownCaveName,
  packagePathOf,
  parseHandoff,
  personOf,
  planFiles,
  readPackage,
  replaceTarget,
  resultLine,
  syncRoute,
  trashedCopyOf,
  sha256Hex,
  storePathOf,
  syncDetails,
  type CopyFile,
  type CopyParts,
  type FilePlan,
  type Handoff,
  type HandoffFile,
  type SyncSummary,
  type Touched,
} from './handoff';
import { noteSync } from './sync-result.svelte';
import { againLine, copyOfName, liveFolded, replaceQuestion, shownName, type Folded } from './bring-in';
import { deviceStore, learnFoldedOf } from './folded-index';
import { freeOffer, freeQuestion, freeableClips, freedEntries, freedLabel, keepAgain, markFreed, noteHeard, noteHoldings, readFreed, readHeard, readHoldings, writeFreed, writeHeard, writeHoldings, type FreeableClip } from './sync-holdings';
import { setClipElsewhere } from './photo-files';
import { refreshPhotos } from './photos.svelte';

const msg = (e: unknown): string => (e instanceof Error ? e.message : String(e));


/** This device's name in sync file names and result lines: `Ana's iPhone`, or `another device` before the person has a name. */
export function syncDeviceName(): string {
  return deviceLabel(personOf(me.name), deviceKind(navigator.userAgent, navigator.platform ?? '', navigator.maxTouchPoints ?? 0));
}

/** Every file this device keeps with cave `id` in its page store (scan pages, photos, LiDAR shots, voice notes), at its package path. */
async function keptFiles(id: string): Promise<{ path: string; data: Uint8Array }[]> {
  if (!id) return [];
  const out: { path: string; data: Uint8Array }[] = [];
  for (const meta of await idbPages.list(id).catch((): PageMeta[] => [])) {
    const page = await idbPages.get(id, meta.path).catch(() => null);
    if (page) out.push({ path: packagePathOf(meta.path), data: new Uint8Array(await page.blob.arrayBuffer()) });
  }
  return out;
}

/**
 * In the desktop app, the photos, clips (with their direction tracks and depth files) and voice-note recordings the cave
 * names that are only in its folder (added there by hand, or not kept in this app's store): read from `images/` and
 * `audio/`, so the sync file carries them too. Zip entries under `<base>/`, skipping names already in `have`.
 */
async function folderFiles(have: Set<string>, base: string): Promise<{ name: string; data: Uint8Array }[]> {
  const home = currentHome();
  if (!isDesktop() || home?.kind !== 'path') return [];
  const out: { name: string; data: Uint8Array }[] = [];
  const take = async (path: string, read: () => Promise<ArrayBuffer>) => {
    const name = `${base}/${path}`;
    if (have.has(name)) return;
    try {
      out.push({ name, data: new Uint8Array(await read()) });
      have.add(name);
    } catch {
      /* not in the folder either */
    }
  };
  const leaf = (p: string) => p.slice(p.lastIndexOf('/') + 1);
  for (const p of engine.photoList()) {
    const stem = p.path.replace(/\.[^./]+$/, '');
    for (const path of /\.(mp4|mov)$/i.test(p.path) ? [p.path, `${stem}.track.json`, `${stem}.depth`] : [p.path]) await take(path, () => readPhotoNative(homeImagesPath(home), leaf(path)));
  }
  for (const n of engine.noteList()) await take(n.path, () => readAudioNative(homeAudioPath(home), leaf(n.path)));
  return out;
}

/**
 * A server cave's photos, clips (with tracks and depth) and voice notes that are not in this device's page store: this
 * device's copy of each (fetched once before), else fetched from the server when it can be. A member's phone with no
 * signal still sends every file it has. Zip entries under `<base>/`, skipping names already in `have`.
 */
async function serverFiles(have: Set<string>, base: string): Promise<{ name: string; data: Uint8Array }[]> {
  if (!onServer()) return [];
  const out: { name: string; data: Uint8Array }[] = [];
  for (const page of [...pages.photos, ...pages.notes]) {
    const name = `${base}/${page.path}`;
    if (have.has(name)) continue;
    const got = await fetchPage(page).catch(() => null);
    if (!got) continue;
    out.push({ name, data: new Uint8Array(await got.arrayBuffer()) });
    have.add(name);
  }
  return out;
}

/**
 * The open cave as a sync file for another device: one zip of the cave file, every package file this device holds for it
 * (scans on show and every file the page store keeps with it), and `handoff.json`. The whole package, every time. A cave
 * never written to a file has no `cave_id` yet: it is kept on the shelf first, which writes one. A sentence when no sync
 * file could be made.
 */
export async function buildSyncFile(): Promise<{ name: string; bytes: Uint8Array; files: HandoffFile[] } | string> {
  if (!cave.hasCave) return 'No cave is open.';
  await flush();
  if (!shelf.currentId && !(await storeOpenCave())) return shelf.problem || 'The cave could not be kept on this device, so no sync file was made.';
  await flushHeld(shelf.currentId); // photos and recordings made before the cave had its shelf id: stored, so they go too
  const caveId = engine.caveId(); // the id the cave's file records: written by the save above at the latest
  if (!caveId) return 'This cave has not been saved yet, so no sync file was made. Try again in a moment.';
  const base = projectBase();
  const entries = await projectZipEntries(base, false);
  const have = new Set(entries.map((e) => e.name));
  for (const f of await keptFiles(shelf.currentId)) {
    const name = `${base}/${f.path}`;
    if (have.has(name)) continue;
    entries.push({ name, data: f.data });
    have.add(name);
  }
  for (const f of await folderFiles(have, base)) entries.push(f);
  for (const f of await serverFiles(have, base)) entries.push(f);
  const files: HandoffFile[] = [];
  for (const e of entries.slice(1)) files.push({ path: e.name.slice(base.length + 1), size: e.data.length, sha256: await sha256Hex(e.data) });
  const from = syncDeviceName();
  const caveName = cave.name || base;
  // a clip this device freed is not sent; it is listed as freed, so the receiver neither expects it nor says it is missing
  const listed = [...files, ...freedEntries(readFreed(deviceStore(), caveId))];
  entries.push({ name: `${base}/${HANDOFF_FILE}`, data: new TextEncoder().encode(buildHandoff({ caveId, caveName, fromDevice: from, files: listed })) });
  return { name: handoffName(caveName, from), bytes: zip(entries), files };
}

/** Hands the sync file over: the share sheet on a phone or iPad, the Save dialog in the desktop app, else the browser's own. Null when cancelled. */
async function deliverSyncFile(name: string, data: Uint8Array): Promise<'Shared' | 'Saved' | 'Downloaded' | null> {
  const type = 'application/zip';
  if (phone.on || isMobile()) {
    const how = await deliverFile(name, data, type);
    return how === null ? null : how === 'shared' ? 'Shared' : 'Downloaded';
  }
  if (isDesktop()) return (await saveAsNative(name, data)) ? 'Saved' : null;
  type Writable = { write(d: Uint8Array): Promise<void>; close(): Promise<void> };
  const pick = (window as unknown as { showSaveFilePicker?: (o: unknown) => Promise<{ createWritable(): Promise<Writable> }> }).showSaveFilePicker;
  if (pick) {
    try {
      const h = await pick({ suggestedName: name, types: [{ description: 'CaveCAD sync file (zip)', accept: { 'application/zip': ['.zip'] } }] });
      const w = await h.createWritable();
      await w.write(data);
      await w.close();
      return 'Saved';
    } catch (e) {
      if (e instanceof DOMException && e.name === 'AbortError') return null;
      throw e;
    }
  }
  downloadFile(name, data, type);
  return 'Downloaded';
}

/** Sync to another device (phone) / Sync to phone… (desktop, web): the open cave as one sync file. What to tell the person, or null if they cancelled. */
export async function syncToFile(): Promise<string | null> {
  let made;
  try {
    made = await buildSyncFile();
  } catch (e) {
    return `No sync file was made: ${msg(e)}`;
  }
  if (typeof made === 'string') return made;
  const how = await deliverSyncFile(made.name, made.bytes);
  if (how === null) return null;
  const words = fileWords(made.files.map((f) => f.path));
  return `${how} ${made.name}: the cave${words.length ? ` with ${joinAnd(words)}` : ''}`;
}

/** What a sync did: one line for the person, whether it went through, and (when it did) its Details. */
export type SyncResult = {
  ok: boolean;
  message: string;
  details?: string[];
  complete?: boolean;
  /** A same-name cave was added as its own: the line offers "Bring it into <name>…" (`copyId` the new cave's shelf id, `into` yours). */
  bringIn?: { copyId: string; into: string; name: string };
};

/** A sync file, read and checked before anything is changed. */
interface SyncPackage {
  bundle: Bundle;
  caveId: string;
  manifest: Handoff | null;
  /** Why the sync file's handoff.json is not used ('' when it is, or there is none): then none of its files are proven. */
  manifestProblem: string;
  files: (CopyFile & { sha256: string })[];
}

/** Said when the sync file is of another cave than the one with its id on this shelf (the engine refused it). */
const OTHER_CAVE = 'That sync file is for a different cave. Open it from Import to keep it as its own cave.';

/** Reads a sync file (or a Project export, or a packed or bare cave file). A sentence naming the file when it cannot be read: nothing is changed then. */
async function readSyncFile(name: string, bytes: Uint8Array): Promise<SyncPackage | { error: string }> {
  let parts: CopyParts;
  if (isCaveFile(bytes)) parts = { cave: bytes, caveEntry: name, manifest: null, files: [] };
  else {
    const entries = await unzip(bytes);
    if (!entries) return { error: `${name} could not be read as a zip or a CaveCAD file (it may be damaged). Nothing was changed.` };
    const got = readPackage(entries);
    if ('error' in got) return { error: `${name}: ${got.error} Nothing was changed.` };
    parts = got;
  }
  let bundle;
  try {
    bundle = await unpack(parts.cave); // a damaged container is mended as it is read, where it can be (cave-shield)
  } catch (e) {
    return { error: `${name}: ${msg(e)} Nothing was changed.` };
  }
  if (!bundle) return { error: `${name} holds no readable CaveCAD file. Nothing was changed.` };
  if ('error' in bundle) return { error: `${name}: ${bundle.error} Nothing was changed. Open it (Home > Open) to recover what can still be read.` };
  const caveId = bundle.caveId;
  if (!caveId) return { error: `${name} holds a cave file with no cave id, so it cannot be matched to a cave. Nothing was changed.` };
  let manifest: Handoff | null = null;
  let manifestProblem = '';
  if (parts.manifest !== null) {
    const m = parseHandoff(parts.manifest);
    if ('error' in m) manifestProblem = m.error;
    else if (m.cave_id !== caveId) manifestProblem = 'Its handoff.json is for another cave, so its files were not brought in.';
    else manifest = m;
  }
  // scan pages packed inside the cave file itself count as the sync file's scans
  const inside = bundle.scans.map((s) => ({ path: `scans/${s.path}`, data: s.data })).filter((i) => !parts.files.some((p) => p.path === i.path));
  const files: SyncPackage['files'] = [];
  for (const f of [...parts.files, ...inside]) files.push({ ...f, sha256: await sha256Hex(f.data) });
  return { bundle, caveId, manifest, manifestProblem, files };
}

/** The real path of cave `id`'s folder in the desktop app, or ''. */
async function desktopFolderOf(id: string): Promise<string> {
  if (!isDesktop()) return '';
  const rec = shelf.records.find((r) => r.id === id);
  const home = rec ? await homeOf(rec) : null;
  return home?.kind === 'path' ? home.path : '';
}

/**
 * Writes a sync file's files for cave `id` by the file plan: into this browser's page store at their store keys (within
 * its 25 MB file and 500 MB cave limits), and into the cave's folder in the desktop app (never replacing a file there).
 * Unproven files are never written.
 */
async function keepFiles(id: string, sync: SyncPackage, from: string): Promise<{ plan: FilePlan; written: string[]; notKept: string[]; why: string }> {
  const keptMeta = await idbPages.list(id).catch((): PageMeta[] => []);
  const listed = sync.manifest ? sync.manifest.files : sync.manifestProblem ? [] : null;
  const plan = planFiles(
    keptMeta.map((m) => ({ path: packagePathOf(m.path), size: m.size, sha: m.sha })),
    sync.files.map((f) => ({ path: f.path, size: f.data.length, sha256: f.sha256, ...(f.damaged ? { damaged: true } : {}) })),
    listed,
    from,
    new Set(Object.keys(readFreed(deviceStore(), sync.caveId))), // a clip freed here stays freed
  );
  const data = new Map(sync.files.map((f) => [f.path, f] as const));
  const steps = plan.write.flatMap((s) => {
    const at = storePathOf(s.to);
    return at === null ? [] : [{ ...s, at }];
  });
  const fit = planAdd(keptMeta.map((m) => ({ path: m.path, size: m.size })), steps.map((s) => ({ path: s.at, size: data.get(s.from)!.data.length })));
  const accept = new Set(fit.accept);
  const notKept = steps.filter((s) => !accept.has(s.at)).map((s) => s.to);
  let why = fit.reason;
  const written: string[] = [];
  const folder = await desktopFolderOf(id);
  for (const s of steps) {
    if (!accept.has(s.at)) continue;
    const f = data.get(s.from)!;
    try {
      await idbPages.put(id, s.at, new Blob([f.data as BlobPart], { type: typeOf(s.at) }), { sha: f.sha256, type: typeOf(s.at) });
    } catch (e) {
      notKept.push(s.to);
      why ||= storageMessage(e);
      continue;
    }
    written.push(s.to);
    if (folder) {
      const [sub, ...rest] = s.to.split('/');
      try {
        await writePackageNative(folder, sub, rest.join('/'), f.data);
      } catch (e) {
        engine.log('warn', 'file', `${s.to} is kept in CaveCAD but could not be written to the cave's folder: ${msg(e)}`);
      }
    }
  }
  return { plan, written, notKept, why };
}

/**
 * Syncs a file in. Its cave on the shelf (same `cave_id`): that cave opens and the file is merged (every op either side
 * has is kept). No such cave: it becomes a new cave on the shelf. Then its files are brought in by the file plan, the cave
 * opens again so every view shows them, and what the merge left to look at is read. The one line says what came in;
 * `tail` is a last sentence for it. Null when the person kept the cave on screen.
 */
export async function syncFromBytes(name: string, bytes: Uint8Array, tail = ''): Promise<SyncResult | null> {
  const sync = await readSyncFile(name, bytes);
  if ('error' in sync) return { ok: false, message: sync.error };
  const from = sync.manifest?.from_device ?? '';
  let sameNameAs = '';
  let caveName = sync.manifest?.cave_name || sync.bundle.manifest.name || name.replace(/( sync)?( \(from [^)]*\))?\.(zip|cavecad)$/i, '');
  // the same cave kept listed here merges as a normal sync; only when there is none does a cave brought into another (on
  // this device, or on one this device learned it from) send its later files into that one
  let rec = await shelfCaveWithId(sync.caveId);
  const folded = rec ? null : liveFolded(deviceStore(), sync.caveId, shelf.records);
  const route = syncRoute(rec?.id ?? null, folded?.into ?? null, listed(shelf.records).map((r) => r.id));
  if (route.to === 'folded' && folded) return syncIntoFolded(name, sync, folded, tail);
  // its copy in the Trash comes back with the new changes (never merged into silently, never a second copy)
  let revived = '';
  const inTrash = rec ? null : trashedCopyOf(sync.caveId, shelf.records);
  if (inTrash && (await untrashCave(inTrash))) {
    rec = shelf.records.find((r) => r.id === inTrash) ?? null;
    revived = rec ? shownName(rec) : '';
  }
  let changes = 0;
  let sameAsId = '';
  let touched: Touched[] = [];
  let replaced: Replacing | null = null;
  let ownWritten = 0;
  if (rec) {
    if (shelf.currentId !== rec.id) {
      const r = await openKept(rec.id);
      if (r) return { ok: false, message: r };
      if (shelf.currentId !== rec.id) return null; // the person kept the cave on screen
    }
    const merged = engine.mergeCopy(sync.bundle.image);
    if (!merged.ok) return { ok: false, message: merged.otherCave ? OTHER_CAVE : `${name}: ${merged.error}. Nothing was changed.` };
    changes = merged.added;
    touched = merged.touched;
    if (changes) {
      changed();
      if (!(await storeOpenCave())) return { ok: false, message: `${changes} new change${changes === 1 ? '' : 's'} came in, but ${shelf.problem || 'the cave could not be kept'}` };
    }
    // this cave was here already, and the phone's own cave was brought into it elsewhere: the same offer as for a new one
    replaced = await askReplace(sync.bundle.image, from, rec.id);
    if (replaced) {
      const problem = bringOwnIn(replaced);
      if (replaced.added && !(await storeOpenCave())) return { ok: false, message: `${replaced.added} change${replaced.added === 1 ? '' : 's'} of your own ${replaced.name} came in, but ${shelf.problem || 'the cave could not be kept'}` };
      ownWritten = await settleOwn(replaced, problem);
    }
  } else {
    await flush();
    if (!await confirmDiscard()) return null;
    // this device's own cave was brought into the one that came: after asking, it takes the own copy's place
    replaced = await askReplace(sync.bundle.image, from);
    if (replaced) caveName = replaced.name;
    // a different cave with the same name is never merged: it is added under its own name
    const own = replaced ? { name: caveName, clash: false } : ownCaveName(caveName, from, listed(shelf.records).map(shownName));
    if (own.clash) {
      const key = (n: string) => n.trim().toLowerCase();
      sameAsId = listed(shelf.records).find((r) => key(shownName(r)) === key(caveName))?.id ?? '';
      sameNameAs = caveName;
      caveName = own.name;
    }
    const opened = openImageAsNew(sync.bundle, caveName);
    if (opened) return { ok: false, message: `${name}: ${opened}. Nothing was changed.` };
    if (sync.bundle.surface) await adoptSurfaceParts(sync.bundle.surface);
    const problem = replaced ? bringOwnIn(replaced) : '';
    if (!(await storeOpenCave(`sync:${sync.caveId}`))) return { ok: false, message: `${caveName} opened, but ${shelf.problem || 'it could not be kept on this device'}` };
    // shown on this device as "<name> (from <device>)"; the cave itself keeps its name (a rename would sync to everyone)
    const copyOf = own.clash ? copyOfName(sameNameAs, caveName) : null;
    if (copyOf) await setCopyOf(shelf.currentId, copyOf);
    if (replaced) {
      ownWritten = await settleOwn(replaced, problem);
      if (replaced.kept) {
        // both stay listed: this one is named for where it came from, as for any cave that shares a name
        caveName = ownCaveName(replaced.name, from, listed(shelf.records).filter((r) => r.id !== shelf.currentId).map(shownName)).name;
        const copyOf = copyOfName(replaced.name, caveName);
        if (copyOf) await setCopyOf(shelf.currentId, copyOf);
        cave.name = caveName;
        cave.fileName = `${caveName}.cavecad`;
      }
    }
  }
  // what the sending device holds, for offering to free clips it keeps (kept on this device, never in the cave)
  if (sync.manifest) {
    writeHoldings(deviceStore(), sync.caveId, noteHoldings(readHoldings(deviceStore(), sync.caveId), sync.manifest));
    writeHeard(deviceStore(), sync.caveId, noteHeard(readHeard(deviceStore(), sync.caveId), sync.manifest.from_device, Date.now()));
  }
  const id = shelf.currentId;
  const kept = await keepFiles(id, sync, from);
  if (kept.written.length || ownWritten) {
    const r = await openKept(id); // opened again: the scans panel, photos, LiDAR and voice-note views read the files that came in
    if (r) engine.log('warn', 'file', r);
  }
  await learnFoldedOf(id); // the caves this one holds, as brought in on any device: their later files go into it
  const summary: SyncSummary = {
    changes,
    written: kept.written,
    from,
    newCave: rec ? '' : caveName,
    sameNameAs,
    missing: kept.plan.missing,
    unproven: kept.plan.unproven,
    conflicting: kept.plan.conflicting,
    notKept: kept.notKept,
    notKeptWhy: kept.why,
    note: sync.manifestProblem,
    issues: engine.checkIssues(), // clashes are shown, not hidden: two teams' stations sharing a name, references to deleted things
    tail: [revived ? `${revived} was in the Trash; it is back on the shelf with the new changes.` : '', replaced ? replacedTail(replaced, tail) : tail].filter(Boolean).join(' '),
    ...(sameAsId ? { bringIn: { copyId: id, into: sameAsId } } : {}),
  };
  // Details: from what the merge applied (a cave new to this device came in whole) and the file plan; nothing is stored
  const details = rec ? syncDetails(touched, summary) : ['The whole cave is new on this device.', ...syncDetails([], summary).filter((l) => l !== 'Nothing new.')];
  // the sync kept everything the file carried: nothing missing, skipped, unproven, conflicting or not kept
  const complete = !sync.manifestProblem && !kept.plan.missing.length && !kept.plan.unproven.length && !kept.plan.conflicting.length && !kept.notKept.length;
  const result: SyncResult = { ok: true, message: resultLine(summary), details, complete, ...(summary.bringIn ? { bringIn: { ...summary.bringIn, name: sameNameAs } } : {}) };
  noteSync(result); // the line and its Details link (components/SyncDetails.svelte; Settings > Cave on the phone)
  return result;
}

/** The own copy a cave that came in replaces: its shelf id, cave id, name and image, and how bringing it in went. */
interface Replacing {
  id: string;
  caveId: string;
  name: string;
  image: string;
  /** How many of its changes were not in the cave that came (brought in). */
  added: number;
  /** Why the own copy stays listed instead of going to the Trash ('' when it went). */
  kept: string;
}

/**
 * When the cave in `image` holds a cave kept on this shelf (it was brought in on another device), asks
 * `replaceQuestion`; the own copy to replace on yes, else null (no such cave, it cannot be read, or the person said no).
 */
async function askReplace(image: string, from: string, except = ''): Promise<Replacing | null> {
  let foldIds: string[];
  try {
    foldIds = engine.foldIdsOf(image);
  } catch {
    return null;
  }
  if (!foldIds.length) return null;
  const recs = listed(shelf.records); // never a backup, never a cave in the Trash
  const ids: { id: string; caveId: string }[] = [];
  for (const r of recs) ids.push({ id: r.id, caveId: await caveIdOf(r).catch(() => '') });
  const target = replaceTarget(foldIds, ids, except);
  const rec = target ? recs.find((r) => r.id === target) : undefined;
  if (!rec) return null;
  const got = await imageOf(rec.id, true).catch(() => null);
  if (!got || !('image' in got)) return null; // its own copy cannot be read: nothing could prove it is all in, so no offer
  if (!await ask(replaceQuestion(rec.name, from || 'another device'))) return null;
  return { id: rec.id, caveId: got.caveId, name: rec.name, image: got.image, added: 0, kept: '' };
}

/** Brings into the open cave anything of the own copy not in it yet, by the bring-in rules (no window; none when it holds it all). The problem, or ''. */
function bringOwnIn(r: Replacing): string {
  if (engine.holdsAllOf(r.image)) return '';
  const got = engine.bringInAgain(r.image);
  if (!got.ok) return got.error;
  r.added = got.added;
  if (got.added) changed();
  return got.problem ?? '';
}

/**
 * Once the open cave is kept: the own copy's files are kept with it, and the own copy goes to the Trash only when everything
 * of it is in the open cave (checked again now); else it stays listed and `r.kept` says why. How many files were written.
 */
async function settleOwn(r: Replacing, problem: string): Promise<number> {
  const own = problem ? null : await keepCopyFiles(shelf.currentId, r.id, r.caveId, syncDeviceName());
  const may = mayTrashOwn({ holdsAll: engine.holdsAllOf(r.image), notKept: own?.notKept ?? [], problem });
  if (!may.trash) r.kept = may.why;
  else if (!(await trashCave(r.id))) r.kept = 'it could not be moved to the Trash';
  return own?.written.length ?? 0;
}

/** What follows the line of a sync that replaced the own copy. */
function replacedTail(r: Replacing, tail: string): string {
  const brought = r.added ? `${r.added} change${r.added === 1 ? '' : 's'} of yours that ${r.added === 1 ? 'was' : 'were'} not in it came in` : '';
  const head = r.kept
    ? `${brought ? `${brought.charAt(0).toUpperCase()}${brought.slice(1)}. ` : ''}Your own ${r.name} is kept: ${r.kept}.`
    : `It replaces your own ${r.name}${brought ? `; ${brought}` : ', which it holds in full'}. Your own copy is in the Trash.`;
  return [head, tail].filter(Boolean).join(' ');
}

/**
 * A later sync file of a cave brought into another (`folded`): that cave opens, the file's new changes come in with the
 * renames and ties they call for (`engine.bringInAgain`), and its files are kept with it. Null when the person kept the
 * cave on screen.
 */
async function syncIntoFolded(name: string, sync: SyncPackage, folded: Folded, tail: string): Promise<SyncResult | null> {
  const into = folded.into;
  if (shelf.currentId !== into) {
    const r = await openKept(into);
    if (r) return { ok: false, message: r };
    if (shelf.currentId !== into) return null;
  }
  const from = sync.manifest?.from_device || folded.from || 'Another device';
  const r = engine.bringInAgain(sync.bundle.image);
  if (!r.ok) return { ok: false, message: `${name}: ${r.error}. Nothing was changed.` };
  if (r.added) {
    changed();
    if (!(await storeOpenCave())) return { ok: false, message: `${r.added} new change${r.added === 1 ? '' : 's'} came in, but ${shelf.problem || 'the cave could not be kept'}` };
  }
  if (sync.manifest) {
    writeHoldings(deviceStore(), sync.caveId, noteHoldings(readHoldings(deviceStore(), sync.caveId), sync.manifest));
    writeHeard(deviceStore(), sync.caveId, noteHeard(readHeard(deviceStore(), sync.caveId), sync.manifest.from_device, Date.now()));
  }
  const kept = await keepFiles(into, sync, from);
  if (kept.written.length) {
    const o = await openKept(into);
    if (o) engine.log('warn', 'file', o);
  }
  await learnFoldedOf(into);
  const yourName = shelf.records.find((x) => x.id === into)?.name ?? folded.name;
  const line = againLine(from, sync.manifest?.cave_name || folded.name, yourName, r.added);
  const details = syncDetails(r.touched, { written: kept.written, missing: kept.plan.missing, unproven: kept.plan.unproven, conflicting: kept.plan.conflicting, notKept: kept.notKept, notKeptWhy: kept.why, issues: engine.checkIssues() });
  const message = [line, r.problem ?? '', tail].filter(Boolean).join(' ');
  const complete = !sync.manifestProblem && !kept.plan.missing.length && !kept.plan.unproven.length && !kept.plan.conflicting.length && !kept.notKept.length;
  const result: SyncResult = { ok: true, message, details, complete };
  noteSync(result);
  return result;
}

/**
 * Bring-in: the package files kept on this device with shelf cave `copyId` (their copy) are kept with `intoId` (yours),
 * by the same plan as a sync file's (a different file under a taken name is kept beside it, after `from`). What was written.
 */
export async function keepCopyFiles(intoId: string, copyId: string, caveId: string, from: string): Promise<{ written: string[]; notKept: string[]; why: string; plan: FilePlan }> {
  const files: SyncPackage['files'] = [];
  for (const f of await keptFiles(copyId)) files.push({ path: f.path, data: f.data, sha256: await sha256Hex(f.data) });
  return keepFiles(intoId, { bundle: null as unknown as Bundle, caveId, manifest: null, manifestProblem: '', files }, from);
}

/** Asks for a sync file in a browser (a .zip or a .cavecad). */
function pickInBrowser(): Promise<{ name: string; bytes: Uint8Array } | null> {
  return new Promise((resolve) => {
    const input = document.createElement('input');
    input.type = 'file';
    input.accept = '.zip,.cavecad,application/zip';
    input.onchange = async () => {
      const f = input.files?.[0];
      resolve(f ? { name: f.name, bytes: new Uint8Array(await f.arrayBuffer()) } : null);
    };
    input.oncancel = () => resolve(null);
    openPicker(input);
  });
}

/** Every shelf cave's home folder and home file on this computer: a sync file there is never offered for deletion. */
async function shelfHomePaths(): Promise<string[]> {
  const out: string[] = [];
  for (const rec of shelf.records) {
    const home = await homeOf(rec).catch(() => null);
    if (home?.kind !== 'path') continue;
    out.push(home.path);
    if (home.file) out.push(`${home.path.replace(/[\\/]+$/, '')}/${home.file}`);
  }
  return out;
}

/**
 * Sync from another device (phone) / Sync from phone… (desktop, web): asks for the sync file and syncs it in. In the desktop
 * app the file comes from its own open dialog, and once the sync went through the app offers to delete it (Delete /
 * Keep); on the phone the line says where the file can be deleted. Null when the person cancelled.
 */
export async function syncFromFile(): Promise<SyncResult | null> {
  // the app's own open dialog only on a real desktop: on a phone or tablet (iOS and Android) the page's file picker
  const native = isDesktop() && !isMobile();
  let picked: { name: string; bytes: Uint8Array } | null;
  try {
    if (native) {
      const path = await pickSyncFileNative();
      picked = path ? { name: baseName(path), bytes: new Uint8Array(await readSyncFileNative()) } : null;
    } else picked = await pickInBrowser();
  } catch (e) {
    return { ok: false, message: `The sync file could not be read: ${msg(e)}` };
  }
  if (!picked) return null;
  let r: SyncResult | null;
  try {
    r = await syncFromBytes(picked.name, picked.bytes, phone.on ? 'You can delete the sync file in Files.' : '');
  } catch (e) {
    return { ok: false, message: `${picked.name} could not be synced: ${msg(e)}` };
  }
  if (r?.ok && r.complete && native && (await offerDeleteSyncFileNative(await shelfHomePaths()).catch(() => false))) r = { ...r, message: `${r.message}${/[.…]$/.test(r.message) ? '' : '.'} Deleted ${picked.name}.` };
  return r;
}

/** The clips of the open cave this device may free (another device holds each one byte for byte), with the offer ('' for none). */
export async function clipsToFree(): Promise<{ clips: FreeableClip[]; offer: string }> {
  const id = shelf.currentId;
  const caveId = engine.caveId();
  if (!id || !caveId) return { clips: [], offer: '' };
  const kept = (await idbPages.list(id).catch((): PageMeta[] => [])).map((m) => ({ path: packagePathOf(m.path), size: m.size, sha: m.sha, addedAt: m.addedAt }));
  const clips = freeableClips(kept, readHoldings(deviceStore(), caveId), readFreed(deviceStore(), caveId), syncDeviceName(), readHeard(deviceStore(), caveId));
  return { clips, offer: freeOffer(clips) };
}

/**
 * Frees these clips on this device, after asking: each file leaves this browser's store, then is noted as freed with where
 * it still is (on this device only). What to tell the person, or null when they said no.
 */
export async function freeClips(clips: FreeableClip[]): Promise<string | null> {
  if (!clips.length) return 'There are no clips to free.';
  if (!await ask(freeQuestion(clips))) return null;
  const id = shelf.currentId;
  const caveId = engine.caveId();
  const done: FreeableClip[] = [];
  for (const c of clips) {
    const key = storePathOf(c.path);
    if (!key) continue;
    try {
      await idbPages.remove(id, key);
      done.push(c);
    } catch {
      /* left as it is: not noted as freed */
    }
  }
  writeFreed(deviceStore(), caveId, markFreed(readFreed(deviceStore(), caveId), done));
  void refreshPhotos(); // a freed clip now shows where it is
  return done.length ? `Freed ${done.length} clip${done.length === 1 ? '' : 's'}. ${done.length === 1 ? 'It shows' : 'They show'} where ${done.length === 1 ? 'it is' : 'they are'}.` : 'No clip could be freed.';
}

/** Keep on this phone again: the freed mark goes (one clip, or every freed clip of the open cave), so the next sync that carries it brings it back. */
export function keepClipsAgain(path?: string): string {
  const caveId = engine.caveId();
  const freed = readFreed(deviceStore(), caveId);
  const n = path === undefined ? Object.keys(freed).length : freed[path] ? 1 : 0;
  if (!n) return 'No clip is freed on this phone.';
  writeFreed(deviceStore(), caveId, keepAgain(freed, path));
  void refreshPhotos();
  return `The next sync that carries ${n === 1 ? 'it' : `these ${n} clips`} brings ${n === 1 ? 'it' : 'them'} back to this phone.`;
}

/** How many clips of the open cave this device has freed. */
export const freedCount = (): number => Object.keys(readFreed(deviceStore(), engine.caveId())).length;

/** Where a freed clip of the open cave is (`On Nathan's Mac`), shown by the clip view instead of playing it; '' when it is not freed. */
export const freedClipLabel = (path: string): string => freedLabel(readFreed(deviceStore(), engine.caveId()), path);
setClipElsewhere(freedClipLabel); // the clip views show where a freed clip is instead of a player

/**
 * Open was given a zip: a sync file of a cave this shelf keeps, or any sync file (it has a handoff.json), is synced in
 * rather than opened as a second cave. Null lets Open go on as before (a damaged file included: Open recovers it).
 */
async function routeOpened(name: string, bytes: Uint8Array): Promise<SyncResult | null> {
  const entries = await unzip(bytes);
  if (!entries) return null;
  const parts = readPackage(entries);
  if ('error' in parts) return null;
  const bundle = await unpack(parts.cave).catch(() => null);
  if (!bundle || 'error' in bundle) return null;
  if (parts.manifest === null && !(bundle.caveId && (await shelfCaveWithId(bundle.caveId)))) return null;
  return (await syncFromBytes(name, bytes)) ?? { ok: true, message: 'Nothing was synced.' };
}
setSyncRouter(routeOpened);

/**
 * Syncs in a sync file (a .zip or .cavecad) dropped anywhere on the window. A panel that takes drops of its own (Scans)
 * keeps them: it marks the drop handled first. Returns the function that stops listening.
 */
export function listenForDroppedSyncFiles(tell: (r: SyncResult) => void): () => void {
  const hasFiles = (e: DragEvent) => [...(e.dataTransfer?.items ?? [])].some((i) => i.kind === 'file');
  const over = (e: DragEvent) => {
    if (!e.defaultPrevented && hasFiles(e)) e.preventDefault(); // a file dropped elsewhere never replaces the app's page
  };
  const drop = (e: DragEvent) => {
    if (e.defaultPrevented) return;
    const files = [...(e.dataTransfer?.files ?? [])];
    if (!files.length) return;
    e.preventDefault();
    const f = files.find((x) => /\.(zip|cavecad)$/i.test(x.name));
    if (!f) return;
    void f
      .arrayBuffer()
      .then((b) => syncFromBytes(f.name, new Uint8Array(b)))
      .then(
        (r) => r && tell(r),
        (err) => tell({ ok: false, message: `${f.name} could not be synced: ${msg(err)}` }),
      );
  };
  window.addEventListener('dragover', over);
  window.addEventListener('drop', drop);
  return () => {
    window.removeEventListener('dragover', over);
    window.removeEventListener('drop', drop);
  };
}

// Dev-only handle for checks in the browser console.
if (import.meta.env.DEV) (window as unknown as { __handoff: unknown }).__handoff = { buildSyncFile, syncFromBytes };
