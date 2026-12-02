// The Apple Watch remote, as the web app sees it (docs/WATCH-LINK.md). The only door to the watch: the plugin
// (apps/desktop/src-tauri/plugins/tauri-plugin-watch-link) puts what the watch sends into the page as
// `window.__cavecadWatch(msg)`; this answers through the app's `watch_*` commands. What a message means is in
// `watch-protocol.ts` (pure, tested); this file only wires it to the survey store. In a browser it does nothing.
import { cave } from './cave.svelte';
import { engine } from './engine';
import { accept, discard, laser, nextStation, survey, takeShot, undoLast } from './survey.svelte';
import type { LinkStatus, Snapshot } from './survey-types';
import { buildStatus, eventsBetween, parseInbound, runCommand, type WatchActions, type WatchInbound } from './watch-protocol';

type Invoke = (cmd: string, args?: Record<string, unknown>) => Promise<unknown>;
const invoke = (): Invoke | undefined => (window as unknown as { __TAURI_INTERNALS__?: { invoke: Invoke } }).__TAURI_INTERNALS__?.invoke;

/** At most this often a status goes to the watch. */
const STATUS_EVERY_MS = 250;

const watch = { installed: false, reachable: false };
let seq = 1;
let prevSnap: Snapshot | null = null;
let prevLink: LinkStatus = 'idle';
let statusTimer: ReturnType<typeof setTimeout> | undefined;
let sentOn: boolean | null = null; // the last (on, dim) pair given to the phone
let sentDim: boolean | null = null;

/** The last messages handed to the plugin, newest last (read by the test-build debug bridge). */
const recent: { cmd: string; args?: Record<string, unknown> }[] = [];
/** What went to the plugin lately, for tests (the debug bridge's `watch.sent()`). */
export const recentWatchCalls = () => recent.slice();

const call = (cmd: string, args?: Record<string, unknown>) => {
  recent.push({ cmd, args });
  if (recent.length > 30) recent.shift();
  return invoke()?.(cmd, args).catch(() => undefined);
};

/** The snapshot the survey store mirrors, rebuilt from its fields (the store keeps no copy of the raw one). */
function snapshot(): Snapshot {
  return {
    state: survey.state,
    instruction: survey.instruction,
    standing: survey.standing,
    auto: survey.auto,
    groups_legs: survey.groupsLegs,
    held: survey.held,
    waiting: survey.waiting,
    last: survey.last,
    log: survey.log,
    message: survey.message,
    standing_walls: survey.standingWalls,
  } as Snapshot;
}

/** The standing station's id, or null when it is not in the cave yet (or no engine is ready). */
function standingId(label: string): string | null {
  if (!label) return null;
  try {
    return engine.stationRows(false).find((r) => r.station === label)?.id ?? null;
  } catch {
    return null;
  }
}

const actions: WatchActions = {
  undo: () => undoLast(),
  nextStation,
  accept,
  discard,
  laser,
  fire: () => takeShot(), // one shot now (the phone's shot button aims first on an X1; the watch fires outright)
  canLaser: () => survey.canLaser,
};

function sendStatus() {
  statusTimer = undefined;
  const snap = snapshot();
  const status = buildStatus({ snap, seq: seq++, standingId: standingId(snap.standing), link: survey.status, laser: null, units: cave.units, phoneBattery: null });
  void call('watch_send', { json: JSON.stringify(status), latest: true });
}

/** Keeps the phone awake while a survey link is up and a watch has the app; dims only while the watch is in reach.
 * `force` tells the phone again even when nothing changed (after a reload, or when the app comes back to the screen). */
function setAwake(force = false) {
  const on = survey.status === 'connected' && watch.installed;
  const dim = on && watch.reachable;
  if (on === sentOn && dim === sentDim && !force) return;
  sentOn = on;
  sentDim = dim;
  void call('watch_awake', { on, dim });
}

/** Called whenever something the watch shows may have changed. */
function changed() {
  setAwake();
  if (!watch.installed) {
    prevSnap = null; // events start afresh once a watch has the app
    prevLink = survey.status;
    return;
  }
  const snap = snapshot();
  for (const e of eventsBetween(prevSnap, snap, prevLink, survey.status, seq)) {
    seq = e.seq + 1;
    void call('watch_send', { json: JSON.stringify(e), latest: false });
  }
  prevSnap = $state.snapshot(snap) as Snapshot;
  prevLink = survey.status;
  if (statusTimer === undefined) statusTimer = setTimeout(sendStatus, STATUS_EVERY_MS); // throttle, not debounce
}

const reply = (id: string, error: string) => void call('watch_reply', { id, json: JSON.stringify({ v: 1, type: 'reply', id, ok: false, error }) });

function received(m: WatchInbound) {
  if (m.type === 'cmd') {
    try {
      void call('watch_reply', { id: m.id, json: JSON.stringify(runCommand(m, actions)) });
    } catch (e) {
      reply(m.id, e instanceof Error ? e.message : String(e));
    }
  }
  // note and baro: phase 2
}

/** Starts the watch link (CaveCAD on iPhone; a no-op elsewhere). */
export async function startWatchLink() {
  if (!invoke()) return;
  (window as unknown as { __cavecadWatch?: (m: unknown) => void }).__cavecadWatch = (m) => {
    const o = m as { type?: string; installed?: boolean; reachable?: boolean };
    if (o?.type === 'link') {
      watch.installed = !!o.installed;
      watch.reachable = !!o.reachable;
      changed();
      return;
    }
    const parsed = parseInbound(JSON.stringify(m));
    if ('error' in parsed) {
      const id = (m as { id?: unknown })?.id;
      if (o?.type === 'cmd' && typeof id === 'string') reply(id, parsed.error === 'version' ? 'Update CaveCAD on phone or watch' : 'Bad message');
      return;
    }
    received(parsed);
  };
  const st = (await call('watch_state')) as { installed?: boolean; reachable?: boolean } | undefined;
  watch.installed = !!st?.installed;
  watch.reachable = !!st?.reachable;
  setAwake(true); // after a reload the plugin may still hold the old wish: give it the real one
  $effect.root(() => {
    $effect(() => {
      // read everything the watch shows, so this runs again when any of it changes
      void [survey.log, survey.waiting, survey.message, survey.standing, survey.standingWalls, survey.held, survey.state, survey.status, survey.auto, survey.last, cave.units];
      changed();
    });
  });
  document.addEventListener('visibilitychange', () => {
    if (document.visibilityState === 'visible') setAwake(true); // the phone let go when the app left the screen: ask again
  });
}
