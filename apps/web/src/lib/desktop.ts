// The desktop app (Tauri) wraps this same web app in a native window and adds what a browser is not
// allowed to do: the folder dialog gives the real path of the scans folder, pages are read straight
// from it, and Reveal opens Finder or Explorer on the real file. In a browser none of this exists
// and `isDesktop()` is false; every caller keeps its browser way of doing things.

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
/** Writes a voice note's recording into a cave's `audio/` folder (never replacing a different file). Gives back its name there. */
export const writeAudioNative = (root: string, rel: string, bytes: Uint8Array): Promise<string> => send('write_audio', bytes, { 'x-root': root, 'x-rel': rel });

/** A voice note's recording, straight from a cave's `audio/` folder. */
export const readAudioNative = (root: string, rel: string): Promise<ArrayBuffer> => call('read_audio', { root, rel });

/** True when this device can turn speech into text on the device itself (the iPhone, iPad, Android 13+ and Mac apps where the OS can). False in a browser, on Windows and on Linux. */
export const speechAvailableNative = async (): Promise<boolean> => isDesktop() && (await call<boolean>('speech_available').catch(() => false));

/** The text of a note's sound (16-bit mono samples at `rate` Hz), made on the device; null when nothing was recognised. */
export const speechTranscribeNative = (pcm: Uint8Array, rate: number): Promise<string | null> => send('speech_transcribe', pcm, { 'x-rate': String(rate) });

/** The text so far of the transcript being made. */
export const speechProgressNative = (): Promise<string> => call('speech_progress');

/** Opens Finder or Explorer on the real file, selected (an empty `rel` is the folder itself). */
/** Opens an https address in the system browser (the desktop sign-in). */
export const openUrlNative = (url: string): Promise<void> => call('open_url', { url });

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

// ---- CaveCAD Capture on the same iPhone or iPad (src-tauri/src/capture.rs, tauri-plugin-capture-link) ----

/** True only in CaveCAD on iPhone and iPad, where Capture can be linked. */
export const captureLinkAvailable = async (): Promise<boolean> => isDesktop() && (await call<boolean>('capture_link_available').catch(() => false));

/** Writes one cave's shared stations JSON into the keychain group shared with Capture. The bytes written, or null when unchanged. */
export const captureShareStations = (caveId: string, json: string): Promise<number | null> => call('capture_share_stations', { caveId, json });

/** Deletes one cave's shared stations (the cave left this device). */
export const captureForgetStations = (caveId: string): Promise<void> => call('capture_forget_stations', { caveId });

/** Where the link to Capture's shots folder stands. */
export type CaptureLinkState = { linked: boolean; stale: boolean; problem: string };

/** Resolves the remembered Capture folder (cheap: call on every focus). */
export const captureLinkState = (): Promise<CaptureLinkState> => call('capture_link_state');

/** Shows the Files picker to link Capture's folder. */
export const captureLink = (): Promise<CaptureLinkState> => call('capture_link');

/** One shot file of the open cave, placed as Capture places it. */
export type ShotRow = {
  file: string;
  shotId: string;
  label: string;
  capturedAtMs: number;
  modifiedMs: number;
  status: 'placed' | 'waiting' | 'gone' | 'unreadable';
  source: string;
  /** The station the room follows in the view; null when drawn at `anchor` only. */
  stationId: string | null;
  anchor: [number, number, number] | null;
  /** [yaw rad, shift x, y, z]: survey-axis capture points to survey. */
  rigid: [number, number, number, number] | null;
  vertices: number;
};

/** The open cave's shots in Capture's folder. `stations` are the shared stations (`engine.captureStations`). */
export const captureShots = (caveId: string, stations: { id: string; label: string; x: number; y: number; z: number }[]): Promise<ShotRow[]> =>
  call('capture_shots', { caveId, stations });

/** One placed shot's points, thinned on `cellM`, relative to its anchor (x y z per point). */
export const captureShotPoints = async (caveId: string, file: string, rigid: number[], anchor: number[], cellM: number): Promise<Float32Array> =>
  new Float32Array(await call<ArrayBuffer>('capture_shot_points', { caveId, file, rigid, anchor, cellM }));

/** A placed shot as its row has it, passed back for slicing. */
export type PlacedShot = { file: string; rigid: number[]; anchor: number[] };

/** A LiDAR slice: 2-D polylines in metres (a closed one repeats its first point). */
export type SliceLines = [number, number][][];

/** One placed shot's plan walls: cut level at `heightM` above its anchor, `[east, north]` metres from the anchor. */
export const captureShotPlanWalls = (caveId: string, shot: PlacedShot, heightM: number): Promise<SliceLines> => call('capture_plan_walls', { caveId, shot, heightM });

/** One placed shot's profile walls: cut upright along `along` ([east, north]) through its anchor, `[s, up]` metres from the anchor. */
export const captureShotProfileWalls = (caveId: string, shot: PlacedShot, along: [number, number]): Promise<SliceLines> => call('capture_profile_walls', { caveId, shot, along });

/** The LiDAR cross section at the station at `at`, in the plane of `right` and `up`: `[across, up]` metres from it, from every shot within 3 m. */
export const captureSection = (caveId: string, shots: PlacedShot[], at: number[], right: number[], up: number[]): Promise<{ lines: SliceLines; shots: number }> =>
  call('capture_section', { caveId, shots, at, right, up });
