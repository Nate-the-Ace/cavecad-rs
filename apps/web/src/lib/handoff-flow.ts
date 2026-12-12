// Syncing a cave between devices with one file (spec 2026-12-11, Part B): writing the open cave as a sync file, and
// bringing one in. The rules are in handoff.ts (browser-free, checked by tests/handoff.check.ts); this file does the work:
// the zip, the shelf, the merge, the page store and the cave's folder.
import { cave } from './cave.svelte';
import { me } from './me.svelte';
import { phone } from './phone.svelte';
import { engine } from './engine';
import { flush, shelf, storeOpenCave } from './shelf.svelte';
import { projectBase, projectZipEntries } from './files';
import { zip } from './zip';
import { deliverFile, downloadFile, isIOS } from './deliver-file';
import { isDesktop, readAudioNative, readPhotoNative, saveAsNative } from './desktop';
import { currentHome, homeAudioPath, homeImagesPath } from './cavefolder.svelte';
import { idbPages } from './local-pages-idb';
import type { PageMeta } from './local-pages';
import { HANDOFF_FILE, buildHandoff, deviceKind, deviceLabel, fileWords, handoffName, joinAnd, packagePathOf, personOf, sha256Hex, type HandoffFile } from './handoff';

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
 * The open cave as a sync file for another device: one zip of the cave file, every package file this device holds for it
 * (scans on show and every file the page store keeps with it), and `handoff.json`. The whole package, every time. A cave
 * never written to a file has no `cave_id` yet: it is kept on the shelf first, which writes one. A sentence when no sync
 * file could be made.
 */
export async function buildSyncFile(): Promise<{ name: string; bytes: Uint8Array; files: HandoffFile[] } | string> {
  if (!cave.hasCave) return 'No cave is open.';
  await flush();
  if (!shelf.currentId && !(await storeOpenCave())) return shelf.problem || 'The cave could not be kept on this device, so no sync file was made.';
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
  const files: HandoffFile[] = [];
  for (const e of entries.slice(1)) files.push({ path: e.name.slice(base.length + 1), size: e.data.length, sha256: await sha256Hex(e.data) });
  const from = syncDeviceName();
  const caveName = cave.name || base;
  entries.push({ name: `${base}/${HANDOFF_FILE}`, data: new TextEncoder().encode(buildHandoff({ caveId, caveName, fromDevice: from, files })) });
  return { name: handoffName(caveName, from), bytes: zip(entries), files };
}

/** Hands the sync file over: the share sheet on a phone or iPad, the Save dialog in the desktop app, else the browser's own. Null when cancelled. */
async function deliverSyncFile(name: string, data: Uint8Array): Promise<'Shared' | 'Saved' | 'Downloaded' | null> {
  const type = 'application/zip';
  if (phone.on || isIOS()) {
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

// Dev-only handle for checks in the browser console.
if (import.meta.env.DEV) (window as unknown as { __handoff: unknown }).__handoff = { buildSyncFile };
