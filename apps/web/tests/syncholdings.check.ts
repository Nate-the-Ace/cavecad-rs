// What other devices hold of a cave, and freeing clips on a phone (lib/sync-holdings.ts). Run: npm run test:syncholdings
import type { KeyValueStorage } from '../src/lib/local-pages.ts';
import { buildHandoff, parseHandoff, planFiles } from '../src/lib/handoff.ts';
import { freeOffer, freeQuestion, freeableClips, freedEntries, freedLabel, keepAgain, keepsForGood, markFreed, noteHeard, noteHoldings, readFreed, readHeard, readHoldings, writeFreed, writeHeard, writeHoldings } from '../src/lib/sync-holdings.ts';

let bad = 0;
const ok = (c: boolean, m: string) => { if (!c) { bad++; console.log('FAIL', m); } };
const same = (a: unknown, b: unknown, m: string) => ok(JSON.stringify(a) === JSON.stringify(b), `${m}: ${JSON.stringify(a)} !== ${JSON.stringify(b)}`);
const H = (c: string) => c.repeat(64);
const MB = 1024 * 1024;
const CLIP = 'images/01J9Z8Q4V6W2X3Y4Z5A6B7C8D9.mp4';
const CLIP2 = 'images/01J9Z8Q4V6W2X3Y4Z5A6B7C8DA.mov';
const PHOTO = 'images/01J9Z8Q4V6W2X3Y4Z5A6B7C8DB.jpg';
const mem = (): KeyValueStorage => { const m = new Map<string, string>(); return { getItem: (k) => m.get(k) ?? null, setItem: (k, v) => void m.set(k, v), removeItem: (k) => void m.delete(k) }; };

// what other devices hold, from their sync files' manifests
let h = noteHoldings({}, { from_device: "Nathan's Mac", files: [{ path: CLIP, size: 200 * MB, sha256: H('a') }, { path: PHOTO, size: 3, sha256: H('e') }, { path: CLIP2, size: 30 * MB, sha256: H('b'), freed: true }] });
same(h, { "Nathan's Mac": { [CLIP]: H('a'), [PHOTO]: H('e') } }, 'a device holds what it sent; a file it freed it does not hold');
h = noteHoldings(h, { from_device: "Nathan's Mac", files: [{ path: CLIP, size: 200 * MB, sha256: H('a') }] });
same(h, { "Nathan's Mac": { [CLIP]: H('a') } }, 'a later sync file replaces what was known of that device');
same(noteHoldings(h, { from_device: '', files: [{ path: CLIP2, size: 1, sha256: H('b') }] }), h, 'a sync file with no device name teaches nothing');

// what may be freed: only clips another device holds byte for byte
const kept = [
  { path: CLIP, size: 200 * MB, sha: H('a') },
  { path: CLIP2, size: 30 * MB, sha: H('b') },
  { path: PHOTO, size: 3, sha: H('e') },
];
const h2 = noteHoldings(h, { from_device: "Ana's iPhone", files: [{ path: CLIP2, size: 30 * MB, sha256: H('f') }, { path: PHOTO, size: 3, sha256: H('e') }] });
const can = freeableClips(kept, h2, {}, "Ana's iPhone");
same(can, [{ path: CLIP, size: 200 * MB, sha256: H('a'), on: "Nathan's Mac" }], 'a clip held elsewhere with the same hash; not one with another hash, not a photo, never this device itself');
same(freeableClips([{ path: CLIP, size: 1, sha: H('a') }], {}, {}, ''), [], 'a clip never synced anywhere is never offered');
ok(freeOffer(can) === 'Free 200 MB of clips already on another device', 'the offer');
ok(freeOffer([]) === '', 'nothing to free: no offer');
ok(/^Free 200 MB on this phone\? 1 clip stays on Nathan's Mac/.test(freeQuestion(can)), 'asked first, saying where it stays');

// freeing, and keeping again
const freed = markFreed({}, can);
same(freed, { [CLIP]: { sha256: H('a'), size: 200 * MB, on: "Nathan's Mac" } }, 'freed, with where it is');
ok(freedLabel(freed, CLIP) === "On Nathan's Mac" && freedLabel(freed, PHOTO) === '', 'a freed clip shows where it is');
same(freeableClips(kept, h2, freed, "Ana's iPhone"), [], 'a freed clip is not offered again');
same(keepAgain(freed, CLIP), {}, 'keep one on this phone again');
same(keepAgain(markFreed(freed, [{ ...can[0], path: CLIP2 }])), {}, 'keep all on this phone again');

// a sync never brings a freed clip back; one sent while freed is listed, not sent, and not missing on the other side
{
  const plan = planFiles([], [{ path: CLIP, size: 200 * MB, sha256: H('a') }, { path: PHOTO, size: 3, sha256: H('e') }], null, "Nathan's Mac", new Set(Object.keys(freed)));
  same(plan.stayFreed, [CLIP], 'a freed clip stays freed');
  same(plan.write.map((s) => s.to), [PHOTO], 'the rest comes in');
  const fromPhone = parseHandoff(buildHandoff({ caveId: 'c', caveName: 'Pit', fromDevice: "Ana's iPhone", files: [{ path: PHOTO, size: 3, sha256: H('e') }, ...freedEntries(freed)] }));
  ok(!('error' in fromPhone) && fromPhone.files[1].freed === true, 'the manifest marks a freed file');
  const onDesktop = planFiles([], [{ path: PHOTO, size: 3, sha256: H('e') }], 'error' in fromPhone ? [] : fromPhone.files, 'Phone');
  ok(onDesktop.missing.length === 0 && onDesktop.unproven.length === 0 && onDesktop.write.length === 1, 'the receiver neither expects a freed file nor says it is missing');
}

// two phones that each hold a clip never free it against each other (each would count on the other: the clip is lost)
{
  const ANA = "Ana's iPhone";
  const BEN = "Ben's Android";
  const clip = [{ path: CLIP, size: 200 * MB, sha: H('a'), addedAt: 1000 }];
  const anaKnows = noteHoldings({}, { from_device: BEN, files: [{ path: CLIP, size: 200 * MB, sha256: H('a') }] });
  const benKnows = noteHoldings({}, { from_device: ANA, files: [{ path: CLIP, size: 200 * MB, sha256: H('a') }] });
  same(freeableClips(clip, anaKnows, {}, ANA, { [BEN]: 2000 }), [], 'Ana may not free against Ben (a phone)');
  same(freeableClips(clip, benKnows, {}, BEN, { [ANA]: 2000 }), [], 'Ben may not free against Ana (a phone)');
  ok(keepsForGood("Nathan's Mac") && keepsForGood("Jo's Windows PC") && !keepsForGood(ANA) && !keepsForGood("Ana's iPad") && !keepsForGood('another device'), 'only a desktop keeps clips for good');
  const withMac = noteHoldings(anaKnows, { from_device: "Nathan's Mac", files: [{ path: CLIP, size: 200 * MB, sha256: H('a') }] });
  same(freeableClips(clip, withMac, {}, ANA, { [BEN]: 2000, "Nathan's Mac": 2000 }).map((c) => c.on), ["Nathan's Mac"], 'a desktop that holds it: free against the desktop');
  same(freeableClips(clip, withMac, {}, ANA, { "Nathan's Mac": 500 }), [], 'heard from the desktop before this device last changed the clip: not offered');
  same(freeableClips(clip, withMac, {}, ANA, {}), [], 'never heard when: not offered');
  same(noteHeard({}, "Nathan's Mac", 7), { "Nathan's Mac": 7 }, 'heard from a device');
  same(noteHeard({}, '', 7), {}, 'a sync file with no device name teaches nothing');
  const st = mem();
  ok(writeHeard(st, 'c1', { a: 1 }), 'heard kept');
  same(readHeard(st, 'c1'), { a: 1 }, 'heard read back');
}

// kept on this device, per cave
{
  const s = mem();
  ok(writeHoldings(s, 'c1', h2) && writeFreed(s, 'c1', freed), 'kept');
  same(readHoldings(s, 'c1'), h2, 'holdings read back');
  same(readFreed(s, 'c1'), freed, 'freed read back');
  same(readFreed(s, 'c2'), {}, 'another cave has its own');
  same(readHoldings(null, 'c1'), {}, 'no storage: nothing known');
  s.setItem('cavecad.sync.freed:c3', 'not json');
  same(readFreed(s, 'c3'), {}, 'a damaged value reads as nothing freed');
}

console.log(bad ? 'FAILED' : 'syncholdings ok');
process.exit(bad ? 1 : 0);
