// What the Cave Shelf does: open a kept cave, open a sample, start a new trip on a cave. Each ends
// with the cave on screen and the shelf closed.
import { inHere, keeper, Keeper } from './where';
import { engine, type DamagePlanData } from './engine';
export type { DamagePlanData };
import { cave, changed, filter, markSaved } from './cave.svelte';
import { DAMAGED_SAMPLE, DEMOS } from './demos';
import { confirmDiscard, forgetFile } from './files';
import { checkKept, flush, forgetCave, homeOf, imageOf, keepCopies, keptBytes, recoveredFrom, releaseCave, shelf, storeOpenCave, takePlaceOf } from './shelf.svelte';
import { COPIES } from './storage-guard';
import { closeRepair, countPending, openRepair, repairWhatIsSure } from './repair.svelte';
import { folder, openScans, readHome, reachable, setHome, type Home } from './cavefolder.svelte';
import { EXT, pack, salvage, unpack } from './cavefile';
import { caveFileOf, databaseOf } from './cavedb';
import { damageLikeARealFailure, randomFrom, garbleText } from './practice-damage';
import { CAPTURE } from './capture-build';
import { adoptBundled, clearScans } from './scans.svelte';
import { typeOf } from './desktop';
import { workLayout } from './workspace.svelte';
import { openTripSheet } from './trip-sheet.svelte';
import { noRoomForThisCave, serverAccess } from './room.svelte';
import { downloadCave } from './room-client';
import { syncedHash } from './device-key';
import { closeContextMenu } from './context-menu.svelte';
import { describeEntry } from './history-summary';
import { openImage } from './openfile';
import { learnFoldedOf } from './folded-index';

/** A different cave is now on screen: everything that belonged to the last one is let go. */
function landed(name: string, home: Home | null = null) {
  releaseCave(); // another tab may save the cave that was open here
  clearScans(); // the last cave's scan pages go; this one's come back with it
  forgetFile();
  setHome(home);
  shelf.sample = '';
  closeContextMenu(); // a menu opened on the last cave (or the Caves window) has nothing left to act on
  cave.fileName = home?.file ?? `${name}${EXT}`;
  cave.name = name;
  cave.hasCave = true;
  cave.trip = '';
  cave.run = '';
  cave.station = '';
  cave.selected = '';
  filter.hiddenTrips = [];
  cave.opened += 1; // the views re-read and re-frame
  changed();
  shelf.open = false;
}

/**
 * Puts a cave file's tables on screen as a cave this shelf does not keep yet (synced in from another device), as
 * a recovered cave is landed: through `openImage`, then with no record until the caller keeps it (`storeOpenCave`). A
 * sentence when it could not; the cave on screen is then left as it was.
 */
export function openImageAsNew(file: { image: string; carry: Uint8Array | null }, name: string): string | null {
  const opened = openImage(file);
  if (opened) return opened;
  shelf.currentId = '';
  landed(name);
  return null;
}

/**
 * Puts the open cave away: nothing is on screen, nothing can write it back to the shelf, and its room (the live link
 * to the server) closes, as when the app starts with no cave. What was unsaved is kept on the shelf first, so a delete
 * that then fails loses nothing. The engine is given a blank scratch cave so the closed one is not left in memory;
 * it is never stored (autosave needs a cave on screen) and is not counted as unsaved.
 */
export async function closeOpenCave() {
  await flush();
  releaseCave();
  engine.newCave('Untitled', 'First trip', 'm');
  markSaved();
  forgetFile();
  setHome(null);
  shelf.sample = '';
  shelf.currentId = '';
  clearScans();
  closeContextMenu();
  cave.hasCave = false;
  cave.fileName = '';
  cave.name = '';
  cave.trip = '';
  cave.run = '';
  cave.station = '';
  cave.selected = '';
  filter.hiddenTrips = [];
  cave.opened += 1; // the views re-read; the room closes
  changed();
}

/** Opens a cave kept on the shelf. Returns a sentence when it could not. */
export async function openKept(id: string): Promise<string | null> {
  // only a cave on this person's shelf (shelf-owner.ts): one kept for someone else cannot be opened by its id
  if (!shelf.records.some((x) => x.id === id)) return 'That cave is not on this shelf any more.';
  await flush(); // what is open is kept before it is replaced
  if (!await confirmDiscard()) return null;
  const rec = shelf.records.find((x) => x.id === id);
  const home = rec ? await homeOf(rec) : null;
  let fileProblem: string | null = null; // why the folder's file could not be used, said if the shelf copy cannot be used either
  if (home && (await reachable(home, true))) {
    // the file in the cave's folder is the cave; the shelf copy is only the fallback
    const got = await openFileAt(home);
    if (typeof got !== 'string') {
      shelf.currentId = id;
      landed(rec?.name ?? engine.shelfSummary()?.name ?? 'Cave', home);
      markSaved();
      void storeOpenCave().then(() => learnFoldedOf(id)); // the shelf copy catches up with the file; the caves it holds are indexed
      // the Scans panel shows the folder's scans/, plus any page that is only inside the file
      void openScans(home).then(() => adoptBundled(got));
      return null;
    }
    fileProblem = got;
    engine.log('warn', 'file', `${got} Opened the copy ${keeper()} keeps instead.`);
  } else if (rec?.home) {
    engine.log('warn', 'file', `This cave's folder was not found (${rec.home.label}). Opened the copy ${keeper()} keeps; nothing is written to the folder until it is found again.`);
  }
  const kept = await imageOf(id);
  if (!kept) return fileProblem ?? `The copy of that cave ${keeper()} keeps could not be read.`;
  if ('error' in kept) {
    // none of the kept copies opens: the shelf marks the cave and offers to recover what can still be read
    await checkKept(id);
    return `${kept.error} This cave is damaged: press Repair on it here.`;
  }
  if (kept.earlier) {
    // The newest save cannot be read. Opening the earlier copy alone would leave out whatever was made after it, so
    // the cave is repaired instead: what the damaged save still holds, the earlier copies and the change journal are
    // all read, and the Repair window says what came of it.
    shelf.usedPrevious = '';
    markSaved();
    return recoverKept(id, 'readable');
  }
  const opened = openImage(kept);
  if (typeof opened === 'string') return opened;
  shelf.currentId = id;
  landed(rec?.name ?? engine.shelfSummary()?.name ?? 'Cave');
  if (shelf.notice) void checkKept(id); // opened with damage: its card on the shelf says so, and recovers it
  countPending(); // a recovered cave may still have damaged changes set aside: the Repair window works on them
  if (rec?.home) folder.problem = `This cave's folder was not found (${home?.label ?? rec.home.label}), so changes are kept ${inHere()} only. Find it from the Cave Shelf.`;
  markSaved();
  void learnFoldedOf(id); // the caves this one holds (brought in, here or on another device) are indexed on this device
  return null;
}

/** How much of a damaged cave a recovery keeps (the engine's `recoverImage`). */
export type KeepWhat = 'readable' | 'last-good';

/**
 * Puts a recovered cave on screen and keeps it. From a cave on the shelf (`fromRecord`) it **takes that cave's place**:
 * same name, same spot, and the damaged original becomes a backup kept under it (`takePlaceOf`). From a file alone it is
 * a new cave called "(recovered)". Whatever can be repaired exactly (found whole in another copy, or again by its hash)
 * is put back without asking; the Repair window then says what was done and lists what could not be saved.
 *
 * Keeping every change that still reads (`readable`) loses nothing the cave's room on the server has, so the cave keeps
 * its room. Going back to before the damage (`last-good`) gives changes up: that cave gets a room of its own, or the
 * server would send it the very changes it was rolled back from. `replaces` is the repaired cave being replaced by a
 * `last-good` one (its backup is `fromRecord`). A sentence when it could not, else null.
 */
async function landRecovered(damagedImage: string, keep: KeepWhat, name: string, short: string[], fromRecord = '', replaces = '', fromEarlier = false): Promise<string | null> {
  const r = engine.recoverImage(damagedImage, keep);
  if ('error' in r) return `It could not be recovered (${r.error}).`;
  if (!r.kept) return 'Nothing in it could be recovered.';
  const inPlace = !!fromRecord && shelf.records.some((x) => x.id === (replaces || fromRecord));
  const lost = [
    r.damaged ? `${r.damaged} damaged change${r.damaged === 1 ? ' was' : 's were'} ${keep === 'readable' ? 'set aside for repair' : 'left out'}` : '',
    r.after ? `${r.after} later change${r.after === 1 ? ' was' : 's were'} left out to go back to before the damage` : '',
    short.includes('cave_ops') ? 'the file could not be read as a whole and was pieced together from what its pages still hold, so changes may be missing' : '',
    r.snapshotLost ? 'its oldest changes could not be read' : '',
  ].filter(Boolean);
  const said = `This is a repaired copy of ${name}: ${r.kept} change${r.kept === 1 ? '' : 's'} could be kept${lost.length ? `; ${lost.join(', ')}` : ', and nothing was found missing'}. ${inPlace ? 'The damaged original is kept as a backup on its card in the Cave Shelf.' : 'It is a new cave; the damaged file is untouched.'}`;
  const problem = openImage({ image: r.image, carry: null, note: said });
  if (problem) return `What was recovered could not be opened (${problem}).`;
  const fromRoom = engine.roomId();
  if (fromRoom && keep === 'last-good') {
    const own = 'cave_' + Array.from(crypto.getRandomValues(new Uint8Array(12)), (b) => b.toString(16).padStart(2, '0')).join('');
    engine.setRoomId(own);
  }
  // a cave recovered from a file alone is a new cave beside whatever the file was: its name says so
  const called = inPlace || /\(recovered\)$/.test(name) ? name : `${name} (recovered)`;
  engine.setCaveName(called);
  shelf.currentId = '';
  landed(called);
  changed();
  // where it came from: the damaged cave's other copies, and its room's history, may hold what this one lacks
  recoveredFrom({ id: fromRecord, room: fromRoom, was: { pieced: short.length > 0, kept: r.kept, damaged: r.damaged, missing: r.missing, ...(keep === 'last-good' ? { wentBack: r.after } : {}), ...(fromEarlier ? { fromEarlier: true } : {}) } });
  if (!(await storeOpenCave())) return shelf.problem || `The repaired cave opened but ${keeper()} would not keep it. Save a copy now.`;
  // What can be found exactly for the damaged and missing changes is found and put back now, without asking.
  shelf.notice = ''; // the Repair window says it, with what happens next
  if (keep === 'readable') {
    shelf.open = false;
    openRepair(false); // it says "Repairing…" while the copies and the journal are read
    await repairWhatIsSure();
  }
  if (inPlace) {
    const temp = shelf.currentId;
    if (await takePlaceOf(replaces || fromRecord, temp, replaces ? fromRecord : '')) await storeOpenCave();
    // (when the swap could not be made, the repaired cave stays a cave of its own beside the damaged one: nothing is lost)
  }
  openRepair(false); // says what was done, and what is left
  countPending();
  return null;
}

/**
 * Recovers what can still be read from a damaged cave file and opens it as a new cave. `keep` defaults to everything that
 * still checks out. A sentence when nothing could be recovered, else null.
 */
export async function recoverFile(bytes: Uint8Array, name: string, keep: KeepWhat = 'readable', fromRecord = '', replaces = '', fromEarlier = false): Promise<string | null> {
  let got;
  try {
    got = await salvage(bytes);
  } catch (e) {
    return `It could not be read for recovery (${e instanceof Error ? e.message : String(e)}).`;
  }
  if (!got) return 'There is no cave file in it to recover.';
  if ('error' in got) return `It could not be read for recovery (${got.error}).`;
  return landRecovered(got.image, keep, (fromRecord && name) || got.name || name, got.short, fromRecord, replaces, fromEarlier);
}

/**
 * Where the damage is in a cave kept on the shelf: a plan of what can still be read of it, with the damaged parts marked
 * (the Cave Shelf draws it). The newest kept copy that can be read at all is used. A sentence when no plan can be made.
 */
export async function damagePlanOf(id: string): Promise<DamagePlanData | string> {
  for (const earlier of ['newest', ...COPIES] as const) {
    const bytes = await keptBytes(id, earlier);
    if (!bytes) continue;
    try {
      const got = await salvage(bytes);
      if (!got || 'error' in got) continue;
      const plan = engine.damagePlan(got.image);
      if (plan) return { ...plan, pieced: got.short.length > 0 };
    } catch {
      /* the next copy */
    }
  }
  return 'Nothing of this cave can be read well enough to draw it.';
}

/**
 * Repairs a damaged cave kept on the shelf: the repaired cave takes its place and the damaged original is kept under it
 * as a backup. `last-good` goes back to the cave as it was just before the first damaged or missing change; `readable`
 * keeps every change that still checks out. The newest kept copy is tried first, then the earlier ones. `replaces` is the
 * repaired cave a `last-good` one replaces (then `id` is its backup). A sentence when nothing could be recovered, else null.
 */
export async function recoverKept(id: string, keep: KeepWhat, replaces = ''): Promise<string | null> {
  const rec = shelf.records.find((x) => x.id === id);
  if (!rec) return 'That cave is not on this shelf any more.';
  await flush(); // what is open is kept before it is replaced
  if (!await confirmDiscard()) return null;
  let why = `${Keeper()} keeps no copy of it.`;
  for (const earlier of ['newest', ...COPIES] as const) {
    const bytes = await keptBytes(id, earlier);
    if (!bytes) continue;
    // (an earlier copy, when nothing at all could be read from the newest save: the summary says so)
    const failed = await recoverFile(bytes, rec.name, keep, id, replaces, earlier !== 'newest' && !replaces);
    if (failed === null) return null;
    why = failed;
  }
  return `${rec.name} could not be recovered. ${why}`;
}

/**
 * The other thing to keep, chosen in the Repair window's details: instead of every change that still reads, only the cave
 * as it was just before the first damaged or missing change. The repaired cave on screen is replaced, in its place, by
 * that one; the damaged original stays its backup. A sentence when it could not, else null.
 */
export async function goBackToBeforeTheDamage(): Promise<string | null> {
  const copy = shelf.records.find((r) => r.id === shelf.currentId);
  const from = copy?.recoveredFrom?.id;
  if (!copy || !from || !shelf.records.some((r) => r.id === from)) return 'The damaged original this was repaired from is not kept any more.';
  closeRepair();
  engine.repairClear();
  markSaved(); // nothing of the copy being replaced is asked about
  return recoverKept(from, 'last-good', copy.id);
}

/** Loads the cave file from its folder, and gives back the scan pages inside it. A sentence when it could not. */
async function openFileAt(home: Home): Promise<string | { path: string; file: File }[]> {
  let bundle;
  try {
    bundle = await unpack(await readHome(home));
  } catch (e) {
    return `${home.file} could not be read from ${home.label}: ${e instanceof Error ? e.message : String(e)}.`;
  }
  if (!bundle) return `${home.file} in ${home.label} is not a CaveCAD file.`;
  if ('error' in bundle) return bundle.error;
  const opened = openImage(bundle);
  if (typeof opened === 'string') return opened;
  return bundle.scans.map((sc) => ({ path: sc.path, file: new File([sc.data as BlobPart], sc.path.slice(sc.path.lastIndexOf('/') + 1), { type: typeOf(sc.path) }) }));
}

const sha256 = async (s: string) =>
  Array.from(new Uint8Array(await crypto.subtle.digest('SHA-256', new TextEncoder().encode(s))), (b) => b.toString(16).padStart(2, '0')).join('');

/**
 * Opens one of the member's caves from its room on the server (one this shelf does not keep yet): fetches the
 * room's snapshot and history, puts the cave on screen and keeps it on this shelf, where its room keeps it in step
 * from then on. `waiting` when this device has no key for it yet; otherwise a sentence when it could not, or null.
 */
export async function openFromServer(roomId: string): Promise<'waiting' | string | null> {
  await flush();
  if (!await confirmDiscard()) return null;
  const access = await serverAccess();
  if (!access) return "Can't reach the CaveCAD server. Check you are online and signed in, then try again.";
  let got;
  try {
    got = await downloadCave(access, roomId);
  } catch (e) {
    console.warn('[rooms] download', e);
    return "The cave could not be fetched from the server. Try again in a moment.";
  }
  if (got.status === 'waiting') return 'waiting';
  if (got.status === 'unknown') return 'That cave is not on the server any more.';
  const r = engine.syncLoad(got.snapshot ?? '[]');
  if (r !== 'ok') return r.replace(/^error: /, '');
  for (const ops of got.entries) engine.syncApply(ops);
  if (engine.roomId() !== roomId) engine.setRoomId(roomId); // a room whose first snapshot was never uploaded
  // All of this copy came from the room: its next open must not post it back whole.
  await syncedHash.save(roomId, await sha256(engine.syncSnapshot()));
  shelf.currentId = '';
  landed(engine.shelfSummary()?.name ?? 'Cave');
  if (!(await storeOpenCave())) return shelf.problem || `The cave opened but ${keeper()} would not keep it.`;
  return null;
}

/**
 * Opens a cave another phone just sent over Bluetooth (its file, one this shelf does not keep) and keeps it on this shelf.
 * A sentence when it could not, or null.
 */
export async function openFromPeer(bytes: Uint8Array): Promise<string | null> {
  await flush();
  if (!await confirmDiscard()) return null;
  const bundle = await unpack(bytes).catch(() => null);
  if (!bundle) return 'The cave did not arrive whole. Try again.';
  if ('error' in bundle) return bundle.error;
  const opened = openImage(bundle);
  if (typeof opened === 'string') return opened;
  shelf.currentId = '';
  landed(engine.shelfSummary()?.name ?? 'Cave');
  if (!(await storeOpenCave())) return shelf.problem || `The cave opened but ${keeper()} would not keep it.`;
  return null;
}

/** A cave's history as the server keeps it, each entry with its number and a few words on what it changed. */
export type CaveHistory = {
  entries: { number: number; what: string }[];
  before: number;
  /** The room's snapshot ops and every entry's ops after it: what any version is built from (see `versionOps`). */
  snapshot: string | null;
  ops: string[];
};

/**
 * Reads a cave's history from its room (the newest snapshot, then every entry after it) without opening it. `before` is
 * how many entries the snapshot already holds: the earliest point that can be gone back to. A sentence when it could not.
 */
export async function readHistory(roomId: string): Promise<CaveHistory | string> {
  const access = await serverAccess();
  if (!access) return "Can't reach the CaveCAD server. Check you are online and signed in, then try again.";
  try {
    const got = await downloadCave(access, roomId);
    if (got.status === 'waiting') return 'This device does not have the cave key yet.';
    if (got.status === 'unknown') return 'That cave is not on the server.';
    return { entries: got.entries.map((ops, i) => ({ number: got.numbers[i], what: describeEntry(ops) })), before: got.numbers[0] ? got.numbers[0] - 1 : 0, snapshot: got.snapshot, ops: got.entries };
  } catch (e) {
    console.warn('[rooms] history', e);
    return 'The history could not be fetched from the server. Try again in a moment.';
  }
}

/** The ops of the version that has the room's snapshot and its first `keep` entries (one JSON list). */
export function versionOps(h: CaveHistory, keep: number): string {
  const all: unknown[] = [...(h.snapshot ? (JSON.parse(h.snapshot) as unknown[]) : [])];
  for (const ops of h.ops.slice(0, Math.max(0, keep))) all.push(...(JSON.parse(ops) as unknown[]));
  return JSON.stringify(all);
}

/** What a version of the cave looks like (its length, depth, stations), worked out without opening it. */
export function previewVersion(h: CaveHistory, keep: number) {
  return engine.shelfSummarizeNative(versionOps(h, keep));
}

/**
 * Puts the cave that is open back to an earlier version of itself, ON THE SAME CAVE: the version is the room's snapshot with
 * only its first `keep` entries. The restore is one new edit (the cave's whole history stays, the restore is a step in it,
 * and every device receives it), and one Undo on the Map takes it back. A sentence when it could not, else the number of
 * things it changed.
 */
export function restoreOpenCave(h: CaveHistory, roomId: string, keep: number): string {
  if (engine.roomId() !== roomId) return 'That cave is not the one open: open it first, then restore it.';
  const r = engine.restoreToOps(versionOps(h, keep), versionOps(h, h.ops.length), 'map');
  if (!r.startsWith('ok:')) return r.replace(/^error: /, '');
  changed();
  void storeOpenCave();
  return r === 'ok:0' ? 'The cave already is that version.' : `ok:${r.slice(3)}`;
}

/**
 * Opens the cave of `roomId` (the copy this shelf keeps, else the one on the server), then puts it back to the version of
 * `h` with its first `keep` entries, in place. For the history dialog's one button: it needs no cave open first. A sentence
 * when it could not, else `ok:<changes>`.
 */
export async function openAndRestore(h: CaveHistory, roomId: string, keep: number): Promise<string> {
  if (engine.roomId() !== roomId) {
    const kept = shelf.records.find((r) => r.roomId === roomId);
    const problem = kept ? await openKept(kept.id) : await openFromServer(roomId);
    if (problem === 'waiting') return 'This device does not have the cave key yet.';
    if (problem) return problem;
    if (engine.roomId() !== roomId) return 'The cave could not be opened to restore it.';
  }
  return restoreOpenCave(h, roomId, keep);
}

/**
 * Opens an EARLIER version of a server cave as a separate copy: the room's snapshot with only its first `keep` later
 * entries applied. The copy gets a room id of its own, so nothing it does ever reaches the cave it came from (that
 * cave, and its history, are not touched). A sentence when it could not, else null.
 */
export async function openEarlierCopy(roomId: string, keep: number): Promise<string | null> {
  await flush();
  if (!await confirmDiscard()) return 'Cancelled.';
  const access = await serverAccess();
  if (!access) return "Can't reach the CaveCAD server. Check you are online and signed in, then try again.";
  let got;
  try {
    got = await downloadCave(access, roomId);
  } catch (e) {
    console.warn('[rooms] earlier version', e);
    return 'The cave could not be fetched from the server. Try again in a moment.';
  }
  if (got.status !== 'ok') return 'That cave could not be fetched from the server.';
  const r = engine.syncLoad(got.snapshot ?? '[]');
  if (r !== 'ok') return r.replace(/^error: /, '');
  for (const ops of got.entries.slice(0, Math.max(0, keep))) engine.syncApply(ops);
  // its own room: a copy that kept the old room id would sync its older state over the cave it was taken from
  const own = 'cave_' + Array.from(crypto.getRandomValues(new Uint8Array(12)), (b) => b.toString(16).padStart(2, '0')).join('');
  const set = engine.setRoomId(own);
  if (set !== 'ok') return set.replace(/^error: /, '');
  shelf.currentId = '';
  const name = engine.shelfSummary()?.name ?? 'Cave';
  landed(`${name} (earlier version)`);
  if (!(await storeOpenCave())) return shelf.problem || `The copy opened but ${keeper()} would not keep it.`;
  return null;
}

/** The notes the practice cave carries, each written and saved in turn (the Handbook lists them, to type one again). */
export const PRACTICE_NOTES = ['Tight squeeze here', 'Good air, dry floor', 'Water rising in spring', 'Bolt needs replacing'];

/** The seed a recording or a developer asks for (the Handbook's clips must show the same damage every time), or a fresh one. */
function damageSeed(): number {
  const asked = CAPTURE || import.meta.env.DEV ? (window as unknown as { __damageSeed?: number }).__damageSeed : undefined;
  return typeof asked === 'number' ? asked : Math.floor(Math.random() * 0xffffffff);
}

/** A recording (or a developer) may ask for one note to be garbled instead of random damage: the text of that note. */
function damageNote(): string {
  const asked = CAPTURE || import.meta.env.DEV ? (window as unknown as { __damageNote?: string }).__damageNote : undefined;
  return typeof asked === 'string' ? asked : '';
}

/**
 * The practice cave for Repair. Builds a cave (the sample's survey, with a note written on four stations, saved after
 * each), damages its file the way a real failure would (`damageLikeARealFailure`: at random, differently every time), and
 * puts it on the shelf **without opening it**, where it shows as damaged. The copy kept before (from just before the last
 * note was written) is left whole, as an earlier save usually is: Repair finds there what that copy had, and what was
 * written after it is for the person to decide.
 *
 * An earlier practice cave still damaged on the shelf is replaced. A sentence when it could not, else null.
 */
async function makeDamagedSample(json: string, name: string): Promise<string | null> {
  const r = engine.openDemo(json);
  if (r.startsWith('error')) return r.replace(/^error: /, '');
  // the cave that was open is gone from the engine: nothing built here may be saved into its record
  releaseCave();
  shelf.currentId = '';
  shelf.sample = '';
  markSaved();
  try {
    const rows = engine.stationRows(false);
    if (rows.length < 12) return 'The sample has too few stations to practise on.';
    const at = [rows[4], rows[Math.floor(rows.length / 2)], rows[rows.length - 3], rows[rows.length - 8]];
    const id = crypto.randomUUID();
    const saved = async (): Promise<Uint8Array> => {
      const image = engine.fileImage(id, name, `cavecad-rs ${engine.version()}`);
      if (image.startsWith('error:')) throw new Error(image.replace(/^error: /, ''));
      return databaseOf(await pack({ name, image })).slice();
    };
    let earlier: Uint8Array | null = null;
    for (let i = 0; i < at.length; i++) {
      const set = engine.setStationTeamNote(at[i].id, PRACTICE_NOTES[i]);
      if (set !== 'ok') return set.replace(/^error: /, '');
      if (i === 2) earlier = await saved(); // the copy kept before: it has the first three notes
    }
    const whole = await saved();
    const summary = engine.shelfSummary();
    if (!earlier) return 'The practice cave could not be made.';
    for (const old of shelf.records.filter((x) => x.name === name && x.damage && !x.backupOf)) await forgetCave(old.id);
    // Damage that happens to land where it changes nothing (unused space on a page) teaches nothing: try again with the
    // next draw until the file check finds the cave damaged.
    const random = randomFrom(damageSeed());
    let kept = '';
    const note = damageNote();
    for (let attempt = 0; attempt < 12; attempt++) {
      const hurt = whole.slice();
      const did = note ? (garbleText(hurt, note, random) ? 'a burst of garbage inside one note' : 'nothing') : damageLikeARealFailure(hurt, random);
      if (kept) await forgetCave(kept);
      kept = await keepCopies(name, summary, [caveFileOf(earlier), caveFileOf(hurt)]);
      if (await checkKept(kept)) {
        engine.log('info', 'file', `Damaged Cave Test: ${did}, in the part of the file written last.`);
        break;
      }
    }
    shelf.select = kept;
    return null;
  } catch (e) {
    return `The practice cave could not be made (${e instanceof Error ? e.message : String(e)}).`;
  } finally {
    // the cave it was built in is not the practice cave (that one is on the shelf, damaged): nothing stays on screen
    markSaved();
    await closeOpenCave();
    shelf.open = true;
  }
}

/** Opens one of the sample caves. Nothing is kept until it is changed: the first change makes it the person's own copy on the shelf. */
export async function openSample(id: string): Promise<string | null> {
  await flush();
  if (!await confirmDiscard()) return null;
  const d = DEMOS.find((x) => x.id === id);
  if (!d) return 'No such sample.';
  if (d.id === DAMAGED_SAMPLE) return makeDamagedSample(d.json, d.title);
  const r = engine.openDemo(d.json);
  if (r.startsWith('error')) return r.replace(/^error: /, '');
  shelf.currentId = '';
  landed(d.title.replace(/ \(.*\)$/, ''));
  shelf.sample = id;
  noRoomForThisCave(); // a sample never gets a room
  markSaved();
  return null;
}

/**
 * Starts a new trip on a sample cave: the sample becomes a working copy on the shelf (it has to be
 * kept to grow), and the new trip picks up at `station`. Returns a sentence when it could not.
 */
export async function newTripOnSample(id: string, station: string): Promise<string | null> {
  const problem = await openSample(id);
  if (problem) return problem;
  // always a new copy: an earlier copy of this sample is the person's own work and is never written over
  if (!(await storeOpenCave())) return shelf.problem || 'The sample could not be kept.';
  return startTrip(station);
}

/** Starts a trip on the cave now open (tied in at `station`), with the scans and notebook laid out. */
/** Starts a new trip on the open cave picking up at `station` (the right-click menu on a station). A sentence when it could not. */
export function startTripAt(station: string): string | null {
  return startTrip(station);
}

function startTrip(station: string): string | null {
  const trips = engine.notebookTrips();
  const made = engine.notebookNewTrip(`Trip ${trips.length + 1}`);
  if (made.startsWith('error')) return made.replace(/^error: /, '');
  // the trip starts where it was picked up, kept on the trip so a phone it is synced to starts there too
  const at = station ? engine.stationRows(cave.adjusted).find((r) => r.station === station)?.id : undefined;
  if (at) engine.tripSetStart(made, at);
  cave.tripFrom = station; // before the trip is shown, so the Notebook finds it
  cave.trip = made;
  changed();
  workLayout(); // the scans and the notebook side by side, ready to type
  openTripSheet(made); // its name, date, team and station prefix, before the first shot
  void storeOpenCave();
  return null;
}

/**
 * Opens a cave and starts a new trip on it, tied in at `station` when one was picked (the Notebook
 * starts that trip's first shot there). Returns a sentence when it could not.
 */
export async function newTripOn(id: string, station: string): Promise<string | null> {
  const problem = await openKept(id);
  if (problem) return problem;
  return startTrip(station);
}

/** Opens a cave and goes straight to one trip's page. */
export async function openAtTrip(id: string, tripIndex: number): Promise<string | null> {
  const problem = await openKept(id);
  if (problem) return problem;
  const t = engine.notebookTrips()[tripIndex];
  if (t) cave.trip = t.id;
  workLayout();
  return null;
}
