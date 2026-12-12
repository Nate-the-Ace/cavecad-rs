// The rules for scan pages kept in this browser with a local cave (lib/local-pages.ts), and the page store's
// contract, run against the in-memory store (the IndexedDB one keeps the same contract in the browser).
import {
  MAX_PAGE_BYTES,
  MAX_TOTAL_BYTES,
  MemoryPageStore,
  caveRange,
  caveSpace,
  limitOf,
  clipsCrowd,
  spaceText,
  cleanPath,
  mergeAction,
  pageKey,
  planAdd,
  scanPathOfKey,
  scanStoreKey,
  storeKind,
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

// photos and LiDAR shots kept beside the scan pages: a key's kind is its shape
const PID = '01J9Z8Q4V6W2X3Y4Z5A6B7C8D9';
ok(storeKind(`images/${PID}.jpg`) === 'photo' && storeKind(`images/${PID}.HEIC`) === 'photo' && storeKind(`images/${PID}-cdcdcdcd.jpg`) === 'photo', 'images/ + photo id (+ a retake mark) + photo extension is a photo');
ok(storeKind('lidar/188bed09-3d95-48c0-ae27-27fb48823382.cvcap') === 'lidar', 'lidar/ + shot id + .cvcap is a LiDAR shot');
ok(storeKind('images/holiday.jpg') === 'scan' && storeKind('Trip 1/p.jpg') === 'scan' && storeKind('lidar/notes.png') === 'scan', 'anything else is a scan page (a scans folder may have its own images/)');
ok(scanStoreKey('Trip 1/p.jpg') === 'Trip 1/p.jpg' && scanStoreKey('images/holiday.jpg') === 'images/holiday.jpg', 'scan pages keep their paths');
ok(scanStoreKey(`images/${PID}.jpg`) === `/scans/images/${PID}.jpg`, 'a scan page shaped like a photo key goes under the reserved /scans/');
ok(scanStoreKey('scans/x.png') === 'scans/x.png', 'a scan page in a scans/ folder of its own keeps its path');
ok(scanPathOfKey(`/scans/images/${PID}.jpg`) === `images/${PID}.jpg` && scanPathOfKey('Trip 1/p.jpg') === 'Trip 1/p.jpg', 'and back');
ok(scanPathOfKey('scans/x.png') === 'scans/x.png' && scanPathOfKey('scans/scans/x.png') === 'scans/scans/x.png', 'a key kept earlier (scans/x.png) still reads back as itself: not missing, not a duplicate of x.png');
ok(cleanPath('/scans/x.png') === 'scans/x.png', 'no kept page path can start with the reserved /');
ok(scanPathOfKey(`images/${PID}.jpg`) === null && scanPathOfKey('lidar/s.cvcap') === null, 'a photo or LiDAR key is not a scan page');
ok(cleanPath(`images/${PID}.jpg`) === `images/${PID}.jpg` && cleanPath('images/../../x.jpg') === null, 'an images/ path is kept; one that climbs out is refused');
ok(storeKind(`images/${PID}.depth`) === 'depth' && scanStoreKey(`images/${PID}.depth`) === `/scans/images/${PID}.depth`, 'a clip’s depth has its own kind (the sync carries it); no scan page takes its key');
ok(limitOf(`images/${PID}.depth`) === 40 * MB, 'a depth file up to 40 MB');
ok(caveSpace([{ path: `images/${PID}.depth`, size: 9 * MB }]).clips === 9 * MB, 'depth counts with clips');
ok(storeKind(`images/${PID}.track.json`) === 'track' && storeKind(`images/${PID}-cdcdcdcd.track.json`) === 'track', 'a clip’s direction track has its own kind (the sync carries it)');
ok(scanStoreKey(`images/${PID}.track.json`) === `/scans/images/${PID}.track.json` && scanPathOfKey(`images/${PID}.track.json`) === null, 'a scan page can never take a track’s key');
// voice notes (spec Part F): audio/ + note id (+ a Re-record mark) + a recording extension
ok(storeKind(`audio/${PID}.m4a`) === 'audio' && storeKind(`audio/${PID}.WEBM`) === 'audio' && storeKind(`audio/${PID}-cdcdcdcd.mp3`) === 'audio', 'audio/ + note id + a recording extension is a voice note');
ok(storeKind('audio/interview.m4a') === 'scan' && storeKind(`audio/${PID}.txt`) === 'scan', 'any other audio/ name is a scan page');
ok(scanStoreKey(`audio/${PID}.m4a`) === `/scans/audio/${PID}.m4a` && scanPathOfKey(`audio/${PID}.m4a`) === null && scanPathOfKey(`/scans/audio/${PID}.m4a`) === `audio/${PID}.m4a`, 'a scan page shaped like a voice note goes under /scans/; a voice note is not a scan page');
{
  ok(storeKind(`images/${PID}.mp4`) === 'photo' && storeKind(`images/${PID}.MOV`) === 'photo', 'a clip is kept as a photo (by its shape)');
  const c = planAdd([], [{ path: `images/${PID}.mp4`, size: 90 * MB }, { path: `images/${PID}-cdcdcdcd.mov`, size: 101 * MB }, { path: 'big.png', size: 26 * MB }]);
  ok(c.accept.join() === `images/${PID}.mp4` && c.tooBig.length === 2 && /100 MB for a clip/.test(c.reason), 'a clip may be up to 100 MB; a page or photo still 25 MB');
  const p = planAdd([{ path: `images/${PID}.jpg`, size: 495 * MB }], [{ path: 'p.jpg', size: 10 * MB }]);
  ok(p.noRoom.join() === 'p.jpg' && /scans, photos and voice notes/.test(p.reason), 'photos count toward the cave’s 500 MB, and the reason says so');
}

// the cave's space in this browser (Settings > Cave)
{
  const s = caveSpace([
    { path: `images/${PID}.jpg`, size: 92 * MB },
    { path: `images/${PID}-cdcdcdcd.mov`, size: 229 * MB },
    { path: `images/${PID}-cdcdcdcd.track.json`, size: 1 * MB },
    { path: `audio/${PID}.m4a`, size: 18 * MB },
  ]);
  ok(s.photos === 92 * MB && s.clips === 230 * MB && s.notes === 18 * MB && s.other === 0 && s.free === 160 * MB, 'photos, clips (with tracks) and notes apart, and the room left');
  ok(spaceText(s) === 'Photos 92 MB · Clips 230 MB · Notes 18 MB · 160 MB free of 500 MB', `the space in words (got ${spaceText(s)})`);
  ok(clipsCrowd(s), 'clips taking most of the room are named');
  const t = caveSpace([{ path: 'Trip 1/p.jpg', size: 10 * MB }]);
  ok(spaceText(t) === 'Photos 0 MB · Clips 0 MB · Notes 0 MB · Scans 10 MB · 490 MB free of 500 MB' && !clipsCrowd(t), 'scan pages are counted too');
}

// the store contract
async function contract(store: LocalPageStore) {
  const blob = (s: string) => new Blob([s], { type: 'image/png' });
  await store.put('c1', 'Trip 1/a.png', blob('aaaa'), { sha: 'x' });
  await store.put('c1', 'b.png', blob('bb'));
  await store.put('c2', 'a.png', blob('zzzzzz'));
  await store.put('c1', `images/${PID}.jpg`, blob('photo'));
  const list = await store.list('c1');
  ok(list.map((p) => p.path).sort().join() === `Trip 1/a.png,b.png,images/${PID}.jpg`, 'a cave lists only its own pages (and photos)');
  ok(list.find((p) => p.path === 'Trip 1/a.png')?.size === 4 && list[0].type === 'image/png' && list[0].addedAt > 0, 'a listed page has size, type and when it was added');
  ok(list.find((p) => p.path === 'Trip 1/a.png')?.sha === 'x', 'a fingerprint given is kept');
  const got = await store.get('c1', 'Trip 1/a.png');
  ok(!!got && (await got.blob.text()) === 'aaaa' && got.path === 'Trip 1/a.png', 'a page comes back whole');
  ok((await store.get('c2', 'b.png')) === null, 'another cave’s page is not there');
  ok((await store.usage('c1')) === 11 && (await store.usage('c2')) === 6 && (await store.usage()) === 17, 'usage per cave and in all');
  await store.put('c1', 'b.png', blob('bbbbbbbb'));
  ok((await store.list('c1')).length === 3 && (await store.usage('c1')) === 17, 'putting the same path again replaces it');
  await store.remove('c1', 'b.png');
  ok((await store.list('c1')).map((p) => p.path).sort().join() === `Trip 1/a.png,images/${PID}.jpg`, 'a removed page is gone');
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
