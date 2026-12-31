import { readWaiting, scannedNames, waitingFor, writeWaiting, type WaitingPage } from '../src/lib/scanned-pages.ts';

let bad = 0;
const ok = (v: boolean, what: string) => {
  if (!v) bad += 1;
  console.log(`${v ? 'ok  ' : 'FAIL'} ${what}`);
};
const mem = new Map<string, string>();
const store = { getItem: (k: string) => mem.get(k) ?? null, setItem: (k: string, v: string) => void mem.set(k, v) };
const w = (file: string, room: string, shelf: string): WaitingPage => ({ file, path: `${file}.jpg`, room, shelf });

ok(readWaiting(store).length === 0 && readWaiting(null).length === 0, 'nothing waits at first');
writeWaiting(store, [w('a', 'r1', 's1'), w('b', '', 's2'), w('c', 'r2', '')]);
ok(readWaiting(store).map((x) => x.file).join() === 'a,b,c', 'the list comes back in order');
ok(waitingFor(readWaiting(store), 'r1', '').length === 1, 'found by the server id');
ok(waitingFor(readWaiting(store), 'r9', 's2')[0]?.file === 'b', 'a cave put on the server later is still found by its shelf id');
ok(waitingFor(readWaiting(store), '', '').length === 0, 'a cave with no id never takes another one\'s pages');
mem.set('cavecad.scannedPages', '{broken');
ok(readWaiting(store).length === 0, 'a broken list reads as empty');
mem.set('cavecad.scannedPages', '[null,{"file":1}]');
ok(readWaiting(store).length === 0, 'and so do broken rows');

const at = new Date(2026, 11, 31, 9, 5, 7);
ok(scannedNames(at, 2).join() === 'Scan 2026-12-31 09.05.07 p1.jpg,Scan 2026-12-31 09.05.07 p2.jpg', 'named by the time and the page');
const many = scannedNames(at, 12);
ok([...many].sort().join() === many.join(), 'twelve pages sort in the order they were scanned');
process.exit(bad ? 1 : 0);
