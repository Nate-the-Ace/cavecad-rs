// Phone-to-phone sync in the real app (Nathan, 2026-12-23: manual for now). The instruments phone opens the link as
// hub; the other phones Join; the instruments phone taps Sync and every linked phone gets the new stations, shots and
// LRUDs (and sends back what it made). Rides the peer-link spike (`tauri-plugin-peer-link`, `peer-spike/exchange.ts`):
// both phones must hold the same cave (the cave file's id); a phone holding another cave is refused, never replaced.
// Native app on a phone only (`available`). Spike code: the shipped design is the cave-mode spec, decision 20.
import { engine } from './engine';
import { cave, changed } from './cave.svelte';
import { isDesktop, peerLink } from './desktop';
import { isMobile } from './deliver-file';
import { caveMode, joinTrip } from './cave-mode.svelte';
import { whoIsHere } from './identity';
import { PeerExchange, type Meeting } from './peer-spike/exchange';
import { noteIncoming } from './shot-review.svelte';

export type PeerRow = { id: string; name: string; role: 'hub' | 'client'; caughtUp: boolean; same: boolean; rssi: number | null; syncedAt: number | null };

export const peer = $state({
  mode: 'off' as 'off' | 'hub' | 'client',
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
  peer.links = [...ex.links.values()].map((l) => ({ id: l.id, name: l.peerTag || 'Phone', role: l.role, caughtUp: l.caughtUp, same: l.same, rssi: l.rssi ?? l.peerRssi, syncedAt: l.syncedAt }));
  peer.allSame = ex.allSame();
}

function meeting(m: Meeting): void {
  peer.lastSync = { ...peer.lastSync, [m.peer]: m.at };
  peer.last = `Synced with ${m.peer} · ${m.opsIn} in, ${m.opsOut} out · ${m.seconds.toFixed(1)} s`;
  pendingSync.delete(m.link);
  if (!pendingSync.size) peer.syncing = false;
}

function makeExchange(): PeerExchange {
  return new PeerExchange({
    // another phone's ops: the shots they change are flagged first (who changed what, for Look and Revert)
    engine: { outbox: engine.syncOutbox, apply: (ops) => (noteIncoming(ops, from), engine.syncApply(ops)), snapshot: engine.syncSnapshot, load: engine.syncLoad },
    cave: engine.caveId(),
    tag: short(),
    fromSnapshot: true,
    adopt: false,
    revision: engine.revision,
    send: (link, text) => void peerLink('send', { link, text }).catch((e) => (peer.error = `Send failed: ${e}`)),
    onMeeting: meeting,
    onOtherCave: () => (peer.error = 'Another cave is open on that phone: open the same cave on both'),
    changed: () => changed(),
    trip: () => (caveMode.ready ? caveMode.trip : cave.trip || caveMode.trip),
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
        pendingSync.delete(link);
        if (!pendingSync.size) peer.syncing = false;
        break;
      case 'msg':
        from = ex?.links.get(link)?.peerTag || 'another phone';
        ex?.receive(link, String(e.text));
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

/** Opens the link: `hub` on the instruments phone, `client` on the others. */
export async function startPeer(as: 'hub' | 'client'): Promise<void> {
  peer.error = '';
  await stopPeer();
  ex = makeExchange();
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
  pingTimer = setInterval(() => ex?.ping(++pings), 3000);
}

export async function stopPeer(): Promise<void> {
  if (timer) clearInterval(timer);
  if (pingTimer) clearInterval(pingTimer);
  timer = pingTimer = null;
  if (peer.mode !== 'off') await peerLink('stop').catch(() => {});
  for (const id of [...(ex?.links.keys() ?? [])]) ex?.linkDown(id, 'stopped');
  ex = null;
  pendingSync = new Set();
  Object.assign(peer, { mode: 'off', state: 'idle', detail: '', links: [], syncing: false, allSame: false });
}

/** The instruments phone's Sync: every linked phone and this one swap what the other lacks. */
export function syncPeers(): void {
  if (!ex || !ex.links.size) return;
  peer.error = '';
  pendingSync = new Set(ex.links.keys());
  peer.syncing = true;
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
