// Where this device is (lib/locate.ts): the Mac app's own answer first, the web view where the app leaves it to that, and why not.
import assert from 'node:assert/strict';
import { devicePosition, NoFix } from '../src/lib/locate.ts';

const w = ((globalThis as { window?: unknown }).window = {} as { __TAURI_INTERNALS__?: unknown });
const native = (answer: () => Promise<unknown>) => (w.__TAURI_INTERNALS__ = { invoke: (cmd: string) => (assert.equal(cmd, 'device_location'), answer()) });
let webAsked = 0;
const web = (code: number | null) =>
  Object.defineProperty(globalThis, 'navigator', {
    configurable: true,
    value: code === -1 ? {} : { geolocation: { getCurrentPosition: (ok: (p: unknown) => void, no: (e: unknown) => void) => (webAsked++, code === null ? ok({ coords: { latitude: 1, longitude: 2, accuracy: 9 } }) : no({ code })) } },
  });
const fails = (why: string, settings: boolean) => assert.rejects(devicePosition(), (e) => e instanceof NoFix && e.why === why && e.settings === settings);

web(null);
assert.deepEqual(await devicePosition(), { lat: 1, lon: 2, accuracy: 9 }, 'a browser');
native(async () => ({ lat: 3, lon: 4, accuracy: 40 }));
webAsked = 0;
assert.deepEqual(await devicePosition(), { lat: 3, lon: 4, accuracy: 40 }, 'the Mac app');
native(() => Promise.reject('denied'));
await fails('denied', true);
native(() => Promise.reject('nofix'));
await fails('nofix', false);
assert.equal(webAsked, 0, 'a Mac that said no is not asked again through the web view');
native(() => Promise.reject('unsupported'));
assert.equal((await devicePosition()).lat, 1, 'Windows, Linux and phones: the web view');
web(1);
await fails('denied', false);
web(3);
await fails('nofix', false);
web(-1);
await fails('unsupported', false);
console.log('locate: ok');
