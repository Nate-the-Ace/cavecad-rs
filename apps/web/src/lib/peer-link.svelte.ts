// Phone-to-phone sync in the real app (Nathan, 2026-12-23: manual for now). The instruments phone opens the link as
// hub; the other phones Join; the instruments phone taps Sync and every linked phone gets the new stations, shots and
// LRUDs (and sends back what it made). Rides the peer-link spike (`tauri-plugin-peer-link`, `peer-spike/exchange.ts`):
// both phones must hold the same cave (its file's id, or its account id); a phone holding another cave is refused, never
// replaced. A phone with no cave open looks for a trip by itself (`lookForTrips`, Nathan, 2026-12-31): it shows what the
// hubs near it say, and Join opens the cave it has or, when the person at the hub agrees, takes the cave from there.
// Native app on a phone only (`available`). Spike code: the shipped design is the cave-mode spec, decision 20.
import { autoSyncDue, STUCK_MS } from './auto-sync';
import { engine, loadEngine } from './engine';
import { cave, changed } from './cave.svelte';
import { isDesktop, peerLink } from './desktop';
import { isMobile } from './deliver-file';
import { caveMode, crew, joinTrip, openReady, setKept } from './cave-mode.svelte';
import { whoIsHere } from './identity';
import { PeerExchange, type Invite, type Meeting } from './peer-spike/exchange';
import { ask } from './ask';
import { caveIdOf, shelf } from './shelf.svelte';
import { noteIncoming } from './shot-review.svelte';

export type PeerRow = { id: string; name: string; role: 'hub' | 'client'; caughtUp: boolean; same: boolean; rssi: number | null; syncedAt: number | null; holder: string };

export const peer = $state({
  mode: 'off' as 'off' | 'look' | 'hub' | 'client',
  /** The trips heard while looking. */
  invites: [] as Invite[],
  /** The link of the trip being joined, '' for none, and whether the other person is being asked for the cave. */
  joining: '',
  asking: false,
  /** The native link's state: idle, advertising, scanning, connecting, linked, off. */
  state: 'idle',
  detail: '',
  error: '',
  links: [] as PeerRow[],
  /** The last sync's result in words ("Synced with Ari · 12 in, 3 out"), '' before one. */
  last: '',
  /** When this phone last synced with each other phone, by name. */
  lastSync: {} as Record<string, number>,
  /** A Sync was tapped and not every linked phone has answered yet. */
  syncing: false,
  /** Every linked phone holds exactly what this one holds (from their pings). */
  allSame: false,
});

/** Only the native app on a phone or tablet has the radio (an iPad calls itself a Mac: `isMobile` knows). */
export const available = (): boolean => isDesktop() && isMobile();

let ex: PeerExchange | null = null;
/** Whose message is being taken in now (its ops' changes are flagged under that name). */
let from = 'another phone';
let timer: ReturnType<typeof setInterval> | null = null;
let pingTimer: ReturnType<typeof setInterval> | null = null;
let pings = 0;
let pendingSync = new Set<string>();

function short(): string {
  const who = whoIsHere();
  return who ? who.split(/\s+/)[0].slice(0, 16) : 'Phone';
}

function rows(): void {
  if (!ex) return void (peer.links = []);
  peer.links = ex.joined().map((l) => ({ id: l.id, name: l.peerTag || 'Phone', role: l.role, caughtUp: l.caughtUp, same: l.same, rssi: l.rssi ?? l.peerRssi, syncedAt: l.syncedAt, holder: l.holder }));
  peer.allSame = ex.allSame();
}

function meeting(m: Meeting): void {
  peer.lastSync = { ...peer.lastSync, [m.peer]: m.at };
  peer.last = `Synced with ${m.peer} · ${m.opsIn} in, ${m.opsOut} out · ${m.seconds.toFixed(1)} s`;
  pendingSync.delete(m.link);
  if (!pendingSync.size) peer.syncing = false;
}

const toBase64 = (b: Uint8Array): string => {
  let s = '';
  for (let i = 0; i < b.length; i += 0x8000) s += String.fromCharCode(...b.subarray(i, i + 0x8000));
  return btoa(s);
};

export const tripHere = (): string => (caveMode.ready ? caveMode.trip : cave.trip || caveMode.trip);

/** A phone without this cave asks for it: only the person here may hand it over. */
async function giveFile(_link: string, tag: string): Promise<string | null> {
  if (!(await ask(`Give ${cave.name || 'this cave'} to ${tag || 'a phone'}? They are asking to join your trip.`))) return null;
  const { caveBytes } = await import('./files');
  return toBase64(await caveBytes(false, false));
}

// ---- Roles: who holds each phone and what they draw (Nathan, 2026-12-31) ----
// What a caver draws is in the cave; who holds a phone is the phone's own, so the hub sends it that.

/** Who the hub gave this phone to, until this phone knows that caver and is on that trip. */
let given: { trip: string; holder: string } | null = null;
let roleTimer: ReturnType<typeof setTimeout> | undefined;

function takeHold(): void {
  if (!given || caveMode.trip !== given.trip || !crew(given.trip).some((m) => m.caver === given?.holder)) return;
  setKept({ holder: given.holder });
  given = null;
  ex?.ping(++pings); // the hub sees it at once
}

/** The X1 device gives a linked phone to a caver. */
export function giveTo(link: string, caver: string): void {
  ex?.hold(link, tripHere(), caver);
  rows();
  rolesChanged(); // the caver may be new to that phone
}

/** The team or what someone draws changed at the X1 device: the phones get it without a tap on Sync. */
export function rolesChanged(): void {
  clearTimeout(roleTimer);
  if (peer.mode === 'hub') roleTimer = setTimeout(syncPeers, 500); // several taps are one sync
}

function makeExchange(looking = false): PeerExchange {
  return new PeerExchange({
    // another phone's ops: the shots they change are flagged first (who changed what, for Look and Revert)
    engine: { outbox: engine.syncOutbox, apply: (ops) => (noteIncoming(ops, from), engine.syncApply(ops)), snapshot: engine.syncSnapshot, load: engine.syncLoad },
    cave: engine.caveId(),
    tag: short(),
    looking,
    room: () => engine.roomId(),
    about: () => ({ name: cave.name || 'Untitled cave', trip: tripHere(), tripName: engine.notebookTrips().find((t) => t.id === tripHere())?.name ?? '' }),
    onInvite: (i) => (peer.invites = [...peer.invites.filter((x) => x.link !== i.link), i]),
    giveFile,
    onFile: (link, b64) => void gotFile(link, b64),
    fromSnapshot: true,
    adopt: false,
    revision: engine.revision,
    send: (link, text) => void peerLink('send', { link, text }).catch((e) => (peer.error = `Send failed: ${e}`)),
    onMeeting: meeting,
    onOtherCave: () => (peer.error = 'Another cave is open on that phone: open the same cave on both'),
    changed: () => (changed(), takeHold()),
    holder: () => caveMode.holder,
    onHold: (trip, holder) => ((given = { trip, holder }), takeHold()),
    trip: tripHere,
    onTrip: joinTrip,
    log: (s) => console.info(`[peer] ${s}`),
  });
}

async function poll(): Promise<void> {
  let r: { state: string; events: Record<string, unknown>[] };
  try {
    r = (await peerLink('poll')) as typeof r;
  } catch (e) {
    peer.error = String(e);
    return;
  }
  for (const e of r.events) {
    const link = String(e.link ?? '');
    switch (e.e) {
      case 'state':
        peer.state = String(e.state);
        peer.detail = String(e.detail ?? '');
        break;
      case 'up':
        ex?.linkUp(link, e.role === 'hub' ? 'hub' : 'client');
        break;
      case 'down':
        ex?.linkDown(link, String(e.reason));
        peer.invites = peer.invites.filter((i) => i.link !== link);
        if (peer.joining === link && peer.mode === 'look') Object.assign(peer, { joining: '', asking: false, error: 'The link was lost. Stand closer and join again.' });
        pendingSync.delete(link);
        if (!pendingSync.size) peer.syncing = false;
        break;
      case 'msg':
        from = ex?.links.get(link)?.peerTag || 'another phone';
        ex?.receive(link, String(e.text));
        takeHold(); // its trip may have just changed
        break;
      case 'rssi':
        ex?.setRssi(link, Number(e.rssi));
        break;
      case 'log':
        console.info(`[peer native] ${e.text}`);
        break;
    }
  }
  peer.state = r.state;
  rows();
}

/** A phone with no cave open looks for trips to join, until a cave is opened or `stopLooking`. */
export async function lookForTrips(): Promise<void> {
  if (!available()) return;
  await loadEngine(); // the shelf is on screen before the engine is
  if (peer.mode === 'off' && !cave.hasCave) await startPeer('look');
}

export async function stopLooking(): Promise<void> {
  if (peer.mode === 'look' && !peer.joining) await stopPeer();
}

/** Joins a trip that was heard: opens its cave (asking the hub for it when this phone has none), then syncs. */
export async function joinHeard(i: Invite): Promise<void> {
  if (!ex || peer.joining) return;
  Object.assign(peer, { joining: i.link, asking: false, error: '' });
  let id = '';
  for (const r of shelf.records) {
    if ((i.room && r.roomId === i.room) || (await caveIdOf(r)) === i.cave) {
      id = r.id;
      break;
    }
  }
  if (!id) {
    peer.asking = true;
    ex?.askFile(i.link);
    return;
  }
  const { openKept } = await import('./caves');
  await joined(i, await openKept(id));
}

async function gotFile(link: string, b64: string | null): Promise<void> {
  const i = peer.invites.find((x) => x.link === link);
  if (!i || peer.joining !== link || !peer.asking) return; // not asked for
  peer.asking = false;
  if (b64 === null) return void Object.assign(peer, { joining: '', error: `${i.tag || 'They'} did not share the cave` });
  const { openFromPeer } = await import('./caves');
  await joined(i, await openFromPeer(Uint8Array.from(atob(b64), (c) => c.charCodeAt(0))));
}

/** The hub's cave is open here now: on to Get ready as a joining phone, while the sync brings it up to date. */
async function joined(i: Invite, problem: string | null): Promise<void> {
  const right = cave.hasCave && (engine.caveId() === i.cave || (!!i.room && engine.roomId() === i.room));
  peer.joining = '';
  if (problem || !right || !ex) return void (peer.error = problem || peer.error || 'That cave could not be opened here');
  peer.mode = 'client';
  peer.invites = [];
  setKept({ primary: false, ...(i.about?.trip ? { trip: i.about.trip } : {}) });
  openReady('phones');
  ex.enter(i.link, engine.caveId());
  rows();
}

/** Opens the link: `hub` on the instruments phone, `client` on the others, `look` on a phone with no cave open. */
export async function startPeer(as: 'look' | 'hub' | 'client'): Promise<void> {
  peer.error = '';
  await stopPeer();
  ex = makeExchange(as === 'look');
  try {
    if (as === 'hub') await peerLink('startHub', { name: `CaveCAD ${short()}`, saver: false });
    else await peerLink('join', { saver: false });
  } catch (e) {
    peer.error = String(e);
    ex = null;
    return;
  }
  peer.mode = as;
  timer = setInterval(() => {
    void poll();
  }, 200);
  // Pings carry each phone's op count and digest, so "up to date" is known without a Sync.
  pingTimer = setInterval(() => {
    ex?.ping(++pings);
    keepInStep();
  }, 3000);
}

export async function stopPeer(): Promise<void> {
  if (timer) clearInterval(timer);
  if (pingTimer) clearInterval(pingTimer);
  timer = pingTimer = null;
  if (peer.mode !== 'off') await peerLink('stop').catch(() => {});
  for (const id of [...(ex?.links.keys() ?? [])]) ex?.linkDown(id, 'stopped');
  ex = null;
  given = null;
  clearTimeout(roleTimer);
  pendingSync = new Set();
  Object.assign(peer, { mode: 'off', state: 'idle', detail: '', links: [], invites: [], joining: '', asking: false, syncing: false, allSame: false });
}

/** When the last sync that began by itself did, and when the running one began. */
let stepped = 0;
let began = 0;
/** Devices of a trip keep in step by themselves while they are near each other (Nathan, 2026-12-31): the X1's device
 *  starts a sync when a ping says another device holds something else, never while a line is being drawn. */
function keepInStep(): void {
  if (peer.mode !== 'hub') return;
  const now = Date.now();
  if (peer.syncing && now - began > STUCK_MS) peer.syncing = false; // a device walked off in the middle of one
  if (autoSyncDue({ syncing: peer.syncing, drawing: cave.gathering, behind: peer.links.some((l) => !l.same), since: now - stepped })) {
    stepped = now;
    syncPeers();
  }
}

/** The instruments phone's Sync: every linked phone and this one swap what the other lacks. */
export function syncPeers(): void {
  if (!ex || !ex.joined().length) return;
  peer.error = '';
  pendingSync = new Set(ex.joined().map((l) => l.id));
  peer.syncing = true;
  began = Date.now();
  ex.syncNow();
}

/** "3 min ago" for a last-synced time. */
export function ago(t: number | null | undefined, now = Date.now()): string {
  if (!t) return 'not yet';
  const s = Math.round((now - t) / 1000);
  if (s < 60) return 'just now';
  const m = Math.round(s / 60);
  return m < 60 ? `${m} min ago` : `${Math.floor(m / 60)} h ${m % 60} min ago`;
}
