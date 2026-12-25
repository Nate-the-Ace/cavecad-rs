// The scans folder the desktop app remembers for each cave (lib/local-pages.ts: rootKey, readRoot, writeRoot,
// forgetRoot), run against a fake storage, and which folder added pages are written into (scanWriteRoot). The desktop wiring in scans.svelte.ts is a thin layer over these.
import { LEGACY_ROOT_KEY, addPrefix, caveKeyOf, fileStillUsed, folderRead, homeNames, homeRel, forgetRoot, listedHidden, readRoot, revealPlaces, rootKey, scanWriteRoot, writeRoot, type KeyValueStorage } from '../src/lib/local-pages.ts';

let bad = 0;
const ok = (c: boolean, m: string) => {
  if (!c) {
    bad += 1;
    console.log(`FAIL: ${m}`);
  }
};

class Fake implements KeyValueStorage {
  m = new Map<string, string>();
  getItem(k: string) {
    return this.m.get(k) ?? null;
  }
  setItem(k: string, v: string) {
    this.m.set(k, v);
  }
  removeItem(k: string) {
    this.m.delete(k);
  }
}
const Throwing: KeyValueStorage = {
  getItem() {
    throw new Error('blocked');
  },
  setItem() {
    throw new Error('full');
  },
  removeItem() {
    throw new Error('blocked');
  },
};

// keys
const keys = [caveKeyOf('local', 'a'), caveKeyOf('local', 'b'), caveKeyOf('room', 'a'), caveKeyOf('room', 'b'), caveKeyOf('local', 'room:a')];
ok(new Set(keys).size === keys.length, 'cave keys differ by kind and id');
ok(new Set(keys.map(rootKey)).size === keys.length, 'per-cave storage keys never collide');
ok(!keys.map(rootKey).includes(LEGACY_ROOT_KEY), 'no per-cave key is the legacy global key');
ok(caveKeyOf('local', '') === '' && rootKey('') === '', 'no id, no key');

// round trip
const s = new Fake();
const a = caveKeyOf('local', 'cave-a');
const b = caveKeyOf('room', 'cave-a');
ok(readRoot(s, a) === '', 'nothing remembered at first');
ok(writeRoot(s, a, '/Users/me/Scans A') && readRoot(s, a) === '/Users/me/Scans A', 'a written folder is read back');
ok(readRoot(s, b) === '', 'another cave does not see it');
writeRoot(s, b, 'C:\\Scans\\B');
ok(readRoot(s, a) === '/Users/me/Scans A' && readRoot(s, b) === 'C:\\Scans\\B', 'two caves keep their own');
writeRoot(s, a, '/Users/me/Moved');
ok(readRoot(s, a) === '/Users/me/Moved', 'writing again replaces');
forgetRoot(s, a);
ok(readRoot(s, a) === '' && readRoot(s, b) === 'C:\\Scans\\B', 'forgetting one leaves the other');
ok(!writeRoot(s, '', '/x') && s.m.size === 1, 'nothing is written for a cave with no key');
ok(!writeRoot(s, a, ''), 'an empty path is not remembered');

// what the pages added from a folder are filed under
const H = '/c/Truitt/scans';
ok(addPrefix(H, '/elsewhere/2025 Scans', '2025 Scans') === '2025 Scans', 'a folder from elsewhere keeps its name');
ok(addPrefix(H, H, 'scans') === '' && addPrefix(H, `${H}/2025 Scans/May`, 'May') === '2025 Scans/May', "the cave's own scans folder, or one inside it: pages keep the paths they have there");
ok(addPrefix('', '/x/scans', 'scans') === 'scans' && addPrefix(H, '', 'scans') === 'scans' && addPrefix(H, `${H}2`, 'scans2') === 'scans2', 'no cave folder, no known source, or only a similar name');
ok(addPrefix(H, H, 'scans', ['scans/2024/p.jpg']) === 'scans' && addPrefix(H, H, 'scans', ['2024/p.jpg']) === '', 'a cave that already files them under the name goes on doing so');
const named = (disk: string[], kept: string[]) => [...homeNames(disk, kept)].map((x) => x.join('>')).join();
ok(named(['24/a.jpg', '24/b.jpg'], ['scans/24/a.jpg']) === '24/a.jpg>scans/24/a.jpg,24/b.jpg>scans/24/b.jpg', 'a cave that files pages under scans/ lists each file once, new files beside them');
ok(named(['24/a.jpg'], ['24/a.jpg']) === '' && named(['24/a.jpg'], []) === '', 'a cave that does not keeps the plain names');
ok(named(['a.jpg', 'b.jpg', 'c.jpg'], ['scans/a.jpg', 'b.jpg']) === 'a.jpg>scans/a.jpg', 'a cave with both: each by the name it is kept by');
ok(homeRel('scans/24/a.jpg') === '24/a.jpg' && homeRel('24/scans/a.jpg') === '24/scans/a.jpg', 'a page’s place in the folder');
ok(fileStillUsed('24/a.jpg', ['24/a.jpg', 'scans/24/a.jpg'], new Set(['24/a.jpg'])), 'the file stays while its other page does');
ok(!fileStillUsed('24/a.jpg', ['24/a.jpg', 'scans/24/a.jpg'], new Set(['24/a.jpg', 'scans/24/a.jpg'])), 'and goes when both go');
ok(!fileStillUsed('24/a.jpg', ['24/a.jpg', '25/a.jpg'], new Set(['24/a.jpg'])), 'another folder’s page of the same name is another file');
ok(addPrefix('C:\\T\\scans', 'C:\\T\\scans\\A', 'A') === 'A', 'Windows paths');

// where Reveal looks, in order
const places = (rel: string, root: string, home: string, added: [string, string][] = []) => revealPlaces(rel, { root, home, added }).map((p) => `${p.root}>${p.rel}`).join(' ');
ok(places('A/p.jpg', H, H) === `${H}>A/p.jpg`, "the cave's scans folder, once");
ok(places('scans/A/p.jpg', '', H) === `${H}>scans/A/p.jpg ${H}>A/p.jpg`, "a page filed under the scans folder's own name is found in it");
ok(places('2025 Scans/A', '', H, [['2025 Scans', '/src/2025 Scans']]) === `${H}>2025 Scans/A /src/2025 Scans>A`, "a page added from elsewhere: the cave's copy, then where it came from");
ok(places('2025 Scans', '', '', [['2025 Scans', '/src/2025 Scans']]) === '/src/2025 Scans>' && places('x', '', '') === '', 'the added folder itself; nowhere known');

// hidden pages whose file was deleted from the cave's scans folder leave the Hidden list
const first = folderRead(null, ['a', 'b'], ['b', 'old']);
ok([...first.gone].join() === 'old' && first.seen.join() === 'a,b,old', 'first read: a hidden page with no file is gone');
const next = folderRead(first.seen, ['a'], ['b', 'never']);
ok([...next.gone].sort().join() === 'b,old', 'a file seen before and deleted is gone; one never in the folder is not');
ok([...folderRead(next.seen, ['a', 'b'], ['b']).gone].join() === 'old', 'a file put back is not gone');
ok(listedHidden(['z', 'b', 'a', 'none'], ['a', 'b', 'z'], new Set(['b'])).join() === 'a,z', 'listed: hidden, held somewhere, and not gone');

// a legacy global value is not any cave's
const l = new Fake();
l.setItem(LEGACY_ROOT_KEY, '/old/folder');
ok(readRoot(l, a) === '' && readRoot(l, b) === '', 'the legacy global value is not returned for a cave');
forgetRoot(l, a);
ok(l.getItem(LEGACY_ROOT_KEY) === '/old/folder', 'forgetting a cave leaves the legacy value alone');

// storage that throws
ok(readRoot(Throwing, a) === '', 'a throwing read gives nothing');
ok(writeRoot(Throwing, a, '/x') === false, 'a throwing write says it was not kept');
forgetRoot(Throwing, a);
ok(readRoot(null, a) === '' && writeRoot(null, a, '/x') === false, 'no storage at all is fine');

// which scans folder added pages are written into (desktop app)
const home = '/Users/me/Caves/Pit/scans';
const kept = '/Volumes/Field/Pit scans';
ok(scanWriteRoot(home, kept) === home, "the cave's own scans/ comes first");
ok(scanWriteRoot('', kept) === kept, 'else the folder remembered for the cave');
ok(scanWriteRoot('', '') === '', 'neither: kept in this browser only');
ok(scanWriteRoot(home, kept, '/Users/me/Desktop/new pages') === home, 'pages from elsewhere are written');
ok(scanWriteRoot(home, kept, home) === '', 'never into the folder they were read from');
ok(scanWriteRoot(home, '', `${home}/2024/`) === '', 'nor into one that holds it');
ok(scanWriteRoot('', kept, '/volumes/field/pit scans/') === '', 'compared without case or a trailing slash');
ok(scanWriteRoot('', 'C:\\Scans', 'C:/Scans/Trip 1') === '', 'either slash');
ok(scanWriteRoot(home, '', '/Users/me/Caves/Pit/scans 2') === home, 'a folder whose name only starts the same is another folder');
ok(scanWriteRoot(home, kept, '/Users/me/Caves/Pit') === home, 'a source that holds the target is not refused');

if (bad) {
  console.log(`${bad} failed`);
  process.exit(1);
}
console.log('scan root: ok');
