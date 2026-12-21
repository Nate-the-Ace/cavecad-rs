// The open cave's station photos in this browser: the list from the engine, each picture found where the cave keeps it
// (this browser's page store for a local cave, the cave's own `images/` folder in the desktop app, the CaveCAD server
// for a member's cave) and checked against the size and SHA-256 the cave recorded, and adding photos: the entry is one
// undoable edit in the panel that took it, the picture is kept beside the cave's scan pages. A picture that is missing
// or changed is a status (the panel and the Map name the file), never damage. The rules are in photo-files.ts.
import { untrack } from 'svelte';
import { engine, type DepthInfo, type PhotoInfo, type Scope } from './engine';
import { depthPathOf, type ClipPlace } from './depth-view';
import { cave, changed } from './cave.svelte';
import { shelf } from './shelf.svelte';
import { idbPages } from './local-pages-idb';
import { cannotAdd, fetchPage, onServer, pages, refreshPages } from './cave-pages.svelte';
import { flushHeld, forgetHeld, heldFile, keepFile } from './keep-file.svelte';
import { isDesktop, readPhotoNative, writePhotoNative } from './desktop';
import { currentHome, homeImagesPath } from './cavefolder.svelte';
import { alignToClip, makeTrack, parseTrack, trackPathOf, type ClipTrack, type TimedSample } from './clip-track';
import { clipProblem, isClip, photoExt, photoFileName, photoProblem, pictureKey, sha256Hex, staleCached } from './photo-files';
import { checkPicture, type VerifiedStore } from './verified-files';
import { forgetWarm, warmClips } from './clip-warm';
import { isoLocal } from './media-time';

/** This browser's storage for which picture files were already checked (verified-files.ts), or null when blocked. */
const verifiedStore: VerifiedStore | null = (() => {
  try {
    return localStorage;
  } catch {
    return null;
  }
})();

/** A clip's length in seconds, read by the browser from the file's own header; null when it cannot tell (8 s at most). */
export function videoSeconds(blob: Blob): Promise<number | null> {
  return new Promise((resolve) => {
    const v = document.createElement('video');
    const url = URL.createObjectURL(blob);
    let settled = false;
    const done = (s: number | null) => {
      if (settled) return;
      settled = true;
      clearTimeout(timer);
      URL.revokeObjectURL(url);
      v.removeAttribute('src');
      resolve(s);
    };
    const timer = setTimeout(() => done(null), 8000);
    v.preload = 'metadata';
    v.muted = true;
    v.onloadedmetadata = () => done(Number.isFinite(v.duration) && v.duration > 0 ? v.duration : null);
    v.onerror = () => done(null);
    v.src = url;
  });
}

export type PhotoStatus = 'ok' | 'missing' | 'changed' | 'loading';

/** Each loaded clip's depth file, by photo id, as the engine has it: handed to the cave void's worker (lib/void.svelte.ts). */
export const depthBytes = new Map<string, { bytes: Uint8Array; sha: string }>();

export const photos = $state({
  list: [] as PhotoInfo[],
  /** Object URLs of the pictures found, by photo id. */
  urls: {} as Record<string, string>,
  status: {} as Record<string, PhotoStatus>,
  /** What the last add said, or ''. */
  message: '',
  /** The last add or retake had a picture that could not be kept anywhere (the caller still has it and offers Retry). */
  unkept: false,
  busy: false,
  /** The photo looked at now (the Photos panel's large picture, the full view): the Map draws its direction. */
  selected: '',
  /** Each clip's direction track (null: none, or not this clip's), by photo id. */
  tracks: {} as Record<string, ClipTrack | null>,
  /** The clip playing in the Photos panel and its true heading now: the Map's line sweeps with it. Null: none playing. */
  playing: null as { id: string; heading: number | null; tilt: number | null; t: number } | null,
  /** Each clip's loaded depth (null: none, or another clip's), by photo id. */
  depth: {} as Record<string, DepthInfo | null>,
  /** How each clip with depth is placed (by cards or compass), by photo id. */
  place: {} as Record<string, ClipPlace | null>,
});

/** A picture or clip taken to be placed at a station chosen after (CameraButton's `ask`), not yet in the cave. */
export interface HeldPicture {
  file: File;
  aim: { heading: number | null; tilt: number | null };
  raw: RawTrack | null;
  depth: Uint8Array | null;
  /** The cave it was taken in: the file's `cave_id` ('' while the cave has none yet) and the shelf place ('' for a sample). */
  cave: HeldCave;
}
/** Which cave a held picture belongs to. */
export interface HeldCave {
  caveId: string;
  place: string;
}
/** The open cave, as a held picture is tagged. Reads the shelf's fields, so a derived that calls it follows a switch. */
export function openCave(): HeldCave {
  const place = shelf.currentId || shelf.sample;
  return { caveId: engine.caveId(), place };
}
/** Whether `c` is the open cave: equal `cave_id`s when both have one, else the same shelf place (a cave gets its id on its first save). */
export function isOpenCave(c: HeldCave): boolean {
  const now = openCave();
  return c.caveId && now.caveId ? c.caveId === now.caveId : c.place === now.place;
}
/** The held pictures, by kind of button and cave (`<scope>:<mode>#<n>`): kept here rather than in the button, so a closed
 * panel or a closed or switched cave never loses one. Only the cave it was taken in shows it again ("Choose station")
 * or saves it; in another cave it stays held, unseen. Use `heldFor` / `holdPicture` / `releasePicture`. */
export const heldPictures = $state<Record<string, HeldPicture>>({});
/** The picture held for this kind of button in the open cave, or null. */
export function heldFor(base: string): HeldPicture | null {
  for (const [k, h] of Object.entries(heldPictures)) if (k.startsWith(`${base}#`) && isOpenCave(h.cave)) return h;
  return null;
}
/** Holds a picture for the open cave (one per kind of button per cave). */
export function holdPicture(base: string, h: Omit<HeldPicture, 'cave'>) {
  releasePicture(base);
  heldPictures[`${base}#${Date.now()}-${Math.random().toString(36).slice(2)}`] = { ...h, cave: openCave() };
}
/** Drops the open cave's held picture of this kind (after it is kept). */
export function releasePicture(base: string) {
  for (const [k, h] of Object.entries(heldPictures)) if (k.startsWith(`${base}#`) && isOpenCave(h.cave)) delete heldPictures[k];
}

/** Pictures found this session, by path. */
const found = new Map<string, Blob>();
/** By photo id, the picture (`pictureKey`) its status, URL and track were found for: the cache follows the picture. */
let cachedFor: Record<string, string> = {};

async function findPicture(p: PhotoInfo): Promise<Blob | null> {
  return (await findPictureFrom(p))?.blob ?? null;
}

/** The picture and where its bytes were read (what a remembered check is tied to: verified-files.ts). */
async function findPictureFrom(p: PhotoInfo): Promise<{ blob: Blob; from: string } | null> {
  const mem = found.get(p.path) ?? heldFile(p.path);
  if (mem) return { blob: mem, from: 'session' };
  if (shelf.currentId) {
    try {
      const got = await idbPages.get(shelf.currentId, p.path);
      if (got) return { blob: got.blob, from: `shelf:${shelf.currentId}` };
    } catch {
      /* storage blocked: try the folder */
    }
  }
  const home = currentHome();
  if (isDesktop() && home?.kind === 'path') {
    try {
      const dir = homeImagesPath(home);
      return { blob: new Blob([await readPhotoNative(dir, photoFileName(p.path))]), from: `folder:${dir}` };
    } catch {
      /* not in the folder */
    }
  }
  const page = pages.photos.find((pg) => pg.path === p.path);
  const got = page ? await fetchPage(page) : null;
  return got ? { blob: got, from: 'server' } : null;
}

let seq = 0;

/** Reads the photos again and finds (and checks) the pictures not found yet. */
export async function refreshPhotos(): Promise<void> {
  const mine = ++seq;
  let list: PhotoInfo[] = [];
  try {
    list = engine.photoList();
  } catch {
    list = []; // the engine has not loaded yet
  }
  photos.list = list;
  for (const id of staleCached(list, cachedFor)) {
    const u = photos.urls[id];
    if (u) {
      URL.revokeObjectURL(u);
      forgetWarm(u);
    }
    delete photos.urls[id];
    delete photos.status[id];
    delete photos.tracks[id];
    if (id in photos.depth) engine.depthDrop(id);
    delete photos.depth[id];
    depthBytes.delete(id);
    delete photos.place[id];
    placedAt.delete(id);
    delete cachedFor[id];
  }
  const settled = (id: string) => photos.status[id] === 'ok' || photos.status[id] === 'changed';
  if (onServer() && list.some((p) => !settled(p.id) && !pages.photos.some((pg) => pg.path === p.path))) await refreshPages();
  // First every picture gets its URL as soon as its file is found, so a clip opens and plays at once; then every clip's
  // track and depth, so its overlays are not held behind checksums; then the checksums (a full read of up to 100 MB
  // in the phone's WebView), skipped for a file this device checked within the last days (verified-files.ts). A
  // picture stays 'loading' until its check is done.
  const pending: { p: PhotoInfo; blob: Blob; from: string }[] = [];
  for (const p of list) {
    if (settled(p.id)) continue;
    photos.status[p.id] = 'loading';
    cachedFor[p.id] = pictureKey(p);
    const got = await findPictureFrom(p);
    if (mine !== seq) return;
    if (!got) {
      photos.status[p.id] = 'missing';
      continue;
    }
    found.set(p.path, got.blob);
    photos.urls[p.id] ??= URL.createObjectURL(got.blob);
    pending.push({ p, ...got });
  }
  // the clips' openings are read now, quietly, so a clip opens at once when the person taps it (lib/clip-warm.ts)
  void warmClips(pending.filter(({ p }) => p.seconds !== null && isClip(p.path)).map(({ p }) => photos.urls[p.id]!));
  for (const { p } of pending) {
    if (p.seconds !== null && !(p.id in photos.tracks)) {
      const t = await findPicture({ ...p, path: trackPathOf(p.path) });
      photos.tracks[p.id] = t ? parseTrack(await t.text(), p.sha) : null;
    }
    if (p.seconds !== null && !(p.id in photos.depth)) {
      const d = await findPicture({ ...p, path: depthPathOf(p.path) });
      if (mine !== seq) return;
      const bytes = d ? new Uint8Array(await d.arrayBuffer()) : null;
      const info = bytes ? engine.depthLoad(p.id, bytes, p.sha) : null;
      photos.depth[p.id] = info && typeof info !== 'string' ? info : null;
      if (bytes && photos.depth[p.id]) depthBytes.set(p.id, { bytes, sha: p.sha });
      if (photos.depth[p.id]) {
        placeClip(p);
        photos.list = engine.photoList(); // a card-placed clip is listed at the CURRENT card's station
        changed();
      }
    }
  }
  for (const { p, blob, from } of pending) {
    const status = await checkPicture(verifiedStore, from, p.path, blob, p.size, p.sha, sha256Hex);
    if (mine !== seq) return;
    photos.status[p.id] = status;
  }
  // the placement is derived from the survey as it is now: a survey edit or a chosen station moves it (once per clip
  // and cave version, so redraws cost nothing)
  let moved = false;
  for (const p of photos.list) {
    if (photos.depth[p.id] && placedAt.get(p.id) !== cave.version) moved = placeClip(p) || moved;
  }
  if (moved) photos.list = engine.photoList(); // and listed at the CURRENT card's station once it is known
}

/** The cave version each clip was last placed at, by photo id. */
const placedAt = new Map<string, number>();

/** Places a clip with depth against the survey as it is now, and its direction from the tracked pose when the cards
 *  place it. True when where it is placed changed. */
function placeClip(p: PhotoInfo): boolean {
  placedAt.set(p.id, cave.version);
  const before = photos.place[p.id];
  const place = engine.clipPlace(p.id);
  const same = JSON.stringify(before ?? null) === JSON.stringify(place ?? null);
  if (!same) photos.place[p.id] = place;
  const hadPose = !!before?.by_cards;
  if (place?.by_cards && (!same || !hadPose)) {
    // placed by cards: the direction comes from the tracked pose (true heading); stored as a track whose headings
    // are taken back to magnetic with this photo's declination, so every view adds it again the same way
    const pose = engine.clipPoseTrack(p.id).map(([t, h, tilt]) => [t, h === null ? null : h - (p.declination ?? 0), tilt] as [number, number | null, number | null]);
    photos.tracks[p.id] = makeTrack(p.sha, pose);
  } else if (!place?.by_cards && hadPose) {
    delete photos.tracks[p.id]; // no longer placed by cards: the compass track is read again
    if (photos.status[p.id] === 'ok' || photos.status[p.id] === 'changed') void reloadTrack(p);
  }
  return !same;
}

/** Reads a clip's compass track again (after its card placement stopped standing). */
async function reloadTrack(p: PhotoInfo): Promise<void> {
  const t = await findPicture({ ...p, path: trackPathOf(p.path) });
  photos.tracks[p.id] = t ? parseTrack(await t.text(), p.sha) : null;
}

/** Forgets the pictures of the cave that was open. */
function forget() {
  for (const u of Object.values(photos.urls)) URL.revokeObjectURL(u);
  photos.urls = {};
  photos.status = {};
  photos.list = [];
  photos.message = '';
  photos.selected = '';
  photos.tracks = {};
  photos.playing = null;
  for (const id of Object.keys(photos.depth)) engine.depthDrop(id);
  photos.depth = {};
  depthBytes.clear();
  photos.place = {};
  placedAt.clear();
  found.clear();
  forgetHeld();
  cachedFor = {};
}

/**
 * Follows the open cave: its photos are listed again after every change, and pictures added before a new local cave had
 * its shelf id are kept under it once it has one. Call once, at start-up.
 */
export function startPhotos(): () => void {
  let opened = -1;
  return $effect.root(() => {
    $effect(() => {
      void cave.version;
      const now = cave.opened;
      untrack(() => {
        if (now !== opened) {
          forget();
          opened = now;
        }
        void refreshPhotos();
      });
    });
    $effect(() => {
      const key = shelf.currentId;
      untrack(() => void flushHeld(key).then((m) => m && (photos.message = m)));
    });
  });
}

/**
 * Keeps a picture where the open cave keeps its files. `kept` false when it is kept nowhere at `path`. `renamed`: the
 * cave's images folder already had a different file by that name, so it was written under another one, which the
 * photo's path would never find (it does not count as kept there).
 */
async function keepPicture(path: string, file: Blob, sha: string): Promise<{ kept: boolean; message: string; renamed: boolean }> {
  found.set(path, file);
  let renamed = false;
  // kept on this device first, always; a server cave has it uploaded from there (now, or when the network is back)
  let { kept, message } = await keepFile(path, file, sha, 'photo');
  const home = currentHome();
  if (isDesktop() && home?.kind === 'path') {
    try {
      const name = photoFileName(path);
      const at = await writePhotoNative(homeImagesPath(home), name, new Uint8Array(await file.arrayBuffer()));
      if (at === name) kept = true;
      else {
        renamed = true;
        message = `A different file already had this photo’s name in the images folder, so it was written as ${at}.`;
      }
    } catch {
      message ||= 'The photo could not be written to the cave’s images folder.';
    }
  }
  return { kept, message, renamed };
}

/** What a recorder sampled while a clip recorded: on its own clock, with the moment the clip ended. */
export interface RawTrack {
  samples: TimedSample[];
  endAt: number;
}

/** Keeps a clip's direction track beside it (nothing when too few samples fall inside the clip). */
/** Keeps a clip's depth file beside it (the native recorder's; crates/cave-depth checks it names this clip when loaded). */
async function keepDepth(clipPath: string, bytes: Uint8Array | null | undefined): Promise<void> {
  if (!bytes || !bytes.length) return;
  const blob = new Blob([bytes as Uint8Array<ArrayBuffer>], { type: 'application/octet-stream' });
  await keepPicture(depthPathOf(clipPath), blob, await sha256Hex(blob));
}

async function keepTrack(clipPath: string, clipSha: string, seconds: number, raw: RawTrack | null | undefined): Promise<void> {
  if (!raw) return;
  const track = makeTrack(clipSha, alignToClip(raw.samples, raw.endAt, seconds));
  if (!track) return;
  const blob = new Blob([JSON.stringify(track)], { type: 'application/json' });
  await keepPicture(trackPathOf(clipPath), blob, await sha256Hex(blob));
}

/** Where new photos go: a station id (the Photos panel's picked station), or the label of the station stood at (the
 *  phone), and the trip (the phone: the survey session's trip; '' for the trip that reached the station). */
export interface PhotoTarget {
  station: string;
  label: string;
  trip: string;
  /** Who took it (a caver id: the trip's photographer, crates/cave-team `capture_photographer`), or nothing. */
  by?: string;
}

/**
 * Adds photos to the open cave, each tied to `at`, each one undoable edit in `scope` (the panel it was added in).
 * `aim`: the camera's heading and tilt when the shutter screen opened (the phone's camera button), else nothing measured.
 * Gives back what to tell the person, or ''.
 */
export async function addPhotos(files: File[], at: PhotoTarget, scope: Scope, aim: { heading: number | null; tilt: number | null } = { heading: null, tilt: null }, raw: RawTrack | null = null, depth: Uint8Array | null = null): Promise<{ ids: string[]; message: string }> {
  photos.unkept = false;
  const no = cannotAdd('photos');
  if (no) return { ids: [], message: (photos.message = no) };
  if (!at.station && !at.label.trim()) return { ids: [], message: (photos.message = 'Pick a station first: a photo is kept at a station.') };
  const said: string[] = [];
  const ids: string[] = [];
  photos.busy = true;
  try {
    for (const f of files) {
      const problem = photoProblem(f.name, f.size, f.type);
      if (problem) {
        said.push(problem);
        continue;
      }
      const ext = photoExt(f.name, f.type)!;
      const seconds = isClip(`x.${ext}`) ? await videoSeconds(f) : null;
      const tooLong = isClip(`x.${ext}`) ? clipProblem(f.name, seconds) : '';
      if (tooLong) {
        said.push(tooLong); // over 30 s, or its length could not be read
        continue;
      }
      const sha = await sha256Hex(f);
      // The picture is kept first and the entry added after, with nothing awaited between: a picture kept nowhere adds
      // nothing, so there is never an undo to make (an undo after an await could take back another edit in `scope`,
      // a Bluetooth shot in the notebook).
      // A different file already named like it in the images folder: a fresh id gives it a name of its own.
      let plan = engine.photoNew(ext);
      let kept = await keepPicture(plan.path, f, sha);
      for (let tries = 0; kept.renamed && tries < 3; tries++) {
        plan = engine.photoNew(ext);
        kept = await keepPicture(plan.path, f, sha);
      }
      if (!kept.kept) {
        photos.unkept = true;
        said.push(kept.message || 'The photo could not be kept, so it was not added.');
        continue;
      }
      // the photo and who took it are one undo step (nothing awaited between)
      const r = engine.editGroup(() => {
        const made = engine.photoAdd(
          { id: plan.id, ext, sha, size: f.size, station: at.station, label: at.label, trip: at.trip, caption: '', heading: aim.heading, tilt: aim.tilt, taken_at: isoLocal(new Date(f.lastModified || Date.now())), seconds },
          scope,
        );
        if (typeof made !== 'string' && at.by) engine.photoSetBy([made.id], at.by, scope);
        return made;
      });
      if (typeof r === 'string') {
        said.push(r.replace(/^error: /, '')); // the picture stays kept, unused: never damage
        continue;
      }
      ids.push(r.id);
      if (seconds !== null) await keepTrack(r.path, sha, seconds, raw);
      if (seconds !== null) await keepDepth(r.path, depth);
      if (kept.message) said.push(kept.message);
    }
  } finally {
    photos.busy = false;
    changed();
  }
  photos.message = said.join(' ');
  await refreshPhotos(); // the sheet that opens next shows the new photo at once
  return { ids, message: photos.message };
}

/**
 * Retake: replaces the picture of photo `id` with `file` (same photo, station and caption), one undoable edit in `scope`.
 * The picture it replaces stays in the package, so an undo brings it back. Gives back what to tell the person, or ''.
 */
export async function retakePhoto(id: string, file: File, scope: Scope, aim: { heading: number | null; tilt: number | null }, raw: RawTrack | null = null, depth: Uint8Array | null = null): Promise<string> {
  photos.unkept = false;
  const problem = photoProblem(file.name, file.size, file.type);
  if (problem) return problem;
  const ext = photoExt(file.name, file.type)!;
  const seconds = isClip(`x.${ext}`) ? await videoSeconds(file) : null;
  const tooLong = isClip(`x.${ext}`) ? clipProblem(file.name, seconds) : '';
  if (tooLong) return tooLong;
  const sha = await sha256Hex(file);
  // The new picture is kept first, then the retake is made (no undo after an await: see addPhotos).
  const path = engine.photoRetakePath(id, sha, ext);
  if (path.startsWith('error')) return path.replace(/^error: /, '');
  const kept = await keepPicture(path, file, sha);
  if (!kept.kept) {
    photos.unkept = true;
    return kept.message || 'The new picture could not be kept, so the photo is unchanged.';
  }
  const r = engine.photoRetake(id, { ext, sha, size: file.size, heading: aim.heading, tilt: aim.tilt, taken_at: isoLocal(new Date(file.lastModified || Date.now())), seconds }, scope);
  if (typeof r === 'string') return r.replace(/^error: /, '');
  if (seconds !== null) await keepTrack(r.path, sha, seconds, raw);
  if (seconds !== null) await keepDepth(r.path, depth);
  changed(); // the refresh finds the new picture: the cache follows the picture, not the photo id
  await refreshPhotos();
  return kept.message;
}
