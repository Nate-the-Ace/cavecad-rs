// apps/web/tests/native.check.ts
import { readFileSync } from 'node:fs';
import { capability, isNative, resetNativeForTests } from '../src/lib/native.ts';
import { haptic, keepAwake } from '../src/lib/native-feel.ts';

let bad = 0;
const ok = (c: boolean, m: string) => { if (!c) { bad++; console.log('FAIL', m); } };
const same = (a: unknown, b: unknown) => JSON.stringify(a) === JSON.stringify(b);
const g = globalThis as unknown as Record<string, unknown>;

// Outside the app.
resetNativeForTests();
ok(!isNative(), 'no host: not native');
let rejected = '';
await capability('ble').call('ping', {}).catch((e: Error) => (rejected = e.message));
ok(/not in the app/.test(rejected), 'a call outside the app rejects with "not in the app"');

// iOS and Android both count.
const posted: string[] = [];
g.webkit = { messageHandlers: { cavecad: { postMessage: (s: string) => posted.push(s) } } };
ok(isNative(), 'iOS handler makes it native');
delete g.webkit;
g.CaveCADNative = { postMessage: (s: string) => posted.push(s) };
ok(isNative(), 'Android interface makes it native');

type Step = { kind: 'call' | 'event'; ns?: string; type?: string; data?: unknown; posted?: Record<string, unknown>; reply?: Record<string, unknown>; result?: unknown; error?: string; message?: Record<string, unknown>; heardBy?: string; heard?: unknown };
const receive = g.__cavecadNative as (json: string) => void;

for (const file of ['envelope', 'ble-session']) {
  const fx = JSON.parse(readFileSync(new URL(`../../native-contract/fixtures/${file}.json`, import.meta.url), 'utf8')) as { steps: Step[] };
  resetNativeForTests();
  g.CaveCADNative = { postMessage: (s: string) => posted.push(s) };
  const heard: Record<string, { type: string; data: unknown } | null> = {};
  const caps = new Map<string, ReturnType<typeof capability>>();
  const cap = (ns: string) => caps.get(ns) ?? (caps.set(ns, capability(ns)), caps.get(ns)!);
  cap('ble').on((type, data) => (heard.ble = { type, data }));
  let n = 0;
  for (const s of fx.steps) {
    n++;
    const label = `${file} step ${n}`;
    if (s.kind === 'call') {
      posted.length = 0;
      const p = cap(s.ns!).call(s.type!, s.data);
      const sent = JSON.parse(posted[0]) as { id: number };
      const want = JSON.parse(JSON.stringify(s.posted).replace('"$id"', String(sent.id)));
      ok(same(sent, want), `${label}: posted message matches`);
      receive(JSON.stringify(s.reply).replace('"$id"', String(sent.id)));
      if (s.error !== undefined) {
        let e = '';
        await p.catch((x: Error) => (e = x.message));
        ok(e === s.error, `${label}: rejects with ${s.error}`);
      } else {
        ok(same(await p, s.result), `${label}: result matches`);
      }
    } else {
      heard.ble = null;
      receive(JSON.stringify(s.message));
      ok(same(heard[s.heardBy!] ?? null, s.heard), `${label}: event heard as expected`);
    }
  }
}

// Haptics and keep-awake: silent in a browser, exact contract messages in the app.
resetNativeForTests();
haptic('shot'); keepAwake(true); // browser: silent
const sent: string[] = [];
g.CaveCADNative = { postMessage: (s: string) => sent.push(s) };
haptic('shot');
keepAwake(true);
ok(same(JSON.parse(sent[0]), { ns: 'haptics', type: 'tap', data: { kind: 'shot' } }), 'haptic posts the contract message');
ok(same(JSON.parse(sent[1]), { ns: 'keepAwake', type: 'set', data: { on: true } }), 'keepAwake posts the contract message');
process.exit(bad ? 1 : 0);
