// Bringing one cave into another (spec 2026-12-11, Part B "Bringing one cave into another"): the window's state and the
// steps it runs. Theirs is a "<name> (from <device>)" copy on the shelf (another cave id, made when a phone started its
// own cave); yours is the shelf cave whose name the copy carries. The rules and the words are in bring-in.ts; the
// engine does the merge (engine.bringIn). Undo bring-in is the copy kept just before it (shelf.svelte.ts), never a
// panel's undo. Phones never open the window (they learn the folded index and bring later files in by themselves).
import { inHere, keeper } from './where';
import { changed, unsaved } from './cave.svelte';
import { engine, type BringInPreview, type BringInTie } from './engine';
import { closeOpenCave, openKept } from './caves';
import { reachable, writeHome } from './cavefolder.svelte';
import { beforeBringInBytes, flush, keptBytes, headOfImage, homeOf, imageOf, keepBeforeBringIn, listed, putBackBeforeBringIn, setBringInUndo, shelf, storeOpenCave, trashCave, untrashCave } from './shelf.svelte';
import { broughtInLine, shownName, undoneLine, type CopyOf, checkBringInPrefix, forgetFolded, writeFolded } from './bring-in';
import { deviceStore, learnFoldedOf } from './folded-index';
import { keepCopyFiles } from './handoff-flow';
import { syncDetails } from './handoff';
import { noteSync } from './sync-result.svelte';

/** One side of a bring-in: their copy (`id` is its cave id, `image` its file's tables, `from` the device it came from). */
export interface BringInTheirs {
  id: string;
  name: string;
  image: string;
  from: string;
}

/** The open bring-in window. */
export interface BringInWindow {
  /** The shelf id of their copy. */
  copyId: string;
  theirs: BringInTheirs;
  /** Your cave: its shelf id and name. */
  yours: { id: string; name: string };
  ties: BringInTie[];
  /** The prefix for their clashing station names (ignored with `keepBoth`). */
  prefix: string;
  /** Keep both names: no prefix. */
  keepBoth: boolean;
  step: 0 | 1 | 2;
  preview: BringInPreview | null;
  busy: boolean;
  /** Why the last step could not be done, or ''. */
  problem: string;
}

/** The bring-in window: which cave comes into which, the ties, the prefix and the preview. Null when closed. */
export const bringIn = $state<{ win: BringInWindow | null }>({ win: null });

const key = (n: string): string => n.trim().toLowerCase();

/** A copy's name split as `ownCaveName` made it: `Pitfall Cave (from Ana's iPhone 2)` is `Pitfall Cave` from `Ana's iPhone`. */
export function splitCopyName(name: string): { base: string; from: string } {
  const m = /^(.*) \(from (.+?)(?: \d+)?\)$/.exec(name.trim());
  return m ? { base: m[1], from: m[2] } : { base: name.trim(), from: '' };
}

/**
 * The name a copy shares with the cave it came beside, and the device it came from: from the shelf's `copyOf` (a sync
 * added it under the same name as yours), else from a name that really reads `<name> (from <device>)`; `from` is '' for neither.
 */
export function copyOfParts(rec: { name: string; copyOf?: CopyOf }): { base: string; from: string } {
  return rec.copyOf ? { base: rec.copyOf.base, from: rec.copyOf.from.replace(/ \d+$/, '') } : splitCopyName(rec.name);
}

/** Your cave is the one on screen (opened when it is not). A sentence when it could not be opened. */
async function openYours(id: string): Promise<string | null> {
  if (shelf.currentId === id) return null;
  const r = await openKept(id);
  if (r) return r;
  return shelf.currentId === id ? null : 'Your cave was not opened.';
}

/**
 * Opens the window for their copy `copyId` (a shelf id), into `into` (a shelf id; omitted: the listed cave whose name
 * the copy carries). Your cave opens and the preview is loaded with the suggested ties. A sentence when it could not.
 */
export async function openBringIn(copyId: string, into = ''): Promise<string | null> {
  const copy = shelf.records.find((r) => r.id === copyId);
  if (!copy) return 'That cave is not on this shelf any more.';
  const copyName = shownName(copy);
  const { base, from } = copyOfParts(copy);
  const yours = into ? shelf.records.find((r) => r.id === into) : listed(shelf.records).find((r) => r.id !== copyId && key(shownName(r)) === key(base));
  if (!yours) return `There is no cave named ${base} on this shelf to bring ${copyName} into.`;
  const got = await imageOf(copyId, true);
  if (!got || !('image' in got)) return `${copyName} could not be read${got && 'error' in got ? ` (${got.error})` : ''}.`;
  if (!got.caveId) return `${copyName} has no cave id, so it cannot be brought in.`;
  bringIn.win = {
    copyId,
    theirs: { id: got.caveId, name: copyName, image: got.image, from },
    yours: { id: yours.id, name: shownName(yours) },
    ties: [],
    prefix: '',
    keepBoth: false,
    step: 0,
    preview: null,
    busy: false,
    problem: '',
  };
  const opened = await openYours(yours.id);
  if (opened) {
    closeBringIn();
    return opened;
  }
  refreshPreview();
  const w = bringIn.win;
  // the offered prefix; the suggested ties are offered in the window (Tie), never made for the person: a same name in
  // two caves surveyed apart is often not the same place
  if (w?.preview) w.prefix = w.preview.next_prefix;
  return null;
}

/** Ties their station to yours (ids as text); a tie of either station already made is replaced. */
export function addTie(t: BringInTie): void {
  const w = bringIn.win;
  if (!w) return;
  w.ties = [...w.ties.filter((x) => x.theirs !== t.theirs && x.yours !== t.yours), t];
  refreshPreview();
}

/** Removes the tie at `i`. */
export function removeTie(i: number): void {
  const w = bringIn.win;
  if (!w || i < 0 || i >= w.ties.length) return;
  w.ties = w.ties.filter((_, k) => k !== i);
  refreshPreview();
}

/** Sets the prefix for their clashing names (as typed; checked when it is used). */
export function setPrefix(p: string): void {
  const w = bringIn.win;
  if (!w) return;
  w.prefix = p;
  const ok = checkBringInPrefix(p);
  w.problem = ok.ok ? '' : ok.why;
  if (ok.ok) refreshPreview();
}

/** Keep both names (no prefix) or not. */
export function setKeepBoth(b: boolean): void {
  const w = bringIn.win;
  if (!w) return;
  w.keepBoth = b;
  refreshPreview();
}

/** The prefix the engine is given: '' keeps both names; undefined (no valid prefix yet) lets it offer one. */
function prefixFor(w: BringInWindow): string | undefined {
  if (w.keepBoth) return '';
  const ok = checkBringInPrefix(w.prefix);
  return ok.ok ? ok.prefix : undefined;
}

/** Works out the preview again for the window's ties and prefix, against your cave (which is on screen). */
export function refreshPreview(): void {
  const w = bringIn.win;
  if (!w) return;
  if (shelf.currentId !== w.yours.id) {
    w.problem = `${w.yours.name} is not open, so nothing can be worked out.`;
    return;
  }
  const p = engine.bringInPreview(w.theirs.image, w.ties, prefixFor(w));
  if ('error' in p) {
    w.problem = p.error;
    return;
  }
  w.preview = p;
  w.problem = '';
}

/**
 * Caves whose `@bringin` slot holds them as they were before a bring-in whose result was not kept yet (the store failed):
 * a retry must not overwrite that slot with the merged cave. Cleared once the bring-in is kept.
 */
const beforeHeld = new Set<string>();

/**
 * Brings their cave into yours: a copy of yours is kept first ("Before bringing in <their name>"), then their changes come
 * in with the ties and the prefix, yours is kept, their files are kept with it, this device remembers where their cave
 * went (so later files of it go into yours), their copy goes to the shelf's Trash, and the line says what came in with
 * an Undo. The line, or null when nothing was done (the reason is `bringIn.win.problem`).
 */
export async function runBringIn(): Promise<string | null> {
  const w = bringIn.win;
  if (!w || w.busy) return null;
  let prefix = '';
  if (!w.keepBoth) {
    const ok = checkBringInPrefix(w.prefix);
    if (!ok.ok) {
      w.problem = ok.why;
      return null;
    }
    prefix = ok.prefix;
  }
  w.busy = true;
  try {
    const fail = (why: string): null => {
      w.problem = why;
      return null;
    };
    await flush();
    const opened = await openYours(w.yours.id);
    if (opened) return fail(opened);
    // what opening it set going (the shelf copy catching up with its folder file) is kept first, so the copy from
    // before holds yours exactly as it is
    await flush();
    refreshPreview(); // the counts the line gives are for exactly these ties and this prefix
    const preview = w.preview;
    if (preview?.needs_new_ids) return fail(preview.new_ids_note);
    if (!beforeHeld.has(w.yours.id)) {
      if (!(await keepBeforeBringIn(w.yours.id))) return fail(`A copy of ${w.yours.name} from before could not be kept, so nothing was brought in.`);
      beforeHeld.add(w.yours.id);
    }
    const r = engine.bringIn(w.theirs.image, { cave_id: w.theirs.id, cave_name: w.theirs.name, from_device: w.theirs.from, ties: w.ties, prefix });
    if (!r.ok) {
      beforeHeld.delete(w.yours.id); // nothing came in: the next try keeps a fresh copy
      return fail(`${r.error.replace(/\.$/, '')}. Nothing was changed.`);
    }
    changed();
    if (!(await storeOpenCave()))
      return fail(`${w.theirs.name} came into ${w.yours.name}, but it could not be kept: ${shelf.problem || `${keeper()} would not keep it`}. ${w.theirs.name} stays on the shelf and the copy of ${w.yours.name} from before is kept; press Bring in again to retry.`);
    beforeHeld.delete(w.yours.id);
    const kept = await keepCopyFiles(w.yours.id, w.copyId, w.theirs.id, w.theirs.from || 'another device');
    if (kept.written.length) {
      const o = await openKept(w.yours.id); // opened again: the photos, clips and voice notes that came in show
      if (o) engine.log('warn', 'file', o);
    }
    writeFolded(deviceStore(), w.theirs.id, { into: w.yours.id, name: w.yours.name, from: w.theirs.from });
    await learnFoldedOf(w.yours.id);
    await trashCave(w.copyId);
    await flush(); // a save started by opening it again finishes first, so it cannot write the record without Undo
    const now = await imageOf(w.yours.id, true);
    const head = now && 'image' in now ? await headOfImage(now.image) : '';
    if (head) await setBringInUndo(w.yours.id, { copyId: w.copyId, theirCaveId: w.theirs.id, theirName: w.theirs.name, earlierCopy: `Before bringing in ${w.theirs.name}`, headAfter: head });
    const named = preview?.clashes.find((c) => c.clash === 'name-clash');
    const labels = !prefix || !named || named.clash !== 'name-clash' ? [] : named.labels;
    const c = preview?.counts;
    const line = broughtInLine({
      theirName: w.theirs.name,
      yourName: w.yours.name,
      stations: c?.stations ?? 0,
      tied: w.ties.length,
      renamed: labels.length ? [labels[0], labels[labels.length - 1]].map((l) => l.replace(/^[A-Za-z]*/, prefix)) : [], // A2 becomes N2
      renamedCount: labels.length,
      trips: c?.trips ?? 0,
      photos: c?.photos ?? 0,
      clips: c?.clips ?? 0,
      notes: c?.voice_notes ?? 0,
      from: w.theirs.from || 'The other device',
    });
    const message = r.problem ? `${line} ${r.problem}` : line;
    const details = syncDetails(r.touched, { written: kept.written, missing: [], unproven: [], conflicting: kept.plan.conflicting, notKept: kept.notKept, notKeptWhy: kept.why, issues: engine.checkIssues() });
    noteSync({ message, details, ...(head ? { undo: w.yours.id } : {}) });
    closeBringIn();
    return message;
  } finally {
    w.busy = false;
  }
}

/**
 * Undo bring-in of the last cave brought into shelf cave `yoursId`, while nothing else changed since: the copy kept
 * before it is put back (its folder file first, in the desktop app), their copy comes back from the Trash, and this
 * device forgets where their cave went. Anything that stops it leaves everything as it was. What to tell the person.
 */
export async function undoBringIn(yoursId: string): Promise<string> {
  const rec = shelf.records.find((r) => r.id === yoursId);
  const u = rec?.bringInUndo;
  if (!rec || !u) return 'There is no bring-in to undo.';
  const changedSince = `${rec.name} changed since; its earlier copies are in the shelf's history.`;
  const headNow = async (): Promise<string> => {
    const now = await imageOf(yoursId, true);
    return now && 'image' in now ? headOfImage(now.image) : '';
  };
  await flush();
  if ((await headNow()) !== u.headAfter) {
    await setBringInUndo(yoursId, null);
    return changedSince;
  }
  // their copy may have been deleted forever since: yours is still put back, and the line says the copy is not
  const copyThere = shelf.records.some((r) => r.id === u.copyId);
  const before = await beforeBringInBytes(yoursId);
  if (!before) return `The copy of ${rec.name} from before the bring-in is not kept any more; its earlier copies are in the shelf's history.`;
  // the cave's folder file is the cave in the desktop app: it is put back too, so it must be there
  const home = await homeOf(rec).catch(() => null);
  if (home && !(await reachable(home, true))) return `Nothing was undone: ${rec.name}'s folder (${home.label}) was not found. Find it from the Cave Shelf, then try again.`;
  // the cave is put away first, so nothing on screen can be saved over the copy put back
  const wasOpen = shelf.currentId === yoursId;
  const reopen = async () => {
    if (wasOpen) await openKept(yoursId);
  };
  if (wasOpen) {
    if (unsaved()) return changedSince; // an edit not kept yet: it is kept as usual, and the bring-in stays
    await closeOpenCave();
  }
  if ((await headNow()) !== u.headAfter) {
    await reopen();
    return changedSince;
  }
  if (home) {
    try {
      await writeHome(home, before);
    } catch (e) {
      await reopen();
      return `Nothing was undone: ${rec.name}'s folder could not be written (${e instanceof Error ? e.message : String(e)}).`;
    }
  }
  if (!(await putBackBeforeBringIn(yoursId))) {
    // the folder file goes back to what the shelf still holds, so the two never disagree
    const newest = home ? await keptBytes(yoursId) : null;
    if (home && newest) await writeHome(home, newest).catch(() => {});
    await reopen();
    return `Nothing was undone: ${rec.name} could not be put back ${inHere()}.`;
  }
  const copyBack = copyThere && (await untrashCave(u.copyId));
  forgetFolded(deviceStore(), u.theirCaveId);
  const opened = await openKept(yoursId);
  if (opened) engine.log('warn', 'file', opened);
  else await storeOpenCave(); // its card on the shelf counts what it holds again
  const message = undoneLine(u.theirName, rec.name, copyBack);
  noteSync({ message });
  return message;
}

/** Closes the window (nothing more is done). */
export function closeBringIn(): void {
  bringIn.win = null;
}
