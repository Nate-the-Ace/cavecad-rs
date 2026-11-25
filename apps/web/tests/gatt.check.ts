// apps/web/tests/gatt.check.ts
import { GattInstrument, type GattChar, type GattDevice, type GattLink, type GattService, type GattTransport, type InstrumentCatalog, type InstrumentPlugin } from '../src/lib/instrument/gatt.ts';
import { Registry } from '../src/lib/plugin.ts';
import type { LinkEvents, LinkStatus, Reading } from '../src/lib/instrument/types.ts';

let bad = 0;
const ok = (c: boolean, m: string) => { if (!c) { bad++; console.log('FAIL', m); } };
const sleep = (ms: number) => new Promise((r) => setTimeout(r, ms));

class FakeChar implements GattChar {
  readonly uuid: string;
  readonly props: string[];
  written: { bytes: number[]; response: boolean }[] = [];
  private cb: ((b: Uint8Array) => void) | null = null;
  constructor(uuid: string, props: string[]) { this.uuid = uuid; this.props = props; }
  async subscribe(cb: (b: Uint8Array) => void) { this.cb = cb; }
  async read() { return Uint8Array.of(); }
  async write(d: Uint8Array, response: boolean) { this.written.push({ bytes: [...d], response }); }
  emit(bytes: number[]) { this.cb?.(Uint8Array.from(bytes)); }
}
class FakeService implements GattService {
  readonly uuid: string;
  readonly list: FakeChar[];
  constructor(uuid: string, list: FakeChar[]) { this.uuid = uuid; this.list = list; }
  async characteristics() { return this.list; }
  async characteristic(u: string) { return this.list.find((c) => c.uuid === u) ?? null; }
}
class FakeDevice implements GattDevice {
  readonly name?: string;
  readonly svc: FakeService[];
  private onLost: (() => void) | null = null;
  connects = 0;
  constructor(name: string, svc: FakeService[]) { this.name = name; this.svc = svc; }
  async connect(): Promise<GattLink> {
    this.connects++;
    return { services: async () => this.svc, service: async (u: string) => this.svc.find((s) => s.uuid === u) ?? null };
  }
  disconnect() {}
  onDisconnect(l: () => void) { this.onLost = l; }
  drop() { this.onLost?.(); }
}

// A stub instrument: one service, one notify char (one byte = distance in metres), one write char; takeShot writes [1].
const STUB_SVC = 'stub-svc', STUB_RX = 'stub-rx', STUB_TX = 'stub-tx';
const stubPlugin: InstrumentPlugin = {
  apiVersion: 1,
  id: 'stub',
  label: 'Stub',
  create(env) {
    return {
      reset() {},
      async attach(link, slot) {
        const s = await link.service(STUB_SVC);
        if (!s) throw new Error('no stub service');
        slot.use(await s.characteristic(STUB_TX));
        const rx = await s.characteristic(STUB_RX);
        await rx!.subscribe((b) => env.events.reading({ distance: b[0], azimuth: 0, inclination: 0, roll: null, source: 'stub' }));
        return { canTakeShot: true };
      },
      takeShot: () => Uint8Array.of(1),
    };
  },
};
const registry = new Registry<InstrumentPlugin>('instruments', 1);
registry.register(stubPlugin);
const catalog: InstrumentCatalog = {
  registry,
  request: (o) => ({ anyDevice: !!o.anyDevice, namePrefixes: ['STUB-'], filterServices: [], reach: [STUB_SVC, ...(o.services ?? [])] }),
  identify: (name) => (name?.startsWith('STUB-') ? { id: 'stub', label: 'Stub' } : name?.startsWith('NOPE-') ? { unsupported: 'Nope' } : null),
};

function rig(device: GattDevice | Error | null, available: string | null = null, retryWaits = [5]) {
  const statuses: { s: LinkStatus; d: string }[] = [];
  const readings: Reading[] = [];
  const ev: LinkEvents = { status: (s, d = '') => statuses.push({ s, d }), frame: () => {}, reading: (r) => readings.push(r) };
  const transport: GattTransport = { available: () => available, request: async () => { if (device instanceof Error) throw device; return device; } };
  return { statuses, readings, inst: new GattInstrument(transport, catalog, ev, { mode: 'auto', retryWaits }) };
}

const tx = new FakeChar(STUB_TX, ['write', 'writeNoResponse']);
const rx = new FakeChar(STUB_RX, ['notify']);
const dev = new FakeDevice('STUB-1', [new FakeService(STUB_SVC, [tx, rx])]);
const a = rig(dev);
await a.inst.connect();
ok(a.statuses.at(-1)?.s === 'connected', 'a stub plugin connects through the neutral layer');
ok(a.inst.canTakeShot && a.inst.kind === 'stub', 'it can take a shot, and the kind is the plugin id');
rx.emit([7]);
ok(a.readings.length === 1 && a.readings[0].distance === 7, 'a notification becomes a reading');
a.inst.takeShot();
await sleep(150);
ok(tx.written.length === 1 && tx.written[0].bytes[0] === 1 && tx.written[0].response === false, 'Take shot writes the plugin\'s command, without response');

const u = rig(dev, 'No Bluetooth here.');
await u.inst.connect();
ok(u.statuses.at(-1)?.s === 'unsupported' && u.statuses.at(-1)?.d === 'No Bluetooth here.', 'an unavailable transport says so');

const c = rig(null);
await c.inst.connect();
ok(c.statuses.at(-1)?.s === 'idle', 'a cancelled chooser is idle, not an error');

const e = rig(new Error('adapter off'));
await e.inst.connect();
ok(e.statuses.at(-1)?.s === 'error' && /adapter/.test(e.statuses.at(-1)?.d ?? ''), 'any other failure is said');

const none = rig(new FakeDevice('???', [new FakeService('x', [])]));
await none.inst.connect();
ok(none.statuses.at(-1)?.s === 'error' && /none of the services/.test(none.statuses.at(-1)?.d ?? ''), 'an unidentified device is refused with what to try');

const unsup = rig(new FakeDevice('NOPE-1', []));
await unsup.inst.connect();
ok(unsup.statuses.at(-1)?.s === 'error' && /not supported yet/.test(unsup.statuses.at(-1)?.d ?? ''), 'a recognised but unsupported instrument is said');

const d2 = new FakeDevice('STUB-2', [new FakeService(STUB_SVC, [new FakeChar(STUB_TX, ['write']), new FakeChar(STUB_RX, ['notify'])])]);
const r = rig(d2);
await r.inst.connect();
d2.drop();
ok(r.statuses.at(-1)?.s === 'lost', 'a drop is reported as lost');
await sleep(60);
ok(r.statuses.at(-1)?.s === 'connected' && d2.connects === 2, 'and it reconnects after the wait');

process.exit(bad ? 1 : 0);
