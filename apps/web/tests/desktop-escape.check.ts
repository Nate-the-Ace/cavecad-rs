// Escape never reaches macOS (which would leave full screen), and the app's own listeners still see it as unused (lib/desktop-escape.ts).
import { keepEscape } from '../src/lib/desktop-escape.ts';

let bad = false;
const ok = (c: boolean, m: string) => {
  if (!c) {
    bad = true;
    console.error('FAIL:', m);
  }
};
const w = ((globalThis as { window?: unknown }).window = new EventTarget() as EventTarget & { __TAURI_INTERNALS__?: unknown });
const press = (key: string, more: object = {}) => Object.defineProperties(new Event('keydown', { cancelable: true }), Object.fromEntries(Object.entries({ key, isComposing: false, ...more }).map(([k, value]) => [k, { value }])));
/** Whether the page really kept the key: the event's own flag, which the web view goes by, not what our listeners are told. */
const flag = Object.getOwnPropertyDescriptor(Event.prototype, 'defaultPrevented')!.get!;
const kept = (e: Event) => (w.dispatchEvent(e), flag.call(e) as boolean);

keepEscape();
ok(!kept(press('Escape')), 'a browser is left alone');

w.__TAURI_INTERNALS__ = { invoke: async () => null };
const stop = keepEscape();
const seen: boolean[] = [];
const first = (e: Event) => (seen.push(e.defaultPrevented), e.preventDefault());
const second = (e: Event) => seen.push(e.defaultPrevented);
w.addEventListener('keydown', first);
w.addEventListener('keydown', second);
ok(kept(press('Escape')), 'Escape is kept from the window');
ok(seen[0] === false, "the app's first listener sees the key unused");
ok(seen[1] === true, 'the next one sees that the first used it');
w.removeEventListener('keydown', first);
w.removeEventListener('keydown', second);

ok(kept(press('Escape')), 'kept with nothing to end too');
const stopper = (e: Event) => e.stopImmediatePropagation();
w.addEventListener('keydown', stopper);
ok(kept(press('Escape')), 'kept when a listener stops it on the way');
w.removeEventListener('keydown', stopper);

ok(!kept(press('a')), 'other keys are left alone');
ok(!kept(press('Escape', { isComposing: true })), 'an accent or input method being typed is left alone');
ok(!kept(press('Escape', { target: { type: 'search', value: 'x' } })), 'a search box with words clears itself');
ok(kept(press('Escape', { target: { type: 'search', value: '' } })), 'an empty search box does not leave full screen');
stop();
ok(!kept(press('Escape')), 'stopped');

if (bad) process.exit(1);
console.log('desktop-escape: ok');
