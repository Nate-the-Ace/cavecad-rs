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
// Manual sync (Nathan, 2026-12-23): live push is on hold. Ops made on a phone wait in its store; the instruments phone
// (the hub) taps Sync, which sends `sync` and `have` to every linked phone; each answers with its own `have`, so both sides
// send what the other lacks and the hub relays what it gets to the other phones in the same round. A phone joining a hub
// still catches up once on link up (it asked to join). `live: true` brings the old push back for comparison.
//
// Sync stops (all phones brought together): live push carries ops while a link is up, but nothing depends on it. Each
// ping carries the sender's op count and a digest of its sorted hashes, so either side can tell "this peer holds exactly
// what I hold" (`same`); the hub ticks phones off and `allSame` says every linked phone has everything. Hub and spoke is
// enough: the hub relays what each client sends to the others, so all converge through it.

/** What the exchange needs from the cave engine (the same hooks the server rooms use, `room-client.ts`). */
export type SpikeEngine = { outbox(): string; apply(ops: string): number; snapshot(): string; load(ops: string): string };

export type Msg =
  | { t: 'have'; cave: string; tag: string; hashes: string[]; room?: string; about?: About }
  | { t: 'look'; tag: string }
  | { t: 'want-file' }
  | { t: 'file'; cave: string; b64: string }
  | { t: 'no-file' }
  | { t: 'synced'; sent: number }
  | { t: 'ops'; ops: unknown[] }
  | { t: 'want-cave' }
  | { t: 'sync' }
  | { t: 'cave'; cave: string; ops: unknown[] }
  | { t: 'ping'; rssi: number | null; n: number; count: number; digest: string; trip?: string; holder?: string }
  /** The hub says who holds that phone now, on which trip. */
  | { t: 'hold'; trip: string; holder: string };

/** What a hub says of its trip, for a phone with no cave open to choose by. */
export type About = { name: string; trip: string; tripName: string };

/** A trip a looking phone has heard: the hub's cave (its file id, and its account id where it has one). */
export type Invite = { link: string; tag: string; cave: string; room: string; about: About | null };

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
  /** Who holds the other phone (a caver's id, from its pings), '' until known. */
  holder: string;
  /** Since when `same` has held (null while it does not). */
  sameSince: number | null;
  /** When this round began (link up, or the last Sync), and the counters then: a meeting reports only this round. */
  roundAt: number;
  roundBase: { opsIn: number; opsOut: number; bytesIn: number; bytesOut: number };
};

/** One meeting's catch-up, as `onMeeting` gets it. */
export type Meeting = {
  link: string;
  peer: string;
  opsIn: number;
  opsOut: number;
  bytesIn: number;
  bytesOut: number;
  /** Round start (link up or Sync) to the other side's `synced`. */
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
  /** The cave's account (room) id, '' without one. A cave each device fetched from the account has a file id of its own
   *  on every one of them, so either id being the same makes it the same cave. */
  room?: () => string;
  /** What this hub says of its trip. */
  about?: () => About;
  /** A client with no cave open: it only listens for hubs (`onInvite`) until `enter`. */
  looking?: boolean;
  onInvite?: (i: Invite) => void;
  /** A looking phone without the cave asks for it: the cave file as base64, or null when the person here said no. */
  giveFile?: (link: string, tag: string) => Promise<string | null>;
  /** The hub's answer to `askFile`: the file, or null for a no. */
  onFile?: (link: string, b64: string | null) => void;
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
  /** Push new ops to linked phones as they are made (default false: they wait for Sync). */
  live?: boolean;
  /** Read what this phone holds from the engine's whole cave each time it is needed, and never drain the outbox (the
   *  real app: a server room may own the outbox). Default false: the test screen drains the outbox. */
  fromSnapshot?: boolean;
  /** A client holding another cave takes the hub's (default true: throwaway test caves). False in the real app: the
   *  link is refused and `onOtherCave` says so; nobody's cave is replaced. */
  adopt?: boolean;
  onOtherCave?: (link: string, theirs: string) => void;
  /** The trip this phone is on (a hub tells it with each ping, so the others join that trip). */
  trip?: () => string;
  /** Who holds this phone (told with each ping). */
  holder?: () => string;
  /** The hub gave this phone to someone. */
  onHold?: (trip: string, holder: string) => void;
  /** The hub's trip, with each of its pings (a client only). */
  onTrip?: (trip: string) => void;
  /** The engine's edit count: with `fromSnapshot`, the cave is read again only when it moved. */
  revision?: () => number;
};

export class PeerExchange {
  /** hash -> op JSON */
  readonly store = new Map<string, string>();
  readonly links = new Map<string, LinkStats>();
  cave: string;
  /** Push as made (see `ExchangeOptions.live`); the test screen switches it. */
  live: boolean;
  private o: ExchangeOptions;
  private now: () => number;
  private digestCache: { size: number; digest: string } | null = null;
  private seenRevision: number | undefined = undefined;
  /** No cave open here: hubs are only listened to. */
  private looking: boolean;
  /** Links whose other phone is only looking: it holds no cave yet, so no Sync waits for it. */
  readonly lookers = new Map<string, string>();
  /** Lookers whose request is before the person now. */
  private asked = new Set<string>();

  constructor(o: ExchangeOptions) {
    this.o = o;
    this.cave = o.cave;
    this.live = o.live ?? false;
    this.looking = o.looking ?? false;
    this.now = o.now ?? Date.now;
    this.reseed();
  }

  /** Forgets the store and refills it from the engine's whole cave (after a load). */
  reseed(): void {
    this.store.clear();
    this.digestCache = null;
    if (!this.o.fromSnapshot) this.o.engine.outbox(); // what was pending is in the snapshot too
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
    const on = this.joined();
    return on.length > 0 && on.every((l) => l.same);
  }

  /** The links that hold a cave (not the phones still looking). */
  joined(): LinkStats[] {
    return [...this.links.values()].filter((l) => !this.lookers.has(l.id));
  }

  private sameCave(m: { cave: string; room?: string }): boolean {
    const room = this.o.room?.() ?? '';
    return m.cave === this.cave || (!!room && m.room === room);
  }

  /** The phone that was looking now has the hub's cave open: it holds `cave` and syncs from here on. */
  enter(link: string, cave: string): void {
    this.looking = false;
    this.cave = cave;
    this.seenRevision = undefined;
    this.reseed();
    if (this.links.has(link)) this.sendMsg(link, this.have());
  }

  /** Asks the hub for its cave (this phone does not have it); the person there answers. */
  askFile(link: string): void {
    this.sendMsg(link, { t: 'want-file' });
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
    if (this.o.fromSnapshot) this.flush();
    const room = this.o.room?.() ?? '';
    const about = this.o.about?.();
    return { t: 'have', cave: this.cave, tag: this.o.tag ?? '', hashes: [...this.store.keys()], ...(room ? { room } : {}), ...(about ? { about } : {}) };
  }

  linkUp(id: string, role: 'hub' | 'client', foundAt: number | null = null): void {
    const t = this.now();
    this.links.set(id, { id, role, upAt: t, lastHeard: t, opsSent: 0, opsReceived: 0, bytesSent: 0, bytesReceived: 0, rssi: null, peerRssi: null, caughtUp: false, peerTag: '', holder: '', foundAt, syncedAt: null, same: false, sameSince: null, roundAt: t, roundBase: { opsIn: 0, opsOut: 0, bytesIn: 0, bytesOut: 0 } });
    this.log(`link up ${id} as ${role}`);
    this.sendMsg(id, this.looking ? { t: 'look', tag: this.o.tag ?? '' } : this.have());
  }

  linkDown(id: string, reason: string): void {
    const l = this.links.get(id);
    if (!l) return;
    this.links.delete(id);
    this.lookers.delete(id);
    this.asked.delete(id);
    this.log(`link down ${id} (${reason}) after ${((this.now() - l.upAt) / 1000).toFixed(1)} s, silent ${((this.now() - l.lastHeard) / 1000).toFixed(1)} s, sent ${l.opsSent} ops, got ${l.opsReceived}`);
  }

  /** Takes the engine's new local ops into the store; pushes them to every link only when `live`. The count taken. */
  flush(): number {
    if (this.o.fromSnapshot) {
      const rev = this.o.revision?.();
      if (rev !== undefined && rev === this.seenRevision) return 0;
      this.seenRevision = rev;
      const before = this.store.size;
      for (const op of JSON.parse(this.o.engine.snapshot()) as unknown[]) this.keep(op);
      return this.store.size - before;
    }
    const fresh: unknown[] = [];
    for (const op of JSON.parse(this.o.engine.outbox()) as unknown[]) if (this.keep(op)) fresh.push(op);
    // A link not caught up yet gets these in its answer to `have` (or holds another cave).
    if (fresh.length && this.live) for (const l of this.links.values()) if (l.caughtUp) this.sendMsg(l.id, { t: 'ops', ops: fresh });
    return fresh.length;
  }

  private startRound(l: LinkStats): void {
    l.roundAt = this.now();
    l.roundBase = { opsIn: l.opsReceived, opsOut: l.opsSent, bytesIn: l.bytesReceived, bytesOut: l.bytesSent };
    l.syncedAt = null;
    l.foundAt = null; // discovery-to-done is the first round's number only
  }

  /** The instruments phone's Sync: every linked phone and this one swap what the other lacks. The links asked. */
  syncNow(): number {
    this.flush();
    for (const l of this.joined()) {
      this.startRound(l);
      this.sendMsg(l.id, { t: 'sync' }); // first, so the other phone starts its round before answering our `have`
      this.sendMsg(l.id, this.have());
    }
    this.log(`sync: asked ${this.links.size} phone(s), holding ${this.store.size} ops`);
    return this.joined().length;
  }

  ping(n: number): void {
    if (this.looking) {
      for (const l of this.links.values()) this.sendMsg(l.id, { t: 'look', tag: this.o.tag ?? '' }); // still here, still looking
      return;
    }
    if (this.o.fromSnapshot) this.flush();
    const count = this.store.size;
    const digest = this.digest();
    const trip = this.o.trip?.() || undefined;
    const holder = this.o.holder?.() || undefined;
    for (const l of this.links.values()) this.sendMsg(l.id, { t: 'ping', rssi: l.rssi, n, count, digest, ...(l.role === 'hub' && trip ? { trip } : {}), ...(holder ? { holder } : {}) });
  }

  /** Says who holds the phone on `link` (the hub's to say). */
  hold(link: string, trip: string, holder: string): void {
    const l = this.links.get(link);
    if (l?.role !== 'hub' || !l.caughtUp) return;
    l.holder = holder;
    this.sendMsg(link, { t: 'hold', trip, holder });
  }

  setRssi(id: string, rssi: number): void {
    const l = this.links.get(id);
    if (l) l.rssi = rssi;
  }

  private answer(id: string, b64: string | null): void {
    this.asked.delete(id);
    if (this.links.has(id)) this.sendMsg(id, b64 === null ? { t: 'no-file' } : { t: 'file', cave: this.cave, b64 });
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
    if (this.looking) {
      // no cave here: only what a hub says of itself, and its answer to a request for the cave
      if (m.t === 'have' && l.role === 'client') {
        l.peerTag = m.tag ?? '';
        this.o.onInvite?.({ link: id, tag: l.peerTag, cave: m.cave, room: m.room ?? '', about: m.about ?? null });
      } else if (m.t === 'file') this.o.onFile?.(id, m.b64);
      else if (m.t === 'no-file') this.o.onFile?.(id, null);
      return;
    }
    switch (m.t) {
      case 'look':
        l.peerTag = m.tag ?? '';
        if (!this.lookers.has(id)) this.log(`${m.tag || id} is looking for a trip`);
        this.lookers.set(id, l.peerTag);
        return;
      case 'want-file': {
        if (l.role !== 'hub' || !this.o.giveFile || this.asked.has(id)) return;
        this.asked.add(id);
        void this.o.giveFile(id, l.peerTag).then(
          (b64) => this.answer(id, b64),
          () => this.answer(id, null),
        );
        return;
      }
      case 'file':
      case 'no-file':
        return;
      case 'have': {
        l.peerTag = m.tag ?? '';
        const wasLooking = this.lookers.delete(id);
        if (!this.sameCave(m)) {
          if (this.o.adopt === false) {
            this.log(`${m.tag || id} holds another cave (${m.cave}); this phone holds ${this.cave}: not syncing`);
            this.o.onOtherCave?.(id, m.cave);
            return;
          }
          if (l.role === 'client') {
            this.log(`hub holds cave ${m.cave}, this phone ${this.cave}: taking the hub's`);
            this.sendMsg(id, { t: 'want-cave' });
          }
          // a hub ignores a client's other cave: the client will ask for this one
          return;
        }
        if (this.o.fromSnapshot) this.flush(); // edits made since the last look
        if (wasLooking) this.sendMsg(id, this.have()); // it had no cave when this one last said what it holds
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
          opsIn: l.opsReceived - l.roundBase.opsIn,
          opsOut: l.opsSent - l.roundBase.opsOut,
          bytesIn: l.bytesReceived - l.roundBase.bytesIn,
          bytesOut: l.bytesSent - l.roundBase.bytesOut,
          seconds: (t - l.roundAt) / 1000,
          fromFound: l.foundAt === null ? null : (t - l.foundAt) / 1000,
          at: t,
        };
        this.log(`synced with ${meeting.peer}: in ${meeting.opsIn} ops ${meeting.bytesIn} B, out ${meeting.opsOut} ops ${meeting.bytesOut} B, ${meeting.seconds.toFixed(2)} s from round start${meeting.fromFound === null ? '' : `, ${meeting.fromFound.toFixed(2)} s from discovery`}`);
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
      case 'sync':
        // The hub's Sync (its `have` follows): answer with this phone's, so the hub sends what this one lacks.
        this.startRound(l);
        this.flush();
        this.sendMsg(id, this.have());
        return;
      case 'want-cave':
        if (this.o.adopt === false) return;
        this.sendMsg(id, { t: 'cave', cave: this.cave, ops: JSON.parse(this.o.engine.snapshot()) as unknown[] });
        return;
      case 'cave': {
        if (l.role !== 'client' || this.o.adopt === false) return;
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
      case 'hold':
        if (l.role === 'client' && l.caughtUp) this.o.onHold?.(m.trip, m.holder);
        return;
      case 'ping': {
        l.peerRssi = m.rssi;
        l.holder = m.holder ?? '';
        const same = m.count === this.store.size && m.digest === this.digest();
        if (same && !l.same) {
          l.sameSince = this.now();
          this.log(`${l.peerTag || id} holds the same ${m.count} ops (${((l.sameSince - l.upAt) / 1000).toFixed(1)} s after link up)`);
        }
        if (!same) l.sameSince = null;
        l.same = same;
        if (l.role === 'client' && l.caughtUp && m.trip) this.o.onTrip?.(m.trip);
        return;
      }
    }
  }
}
