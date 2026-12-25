// Nothing happens before a question is answered (lib/ask.ts), in a browser and in the desktop app, whose confirm gives a promise.
import { readdirSync, readFileSync } from 'node:fs';
import { join } from 'node:path';
import { ask } from '../src/lib/ask.ts';

let bad = false;
const ok = (c: boolean, m: string) => {
  if (!c) {
    bad = true;
    console.error('FAIL:', m);
  }
};
const w = ((globalThis as { window?: unknown }).window = {} as { confirm?: (q: string) => unknown });

w.confirm = () => true;
ok((await ask('?')) === true, 'a browser yes');
w.confirm = () => false;
ok((await ask('?')) === false, 'a browser no');
w.confirm = async () => false;
ok((await ask('?')) === false, 'a desktop no is a no');
let answer: (v: boolean) => void = () => {};
w.confirm = () => new Promise<boolean>((r) => (answer = r));
let done = false;
const asked = ask('?').then((yes) => (done = yes));
await new Promise((r) => setTimeout(r, 20));
ok(!done, 'nothing is done while the question is open');
answer(true);
await asked;
ok(done, 'a desktop yes, once it is answered');
w.confirm = () => Promise.reject(new Error('not allowed'));
ok((await ask('?')) === false, 'a question that could not be shown is a no');

// every question goes through ask, and every answer is waited for
const src = join(import.meta.dirname, '../src');
for (const f of readdirSync(src, { recursive: true, encoding: 'utf8' })) {
  if (!/\.(ts|svelte)$/.test(f) || f === join('lib', 'ask.ts')) continue;
  readFileSync(join(src, f), 'utf8').split('\n').forEach((line, i) => {
    if (/^\s*(\/\/|\*|\/\*)/.test(line)) return;
    ok(!/(?<![\w.])(window\.|globalThis\.)?confirm\(/.test(line), `${f}:${i + 1} calls confirm: use ask (lib/ask.ts)`);
    if (/function (ask|mayLeave|confirmDiscard|deleteTripAsked|startCave)\b/.test(line)) return;
    ok(!/(?<!await )(?<![\w.])(ask|mayLeave|confirmDiscard|deleteTripAsked|startCave)\(/.test(line), `${f}:${i + 1} does not wait for the answer`);
  });
}

if (bad) process.exit(1);
console.log('ask: ok');
