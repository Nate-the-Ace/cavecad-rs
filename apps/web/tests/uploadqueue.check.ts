// Uploads waiting for the network (lib/upload-queue.ts): a server cave's photos and notes are kept on the device first and
// leave the queue only when the server confirmed them. Run: npm run test:uploadqueue
import type { KeyValueStorage } from '../src/lib/local-pages.ts';
import { drainQueue, queueAdd, queueDrop, readQueue, writeQueue, type PendingUpload } from '../src/lib/upload-queue.ts';

let bad = 0;
const ok = (c: boolean, m: string) => { if (!c) { bad++; console.log('FAIL', m); } };
const same = (a: unknown, b: unknown, m: string) => ok(JSON.stringify(a) === JSON.stringify(b), `${m}: ${JSON.stringify(a)} !== ${JSON.stringify(b)}`);
const mem = (): KeyValueStorage => { const m = new Map<string, string>(); return { getItem: (k) => m.get(k) ?? null, setItem: (k, v) => void m.set(k, v), removeItem: (k) => void m.delete(k) }; };

const A: PendingUpload = { store: 'rec1', path: 'audio/01J9Z8Q4V6W2X3Y4Z5A6B7C8D9.m4a', sha: 'a', size: 3 };
const B: PendingUpload = { store: 'rec1', path: 'images/01J9Z8Q4V6W2X3Y4Z5A6B7C8DA.jpg', sha: 'b', size: 4 };
const C: PendingUpload = { store: 'rec2', path: 'images/01J9Z8Q4V6W2X3Y4Z5A6B7C8DB.mp4', sha: 'c', size: 5 };

// the list on the device
const s = mem();
same(readQueue(s), [], 'nothing waits at first');
writeQueue(s, queueAdd(queueAdd([], A), B));
same(readQueue(s), [A, B], 'kept on the device');
same(queueAdd([A], { ...A, sha: 'a2' }), [{ ...A, sha: 'a2' }], 'a newer file at the same path replaces the older');
same(queueDrop([{ ...A, sha: 'a2' }], A), [{ ...A, sha: 'a2' }], 'a confirmation of older bytes never drops the newer file');
same(queueDrop([A, B], A), [B], 'the confirmed file leaves');
writeQueue(s, []);
same(readQueue(s), [], 'an empty list is cleared');
const broken = mem();
broken.setItem('cavecad.uploads.pending', '{not json');
same(readQueue(broken), [], 'a damaged list reads as empty');

// sending: offline, nothing leaves; back online, only confirmed files leave
const bytes = new Map<string, Blob>([[A.path, new Blob(['abc'])], [B.path, new Blob(['abcd'])]]);
const rooms: Record<string, string> = { rec1: 'room1', rec2: '' };
let online = false;
const sentTo: string[] = [];
const deps = {
  roomOf: (st: string) => rooms[st] ?? '',
  bytes: async (_st: string, p: string) => bytes.get(p) ?? null,
  send: async (room: string, p: string) => {
    if (!online) throw new Error('no network');
    sentTo.push(`${room}:${p}`);
    return p !== B.path || sentTo.filter((x) => x.endsWith(B.path)).length > 1; // B is refused the first time it is tried
  },
};
let r = await drainQueue([A, B, C], deps);
same(r.left, [A, B, C], 'in a cave with no signal every file keeps waiting');
same(r.sent, [], 'nothing counts as sent offline');
online = true;
r = await drainQueue([A, B, C], deps);
same(r.sent, [A], 'back online: what the server confirmed is sent');
same(r.left, [B, C], 'a refused file, and one whose cave has no server id yet, keep waiting');
r = await drainQueue(r.left, deps);
same(r.sent, [B], 'retried later, it goes');
bytes.delete(A.path);
r = await drainQueue([A], deps);
same(r.gone, [A], 'a file the device no longer has is named, not retried for ever');
const throwing = { ...deps, bytes: async () => { throw new Error('blocked'); } };
r = await drainQueue([B], throwing);
same(r.left, [B], 'storage blocked now: kept for later, never dropped');

if (bad) {
  console.log(`${bad} upload queue check(s) failed`);
  process.exit(1);
}
console.log('upload queue checks passed');
