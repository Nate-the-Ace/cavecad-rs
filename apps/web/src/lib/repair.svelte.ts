// The Repair window's store: the damaged stretch of the open (recovered) cave, worked on apart from the cave and put back
// at once. The engine holds the bench (crates/cave-oplog/src/bench.rs): which repairs are staged, the section step by
// step, the cave as it was at a step. This file finds the other copies to look in, keeps what the window shows, and says
// in plain words what each attempt did.
//
// The ways a change comes back are tried in the order of how sure they are:
//   1. another copy of the cave (the copies this browser keeps of the damaged cave, a file the person adds, the server);
//   2. its own hash (small damage is searched for until the hash matches: proof);
//   3. accepted as it reads (the person's call);
//   4. typed again (a new edit).
import { engine, type DamagePlanData, type RepairSection, type RepairStep } from './engine';
import { cave, changed } from './cave.svelte';
import { keptBytes, shelf, storeOpenCave, type RecoveryReport } from './shelf.svelte';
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
});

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
  try {
    return await job();
  } catch (e) {
    say(`${what} did not work: ${e instanceof Error ? e.message : String(e)}`);
    return null;
  } finally {
    repair.busy = '';
    refreshRepair();
  }
}

/** Stages what one other copy (a cave file's bytes) can give back; says what happened. Returns how many. */
async function fromBytes(bytes: Uint8Array, source: string): Promise<number> {
  const got = await salvage(bytes);
  if (!got || 'error' in got) {
    say(`${source}: it could not be read${got ? ` (${got.error})` : ''}.`);
    return 0;
  }
  const n = engine.repairFromCopy(got.image, source);
  if (typeof n === 'string') {
    say(`${source}: ${n}.`);
    return 0;
  }
  say(n ? `${source}: ${many(n, 'change', 'changes')} found whole. Ready to put back.` : `${source}: nothing there that this cave lacks.`);
  return n;
}

/**
 * Way 1, the copies this browser keeps of the damaged cave: its newest (damaged, but not every change in it is), the one
 * kept before it and the one before that. Returns how many changes were found.
 */
export async function lookInKeptCopies(): Promise<number> {
  const from = origin();
  if (!from) {
    say('This browser keeps no other copy of this cave.');
    return 0;
  }
  return (
    (await during('Looking in the kept copies', async () => {
      let found = 0;
      const names = ['The newest kept copy', 'The copy kept before it', 'The oldest kept copy'];
      for (const earlier of [0, 1, 2] as const) {
        const bytes = await keptBytes(from.id, earlier);
        if (bytes) found += await fromBytes(bytes, names[earlier]);
      }
      if (!found && !repair.said.length) say('The kept copies hold nothing this cave lacks.');
      return found;
    })) ?? 0
  );
}

/** Way 1, a copy the person has somewhere else (a backup, a file sent to someone, another computer's copy). */
export async function addCopy(file: File): Promise<number> {
  return (await during(`Reading ${file.name}`, async () => fromBytes(new Uint8Array(await file.arrayBuffer()), file.name))) ?? 0;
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
      say(found ? `The server: ${many(found, 'change', 'changes')} found. Ready to put back.` : 'The server: nothing there that this cave lacks.');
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
      say(n ? `By hash: ${many(n, 'change', 'changes')} found again exactly. Ready to put back.` : 'By hash: none of the open changes has damage small enough to be found this way.');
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
  changed();
  refreshRepair();
  await storeOpenCave();
  countPending();
}

/**
 * What can be tried without asking, when a cave has just been recovered: the kept copies, then the hash search. Nothing
 * is applied: what is found waits on the bench for the person to look at and put back.
 */
export async function tryTheSureWays(): Promise<void> {
  repair.said = [];
  refreshRepair();
  // (only when something is damaged or missing: a cave recovered whole has nothing to look for)
  if (!repair.section?.open && !repair.section?.missing) return;
  await lookInKeptCopies();
  refreshRepair();
  if (repair.section?.open) await searchByHash();
}

/** What the recovery that made the cave on screen found and did, when this browser still knows. */
export const recoveryReport = (): RecoveryReport | null => origin()?.was ?? null;
