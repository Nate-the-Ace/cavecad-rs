// Opening and saving a cave on the person's own machine. Nothing is uploaded: the file is read and
// written in the browser. A cave is saved in CaveCAD's own file (.cavecad: the whole cave, with the
// scans it uses bundled in); a DXF is an export, and so is a whole project (everything in the
// cave's folder), and so is the survey alone in one of the standard cave data formats (Compass, Walls,
// Survex, Therion, CSV), which Open and Import also read. Where the File System Access API exists (Chromium) the open file is remembered so
// Save writes back to it; elsewhere Open uses a file input and Save downloads a copy.
import { ask } from './ask';
import { decodeSurveyText } from './text-decode';
import { engine } from './engine';
import { cave, changed, markSaved, markUnsaved, option, unsaved } from './cave.svelte';
import { carryOfOpenCave, openCaveLocked, openImage } from './openfile';
import { recoverFile } from './caves'; // (caves.ts imports this file too: both only call each other from functions)
import { FAULT_WHY, fault } from './readonly';
import { noteCopiedOut, releaseCave, setHomeWriter, shelf as shelfState, storeOpenCave } from './shelf.svelte';
import { canMakeFolders, choosePlace, currentHome, exportPlace, folder, look, make, openScans, readHome, revealHome, setHome, writeHome, type Home } from './cavefolder.svelte';
import { EXT, pack, unpack, type SurfaceParts } from './cavefile';
import { isCaveFile } from './cavedb';
import { refreshIdentity } from './identity';
import { unzip } from './unzip';
import { zip, type ZipEntry } from './zip';
import { deliverFile, isIOS, openPicker } from './deliver-file';
import { adoptBundled, clearScans, fileOf, localPaths, scans } from './scans.svelte';


/** The subset of the File System Access API this file uses. */
interface Handle {
  name: string;
  getFile(): Promise<File>;
  createWritable(): Promise<{ write(data: string | Uint8Array): Promise<void>; close(): Promise<void> }>;
}
type Picker = {
  showOpenFilePicker?: (o: unknown) => Promise<Handle[]>;
  showSaveFilePicker?: (o: unknown) => Promise<Handle>;
};
const picker = window as unknown as Picker;
/** The survey data files Open and Import read (Compass, Walls, Survex, Therion, CSV). */
const SURVEY_EXTS = ['.dat', '.srv', '.svx', '.th', '.csv', '.tsv', '.txt', '.mak', '.wpj', '.thconfig'];
/** A project file: one that names the survey files of a cave (Compass .mak, Walls .wpj, Therion thconfig). */
const isProjectFile = (name: string) => /\.(mak|wpj|thconfig)$|(^|[\\/])thconfig(\.[^\\/]*)?$/i.test(name);
const isSurveyFile = (name: string) => SURVEY_EXTS.some((e) => name.toLowerCase().endsWith(e)) || isProjectFile(name);
/** Picked with survey data, never read on their own: Therion sketch pages, drawn onto the map of the survey that pulls them in. */
const SKETCH_EXTS = ['.th2'];
/** Said when only sketch pages were picked: a sketch is drawn onto survey shots, which it does not hold. */
const SKETCH_ONLY =
  'A .th2 file is only the sketch: it has no survey shots to draw onto. Pick it together with the survey data. ' +
  'From TopoDroid, the easiest is the survey\'s ZIP export (shot list, Export, ZIP): one file with the shots and every sketch. ' +
  'Or pick the sketch together with the survey\'s Therion export (a .th file).';
const isSketchFile = (name: string) => SKETCH_EXTS.some((e) => name.toLowerCase().endsWith(e));
/** TopoDroid's archive: the ZIP its survey Export makes, with the shots and every sketch. */
const ARCHIVE_EXTS = ['.zip'];
const isArchiveFile = (name: string) => ARCHIVE_EXTS.some((e) => name.toLowerCase().endsWith(e));
const SURVEY_TYPES = [
  { description: 'Survey data (Compass, Walls, Survex, Therion, CSV, TopoDroid ZIP) and Therion sketches', accept: { 'text/plain': [...SURVEY_EXTS, ...SKETCH_EXTS], 'application/zip': ARCHIVE_EXTS } },
];
const OPEN_TYPES = [{ description: 'A CaveCAD cave, a DXF drawing, a survey data file, a TopoDroid survey ZIP, or a survey imported from an old drawing', accept: { 'application/zip': [EXT, '.zip'], 'application/dxf': ['.dxf'], 'application/json': ['.json'], 'text/plain': SURVEY_EXTS } }];
const SAVE_TYPES = [{ description: 'CaveCAD cave', accept: { 'application/zip': [EXT] } }];
const DXF_SAVE_TYPES = [{ description: 'DXF drawing', accept: { 'application/dxf': ['.dxf'] } }];

let handle: Handle | null = null;

const isAbort = (e: unknown) => e instanceof DOMException && e.name === 'AbortError';
const safeName = (n: string) => n.replace(/[\\/:*?"<>|]+/g, ' ').trim() || 'cave';
const stem = (n: string) => n.replace(/\.(cavecad|dxf|json|zip|dat|srv|svx|th|csv|txt)$/i, '');

/** Picks a file: with the API when there is one, otherwise with a throwaway `<input type=file>`. */
async function chooseFile(): Promise<{ bytes: Uint8Array; name: string; handle: Handle | null } | null> {
  const read = async (f: File) => new Uint8Array(await f.arrayBuffer());
  if (picker.showOpenFilePicker) {
    try {
      const [h] = await picker.showOpenFilePicker({ types: OPEN_TYPES, multiple: false });
      return { bytes: await read(await h.getFile()), name: h.name, handle: h };
    } catch (e) {
      if (isAbort(e)) return null;
      throw e;
    }
  }
  return new Promise((resolve) => {
    const input = document.createElement('input');
    input.type = 'file';
    input.accept = `${EXT},.dxf,.json,${SURVEY_EXTS.join(',')},application/zip,application/dxf,image/vnd.dxf,application/json`;
    input.onchange = async () => {
      const file = input.files?.[0];
      resolve(file ? { bytes: await read(file), name: file.name, handle: null } : null);
    };
    input.oncancel = () => resolve(null);
    openPicker(input);
  });
}

/** Picks one or more survey data files (several when a Therion project is split across files). */
async function chooseSurveyFiles(): Promise<{ bytes: Uint8Array; name: string }[] | null> {
  const read = async (f: File) => ({ bytes: new Uint8Array(await f.arrayBuffer()), name: f.name });
  if (picker.showOpenFilePicker) {
    try {
      const hs = await picker.showOpenFilePicker({ types: SURVEY_TYPES, multiple: true });
      return Promise.all(hs.map(async (h) => read(await h.getFile())));
    } catch (e) {
      if (isAbort(e)) return null;
      throw e;
    }
  }
  return new Promise((resolve) => {
    const input = document.createElement('input');
    input.type = 'file';
    input.multiple = true;
    input.accept = [...SURVEY_EXTS, ...SKETCH_EXTS, ...ARCHIVE_EXTS].join(',');
    input.onchange = async () => resolve(input.files?.length ? await Promise.all([...input.files].map(read)) : null);
    input.oncancel = () => resolve(null);
    openPicker(input);
  });
}

/** Hands the browser a copy to download. */
function download(name: string, data: Uint8Array | string, type: string) {
  const url = URL.createObjectURL(new Blob([data as BlobPart], { type }));
  const a = document.createElement('a');
  a.href = url;
  a.download = name;
  a.click();
  URL.revokeObjectURL(url);
}

/** Writes a file where the person chooses (or downloads it where there is no picker). Returns the name, or `null` if cancelled. */
async function writeNew(name: string, data: Uint8Array | string, type: string, types: unknown): Promise<string | null> {
  const home = currentHome();
  if (home) {
    // a cave with a folder: exports go to its exports/ (the browser's dialog starts there and can go elsewhere)
    const bytes = typeof data === 'string' ? new TextEncoder().encode(data) : data;
    const at = await exportPlace(home, name, bytes);
    if ('wrote' in at) return at.wrote;
    if (picker.showSaveFilePicker) {
      try {
        const h = await picker.showSaveFilePicker({ suggestedName: name, types, startIn: at.startIn });
        const w = await h.createWritable();
        await w.write(data);
        await w.close();
        return h.name;
      } catch (e) {
        if (isAbort(e)) return null;
        throw e;
      }
    }
  }
  try {
    if (picker.showSaveFilePicker) {
      const h = await picker.showSaveFilePicker({ suggestedName: name, types });
      const w = await h.createWritable();
      await w.write(data);
      await w.close();
      return h.name;
    }
  } catch (e) {
    if (isAbort(e)) return null;
    throw e;
  }
  // no save dialog here (Safari, the iPad's WebView): the share sheet on iOS, where a download link does nothing in the app
  if (isIOS()) return (await deliverFile(name, data, type)) ? name : null;
  download(name, data, type);
  return name;
}

/** Asks before a cave on screen with unsaved changes is replaced. True means go ahead. */
export async function confirmDiscard(): Promise<boolean> {
  if (!unsaved()) return true;
  return await ask('This cave has changes you have not saved. Replace it anyway?');
}

/** Warns before the page is closed or reloaded with unsaved changes (the browser words the question). */
export function guardUnload() {
  const onUnload = (e: BeforeUnloadEvent) => {
    if (!unsaved()) return;
    e.preventDefault();
    e.returnValue = ''; // some browsers need this to show their prompt
  };
  window.addEventListener('beforeunload', onUnload);
  return () => window.removeEventListener('beforeunload', onUnload);
}

const MIME: Record<string, string> = { png: 'image/png', jpg: 'image/jpeg', jpeg: 'image/jpeg', gif: 'image/gif', webp: 'image/webp', bmp: 'image/bmp', tif: 'image/tiff', tiff: 'image/tiff', pdf: 'application/pdf' };
const mimeOf = (path: string) => MIME[path.slice(path.lastIndexOf('.') + 1).toLowerCase()] ?? 'application/octet-stream';

function openSurveyJson(text: string): { ok: boolean; message: string; warnings: string[] } {
  const m = engine.openDemo(text);
  return m.startsWith('error') ? { ok: false, message: m.replace(/^error: /, ''), warnings: [] } : { ok: true, message: m, warnings: [] };
}

/**
 * The scan pages that go inside the cave file, as bytes: those the cave keeps matches, outlines or looks for (or an
 * old link) that are open here, and every page a local cave keeps in this browser (the file is how they travel to
 * another browser).
 */
async function usedScans(): Promise<{ path: string; data: Uint8Array }[]> {
  const out: { path: string; data: Uint8Array }[] = [];
  for (const path of new Set([...engine.scanKeptPages(), ...localPaths()])) {
    const f = fileOf(path);
    if (f) out.push({ path, data: new Uint8Array(await f.arrayBuffer()) });
  }
  return out;
}

// The seam the surface module plugs into (it sets these when it loads), so this file never imports it.
let surfaceParts: () => Promise<SurfaceParts | null> = async () => null;
let adoptSurface: (p: SurfaceParts) => Promise<void> = async () => {};
/** Where the surface module says what to pack into a saved file. */
export function setSurfacePartsSource(fn: () => Promise<SurfaceParts | null>): void { surfaceParts = fn; }
/** Where the surface module takes the surface files that came inside an opened file. */
export function setSurfaceAdopter(fn: (p: SurfaceParts) => Promise<void>): void { adoptSurface = fn; }

/** Adopts surface files that came with a cave synced in from another device (as Open does with a file's own). */
export async function adoptSurfaceParts(p: SurfaceParts): Promise<void> {
  await adoptSurface(p);
}

// The seam sync plugs into (handoff-flow.ts sets it when it loads), so this file never imports it: a sync file of a cave
// this shelf keeps, or any sync file, is synced in instead of opened as a second cave.
let routeSync: (name: string, bytes: Uint8Array) => Promise<{ ok: boolean; message: string } | null> = async () => null;
/** Where Open asks first what to do with a zip (null: open it as before). */
export function setSyncRouter(fn: (name: string, bytes: Uint8Array) => Promise<{ ok: boolean; message: string } | null>): void {
  routeSync = fn;
}

/** The bytes of the open cave as a CaveCAD file, with its scans when asked. */
export async function caveBytes(withScans: boolean, withSurface = true): Promise<Uint8Array> {
  refreshIdentity();
  const name = cave.name || stem(cave.fileName);
  if (fault.message) throw new Error(FAULT_WHY); // what a stopped engine holds is not written over a good file
  const locked = openCaveLocked();
  if (locked) throw new Error(locked); // a file only a newer CaveCAD may write
  const carry = carryOfOpenCave();
  const image = engine.fileImage(engine.roomId() || name, name, `cavecad-rs ${engine.version()}`);
  if (image.startsWith('error:')) throw new Error(image.replace(/^error: /, ''));
  return pack({ name, image, carry, scans: withScans ? await usedScans() : [], surface: withSurface ? await surfaceParts() : null });
}

// Every time the shelf keeps the open cave, a cave with a folder is written there as well.
setHomeWriter(async (home) => writeHome(home, await caveBytes(option('saveScans', true), option('saveSurface', true))));

/**
 * Starts a brand new cave with one empty trip, replacing the one on screen (after asking, if it has
 * unsaved changes). Returns what to tell the person, or `null` if they declined.
 */
export async function startCave(name: string, unit: 'ft' | 'm', home: Home | null = null, asked = false): Promise<{ ok: boolean; message: string } | null> {
  if (!asked && !await confirmDiscard()) return null;
  const clean = name.trim() || 'New cave';
  const r = engine.newCave(clean, 'First trip', unit);
  if (r !== 'ok') return { ok: false, message: r.replace(/^error: /, '') };
  handle = null;
  cave.fileName = `${safeName(clean)}${EXT}`;
  cave.trip = '';
  cave.run = '';
  cave.station = '';
  cave.hasCave = true;
  cave.name = clean;
  shelf0();
  setHome(home);
  if (home) cave.fileName = home.file;
  cave.opened += 1; // the canvas re-reads and re-frames
  changed();
  markUnsaved();
  void storeOpenCave(); // a new cave goes on the shelf at once, and is kept as it grows (and written into its folder)
  if (home) void openScans(home); // the Scans panel opens on the cave's own scans/
  return { ok: true, message: home ? `Started ${clean} in ${home.label}` : `Started ${clean}` };
}

/** Asks for a file and opens it. Returns what to tell the person, or `null` if they cancelled. */
export async function openCave(): Promise<{ ok: boolean; message: string } | null> {
  const picked = await chooseFile();
  if (!picked) return null;
  if (!await confirmDiscard()) return null;
  return openPicked(picked, null);
}

/** Opens the cave file in a cave's folder (New cave found one there). The folder becomes the open cave's. */
export async function openFromHome(home: Home, asked = false): Promise<{ ok: boolean; message: string } | null> {
  if (!asked && !await confirmDiscard()) return null;
  let bytes: Uint8Array;
  try {
    bytes = await readHome(home);
  } catch (e) {
    return { ok: false, message: `${home.file} could not be read: ${e instanceof Error ? e.message : String(e)}` };
  }
  return openPicked({ bytes, name: home.file, handle: null }, home);
}

async function openPicked(picked: { bytes: Uint8Array; name: string; handle: Handle | null }, home: Home | null): Promise<{ ok: boolean; message: string }> {
  const lower = picked.name.toLowerCase();
  const text = () => decodeSurveyText(picked.bytes);
  let ok = false;
  let message = '';
  let warnings: string[] = [];
  let native = false;
  let bundled: { path: string; data: Uint8Array }[] = [];
  let bundledSurface: SurfaceParts | null = null;
  const topodroid = picked.bytes[0] === 0x50 && picked.bytes[1] === 0x4b ? topodroidFiles(await unzip(picked.bytes)) : null;
  if (!topodroid && !home && picked.bytes[0] === 0x50 && picked.bytes[1] === 0x4b) {
    // a sync file of a cave already on the shelf is merged into it: a second cave of one cave is never made by accident
    const routed = await routeSync(picked.name, picked.bytes);
    if (routed) return routed;
  }
  if (topodroid) {
    // TopoDroid's survey ZIP: the shots and every sketch
    const r = engine.importTopodroid(picked.name, topodroid);
    ok = r.ok;
    message = r.message;
    warnings = r.warnings;
  } else if ((picked.bytes[0] === 0x50 && picked.bytes[1] === 0x4b) || isCaveFile(picked.bytes)) {
    // a CaveCAD file (SQLite), a zip holding one, or a whole exported project holding one
    let bundle = await unpack(picked.bytes);
    if (!bundle) {
      const inner = (await unzip(picked.bytes))?.find((f) => f.name.toLowerCase().endsWith(EXT));
      if (inner) bundle = await unpack(inner.data);
    }
    if (!bundle) return { ok: false, message: `${picked.name} is not a CaveCAD file.` };
    if ('error' in bundle) {
      // a damaged file: what can still be read from it opens as a new cave (the file itself is left as it is)
      const failed = await recoverFile(picked.bytes, stem(picked.name));
      return failed === null ? { ok: true, message: `Recovered what could be read from ${picked.name}` } : { ok: false, message: `${bundle.error} ${failed}` };
    }
    const problem = openImage(bundle);
    ok = problem === null;
    message = problem ?? `${bundle.manifest.name}`;
    native = true;
    bundled = bundle.scans;
    bundledSurface = bundle.surface;
  } else if (isSurveyFile(lower)) {
    const r = engine.importSurvey(picked.name, text());
    ok = r.ok;
    message = r.message;
    warnings = r.warnings;
  } else if (lower.endsWith('.json')) {
    // A survey written by tools/import_old_dxf.mjs (a one-off importer for old drawings) opens as a demo-style cave.
    const r = openSurveyJson(text());
    ok = r.ok;
    message = r.message;
  } else {
    const r = engine.openDxf(text());
    ok = r.ok;
    message = r.message;
    warnings = r.warnings;
  }
  if (!ok) return { ok: false, message };
  handle = native ? picked.handle : null; // only a CaveCAD file is saved back to where it came from
  cave.fileName = native ? picked.name : `${stem(picked.name)}${EXT}`;
  cave.hasCave = true;
  cave.name = stem(picked.name);
  shelf0();
  setHome(native ? home : null);
  for (const w of warnings) engine.log('warn', 'file', w);
  // the scans that travelled inside the file are there to use, and a local cave keeps them (once it is on the shelf)
  adoptBundled(bundled.map((s) => ({ path: s.path, file: new File([s.data as BlobPart], s.path.slice(s.path.lastIndexOf('/') + 1), { type: mimeOf(s.path) }) })));
  if (bundled.length) {
    scans.folder = scans.folder === 'from the host' || !scans.folder ? 'inside the file' : scans.folder;
    engine.log('info', 'file', `${bundled.length} scan page${bundled.length === 1 ? '' : 's'} came inside the file`);
  }
  cave.opened += 1; // the canvas re-reads and re-frames
  if (bundledSurface) await adoptSurface(bundledSurface);
  changed();
  markSaved();
  void storeOpenCave(home ? `${home.label}/${home.file}` : picked.name); // a file opened is kept on the shelf (the same file again updates its record)
  if (home && native) void openScans(home).then(() => adoptBundled(bundled.map((b) => ({ path: b.path, file: new File([b.data as BlobPart], b.path.slice(b.path.lastIndexOf('/') + 1), { type: mimeOf(b.path) }) }))));
  return { ok: true, message: `Opened ${picked.name}${native ? '' : ': ' + message}` };
}

/** Saves the open cave as a CaveCAD file. `saveAs` always asks where. Returns what to tell the person, or `null` if they cancelled. */
export async function saveCave(saveAs = false): Promise<string | null> {
  if (!cave.hasCave) return 'Nothing to save: no cave is open.';
  const home = currentHome();
  if (home && !saveAs) {
    // the cave's folder is where it is saved: the shelf copy and the file are written together
    if (!(await storeOpenCave())) return shelfState.problem || 'The cave could not be kept.';
    return folder.problem || `Saved ${home.file} in ${home.label}`;
  }
  const bytes = await caveBytes(option('saveScans', true), option('saveSurface', true));
  try {
    if (picker.showSaveFilePicker) {
      if (!handle || saveAs) handle = await picker.showSaveFilePicker({ suggestedName: cave.fileName, types: SAVE_TYPES });
      const w = await handle.createWritable();
      await w.write(bytes);
      await w.close();
      cave.fileName = handle.name;
      markSaved();
      void noteCopiedOut([shelfState.currentId]); // a copy now exists outside the browser
      return `Saved ${handle.name}`;
    }
  } catch (e) {
    if (isAbort(e)) return null;
    throw e;
  }
  download(cave.fileName, bytes, 'application/zip');
  markSaved();
  void noteCopiedOut([shelfState.currentId]);
  return `Downloaded ${cave.fileName}`;
}

/** Exports the drawing as a DXF (for other CAD programs). It is not how a cave is saved. */
export async function exportDxf(): Promise<string | null> {
  const text = engine.saveDxf(cave.adjusted);
  if (!text) return 'Nothing to export: no cave is open.';
  const name = await writeNew(`${stem(cave.fileName)}.dxf`, text, 'application/dxf', DXF_SAVE_TYPES);
  return name ? `Exported ${name}` : null;
}

/**
 * Imports a survey data file (Compass, Walls, Survex, Therion or CSV) as the cave, replacing the one on
 * screen. Several files can be picked at once: a Therion project split across files is read through
 * the one whose `input` lines pull the others in. Returns what to tell the person, or `null` if cancelled.
 */
export async function importSurvey(): Promise<{ ok: boolean; message: string } | null> {
  const picked = await chooseSurveyFiles();
  if (!picked?.length) return null;
  if (!await confirmDiscard()) return null;
  const archive = picked.find((f) => isArchiveFile(f.name));
  if (archive) return importArchive(archive.name, archive.bytes);
  const files = picked.map((f) => ({ name: f.name, text: decodeSurveyText(f.bytes) }));
  // a project file, or a Therion file that pulls the others in, is the one to read; otherwise the first
  const data = files.filter((f) => !isSketchFile(f.name));
  if (!data.length) return { ok: false, message: SKETCH_ONLY };
  const main = data.find((f) => isProjectFile(f.name)) ?? data.find((f) => /^\s*input\s/im.test(f.text)) ?? data[0];
  const others = Object.fromEntries(files.filter((f) => f !== main).map((f) => [f.name, f.text]));
  const r = engine.importSurvey(main.name, main.text, others);
  if (!r.ok) return { ok: false, message: r.message };
  handle = null;
  cave.fileName = `${stem(main.name)}${EXT}`;
  cave.hasCave = true;
  cave.name = stem(main.name);
  shelf0();
  for (const w of r.warnings) engine.log('warn', 'import', w);
  if (data.length > 1 && !isProjectFile(main.name) && !/^\s*input\s/im.test(main.text)) engine.log('warn', 'import', `Only ${main.name} was read: the other files picked with it were not used.`);
  cave.opened += 1; // the canvas re-reads and re-frames
  changed();
  markUnsaved(); // nothing is a CaveCAD file yet
  void storeOpenCave(main.name);
  return { ok: true, message: `Imported ${main.name}: ${r.message}` };
}

/** The files of a TopoDroid survey ZIP CaveCAD reads (the survey, its version, the sketches), or
 * `null` when the zip is not one (it has no survey.sql and manifest). Photos and audio stay out. */
function topodroidFiles(files: { name: string; data: Uint8Array }[] | null): { name: string; data: Uint8Array }[] | null {
  if (!files) return null;
  const base = (n: string) => n.split('/').pop() ?? n;
  if (!files.some((f) => base(f.name) === 'survey.sql') || !files.some((f) => base(f.name) === 'manifest')) return null;
  return files.filter((f) => base(f.name) === 'survey.sql' || base(f.name) === 'manifest' || /\.tdr$/i.test(f.name));
}

/** Opens a TopoDroid archive (a ZIP from TopoDroid's survey Export) as the cave. */
async function importArchive(name: string, bytes: Uint8Array): Promise<{ ok: boolean; message: string }> {
  const files = topodroidFiles(await unzip(bytes));
  if (!files) return { ok: false, message: `${name} is not a TopoDroid survey: CaveCAD reads the ZIP that TopoDroid's survey Export makes (it holds a survey.sql).` };
  const r = engine.importTopodroid(name, files);
  if (!r.ok) return { ok: false, message: r.message };
  handle = null;
  cave.fileName = `${stem(name)}${EXT}`;
  cave.hasCave = true;
  cave.name = stem(name);
  shelf0();
  for (const w of r.warnings) engine.log('warn', 'import', w);
  cave.opened += 1; // the canvas re-reads and re-frames
  changed();
  markUnsaved(); // nothing is a CaveCAD file yet
  void storeOpenCave(name);
  return { ok: true, message: `Imported ${name}: ${r.message}` };
}

/** The text files of a folder that could be survey data, by path inside it (largest file 20 MB). */
async function chooseFolder(): Promise<{ name: string; files: Record<string, string> } | null> {
  const wanted = (n: string) => isSurveyFile(n) || isSketchFile(n);
  const files: Record<string, string> = {};
  type Dir = { name: string; kind: 'directory'; values(): AsyncIterable<Dir | { name: string; kind: 'file'; getFile(): Promise<File> }> };
  const pickDir = (window as unknown as { showDirectoryPicker?: () => Promise<Dir> }).showDirectoryPicker;
  if (pickDir) {
    let root: Dir;
    try {
      root = await pickDir();
    } catch (e) {
      if (isAbort(e)) return null;
      throw e;
    }
    const walk = async (dir: Dir, at: string, depth: number) => {
      if (depth > 8) return;
      for await (const entry of dir.values()) {
        const path = at ? `${at}/${entry.name}` : entry.name;
        if (entry.kind === 'directory') await walk(entry, path, depth + 1);
        else if (wanted(entry.name)) {
          const f = await entry.getFile();
          if (f.size < 20e6) files[path] = decodeSurveyText(new Uint8Array(await f.arrayBuffer()));
        }
      }
    };
    await walk(root, '', 0);
    return { name: root.name, files };
  }
  return new Promise((resolve) => {
    const input = document.createElement('input');
    input.type = 'file';
    (input as HTMLInputElement & { webkitdirectory: boolean }).webkitdirectory = true;
    input.onchange = async () => {
      const list = [...(input.files ?? [])];
      if (!list.length) return resolve(null);
      for (const f of list) {
        const path = (f as File & { webkitRelativePath?: string }).webkitRelativePath || f.name;
        if (wanted(f.name) && f.size < 20e6) files[path.slice(path.indexOf('/') + 1)] = decodeSurveyText(new Uint8Array(await f.arrayBuffer()));
      }
      const first = (list[0] as File & { webkitRelativePath?: string }).webkitRelativePath ?? '';
      resolve({ name: first.split('/')[0] || 'folder', files });
    };
    input.oncancel = () => resolve(null);
    openPicker(input);
  });
}

/**
 * Imports a whole survey folder as the cave: through its project file (Compass .mak, Walls .wpj,
 * Therion thconfig) when it has one, else every survey file in it as one cave.
 */
export async function importSurveyFolder(): Promise<{ ok: boolean; message: string } | null> {
  const picked = await chooseFolder();
  if (!picked) return null;
  if (!Object.keys(picked.files).length) return { ok: false, message: `${picked.name} holds no survey data files.` };
  if (!await confirmDiscard()) return null;
  const r = engine.importFolder(picked.files);
  if (!r.ok) return { ok: false, message: r.message };
  handle = null;
  cave.fileName = `${safeName(picked.name)}${EXT}`;
  cave.hasCave = true;
  cave.name = picked.name;
  shelf0();
  for (const w of r.warnings) engine.log('warn', 'import', w);
  cave.opened += 1;
  changed();
  markUnsaved();
  void storeOpenCave(`folder:${picked.name}`);
  return { ok: true, message: `Imported ${picked.name}: ${r.message}` };
}

/** Exports the survey in one of the standard cave data formats (an id from `engine.surveyFormats()`). */
export async function exportSurvey(format: string): Promise<string | null> {
  if (!cave.hasCave) return 'Nothing to export: no cave is open.';
  const r = engine.exportSurvey(format);
  if (!r.ok) return r.message;
  const label = engine.surveyFormats().find((f) => f.id === format)?.label ?? format;
  const name = await writeNew(`${safeName(stem(cave.fileName))}.${r.extension}`, r.text, 'text/plain', [{ description: label, accept: { 'text/plain': [`.${r.extension}`] } }]);
  // a station name the format cannot hold was written another way: say which
  if (name && r.message) engine.log('warn', 'export', r.message);
  return name ? `Exported ${name} (${label})${r.message ? ` -- ${r.message}` : ''}` : null;
}

/** The folder name a whole-project zip and a sync file use: the cave's file name without its extension, made safe. */
export const projectBase = (): string => safeName(stem(cave.fileName));

/**
 * The Project export's files, all under `<base>/`: the cave file (without scans: they go beside it), its DXF when asked,
 * and every scan page on show at `scans/<path>`. Sync uses them without the DXF.
 */
export async function projectZipEntries(base: string, withDxf: boolean): Promise<ZipEntry[]> {
  const entries: ZipEntry[] = [{ name: `${base}/${base}${EXT}`, data: await caveBytes(false, option('saveSurface', true)) }];
  if (withDxf) entries.push({ name: `${base}/${base}.dxf`, data: new TextEncoder().encode(engine.saveDxf(cave.adjusted)) });
  for (const path of scans.paths) {
    const f = fileOf(path);
    if (f) entries.push({ name: `${base}/scans/${path}`, data: new Uint8Array(await f.arrayBuffer()) });
  }
  return entries;
}

/** Exports the whole project: the cave, its DXF and everything in the scans folder, as one zip. */
export async function exportProject(): Promise<string | null> {
  if (!cave.hasCave) return 'Nothing to export: no cave is open.';
  const base = projectBase();
  const entries = await projectZipEntries(base, true);
  const name = await writeNew(`${base}-project.zip`, zip(entries), 'application/zip', [{ description: 'Project folder (zip)', accept: { 'application/zip': ['.zip'] } }]);
  return name ? `Exported ${name}: the cave, its DXF and ${entries.length - 2} scan page${entries.length === 3 ? '' : 's'}` : null;
}

/** The next demo or file that opens starts with no remembered file to save back to. */
export function forgetFile() {
  handle = null;
  setHome(null);
}

/**
 * Gives the open cave a project folder (asking where it goes), or shows the one it has. Returns what
 * to tell the person, or `null` if they cancelled.
 */
export async function caveFolder(): Promise<string | null> {
  if (!cave.hasCave) return 'No cave is open.';
  const have = currentHome();
  if (have) return (await revealHome(have)) ? null : `This cave's folder is ${have.label}`;
  if (!canMakeFolders()) return 'This browser cannot make folders. Use Home → Project for a folder of the cave, or open CaveCAD in Chrome, Edge or the desktop app.';
  const place = await choosePlace(null);
  if (!place) return null;
  const name = cave.name || stem(cave.fileName);
  const there = await look(place, name);
  if (there.place.kind === 'hasCave') return `${there.label} already holds a cave (${there.place.file}). Choose another place.`;
  if (there.place.kind === 'notACave' && !await ask(`${there.label} already exists. Use it for this cave? Nothing in it will be changed; the missing folders are added.`)) return null;
  const home = await make(place, name);
  setHome(home);
  cave.fileName = home.file;
  if (!(await storeOpenCave())) return shelfState.problem || 'The cave could not be kept.';
  // the Scans panel stays on whatever it shows: those pages travel inside the cave file
  return folder.problem || `Made ${home.label} and saved the cave in it`;
}

/** A different cave is now open: it is not any record of the shelf until it is stored, and the last cave's scan pages go. */
function shelf0() {
  releaseCave(); // another tab may save the cave that was open here
  shelfState.currentId = '';
  shelfState.usedPrevious = '';
  shelfState.notice = '';
  clearScans();
}
