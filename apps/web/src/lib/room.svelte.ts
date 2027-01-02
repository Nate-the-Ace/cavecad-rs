// Keeps the open cave in step with its rooms on the server (a guest's shared cave too; a watcher's is locked). One RoomClient per open cave. New caves are open
// (stored as plain text on the server, no keys); a cave locked during rooms step 1 is converted to open by the first
// device holding its key that opens it (room-client.ts). The device key stays: it identifies this device to the
// server, and it opens the keys of caves not converted yet.
//
// One choke point: every way a cave comes on screen bumps `cave.opened`, so `startRooms()` watches that (with the
// account) instead of each opener calling in. Sample caves never get a room (`noRoomForThisCave()` after
// `openDemo`), so no room id is ever written into one.
//
// The room id lives in the cave (a `room-id` setting), so it travels wherever the cave's own format goes: the shelf
// and a saved CaveCAD file both keep it (a DXF export does not, and a DXF opened is a new cave). Setting it is kept
// on the shelf at once, so a reload or a reopen finds the same room. There is no "duplicate cave" yet; Save as writes
// the same cave to another place (same room). A future copy-to-a-new-cave must clear `room-id` in the copy so it
// gets a room of its own.
import { noNetwork } from './network';
import { untrack } from 'svelte';
import { engine } from './engine';
import { cave, changed } from './cave.svelte';
import { flush as keepOnShelf } from './shelf.svelte';
import { account } from './account.svelte';
import { desktopBearer } from './desktop-signin';
import { deviceKey, keySeen, pendingEntries, quarantinedEntries, syncedHash } from './device-key';
import { RoomClient, callServer, handOverKeys, type Role, type RoomStatus, type ServerAccess } from './room-client';
import { setWatchLock } from './readonly';
import { startPresence } from './presence.svelte';
import { phone } from './phone.svelte';

/** Each status in plain words (the label beside the user icon, and the Rooms panel). */
export const ROOM_TEXT: Record<RoomStatus, string> = {
  connecting: 'Connecting…',
  synced: 'Synced',
  offline: 'Offline: your edits will join when you reconnect',
  'waiting-key': 'Still coming over: it arrives once a device that has this cave opens CaveCAD',
  error: "Sync stopped: something didn't check out",
};

/** The ring while something is being sent to the server (shown over Synced and Connecting). */
export const UPLOAD_RING = { color: '#3b82f6', pulse: true };

/** The colour of the ring round the user icon for each status, and whether it pulses (still settling). */
export const ROOM_RING: Record<RoomStatus, { color: string; pulse: boolean }> = {
  connecting: { color: '#f0a020', pulse: true },
  synced: { color: '#2fb86a', pulse: false },
  offline: { color: '#8b95a5', pulse: false },
  'waiting-key': { color: '#f0a020', pulse: false },
  error: { color: '#e5484d', pulse: false },
};

/** `reason` says why for `error`; `info` is a one-off note shown for a while in place of the status. */
export const room = $state({ status: '' as RoomStatus | '', reason: '', info: '', role: '' as Role | '', uploading: false });

/** Sends at once (edits, scan pages) still being sent; the ring shows blue while any are, and a little after. */
let sends = 0;
let uploadTimer: ReturnType<typeof setTimeout> | null = null;
function sendsChanged(delta: number) {
  sends = Math.max(0, sends + delta);
  if (uploadTimer) clearTimeout(uploadTimer);
  uploadTimer = null;
  if (sends > 0) room.uploading = true;
  else uploadTimer = setTimeout(() => (room.uploading = false), 600); // a send of a few ms still shows as a blink of blue
}
/** Shows the upload ring while `job` runs. */
export async function uploading<T>(job: () => Promise<T>): Promise<T> {
  sendsChanged(1);
  try {
    return await job();
  } finally {
    sendsChanged(-1);
  }
}

const BASE = (import.meta.env.VITE_ACCOUNT_BASE as string | undefined) ?? '';
const headers = (): Record<string, string> => {
  const t = desktopBearer();
  return t ? { Authorization: 'Bearer ' + t } : {};
};
let current: RoomClient | null = null;
/** Bumped on every open and close, so a slow open that was overtaken gives up. */
let generation = 0;

/** The `cave.opened` count of a cave that must not get a room (a sample). */
let roomless = -1;
let lastKey = '';
/** The member whose device could not be registered yet (the server was out of reach): retried every 30 s. */
let waitingForDevice = '';
/** The member whose keys were last handed on when they signed in. */
let sweptFor = '';
let deviceRetry: ReturnType<typeof setTimeout> | null = null;
let infoTimer: ReturnType<typeof setTimeout> | null = null;

/** The signed-in member's id ('' when signed out): a stored pass is enough, the server may be out of reach. */
const memberNow = (): string => (account.phase === 'ready' || account.phase === 'offline' ? (account.member?.id ?? '') : '');

/** This device's way to the member's caves on the server; null when signed out or the device is not registered yet. */
export async function serverAccess(): Promise<ServerAccess | null> {
  const member = memberNow();
  if (!member) return null;
  const dev = await deviceKey(BASE, member, headers);
  if (!dev || memberNow() !== member) return null;
  return { base: BASE, fetch: (...a) => fetch(...a), device: dev, headers, loadKeySeen: keySeen.load, saveKeySeen: keySeen.save };
}

/** Hands this device's keys of caves still locked to the member's devices that have none (open caves need none). */
export async function handOnKeys(): Promise<void> {
  const access = await serverAccess();
  if (access) await handOverKeys(access).catch(() => 0);
}

/** The label kept on the server for the open cave: its name and shelf summary, for the shelf on other devices. */
function caveLabel(): string | null {
  const summary = engine.shelfSummary();
  if (!summary) return null;
  const full = JSON.stringify({ name: summary.name, summary });
  if (full.length <= 150_000) return full;
  // a big cave's pictures stay off the list first, then a huge trip list
  const plain = JSON.stringify({ name: summary.name, summary: { ...summary, trips: summary.trips.map((t) => ({ ...t, lines: undefined })) } });
  return plain.length <= 150_000 ? plain : JSON.stringify({ name: summary.name });
}

/** True when someone is signed in on this device (a stored pass is enough). */
export function signedIn(): boolean {
  return memberNow() !== '';
}

/** True when the cave on screen is a sample, which never gets a room. */
export function isSampleCave(): boolean {
  return cave.hasCave && cave.opened === roomless;
}

/** The cave just put on screen is a sample: it never gets a room. Call right after `cave.opened` is bumped. */
export function noRoomForThisCave(): void {
  roomless = cave.opened;
}

/**
 * The sample on screen was changed and is now the person's own copy on the shelf: it is a cave of theirs like any
 * other, so it gets a room. For a member that starts now (it used to wait until the cave was closed and opened again,
 * and until then it was kept only on this device although they were signed in); for anyone else it starts if they
 * sign in while it is still open.
 */
export function sampleIsNowOwn(): void {
  if (!cave.hasCave || cave.opened !== roomless) return;
  roomless = -1;
  const member = memberNow();
  if (!member) return;
  lastKey = `${cave.opened}|${member}`; // (what the watcher in `startRooms` would work out: it is not asked again for this)
  void openRoom(member);
}

/** Starts syncing the cave now open, for this member. */
async function openRoom(member: string): Promise<void> {
  closeRoom();
  const mine = ++generation;
  room.status = 'connecting';
  await startClient(member, mine);
}

/** Registers this device if it has to, then starts the room client; until the device is known, retries. */
async function startClient(member: string, mine: number): Promise<void> {
  if (deviceRetry) clearTimeout(deviceRetry);
  deviceRetry = null;
  const dev = await deviceKey(BASE, member, headers);
  if (mine !== generation || current) return;
  if (!dev) {
    room.status = 'offline';
    waitingForDevice = member;
    // (the phone in a cave tries again only now and then; signal coming back tries at once, see `startRooms`)
    deviceRetry = setTimeout(() => void startClient(member, mine), phone.on ? HOLD_HEARTBEAT_MS : 30_000);
    return;
  }
  waitingForDevice = '';
  let counting = false;
  const client = new RoomClient({
    base: BASE,
    fetch: (...a) => fetch(...a),
    // the phone in a cave: no retrying on a timer while the server is out of reach, and fewer wake-ups with signal
    ...(phone.on ? { holdOffline: true, holdHeartbeatMs: HOLD_HEARTBEAT_MS, pollMs: 10_000, flushMs: 1_000, canTry: () => !noNetwork() } : {}),
    engine: {
      roomId: engine.roomId,
      setRoomId: (id) => {
        const r = engine.setRoomId(id);
        if (r === 'ok') {
          changed();
          void keepOnShelf(); // kept now, not at the next edit: a reload must find the same room
        }
        return r;
      },
      outbox: engine.syncOutbox,
      apply: engine.syncApply, // the client calls `changed` (once after catch-up, then per entry)
      snapshot: engine.syncSnapshot,
      load: (ops) => {
        const r = engine.syncLoad(ops);
        changed();
        return r;
      },
    },
    changed: () => changed(), // the views re-read, and the shelf keeps what arrived
    label: caveLabel,
    device: dev,
    headers,
    loadKeySeen: keySeen.load,
    saveKeySeen: keySeen.save,
    loadPending: pendingEntries.load,
    savePending: pendingEntries.save,
    saveQuarantine: quarantinedEntries.save,
    loadSynced: syncedHash.load,
    saveSynced: syncedHash.save,
    onUploading: (on) => {
      // counted once per start, so a client that was closed mid-send still takes its own away and no one else's
      if (on && current === client && !counting) (counting = true), sendsChanged(1);
      else if (!on && counting) (counting = false), sendsChanged(-1);
    },
    onStatus: (s, reason) => {
      if (current !== client) return;
      room.status = s;
      room.reason = reason ?? '';
      if (reason) console.warn('[rooms]', reason);
    },
    onRole: (role) => {
      if (current !== client) return;
      room.role = role;
      setWatchLock(role === 'watcher');
    },
    onInfo: (message) => {
      if (current !== client) return;
      room.info = message;
      if (infoTimer) clearTimeout(infoTimer);
      infoTimer = setTimeout(() => (room.info = ''), 10_000);
    },
  });
  current = client;
  // live presence for as long as this client is the open room: who else is here, and their pointers
  const access: ServerAccess = { base: BASE, fetch: (...a) => fetch(...a), device: dev, headers, loadKeySeen: keySeen.load, saveKeySeen: keySeen.save };
  stopPresence?.();
  stopPresence = startPresence({
    post: (cave, body) => callServer(access, 'POST', `/api/caves/${cave}/presence`, body),
    cave: () => (current === client ? engine.roomId() : ''),
    // not on the phone: it is for work in the cave, offline; it syncs edits once it has signal, and live presence and
    // chat are for the desktop and web app
    ready: () => current === client && room.status === 'synced' && !phone.on,
  });
  await client.open();
}

/** Stops syncing (the cave is closing, or another is opening). */
let stopPresence: (() => void) | null = null;
function closeRoom(): void {
  generation++;
  stopPresence?.();
  stopPresence = null;
  current?.stop();
  current = null;
  if (deviceRetry) clearTimeout(deviceRetry);
  deviceRetry = null;
  waitingForDevice = '';
  room.status = '';
  room.reason = '';
  room.role = '';
  setWatchLock(false);
}

/** How often the phone, holding in a cave, tries the server anyway (signal coming back tries at once). */
const HOLD_HEARTBEAT_MS = 5 * 60_000;

/** Signal may be back (the phone says it is online, or the app is on screen again): sync now instead of waiting. */
/** The person asks to try the server now (the phone's offline cloud was tapped): sync wakes whatever the phone says. */
export function tryServerNow() {
  current?.wake();
  if (waitingForDevice && memberNow() === waitingForDevice) void startClient(waitingForDevice, generation);
}

function signalMayBeBack() {
  if (typeof navigator !== 'undefined' && navigator.onLine === false) return;
  current?.wake();
  if (waitingForDevice && memberNow() === waitingForDevice) void startClient(waitingForDevice, generation);
}

/** Watches for caves opening (and the account) and keeps one room open to match. Call once. */
export function startRooms(): () => void {
  // A device signed in elsewhere may be waiting for keys this one has: hand them on now and then, not only on open
  // (not on a phone that cannot reach the server: that waits for signal like everything else).
  const sweep = setInterval(() => !(phone.on && room.status === 'offline') && void handOnKeys(), 10 * 60_000);
  const onVisible = () => document.visibilityState === 'visible' && signalMayBeBack();
  addEventListener('online', signalMayBeBack);
  document.addEventListener('visibilitychange', onVisible);
  return $effect.root(() => {
    $effect(() => {
      const n = cave.opened;
      const has = cave.hasCave;
      const phase = account.phase;
      const who = account.member;
      const member = phase === 'ready' || phase === 'offline' ? (who?.id ?? '') : '';
      untrack(() => {
        if (member && member !== sweptFor) {
          sweptFor = member;
          void handOnKeys();
        }
        const want = has && member !== '' && n !== roomless;
        const key = want ? `${n}|${member}` : '';
        // the account reached the server again (back online): the open cave's sync tries now, not at its next check
        if (phase === 'ready') current?.wake();
        if (key === lastKey) {
          // Still the same cave and member: if this device is not registered yet, the account changing
          // (back online, signed in again) is the moment to try again.
          if (want && waitingForDevice === member) void startClient(member, generation);
          return;
        }
        lastKey = key;
        if (want) void openRoom(member);
        else closeRoom();
      });
    });
    return () => {
      clearInterval(sweep);
      removeEventListener('online', signalMayBeBack);
      document.removeEventListener('visibilitychange', onVisible);
      closeRoom();
    };
  });
}
