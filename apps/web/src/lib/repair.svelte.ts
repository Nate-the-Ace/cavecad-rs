// The Repair window's store: the damaged stretch of the open (repaired) cave, worked on apart from the cave and put back
// at once. The engine holds the bench (crates/cave-oplog/src/bench.rs): which repairs are staged, the section step by
// step, the cave as it was at a step. This file finds the other copies to look in, keeps what the window shows, and says
// in plain words what each attempt did.
//
// The ways a change comes back are tried in the order of how sure they are:
//   1. another copy of the cave (the copies this browser keeps of the damaged cave, a file the person adds, the server);
//   2. its own hash (small damage is searched for until the hash matches: proof);
//   3. accepted as it reads (the person's call);
//   4. typed again (a new edit).
//
// The first two are exact, so they are not asked about: whatever they find is put back at once (`repairWhatIsSure`, and
// after every later look in a copy). The window then says what was done and lists what could not be saved; the step by
// step view of the section is behind its Details.
import { Keeper } from './where';
import { engine, type DamagePlanData, type RepairSection, type RepairStep } from './engine';
import { cave, changed } from './cave.svelte';
import { journalImages, keptBytes, noteRepaired, shelf, storeOpenCave, type RecoveryReport } from './shelf.svelte';
import { buildReport, download, send } from './feedback';
import { COPIES, COPY_NAME } from './storage-guard';
import { salvage } from './cavefile';
import { serverAccess } from './room.svelte';
import { downloadCave } from './room-client';

export const repair = $state({
  /** The window is showing. */
  open: false,
  section: null as RepairSection | null,
  /** The step being looked at (an index into `section.steps`). */
  at: 0,
  /** The cave as it was at that step, with the step's changes marked. */
  plan: null as DamagePlanData | null,
  /** What is being tried right now ('' when idle). */
  busy: '',
  /** What each attempt did, newest last. */
  said: [] as string[],
  /** Damaged changes of the open cave not yet put back or settled, staged or not (the banner reads it). */
  pending: 0,
  /** The step by step view is showing (the window opens on the plain summary). */
  details: false,
  /** Repair is doing what needs no decision (the window says so, and its numbers are not final yet). */
  working: false,
});

/** What a change found in the change journal is said to have come from. */
const JOURNAL = 'the change journal';

const say = (line: string) => {
  repair.said = [...repair.said.slice(-7), line];
};
const many = (n: number, one: string, more: string) => `${n} ${n === 1 ? one : more}`;

/** Reads the section again from the engine and keeps the step in view. */
export function refreshRepair(): void {
  repair.section = cave.hasCave ? engine.repairSection() : null;
  countPending(); // what is staged but not put back still waits
  const steps = repair.section?.steps ?? [];
  repair.at = Math.min(repair.at, Math.max(0, steps.length - 1));
  drawStep();
}

/** How many damaged changes the open cave has set aside (read when a cave opens or is saved). */
export function countPending(): void {
  try {
    repair.pending = cave.hasCave ? engine.repairOpen() : 0;
  } catch {
    repair.pending = 0; // the engine is not loaded yet
  }
}

function drawStep(): void {
  const step = repair.section?.steps[repair.at];
  if (!step) {
    repair.plan = null;
    return;
  }
  const hurt = step.changes.filter((c) => c.state !== 'sound').map((c) => c.target);
  const sound = step.changes.filter((c) => c.state === 'sound').map((c) => c.target);
  repair.plan = engine.repairPlan(step.until, hurt, sound);
}

/** Looks at another step of the section. */
export function goToStep(index: number): void {
  const n = repair.section?.steps.length ?? 0;
  if (!n) return;
  repair.at = Math.max(0, Math.min(n - 1, index));
  drawStep();
}

/** The first step that still has something open, to start on. */
function firstOpen(steps: RepairStep[]): number {
  const i = steps.findIndex((s) => s.state === 'damaged');
  return i < 0 ? 0 : i;
}

/** Opens the Repair window on the open cave. `fresh` forgets what earlier attempts said (not when they were just made). */
export function openRepair(fresh = true): void {
  if (fresh) repair.said = [];
  repair.details = false;
  repair.at = 0;
  refreshRepair();
  repair.at = firstOpen(repair.section?.steps ?? []);
  drawStep();
  repair.open = true;
}

/** Closes the window. What is staged stays on the bench for as long as the cave is open. */
export function closeRepair(): void {
  repair.open = false;
}

/** The record of the cave on screen, when it is a recovered one. */
const origin = () => shelf.records.find((r) => r.id === shelf.currentId)?.recoveredFrom ?? null;

async function during<T>(what: string, job: () => Promise<T>): Promise<T | null> {
  repair.busy = what;
  const began = performance.now();
  try {
    await new Promise((r) => setTimeout(r, 0)); // a moment for the window to say what is being done
    return await job();
  } catch (e) {
    say(`${what} did not work: ${e instanceof Error ? e.message : String(e)}`);
    return null;
  } finally {
    repair.busy = '';
    refreshRepair();
    await putBackWhatIsSure();
    // (how long each step takes goes into the log, and so into a report sent to CaveCAD)
    engine.log('info', 'repair', `${what}: ${Math.round(performance.now() - began)} ms`);
  }
}

/** The staged repairs of the section, by how they were found. */
function stagedHow(): Record<string, number> {
  const n: Record<string, number> = {};
  for (const st of repair.section?.steps ?? []) {
    for (const c of st.changes) {
      if (c.state !== 'staged' || !c.how) continue;
      n[c.how] = (n[c.how] ?? 0) + 1;
      if (c.how === 'copy' && c.source === JOURNAL) n.journal = (n.journal ?? 0) + 1;
    }
  }
  return n;
}

/**
 * Exact repairs need no decision: when everything waiting on the bench was found whole in a copy or again by its hash,
 * it is put back at once. (If the person has staged a call of their own in Details, nothing moves until they say so.)
 */
async function putBackWhatIsSure(): Promise<void> {
  const how = stagedHow();
  const sure = (how.copy ?? 0) + (how.hash ?? 0);
  if (!sure || Object.keys(how).some((h) => h !== 'copy' && h !== 'hash' && h !== 'journal')) return;
  await putBack();
}

/** Stages what one other copy (a cave file's bytes) can give back; says what happened. Returns how many. */
async function fromBytes(bytes: Uint8Array, source: string, from = source): Promise<number> {
  const got = await salvage(bytes);
  if (!got || 'error' in got) {
    say(`${source}: it could not be read${got ? ` (${got.error})` : ''}.`);
    return 0;
  }
  const n = engine.repairFromCopy(got.image, from);
  if (typeof n === 'string') {
    say(`${source}: ${n}.`);
    return 0;
  }
  say(n ? `${source}: ${many(n, 'change', 'changes')} found whole.` : `${source}: nothing there that this cave lacks.`);
  return n;
}

/**
 * Way 1, the copies this browser keeps of the damaged cave: its newest (damaged, but not every change in it is), the one
 * kept before it and the one before that. Returns how many changes were found.
 */
export async function lookInKeptCopies(): Promise<number> {
  const from = origin();
  if (!from) {
    say(`${Keeper()} keeps no other copy of this cave.`);
    return 0;
  }
  return (
    (await during('Looking in the kept copies', async () => {
      let found = 0;
      for (const copy of ['newest', ...COPIES] as const) {
        const bytes = await keptBytes(from.id, copy);
        if (bytes) found += await fromBytes(bytes, COPY_NAME[copy]);
      }
      if (!found && !repair.said.length) say('The kept copies hold nothing this cave lacks.');
      return found;
    })) ?? 0
  );
}

/**
 * Way 1, the change journal: the cave's newest changes, kept apart from its file (journal.ts). It holds what was made
 * after the last good copy, which no copy has. Returns how many changes were found.
 */
export async function lookInJournal(): Promise<number> {
  const ids = [shelf.currentId, origin()?.id ?? ''].filter(Boolean);
  return (
    (await during('Looking in the change journal', async () => {
      let found = 0;
      for (const id of new Set(ids)) {
        for (const entry of await journalImages(id)) {
          const n = engine.repairFromCopy(entry, JOURNAL);
          if (typeof n === 'number') found += n;
        }
      }
      if (found) say(`The change journal: ${many(found, 'change', 'changes')} found whole.`);
      return found;
    })) ?? 0
  );
}

/** Way 1, a copy the person has somewhere else (a backup, a file sent to someone, another computer's copy). */
export async function addCopy(file: File): Promise<number> {
  // (what is said never names the file: it may go into a report)
  return (await during('Reading the file you added', async () => fromBytes(new Uint8Array(await file.arrayBuffer()), 'The file you added', file.name))) ?? 0;
}

/** Whether the cave this was recovered from had a room on the server (its history may hold what was lost). */
export const hasServerHistory = (): boolean => !!origin()?.room;

/** Way 1, the server's history of the cave this was recovered from. */
export async function lookOnServer(): Promise<number> {
  const room = origin()?.room;
  if (!room) return 0;
  return (
    (await during('Asking the server', async () => {
      const access = await serverAccess();
      if (!access) {
        say("The server: can't reach it. Check you are online and signed in.");
        return 0;
      }
      const got = await downloadCave(access, room);
      if (got.status !== 'ok') {
        say('The server: it does not have this cave (or this device has no key for it yet).');
        return 0;
      }
      let found = 0;
      for (const ops of [got.snapshot ?? '[]', ...got.entries]) {
        const n = engine.repairFromOps(ops, 'the server');
        if (typeof n === 'number') found += n;
      }
      say(found ? `The server: ${many(found, 'change', 'changes')} found.` : 'The server: nothing there that this cave lacks.');
      return found;
    })) ?? 0
  );
}

/** Way 2: searches for each open damaged change by its hash. */
export async function searchByHash(): Promise<number> {
  return (
    (await during('Searching by hash', async () => {
      // (a moment for the window to say it is working: the search itself blocks)
      await new Promise((r) => setTimeout(r, 30));
      const n = engine.repairTryHash();
      if (typeof n === 'string') {
        say(`Its hash: ${n}.`);
        return 0;
      }
      say(n ? `By hash: ${many(n, 'change', 'changes')} found again exactly.` : 'By hash: none of the open changes has damage small enough to be found this way.');
      return n;
    })) ?? 0
  );
}

/** Ways 3 and 4 and their undoing, on one change. Returns why not, or ''. */
export function actOn(action: 'accept' | 'retype' | 'leave-out' | 'unstage', key: string, text = ''): string {
  const why = engine.repairAct(action, key, text);
  refreshRepair();
  return why;
}

/** Puts everything staged back into the cave and saves it. */
export async function putBack(): Promise<void> {
  const how = stagedHow();
  const done = engine.repairPutBack();
  if (typeof done === 'string') {
    say(`Nothing was put back: ${done}.`);
    return;
  }
  const parts = [
    done.restored ? `${many(done.restored, 'change', 'changes')} restored exactly` : '',
    done.accepted ? `${many(done.accepted, 'change', 'changes')} accepted as read` : '',
    done.retyped ? `${many(done.retyped, 'value', 'values')} typed again` : '',
    done.left_out ? `${many(done.left_out, 'change', 'changes')} left out` : '',
  ].filter(Boolean);
  say(parts.length ? `Put back: ${parts.join(', ')}.` : 'There was nothing to put back.');
  if (done.restored || done.retyped) noteRepaired(how.copy ?? 0, how.hash ?? 0, how.journal ?? 0, done.retyped); // the summary says how many, also when opened again later
  changed();
  refreshRepair();
  await storeOpenCave();
  countPending();
}

/**
 * What needs no decision, done when a cave has just been recovered: the kept copies, the server's history when the cave
 * had a room, then the hash search. Each puts back what it finds (exact repairs only).
 */
export async function repairWhatIsSure(): Promise<void> {
  repair.working = true;
  try {
    await sureWays();
  } finally {
    repair.working = false;
  }
}

async function sureWays(): Promise<void> {
  repair.said = [];
  refreshRepair();
  const left = () => (repair.section?.open ?? 0) + (repair.section?.missing ?? 0);
  // The copies and the journal are always read: they may hold changes the recovered cave does not know it lacks (made
  // after the copy it was rebuilt from). The server and the hash search are for what is known to be damaged or missing.
  if (origin()?.id) await lookInKeptCopies();
  await lookInJournal();
  if (left() && hasServerHistory() && navigator.onLine !== false) await lookOnServer();
  if (repair.section?.open) await searchByHash();
}

/** Types a lost value in again and puts it into the cave at once (the summary's "Type it in"). Why not, or ''. */
export async function typeIn(key: string, text: string): Promise<string> {
  const why = actOn('retype', key, text);
  if (why) return why;
  await putBack();
  return '';
}

/** What the recovery that made the cave on screen found and did, when this browser still knows. */
export const recoveryReport = (): RecoveryReport | null => origin()?.was ?? null;

/**
 * The repair as a report for CaveCAD: what was wrong with the file, how each damaged change was dealt with, and what
 * was tried. Numbers and kinds of setting only: no names, no values, nothing from the cave itself.
 */
export function repairReportText(): string {
  const was = recoveryReport();
  const s = repair.section;
  const lines = ['Repair report', ''];
  if (was) {
    if (was.fromEarlier) lines.push('Nothing could be read from the newest save: the cave was rebuilt from an earlier copy.');
    lines.push(was.pieced ? 'The file would not open as a database: its changes were read off its pages.' : was.damaged || was.missing ? 'The file opened; its check found damaged changes.' : 'The file check found nothing wrong.');
    if (was.wentBack !== undefined) lines.push(`Put back to before the damage; sound later changes given up: ${was.wentBack}`);
    lines.push(`Changes read whole: ${was.kept}`, `Damaged: ${was.damaged}`, `Missing from the file: ${was.missing}`, `Put back from another copy: ${was.fromCopy ?? 0}`, `Of those, from the change journal: ${was.fromJournal ?? 0}`, `Typed in again: ${was.typed ?? 0}`, `Put back by hash: ${was.byHash ?? 0}`);
  }
  if (s) lines.push(`Still damaged: ${s.open}`, `Still missing: ${s.missing}`, `Waiting to be put back: ${s.staged}`, `Steps: ${s.before} sound before, ${s.steps.length} in the damaged section, ${s.after} after`);
  const each = (s?.steps ?? []).flatMap((st) => st.changes.filter((c) => c.state !== 'sound'));
  if (each.length) {
    lines.push('', 'Each damaged or restored change (kind, setting, what the file had, where it stands):');
    for (const c of each) lines.push(`- ${c.kind}${c.field ? ` ${c.field}` : ''}: ${c.lost || 'damaged'}, ${c.state === 'staged' ? `ready (${c.how})` : 'not saved'}${c.reads ? ', still reads as a change' : ''}`);
  }
  if (repair.said.length) lines.push('', 'What was tried:', ...repair.said.map((l) => `- ${l}`));
  return lines.join('\n');
}

/** The report as a zip with the app's log, ready to send or save. */
const reportZip = () => buildReport({ kind: 'bug', message: repairReportText(), includeLog: true, includeDetails: true, screenshot: null });

/** Sends the repair report to CaveCAD. What happened, in words. */
export async function sendRepairReport(): Promise<{ ok: boolean; message: string }> {
  try {
    const r = await reportZip();
    return await send(r.name, r.zip);
  } catch {
    return { ok: false, message: 'The report could not be made.' };
  }
}

/** Saves the repair report as a file, to send some other way. */
export async function saveRepairReport(): Promise<void> {
  const r = await reportZip();
  download(r.name, r.zip);
}
