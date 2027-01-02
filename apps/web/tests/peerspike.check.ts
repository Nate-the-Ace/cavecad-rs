// The peer link spike's op exchange (src/lib/peer-spike/exchange.ts): phones on fake links, in one process. A hub and
// two clients converge on joining; after that nothing moves until the hub (the instruments phone) taps Sync, which swaps
// both ways and relays between its clients; a phone dropped and brought back catches up both ways; a client holding
// another cave takes the hub's; `live` brings back push-as-made.
import { PeerExchange, hashOf, type Meeting, type SpikeEngine } from '../src/lib/peer-spike/exchange.ts';

let bad = 0;
const ok = (c: boolean, m: string) => {
  if (!c) {
    bad++;
    console.log('FAIL', m);
  }
};

/** A fake cave: a set of op JSON strings; the outbox gives what was made here since the last call. */
type Fake = SpikeEngine & { make(tag: string): void; ops: Set<string> };
function fake(seed: string[] = []): Fake {
  const ops = new Set<string>(seed);
  let out: string[] = [];
  return {
    ops,
    make(tag) {
      const op = JSON.stringify({ id: tag, set: 'x' });
      ops.add(op);
      out.push(op);
    },
    outbox() {
      const o = out;
      out = [];
      return `[${o.join(',')}]`;
    },
    apply(text) {
      let n = 0;
      for (const op of JSON.parse(text) as unknown[]) {
        const s = JSON.stringify(op);
        if (!ops.has(s)) n++;
        ops.add(s);
      }
      return n;
    },
    snapshot: () => `[${[...ops].join(',')}]`,
    load(text) {
      ops.clear();
      for (const op of JSON.parse(text) as unknown[]) ops.add(JSON.stringify(op));
      out = [];
      return 'ok';
    },
  };
}

/** A radio: messages queue per direction and are delivered by `run`, in order, only while the link is up. */
type Phone = { name: string; eng: Fake; ex: PeerExchange };
const meetings: Meeting[] = [];
const queue: { from: string; to: string; text: string }[] = [];
const up = new Set<string>();
const key = (a: string, b: string) => [a, b].sort().join('|');
const phones = new Map<string, Phone>();
function phone(name: string, cave: string, seed: string[] = []): Phone {
  const eng = fake(seed);
  const ex = new PeerExchange({ engine: eng, cave, tag: name, send: (to, text) => queue.push({ from: name, to, text }), onMeeting: (m) => meetings.push({ ...m, at: 0, link: `${name}<-${m.link}` }) });
  const p = { name, eng, ex };
  phones.set(name, p);
  return p;
}
function connect(hub: Phone, client: Phone) {
  up.add(key(hub.name, client.name));
  hub.ex.linkUp(client.name, 'hub');
  client.ex.linkUp(hub.name, 'client');
}
function cut(hub: Phone, client: Phone) {
  up.delete(key(hub.name, client.name));
  hub.ex.linkDown(client.name, 'test');
  client.ex.linkDown(hub.name, 'test');
}
function run() {
  for (let i = 0; i < 10000 && queue.length; i++) {
    const m = queue.shift()!;
    if (!up.has(key(m.from, m.to))) continue; // lost in the air
    phones.get(m.to)!.ex.receive(m.from, m.text);
  }
}
const same = (a: Phone, b: Phone) => a.eng.ops.size === b.eng.ops.size && [...a.eng.ops].every((o) => b.eng.ops.has(o));

// the hash is stable and tells ops apart
ok(hashOf('{"a":1}') === hashOf('{"a":1}') && hashOf('{"a":1}') !== hashOf('{"a":2}'), 'hash stable and distinct');

const base = ['{"id":"cave","set":"name"}'];
const hub = phone('hub', 'C1', base);
const a = phone('a', 'C1', base);
const b = phone('b', 'C1', base);
hub.eng.make('h1');
a.eng.make('a1');
a.eng.make('a2');
hub.ex.flush();
a.ex.flush();
connect(hub, a);
connect(hub, b);
run();
ok(same(hub, a) && same(hub, b), 'catch-up on connect: everyone holds every op');
ok(b.eng.ops.has(JSON.stringify({ id: 'a1', set: 'x' })), 'b got a1 through the hub');

// each side of each link reports its meeting, with the other phone's tag and what came in
ok(meetings.length === 4, `four meeting reports on first contact (got ${meetings.length})`);
const aFromHub = meetings.find((m) => m.link === 'a<-hub');
ok(aFromHub?.peer === 'hub' && aFromHub.opsIn === 1, 'a heard 1 op from the hub (h1) in its meeting');
const hubFromA = meetings.find((m) => m.link === 'hub<-a');
ok(hubFromA?.peer === 'a' && hubFromA.opsIn === 2, 'the hub heard a1, a2 in its meeting with a');

// manual sync: ops made while linked wait until the hub taps Sync
b.eng.make('b1');
b.ex.flush();
hub.eng.make('h2');
hub.ex.flush();
run();
ok(!a.eng.ops.has(JSON.stringify({ id: 'b1', set: 'x' })) && !a.eng.ops.has(JSON.stringify({ id: 'h2', set: 'x' })), 'nothing moves before Sync');
meetings.length = 0;
ok(hub.ex.syncNow() === 2, 'Sync asks both linked phones');
run();
ok(a.eng.ops.has(JSON.stringify({ id: 'b1', set: 'x' })), 'Sync: a got b1 through the hub in the same round');
ok(same(hub, a) && same(a, b), 'Sync converges every phone');
const roundA = meetings.find((m) => m.link === 'a<-hub');
ok(roundA?.opsIn === 1 && meetings.find((m) => m.link === 'hub<-b')?.opsIn === 1, `a Sync meeting counts only that round (a got ${roundA?.opsIn})`);
meetings.length = 0;
hub.ex.syncNow();
run();
ok(meetings.filter((m) => m.link.startsWith('hub<-')).every((m) => m.opsIn === 0 && m.opsOut === 0), 'a Sync with nothing new moves no ops');

// a drops out; both sides keep working; back in range they catch up
cut(hub, a);
for (let i = 0; i < 5; i++) a.eng.make(`a-away-${i}`);
a.ex.flush();
hub.eng.make('h-while-away');
b.eng.make('b-while-away');
hub.ex.flush();
b.ex.flush();
run();
ok(!a.eng.ops.has(JSON.stringify({ id: 'b-while-away', set: 'x' })), 'nothing reaches a phone out of range');
meetings.length = 0;
connect(hub, a);
run();
ok(same(hub, a), 'back in range: the hub and a caught up both ways');
ok(!a.eng.ops.has(JSON.stringify({ id: 'b-while-away', set: 'x' })), "b's op waits at b for the next Sync");
const back = meetings.find((m) => m.link === 'a<-hub');
ok(back?.opsIn === 1 && meetings.find((m) => m.link === 'hub<-a')?.opsIn === 5, 'the catch-up meeting counts only what each lacked');
hub.ex.syncNow();
run();
ok(same(hub, a) && same(a, b), 'the next Sync brings everyone level');
ok(hub.ex.links.get('a')!.caughtUp && hub.ex.links.get('a')!.syncedAt !== null, 'the link says it is caught up');

// a message lost as the link drops is still caught up by the next have
a.eng.make('a-lost');
a.ex.flush(); // queued, but the link goes before it is delivered
cut(hub, a);
run();
connect(hub, a);
run();
ok(hub.eng.ops.has(JSON.stringify({ id: 'a-lost', set: 'x' })), 'a push lost in the air arrives on reconnect');

// a client holding another cave takes the hub's, then syncs both ways
const c = phone('c', 'OTHER', ['{"id":"mine","set":"y"}']);
let took = '';
c.ex = new PeerExchange({ engine: c.eng, cave: 'OTHER', tag: 'c', send: (to, text) => queue.push({ from: 'c', to, text }), onCave: (id) => (took = id) });
connect(hub, c);
run();
ok(took === 'C1' && c.ex.cave === 'C1', 'client took the hub cave id');
ok(same(hub, c), 'client holds exactly the hub cave');
c.eng.make('c1');
c.ex.flush();
hub.ex.syncNow();
run();
ok(a.eng.ops.has(JSON.stringify({ id: 'c1', set: 'x' })) && same(a, c), 'the adopted client syncs on through the hub');

// a sync stop: after pings, every phone reports every link holds the same ops; a new op breaks it until the next round
const pingAll = () => {
  for (const p of phones.values()) p.ex.ping(1);
  run();
};
pingAll();
ok(hub.ex.allSame() && a.ex.allSame() && b.ex.allSame() && c.ex.allSame(), 'sync stop: every link confirms the same set');
ok(hub.ex.digest() === a.ex.digest() && hub.ex.digest() === c.ex.digest(), 'digests agree across phones');
for (const p of phones.values()) p.ex.live = true; // push as made, for comparison
b.eng.make('late');
b.ex.flush();
for (const p of phones.values()) p.ex.ping(2); // pings and the push cross in the air
hub.ex.receive('b', JSON.stringify({ t: 'ping', rssi: null, n: 3, count: hub.ex.store.size, digest: 'not-the-same' }));
ok(!hub.ex.links.get('b')!.same && !hub.ex.allSame(), 'a differing set is not confirmed');
run();
pingAll();
ok(hub.ex.allSame() && a.ex.allSame(), 'confirmed again once the late op went round');

// stats count what moved
const la = hub.ex.links.get('a')!;
ok(la.opsSent > 0 && la.bytesSent > 0, 'stats count sent ops and bytes');

// the real app: what a phone holds is read from its cave (a server room may own the outbox), and a phone holding
// another cave is refused, never replaced
{
  queue.length = 0;
  const appPhone = (name: string, cave: string, seed: string[]) => {
    const p = phone(name, cave, seed);
    let drained = 0;
    const outbox = p.eng.outbox;
    p.eng.outbox = () => (drained++, outbox());
    const other: string[] = [];
    p.ex = new PeerExchange({ engine: p.eng, cave, tag: name, fromSnapshot: true, adopt: false, revision: () => p.eng.ops.size, send: (to, text) => queue.push({ from: name, to, text }), onOtherCave: (_l, theirs) => other.push(theirs) });
    return { p, drained: () => drained, other };
  };
  const ih = appPhone('ih', 'CAVE', base);
  const ic = appPhone('ic', 'CAVE', base);
  const iz = appPhone('iz', 'ELSEWHERE', ['{"id":"z","set":"y"}']);
  ih.p.eng.make('st1'); // a new station on the instruments phone, never flushed by hand
  connect(ih.p, ic.p);
  connect(ih.p, iz.p);
  run();
  ok(ic.p.eng.ops.has(JSON.stringify({ id: 'st1', set: 'x' })), 'app: a joining phone gets the station from the cave itself');
  ih.p.eng.make('lrud1');
  ic.p.eng.make('sketch1');
  run();
  ok(!ic.p.eng.ops.has(JSON.stringify({ id: 'lrud1', set: 'x' })), 'app: nothing moves before Sync');
  ih.p.ex.syncNow();
  run();
  ok(same(ih.p, ic.p) && ic.p.eng.ops.has(JSON.stringify({ id: 'lrud1', set: 'x' })), 'app: Sync brings the LRUD across and the sketch back');
  ok(ih.drained() === 0 && ic.drained() === 0, 'app: the outbox is never drained');
  ok(iz.p.eng.ops.size === 1 && !iz.p.eng.ops.has(JSON.stringify({ id: 'st1', set: 'x' })), 'app: a phone with another cave keeps its own');
  ok(iz.other.includes('CAVE') || ih.other.includes('ELSEWHERE'), 'app: the other cave is said');
  ok(!ih.p.eng.ops.has('{"id":"z","set":"y"}'), "app: the hub takes nothing from another cave");
}

// the hub's pings say which trip it is on; a client hears it, a hub never takes a client's
{
  queue.length = 0;
  const heard: string[] = [];
  const on = (name: string, trip: string) => {
    const p = phone(name, 'TRIPS', base);
    p.ex = new PeerExchange({ engine: p.eng, cave: 'TRIPS', tag: name, adopt: false, trip: () => trip, onTrip: (t) => heard.push(`${name} ${t}`), send: (to, text) => queue.push({ from: name, to, text }) });
    return p;
  };
  const th = on('th', 'trip-9');
  const tc = on('tc', 'trip-2');
  connect(th, tc);
  run();
  th.ex.ping(1);
  tc.ex.ping(1);
  run();
  ok(heard.join() === 'tc trip-9', `the joining phone hears the hub's trip, not the other way (${heard.join()})`);
}

// a phone with no cave open looks: it hears the trip, asks for the cave, and syncs once it has it; no Sync waits for it
for (const yes of [true, false]) {
  queue.length = 0;
  const heard: string[] = [];
  const files: (string | null)[] = [];
  const h = phone('lh', 'FILE-A', base);
  h.ex = new PeerExchange({ engine: h.eng, cave: 'FILE-A', tag: 'lh', adopt: false, room: () => 'ROOM', about: () => ({ name: 'Baus Haus', trip: 't1', tripName: 'First trip' }), giveFile: async () => (yes ? 'QUJD' : null), onOtherCave: () => heard.push('refused'), send: (to, text) => queue.push({ from: 'lh', to, text }) });
  const c = phone('lc', '', []);
  let here = '';
  c.ex = new PeerExchange({ engine: c.eng, cave: '', tag: 'lc', adopt: false, looking: true, room: () => here, onInvite: (i) => heard.push(`${i.tag} ${i.about?.name} ${i.about?.tripName} ${i.room}`), onFile: (_l, b) => files.push(b), send: (to, text) => queue.push({ from: 'lc', to, text }) });
  connect(h, c);
  run();
  c.ex.ping(1);
  h.ex.ping(1);
  run();
  ok(heard.join('|') === 'lh Baus Haus First trip ROOM', `a looking phone hears the trip once and is not refused (${heard.join('|')})`);
  ok(h.ex.joined().length === 0 && h.ex.syncNow() === 0 && c.eng.ops.size === 0, 'a looking phone holds up no Sync and is sent nothing');
  const link = [...c.ex.links.keys()][0];
  c.ex.askFile(link);
  run();
  await new Promise((r) => setTimeout(r, 0));
  run();
  ok(files.length === 1 && files[0] === (yes ? 'QUJD' : null), `the person at the hub says ${yes ? 'yes: the file comes' : 'no: nothing comes'}`);
  if (yes) {
    here = 'ROOM'; // the same account cave, whose file has another id on this phone
    c.ex.enter(link, 'FILE-B');
    run();
    ok(c.eng.ops.size === h.eng.ops.size && h.ex.joined().length === 1 && !heard.includes('refused'), 'it syncs by the account id though the file ids differ');
  }
}

// the hub gives a phone to someone; the phone's pings say who holds it; a client cannot give the hub away
{
  queue.length = 0;
  const got: string[] = [];
  let mine = 'nathan';
  const h = phone('rh', 'ROLES', base);
  h.ex = new PeerExchange({ engine: h.eng, cave: 'ROLES', tag: 'rh', adopt: false, onHold: (t, w) => got.push(`hub ${t} ${w}`), send: (to, text) => queue.push({ from: 'rh', to, text }) });
  const c = phone('rc', 'ROLES', base);
  c.ex = new PeerExchange({ engine: c.eng, cave: 'ROLES', tag: 'rc', adopt: false, holder: () => mine, onHold: (t, w) => (got.push(`${t} ${w}`), (mine = w)), send: (to, text) => queue.push({ from: 'rc', to, text }) });
  connect(h, c);
  run();
  c.ex.ping(1);
  run();
  const l = [...h.ex.links.values()][0];
  ok(l.holder === 'nathan', 'the hub hears who holds the phone');
  h.ex.hold(l.id, 't1', 'ari');
  c.ex.hold([...c.ex.links.keys()][0], 't1', 'nobody');
  run();
  c.ex.ping(2);
  run();
  ok(got.join() === 't1 ari' && l.holder === 'ari', `the phone is given to ari, once, and says so (${got.join()})`);
}

if (bad) {
  console.log(`${bad} failed`);
  process.exit(1);
}
console.log('peer spike exchange: all passed');
