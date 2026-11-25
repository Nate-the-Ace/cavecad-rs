// apps/web/tests/nativeble.check.ts
import { NativeBleInstrument } from '../src/lib/instrument/native-ble.ts';
import { X1_NOTIFY, X1_SERVICE, X1_WRITE, encodePacket } from '../src/lib/instrument/cavway.ts';
import { hex } from '../src/lib/instrument/caveble.ts';
import { resetNativeForTests } from '../src/lib/native.ts';
import type { LinkEvents, LinkStatus, Reading } from '../src/lib/instrument/types.ts';

let bad = 0;
const ok = (c: boolean, m: string) => { if (!c) { bad++; console.log('FAIL', m); } };
const sleep = (ms: number) => new Promise((r) => setTimeout(r, ms));
const g = globalThis as unknown as Record<string, unknown>;
const receive = () => g.__cavecadNative as (json: string) => void;

// A fake host: answers ble calls like the Swift/Kotlin side would.
function host(opts: { pickError?: string } = {}) {
  resetNativeForTests();
  const log: { type: string; data: Record<string, unknown> }[] = [];
  g.CaveCADNative = {
    postMessage: (s: string) => {
      const m = JSON.parse(s) as { ns: string; type: string; id?: number; data: Record<string, unknown> };
      log.push({ type: m.type, data: m.data });
      const reply = (data: unknown) => queueMicrotask(() => receive()(JSON.stringify({ ns: 'ble', id: m.id, ok: true, data })));
      if (m.type === 'pick') {
        if (opts.pickError) queueMicrotask(() => receive()(JSON.stringify({ ns: 'ble', id: m.id, ok: false, error: opts.pickError })));
        else reply({ deviceId: 'D1', name: 'CavwayX1-1' });
      } else if (m.type === 'connect') {
        reply({ deviceId: 'D1', services: [{ uuid: X1_SERVICE, chars: [{ uuid: X1_WRITE, props: ['write', 'writeNoResponse'] }, { uuid: X1_NOTIFY, props: ['notify'] }] }] });
      } else reply({});
    },
  };
  const statuses: { s: LinkStatus; d: string }[] = [];
  const readings: Reading[] = [];
  const ev: LinkEvents = { status: (s, d = '') => statuses.push({ s, d }), frame: () => {}, reading: (r) => readings.push(r) };
  return { log, statuses, readings, inst: new NativeBleInstrument(ev, { mode: 'auto' }) };
}

const h = host();
await h.inst.connect();
ok(h.statuses.at(-1)?.s === 'connected', 'connected through the host app');
ok(h.log[0].type === 'pick' && (h.log[0].data.namePrefixes as string[]).includes('CavwayX1-'), 'the pick request carries the instrument name prefixes');
ok(h.log.some((c) => c.type === 'subscribe' && c.data.char === X1_NOTIFY), 'the X1 notify characteristic was subscribed');
receive()(JSON.stringify({ ns: 'ble', type: 'value', data: { deviceId: 'D1', service: X1_SERVICE, char: X1_NOTIFY, hex: hex(encodePacket({ distance: 4.25, azimuth: 120, inclination: 5, leg: false, time: 7 })) } }));
await sleep(250);
ok(h.readings.length === 1 && Math.abs(h.readings[0].distance - 4.25) < 1e-3, 'an X1 packet from the host becomes a reading');
ok(h.log.some((c) => c.type === 'write' && c.data.char === X1_WRITE && c.data.response === false), 'and is acknowledged with a write to the X1 write characteristic');
receive()(JSON.stringify({ ns: 'ble', type: 'value', data: { deviceId: 'OTHER', service: X1_SERVICE, char: X1_NOTIFY, hex: '00' } }));
ok(h.readings.length === 1, 'a value from another device is ignored');

const p = host({ pickError: 'permission' });
await p.inst.connect();
ok(p.statuses.at(-1)?.s === 'error' && /Bluetooth permission/.test(p.statuses.at(-1)?.d ?? ''), 'a refused permission is explained');
process.exit(bad ? 1 : 0);
