// SPIKE (2026-12-23): the op exchange that rides the phone-to-phone Bluetooth link (tauri-plugin-peer-link). Pure:
// the engine and the link's send are passed in, so `tests/peerspike.check.ts` runs phones against each other in one
// process. Not the shipped design; it is here to learn what the link carries in a cave.
//
// Every op this phone holds is kept by its content hash (the op's JSON, hashed). On link up each side sends `have`
// (its cave id and every hash); the other answers with the ops missing from that list. Ops made here (the engine's
// outbox) are pushed to every link at once; ops received and new here are applied and passed on to the other links
// (the hub relays between its clients; hashes stop loops). Pings carry the sender's RSSI reading (a hub cannot read
// one) and keep "time since last message" honest. A client whose cave is not the hub's asks for the hub's (`want-cave`)
// and loads it in place of its own: the test caves are throwaway.
//
// Phones are apart most of a trip (rock and distance), so what matters is the meeting: a full sync at the entrance, then a
// catch-up whenever two phones come back in range. After answering `have` each side sends `synced`; the side that hears
// it has everything the other held, and the meeting's numbers (ops and bytes each way, seconds from link up, and from
// discovery where the caller knows it) go to `onMeeting`.
//
// Sync stops (all phones brought together): live push carries ops while a link is up, but nothing depends on it. Each
// ping carries the sender's op count and a digest of its sorted hashes, so either side can tell "this peer holds exactly
// what I hold" (`same`); the hub ticks phones off and `allSame` says every linked phone has everything. Hub and spoke is
// enough: the hub relays what each client sends to the others, so all converge through it.

/** What the exchange needs from the cave engine (the same hooks the server rooms use, `room-client.ts`). */
export type SpikeEngine = { outbox(): string; apply(ops: string): number; snapshot(): string; load(ops: string): string };

export type Msg =
  | { t: 'have'; cave: string; tag: string; hashes: string[] }
  | { t: 'synced'; sent: number }
  | { t: 'ops'; ops: unknown[] }
  | { t: 'want-cave' }
  | { t: 'cave'; cave: string; ops: unknown[] }
  | { t: 'ping'; rssi: number | null; n: number; count: number; digest: string };

export type LinkStats = {
  id: string;
  role: 'hub' | 'client';
  upAt: number;
  lastHeard: number;
  opsSent: number;
  opsReceived: number;
  bytesSent: number;
  bytesReceived: number;
  /** This side's reading of the link (clients only). */
  rssi: number | null;
  /** The other side's reading, from its pings. */
  peerRssi: number | null;
  /** The other side's `have` was read and holds this cave: ops may flow both ways. */
  caughtUp: boolean;
  /** The other phone's tag (from its `have`), '' until then. */
  peerTag: string;
  /** When this phone first heard of the other (a client's scan found the hub); null when unknown (a hub). */
  foundAt: number | null;
  /** When the other side's `synced` arrived (this meeting's catch-up done); null before. */
  syncedAt: number | null;
  /** The other side's last ping said it holds exactly this phone's set of ops (count and digest agree). */
  same: boolean;
  /** Since when `same` has held (null while it does not). */
  sameSince: number | null;
};

/** One meeting's catch-up, as `onMeeting` gets it. */
export type Meeting = {
  link: string;
  peer: string;
  opsIn: number;
  opsOut: number;
  bytesIn: number;
  bytesOut: number;
  /** Link up to the other side's `synced`. */
  seconds: number;
  /** Discovery to `synced` (clients; null on a hub). */
  fromFound: number | null;
  at: number;
};

/** A 53-bit content hash (cyrb53) as hex: fast, synchronous, plenty for a few thousand ops. */
export function hashOf(text: string): string {
  let h1 = 0xdeadbeef ^ 0;
  let h2 = 0x41c6ce57 ^ 0;
  for (let i = 0; i < text.length; i++) {
    const c = text.charCodeAt(i);
    h1 = Math.imul(h1 ^ c, 2654435761);
    h2 = Math.imul(h2 ^ c, 1597334677);
  }
  h1 = Math.imul(h1 ^ (h1 >>> 16), 2246822507) ^ Math.imul(h2 ^ (h2 >>> 13), 3266489909);
  h2 = Math.imul(h2 ^ (h2 >>> 16), 2246822507) ^ Math.imul(h1 ^ (h1 >>> 13), 3266489909);
  return (4294967296 * (2097151 & h2) + (h1 >>> 0)).toString(16).padStart(14, '0');
}

export type ExchangeOptions = {
  engine: SpikeEngine;
  /** Sends one message on a link (the plugin chunks it). */
  send: (link: string, text: string) => void;
  /** This phone's test cave id (kept by the caller). */
  cave: string;
  /** This phone's short tag (names its dummy stations and the phone in the other's summary). */
  tag?: string;
  /** A meeting's catch-up is done (the other side's `synced` arrived). */
  onMeeting?: (m: Meeting) => void;
  /** The cave id changed (this client took the hub's cave). */
  onCave?: (cave: string) => void;
  /** Ops from another phone were applied (redraw counts). */
  changed?: () => void;
  log?: (line: string) => void;
  now?: () => number;
};

export class PeerExchange {
  /** hash -> op JSON */
  readonly store = new Map<string, string>();
  readonly links = new Map<string, LinkStats>();
  cave: string;
  private o: ExchangeOptions;
  private now: () => number;
  private digestCache: { size: number; digest: string } | null = null;

  constructor(o: ExchangeOptions) {
    this.o = o;
    this.cave = o.cave;
    this.now = o.now ?? Date.now;
    this.reseed();
  }

  /** Forgets the store and refills it from the engine's whole cave (after a load). */
  reseed(): void {
    this.store.clear();
    this.digestCache = null;
    this.o.engine.outbox(); // what was pending is in the snapshot too
    for (const op of JSON.parse(this.o.engine.snapshot()) as unknown[]) this.keep(op);
  }

  private keep(op: unknown): string | null {
    const text = JSON.stringify(op);
    const h = hashOf(text);
    if (this.store.has(h)) return null;
    this.store.set(h, text);
    this.digestCache = null;
    return h;
  }

  /** A hash of every op hash this phone holds, sorted: equal digests and counts mean the same set of ops. */
  digest(): string {
    if (this.digestCache?.size !== this.store.size) this.digestCache = { size: this.store.size, digest: hashOf([...this.store.keys()].sort().join(',')) };
    return this.digestCache.digest;
  }

  /** Every linked phone holds exactly what this one holds (false with no links). */
  allSame(): boolean {
    return this.links.size > 0 && [...this.links.values()].every((l) => l.same);
  }

  private log(s: string) {
    this.o.log?.(s);
  }

  private sendMsg(link: string, m: Msg): void {
    const text = JSON.stringify(m);
    const l = this.links.get(link);
    if (l) {
      l.bytesSent += text.length;
      if (m.t === 'ops' || m.t === 'cave') l.opsSent += m.ops.length;
    }
    this.o.send(link, text);
  }

  private have(): Msg {
    return { t: 'have', cave: this.cave, tag: this.o.tag ?? '', hashes: [...this.store.keys()] };
  }

  linkUp(id: string, role: 'hub' | 'client', foundAt: number | null = null): void {
    const t = this.now();
    this.links.set(id, { id, role, upAt: t, lastHeard: t, opsSent: 0, opsReceived: 0, bytesSent: 0, bytesReceived: 0, rssi: null, peerRssi: null, caughtUp: false, peerTag: '', foundAt, syncedAt: null, same: false, sameSince: null });
    this.log(`link up ${id} as ${role}`);
    this.sendMsg(id, this.have());
  }

  linkDown(id: string, reason: string): void {
    const l = this.links.get(id);
    if (!l) return;
    this.links.delete(id);
    this.log(`link down ${id} (${reason}) after ${((this.now() - l.upAt) / 1000).toFixed(1)} s, silent ${((this.now() - l.lastHeard) / 1000).toFixed(1)} s, sent ${l.opsSent} ops, got ${l.opsReceived}`);
  }

  /** Pushes the engine's new local ops to every link. The count pushed. */
  flush(): number {
    const fresh: unknown[] = [];
    for (const op of JSON.parse(this.o.engine.outbox()) as unknown[]) if (this.keep(op)) fresh.push(op);
    // A link not caught up yet gets these in its answer to `have` (or holds another cave).
    if (fresh.length) for (const l of this.links.values()) if (l.caughtUp) this.sendMsg(l.id, { t: 'ops', ops: fresh });
    return fresh.length;
  }

  ping(n: number): void {
    const count = this.store.size;
    const digest = this.digest();
    for (const l of this.links.values()) this.sendMsg(l.id, { t: 'ping', rssi: l.rssi, n, count, digest });
  }

  setRssi(id: string, rssi: number): void {
    const l = this.links.get(id);
    if (l) l.rssi = rssi;
  }

  receive(id: string, text: string): void {
    const l = this.links.get(id);
    if (!l) return;
    l.lastHeard = this.now();
    l.bytesReceived += text.length;
    let m: Msg;
    try {
      m = JSON.parse(text) as Msg;
    } catch {
      this.log(`bad message on ${id} (${text.length} bytes)`);
      return;
    }
    switch (m.t) {
      case 'have': {
        l.peerTag = m.tag ?? '';
        if (m.cave !== this.cave) {
          if (l.role === 'client') {
            this.log(`hub holds cave ${m.cave}, this phone ${this.cave}: taking the hub's`);
            this.sendMsg(id, { t: 'want-cave' });
          }
          // a hub ignores a client's other cave: the client will ask for this one
          return;
        }
        const theirs = new Set(m.hashes);
        const missing: unknown[] = [];
        for (const [h, op] of this.store) if (!theirs.has(h)) missing.push(JSON.parse(op));
        l.caughtUp = true;
        this.log(`${id} holds ${m.hashes.length} ops; sending the ${missing.length} it lacks`);
        if (missing.length) this.sendMsg(id, { t: 'ops', ops: missing });
        this.sendMsg(id, { t: 'synced', sent: missing.length });
        return;
      }
      case 'synced': {
        const t = this.now();
        l.syncedAt = t;
        const meeting: Meeting = {
          link: id,
          peer: l.peerTag || id.slice(0, 8),
          opsIn: l.opsReceived,
          opsOut: l.opsSent,
          bytesIn: l.bytesReceived,
          bytesOut: l.bytesSent,
          seconds: (t - l.upAt) / 1000,
          fromFound: l.foundAt === null ? null : (t - l.foundAt) / 1000,
          at: t,
        };
        this.log(`synced with ${meeting.peer}: in ${meeting.opsIn} ops ${meeting.bytesIn} B, out ${meeting.opsOut} ops ${meeting.bytesOut} B, ${meeting.seconds.toFixed(2)} s from link up${meeting.fromFound === null ? '' : `, ${meeting.fromFound.toFixed(2)} s from discovery`}`);
        this.o.onMeeting?.(meeting);
        return;
      }
      case 'ops': {
        if (!l.caughtUp) return; // another cave's ops (its `have` came first on this link)
        l.opsReceived += m.ops.length;
        const fresh: unknown[] = [];
        for (const op of m.ops) if (this.keep(op)) fresh.push(op);
        if (!fresh.length) return;
        const applied = this.o.engine.apply(JSON.stringify(fresh));
        this.log(`got ${m.ops.length} ops from ${id}: ${fresh.length} new, ${applied} applied`);
        for (const o of this.links.values()) if (o.id !== id && o.caughtUp) this.sendMsg(o.id, { t: 'ops', ops: fresh });
        this.o.changed?.();
        return;
      }
      case 'want-cave':
        this.sendMsg(id, { t: 'cave', cave: this.cave, ops: JSON.parse(this.o.engine.snapshot()) as unknown[] });
        return;
      case 'cave': {
        if (l.role !== 'client') return;
        const r = this.o.engine.load(JSON.stringify(m.ops));
        if (r.startsWith('error')) {
          this.log(`could not load the hub's cave: ${r}`);
          return;
        }
        l.opsReceived += m.ops.length;
        this.cave = m.cave;
        this.reseed();
        for (const o of this.links.values()) o.caughtUp = o.id === id; // the hub's cave is the hub's; any other link must say `have` again
        this.o.onCave?.(m.cave);
        this.log(`took the hub's cave ${m.cave} (${m.ops.length} ops)`);
        this.sendMsg(id, this.have());
        this.o.changed?.();
        return;
      }
      case 'ping': {
        l.peerRssi = m.rssi;
        const same = m.count === this.store.size && m.digest === this.digest();
        if (same && !l.same) {
          l.sameSince = this.now();
          this.log(`${l.peerTag || id} holds the same ${m.count} ops (${((l.sameSince - l.upAt) / 1000).toFixed(1)} s after link up)`);
        }
        if (!same) l.sameSince = null;
        l.same = same;
        return;
      }
    }
  }
}
