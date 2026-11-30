// The rules for scan pages kept in this browser with a local cave (lib/local-pages.ts), and the page store's
// contract, run against the in-memory store (the IndexedDB one keeps the same contract in the browser).
import {
  MAX_PAGE_BYTES,
  MAX_TOTAL_BYTES,
  MemoryPageStore,
  caveRange,
  cleanPath,
  mergeAction,
  pageKey,
  planAdd,
  splitKey,
  storageMessage,
  type LocalPageStore,
} from '../src/lib/local-pages.ts';

let bad = 0;
const ok = (c: boolean, m: string) => { if (!c) { bad++; console.log('FAIL', m); } };
const MB = 1024 * 1024;

// keys
ok(pageKey('c1', 'Trip 1/page 1.jpg') === 'c1\u0000Trip 1/page 1.jpg', 'a key is the cave and the path');
ok(JSON.stringify(splitKey(pageKey('c1', 'a/b.png'))) === JSON.stringify({ cave: 'c1', path: 'a/b.png' }), 'a key splits back into cave and path');
ok(splitKey('no separator') === null, 'a key without a cave is not a page key');
const [lo, hi] = caveRange('c1');
ok(lo <= pageKey('c1', 'a.png') && pageKey('c1', 'zzz/￮.png') <= hi, 'every page of a cave is inside its range');
ok(!(lo <= pageKey('c10', 'a.png') && pageKey('c10', 'a.png') <= hi), 'a cave whose id starts the same is outside the range');
ok(!(lo <= pageKey('c', 'a.png') && pageKey('c', 'a.png') <= hi), 'a shorter cave id is outside the range');
let threw = false;
try { pageKey('', 'a.png'); } catch { threw = true; }
ok(threw, 'a page needs a cave (a sample or a cave not stored yet has none)');

// paths
ok(cleanPath('/Trip 1\\page 1.jpg') === 'Trip 1/page 1.jpg', 'leading slash gone, backslashes become slashes');
ok(cleanPath('a//b/./c.png') === 'a/b/c.png', 'empty and dot parts go');
ok(cleanPath('../../etc/x.png') === null, 'a path that climbs out is refused');
ok(cleanPath('') === null && cleanPath('/') === null, 'an empty path is refused');

// adding again at the same path
ok(mergeAction(undefined, { size: 10, sha: 'a' }) === 'add', 'a new path is added');
ok(mergeAction({ size: 10, sha: 'a' }, { size: 10, sha: 'a' }) === 'same', 'the same page again is left as it is');
ok(mergeAction({ size: 10, sha: 'a' }, { size: 10, sha: 'b' }) === 'replace', 'a changed page at the same path replaces it');
ok(mergeAction({ size: 10, sha: 'a' }, { size: 11, sha: 'a' }) === 'replace', 'a different size is a different page');
ok(mergeAction({ size: 10 }, { size: 10 }) === 'replace', 'without fingerprints the newer page wins');

// size and room
ok(MAX_PAGE_BYTES === 25 * MB, 'the per-page limit is the same 25 MB the server takes');
ok(MAX_TOTAL_BYTES === 500 * MB, 'a cave keeps up to 500 MB of pages in the browser');
{
  const p = planAdd([], [{ path: 'a.jpg', size: 1 * MB }, { path: 'big.jpg', size: 26 * MB }]);
  ok(p.accept.join() === 'a.jpg' && p.tooBig.join() === 'big.jpg' && p.noRoom.length === 0, 'a page over 25 MB is left out, the rest go in');
  ok(/25 MB/.test(p.reason) && /big\.jpg/.test(p.reason), 'the reason names the page that is too big and the limit');
}
{
  const kept = [{ path: 'old.jpg', size: 490 * MB }];
  const p = planAdd(kept, [{ path: 'one.jpg', size: 5 * MB }, { path: 'two.jpg', size: 10 * MB }]);
  ok(p.accept.join() === 'one.jpg' && p.noRoom.join() === 'two.jpg', 'pages go in until the cave’s 500 MB is used, the rest are left out');
  ok(/500 MB/.test(p.reason) && /two\.jpg/.test(p.reason), 'the reason says the cave is full and names what was left out');
  ok(!/server|account|member|room|sign in/i.test(p.reason), 'the reason never mentions the server or accounts');
}
{
  const kept = [{ path: 'same.jpg', size: 499 * MB }];
  const p = planAdd(kept, [{ path: 'same.jpg', size: 20 * MB }]);
  ok(p.accept.join() === 'same.jpg' && p.reason === '', 'a page replacing one at the same path only counts its new size');
}
ok(planAdd([], []).reason === '' && planAdd([], [{ path: 'a.png', size: 5 }]).reason === '', 'nothing to say when everything fits');

// storage errors in words
ok(/no space/i.test(storageMessage(Object.assign(new Error('x'), { name: 'QuotaExceededError' }))), 'a full browser says there is no space');
ok(storageMessage(new Error('boom')).length > 0, 'any other error still says something plain');
ok(!/server|account|member|room/i.test(storageMessage(new Error('boom')) + storageMessage(Object.assign(new Error('x'), { name: 'QuotaExceededError' }))), 'storage messages never mention the server');

// the store contract
async function contract(store: LocalPageStore) {
  const blob = (s: string) => new Blob([s], { type: 'image/png' });
  await store.put('c1', 'Trip 1/a.png', blob('aaaa'), { sha: 'x' });
  await store.put('c1', 'b.png', blob('bb'));
  await store.put('c2', 'a.png', blob('zzzzzz'));
  const list = await store.list('c1');
  ok(list.map((p) => p.path).sort().join() === 'Trip 1/a.png,b.png', 'a cave lists only its own pages');
  ok(list.find((p) => p.path === 'Trip 1/a.png')?.size === 4 && list[0].type === 'image/png' && list[0].addedAt > 0, 'a listed page has size, type and when it was added');
  ok(list.find((p) => p.path === 'Trip 1/a.png')?.sha === 'x', 'a fingerprint given is kept');
  const got = await store.get('c1', 'Trip 1/a.png');
  ok(!!got && (await got.blob.text()) === 'aaaa' && got.path === 'Trip 1/a.png', 'a page comes back whole');
  ok((await store.get('c2', 'b.png')) === null, 'another cave’s page is not there');
  ok((await store.usage('c1')) === 6 && (await store.usage('c2')) === 6 && (await store.usage()) === 12, 'usage per cave and in all');
  await store.put('c1', 'b.png', blob('bbbbbbbb'));
  ok((await store.list('c1')).length === 2 && (await store.usage('c1')) === 12, 'putting the same path again replaces it');
  await store.remove('c1', 'b.png');
  ok((await store.list('c1')).map((p) => p.path).join() === 'Trip 1/a.png', 'a removed page is gone');
  await store.remove('c1', 'never.png');
  ok(true, 'removing a page that is not there is fine');
  await store.clearCave('c1');
  ok((await store.list('c1')).length === 0 && (await store.list('c2')).length === 1, 'clearing a cave leaves the others');
}
await contract(new MemoryPageStore());

if (bad) {
  console.log(`${bad} failed`);
  process.exit(1);
}
console.log('local pages: ok');
