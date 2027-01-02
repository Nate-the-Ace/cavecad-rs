// The desktop app (Tauri) wraps this same web app in a native window and adds what a browser is not
// allowed to do: the folder dialog gives the real path of the scans folder, pages are read straight
// from it, and Reveal opens Finder or Explorer on the real file. In a browser none of this exists
// and `isDesktop()` is false; every caller keeps its browser way of doing things.

import type { VoidDoor } from './void-native';

type Invoke = (cmd: string, args?: Record<string, unknown> | Uint8Array, options?: { headers: Record<string, string> }) => Promise<unknown>;

const invoke = (): Invoke | undefined => (window as unknown as { __TAURI_INTERNALS__?: { invoke: Invoke } }).__TAURI_INTERNALS__?.invoke;

/** True inside the desktop app. */
export const isDesktop = (): boolean => invoke() !== undefined;

async function call<T>(cmd: string, args?: Record<string, unknown>): Promise<T> {
  const f = invoke();
  if (!f) throw new Error('not in the desktop app');
  return (await f(cmd, args)) as T;
}

/** A command that takes a file's bytes as they are (not as JSON), with names in headers. */
async function send<T>(cmd: string, bytes: Uint8Array, headers: Record<string, string>): Promise<T> {
  const f = invoke();
  if (!f) throw new Error('not in the desktop app');
  const escaped = Object.fromEntries(Object.entries(headers).map(([k, v]) => [k, encodeURIComponent(v)]));
  return (await f(cmd, bytes, { headers: escaped })) as T;
}

/** The installed desktop app's own version ("0.2.22"), or `null` in a browser, which has only its build. */
export const appVersion = (): Promise<string | null> => (isDesktop() ? call<string>('plugin:app|version').catch(() => null) : Promise.resolve(null));

/** What the footer calls the app: its name, with the version where it has one. Never the engine's own number. */
export const appLabel = (version: string | null): string => (version ? `CaveCAD ${version}` : 'CaveCAD');

/**
 * The desktop app asks the page to save before its window closes or the app quits (`save_before_closing` in the app's
 * lib.rs calls `window.__cavecadBeforeClose`): `save` runs, and the app is told it may go whether or not the save
 * worked (it goes by itself after a few seconds if the page never answers). Nothing in a browser.
 */
export function saveBeforeClose(save: () => Promise<unknown>): void {
  if (!isDesktop()) return;
  (window as unknown as { __cavecadBeforeClose?: () => void }).__cavecadBeforeClose = () => {
    void save()
      .catch(() => {})
      .finally(() => void call('close_now').catch(() => {}));
  };
}

/** The person's Documents folder, or `null`. */
export const documentsFolderNative = (): Promise<string | null> => call('documents_folder');

/** Asks where a new cave's folder goes, starting at `start` (Documents when it is gone). The real path, or `null` if cancelled. */
export const pickCavePlaceNative = (start: string | null): Promise<string | null> => call('pick_cave_place', { start });

/** What the cave's folder would be under `parent`, and what is there already. */
export const lookCavePlaceNative = (parent: string, name: string): Promise<{ folder: string; place: { kind: 'empty' | 'notACave' } | { kind: 'hasCave'; file: string } }> => call('look_cave_place', { parent, name });

/** Makes (or completes) the cave's folder with its standard subfolders. Its path. */
export const makeCaveFolderNative = (parent: string, name: string): Promise<string> => call('make_cave_folder', { parent, name });

/** `<Documents>/CaveCAD`, the Caves folder proposed the first time, or `null`. */
export const defaultCavesFolderNative = (): Promise<string | null> => call('default_caves_folder');

/** Makes a folder (and its missing parents). Its path. */
export const makeFolderNative = (path: string): Promise<string> => call('make_folder', { path });

/** Asks for the Caves folder, starting at `start` (Documents when it is gone). The real path, or `null` if cancelled. */
export const pickCavesFolderNative = (start: string | null): Promise<string | null> => call('pick_caves_folder', { start });

/** A cave folder found directly inside the Caves folder. */
export type FoundCave = { folder: string; file: string; name: string };

/** The cave folders directly inside `root`. */
export const listCavesNative = (root: string): Promise<FoundCave[]> => call('list_caves', { root });

/** Moves every cave folder in `from` into `to`: each moved `[old, new]`, each left `[folder, why]`. */
export const moveCavesNative = (from: string, to: string): Promise<{ moved: [string, string][]; left: [string, string][] }> => call('move_caves', { from, to });

/** True when a folder is still where it was. */
export const folderExistsNative = (folder: string): Promise<boolean> => call('folder_exists', { folder });

/** Writes the cave file into its folder, backing up the last copy first. `stamp` is local time as `yyyy-mm-dd hhmm`. */
export const writeCaveNative = (folder: string, file: string, bytes: Uint8Array, stamp: string): Promise<void> => send('write_cave', bytes, { 'x-folder': folder, 'x-file': file, 'x-stamp': stamp });

/** The cave file's bytes from its folder. */
export const readCaveNative = (folder: string, file: string): Promise<ArrayBuffer> => call('read_cave', { folder, file });

/** Writes an export into the cave folder's `exports/`. Where it went. */
export const writeExportNative = (folder: string, file: string, bytes: Uint8Array): Promise<string> => send('write_export', bytes, { 'x-folder': folder, 'x-file': file });

/** Saves a sync file where the person chooses with the system's Save dialog. Where it went, or `null` if cancelled. */
export async function saveAsNative(name: string, bytes: Uint8Array): Promise<string | null> {
  if (!(await call<boolean>('pick_save_target', { name }))) return null;
  return send<string>('write_saved', bytes, {});
}

/** Asks for a sync file with the system's open dialog. Its real path (the app remembers it), or `null` if cancelled. */
export const pickSyncFileNative = (): Promise<string | null> => call('pick_sync_file');

/** The bytes of the sync file just picked. */
export const readSyncFileNative = (): Promise<ArrayBuffer> => call('read_sync_file');

/**
 * Offers once to delete the sync file just picked ("Delete the sync file?" Delete / Keep). Never offered for a zip with no
 * handoff.json, nor for one of `protected` (the shelf caves' home files and folders) or a file inside any cave folder.
 * True when it was deleted.
 */
export const offerDeleteSyncFileNative = (protectedPaths: string[]): Promise<boolean> => call('offer_delete_sync_file', { protected: protectedPaths });

/** Writes a file of the cave's package into its folder's `scans/`, `images/`, `lidar/` or `audio/` (`sub`), never replacing anything. Its path from that subfolder. */
export const writePackageNative = (folder: string, sub: string, rel: string, bytes: Uint8Array): Promise<string> => send('write_package', bytes, { 'x-folder': folder, 'x-sub': sub, 'x-rel': rel });

/** Asks which folder, with the system's own dialog. The real path, or `null` if cancelled. */
export const pickFolderNative = (): Promise<string | null> => call<string | null>('pick_folder');

/** The pictures and PDFs under a folder. */
export const listScansNative = (root: string): Promise<{ path: string; size: number }[]> => call('list_scans', { root });

/** One page's bytes, read from the folder. */
export const readScanNative = (root: string, rel: string): Promise<ArrayBuffer> => call('read_scan', { root, rel });

/**
 * Writes a page into a scans folder at `rel`, never replacing anything: the same bytes already there are left, a
 * different file at that name sends the page to `name (2).ext`, `(3)`, …. The path from the folder it is at.
 */
export const writeScanNative = (root: string, rel: string, bytes: Uint8Array): Promise<string> => send('write_scan', bytes, { 'x-root': root, 'x-rel': rel });

/** Writes a photo into a cave's `images/` folder (never replacing a different file). Gives back its name there. */
export const writePhotoNative = (root: string, rel: string, bytes: Uint8Array): Promise<string> => send('write_photo', bytes, { 'x-root': root, 'x-rel': rel });

/** A photo's bytes, straight from a cave's `images/` folder. */
export const readPhotoNative = (root: string, rel: string): Promise<ArrayBuffer> => call('read_photo', { root, rel });

/** True in the phone apps, where clips record at 720p and stop at 30 s by themselves. */
export const clipRecorderAvailable = async (): Promise<boolean> => isDesktop() && (await call<boolean>('clip_recorder_available').catch(() => false));

/** Records a clip with the phone's camera: its temporary file (null: cancelled), length, the direction samples and, on
 * a phone that senses depth, its depth file. `labels`: the stations the CURRENT, FORWARD and REAR cards stand on ('' when
 * unknown), for the depth recorder's card outlines and hints. */
export const recordClipNative = (labels: { current: string; forward: string; rear: string }): Promise<{ path: string | null; seconds: number | null; samples: [number, number | null, number | null][]; ended: number | null; hfov: number | null; depth_path: string | null }> => call('record_clip', labels);

/** A recorded clip's bytes (the temporary file is removed after). */
export const takeClipNative = (path: string): Promise<ArrayBuffer> => call('take_clip', { path });

/** True where the device can scan paper pages with its camera (the iPhone and iPad apps). */
export const pageScannerAvailable = async (): Promise<boolean> => isDesktop() && (await call<boolean>('page_scanner_available').catch(() => false));

/** Opens the page scanner: the files it wrote, in order (none: cancelled), and how many pages could not be written. */
export const scanPagesNative = (): Promise<{ pages: string[]; missed: number }> => call('scan_pages');

/** A scanned page's bytes. Its file stays until `dropPageNative`. */
export const readPageNative = (name: string): Promise<ArrayBuffer> => call('read_page', { name });

/** Deletes a scanned page's file: the cave has the page now, or it was deleted. */
export const dropPageNative = (name: string): Promise<void> => call('drop_page', { name });

/** Writes a voice note's recording into a cave's `audio/` folder (never replacing a different file). Gives back its name there. */
export const writeAudioNative = (root: string, rel: string, bytes: Uint8Array): Promise<string> => send('write_audio', bytes, { 'x-root': root, 'x-rel': rel });

/** A voice note's recording, straight from a cave's `audio/` folder. */
export const readAudioNative = (root: string, rel: string): Promise<ArrayBuffer> => call('read_audio', { root, rel });

/** Where this Mac is, asked of macOS (which prompts the first time); `null` in a browser. Throws `denied`, `nofix`, or `unsupported` where the web view is to be asked instead. */
export const deviceLocationNative = async (): Promise<{ lat: number; lon: number; accuracy: number } | null> => (isDesktop() ? await call('device_location') : null);

/** Opens the Mac's Location Services settings. */
export const openLocationSettingsNative = (): Promise<void> => call('open_location_settings');

/** True when this device can turn speech into text on the device itself (the iPhone, iPad, Android 13+ and Mac apps where the OS can). False in a browser, on Windows and on Linux. */
export const speechAvailableNative = async (): Promise<boolean> => isDesktop() && (await call<boolean>('speech_available').catch(() => false));

/** The text of a note's sound (16-bit mono samples at `rate` Hz) in `lang` (BCP-47; '' for the device's own), made on
 *  the device; null when nothing was recognised. */
export const speechTranscribeNative = (pcm: Uint8Array, rate: number, lang = ''): Promise<string | null> => send('speech_transcribe', pcm, { 'x-rate': String(rate), 'x-lang': lang });

/** The languages this device turns speech into text in on the device itself (BCP-47, sorted); none in a browser. */
export const speechLanguagesNative = async (): Promise<string[]> => (isDesktop() ? await call<string[]>('speech_languages').catch(() => []) : []);

/** The text so far of the transcript being made. */
export const speechProgressNative = (): Promise<string> => call('speech_progress');

/** Opens an https address in the system browser (the desktop sign-in). */
export const openUrlNative = (url: string): Promise<void> => call('open_url', { url });

/** Moves a page of the cave's scans folder to the system Trash (a phone or tablet deletes it). False: it was not there. */
export const trashScanNative = (root: string, rel: string): Promise<boolean> => call('trash_scan', { root, rel });

/** Opens Finder or Explorer on the real file, selected (an empty `rel` is the folder itself). */
export const revealNative = (root: string, rel: string): Promise<void> => call('reveal', { root, rel });

const TYPES: Record<string, string> = { png: 'image/png', jpg: 'image/jpeg', jpeg: 'image/jpeg', webp: 'image/webp', gif: 'image/gif', bmp: 'image/bmp', svg: 'image/svg+xml', avif: 'image/avif', pdf: 'application/pdf' };

/** The media type of a page from its name. */
export const typeOf = (path: string): string => TYPES[path.slice(path.lastIndexOf('.') + 1).toLowerCase()] ?? 'application/octet-stream';

/** The last part of a path, whichever way it is written. */
export const baseName = (path: string): string => path.replace(/[\\/]+$/, '').split(/[\\/]/).pop() || path;

/**
 * Links that open the desktop app (`cavecad://auth` after sign-in, and old `cavecad://join?...` links, which show the
 * moved page) reach the page here: the ones that started the app before the page was ready, and each one that arrives
 * while it runs. Does nothing in a browser.
 */
export function listenForLinks(onLink: (url: string) => void): void {
  if (!isDesktop()) return;
  (window as unknown as { __cavecadLink?: (u: string) => void }).__cavecadLink = (url) => {
    onLink(url);
    void call<string[]>('take_links').catch(() => undefined); // it has been seen: the waiting copy is not needed
  };
  void call<string[]>('take_links').then((urls) => urls.forEach(onLink)).catch(() => undefined);
}

/** A newer desktop version the server offered: downloaded and verified when `installable`. */
export type FoundUpdate = { version: string; installable: boolean };

/** Asks the CaveCAD server (`base`, signed in with `token`) for a newer version of this app, and downloads and
 * verifies it when this copy can install it. `null`: up to date. */
export const updatePrepareNative = (base: string, token: string, channel: 'stable' | 'dev'): Promise<FoundUpdate | null> =>
  call('update_prepare', { base, token, channel });

/** Installs the update `updatePrepareNative` kept, and restarts into it. */
export const updateInstallNative = (): Promise<void> => call('update_install');


/**
 * SPIKE (2026-12-23): one action on the phone-to-phone Bluetooth link (`tauri-plugin-peer-link`, the app's `peer`
 * command), for the peer link test screen only (`lib/peer-spike/`). Fails off the phones.
 */
export const peerLink = (action: 'startHub' | 'join' | 'stop' | 'send' | 'readRssi' | 'poll', args?: Record<string, unknown>): Promise<unknown> => call('peer', { action, args: args ?? null });

/** The cave void built by the app itself (lib/void-native.ts). `null` in a browser; a phone's or tablet's app answers `unsupported`. */
export const voidDoor = (): VoidDoor | null =>
  isDesktop()
    ? {
        depth: (key, sha, bytes) => send('void_depth', bytes, { 'x-key': key, 'x-sha': sha }),
        begin: (body) => send('void_begin', body, {}),
        next: (run) => call<ArrayBuffer>('void_next', { run }),
      }
    : null;

/** Ends the app's void build, if there is one. */
export const voidStopNative = (): Promise<void> => (isDesktop() ? call<void>('void_stop').catch(() => {}) : Promise.resolve());
