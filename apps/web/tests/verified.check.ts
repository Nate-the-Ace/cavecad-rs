// Checked picture files are remembered on this device (lib/verified-files.ts): a file that matched is not hashed again
// for VERIFIED_DAYS, a mismatch is never remembered, and the list stays bounded. Run: npm run test:verified
import { checkPicture, recentlyVerified, rememberVerified, verifiedKey, VERIFIED_DAYS, VERIFIED_KEY, VERIFIED_MAX } from '../src/lib/verified-files.ts';
import { sha256Hex } from '../src/lib/photo-files.ts';

let bad = 0;
const ok = (c: boolean, m: string) => {
  if (!c) {
    bad++;
    console.log('FAIL', m);
  }
};

const memory = () => {
  const m = new Map<string, string>();
  return { getItem: (k: string) => m.get(k) ?? null, setItem: (k: string, v: string) => void m.set(k, v), m };
};
const DAY = 24 * 60 * 60 * 1000;

const bytes = new Uint8Array(4096).map((_, i) => (i * 31) % 251);
const blob = new Blob([bytes]);
const sha = await sha256Hex(blob);
let hashed = 0;
const hash = (b: Blob) => {
  hashed++;
  return sha256Hex(b);
};

{
  const s = memory();
  let now = 1_000_000_000_000;
  const clock = () => now;
  ok((await checkPicture(s, 'idb:cave1', 'images/a.mov', blob, blob.size, sha, hash, clock)) === 'ok', 'a matching file is ok');
  ok(hashed === 1, 'hashed the first time');
  ok((await checkPicture(s, 'idb:cave1', 'images/a.mov', blob, blob.size, sha, hash, clock)) === 'ok' && hashed === 1, 'checked again: not hashed again');
  now += (VERIFIED_DAYS - 1) * DAY;
  ok((await checkPicture(s, 'idb:cave1', 'images/a.mov', blob, blob.size, sha, hash, clock)) === 'ok' && hashed === 1, 'still within the days');
  now += 2 * DAY;
  ok((await checkPicture(s, 'idb:cave1', 'images/a.mov', blob, blob.size, sha, hash, clock)) === 'ok' && hashed === 2, 'after the days: hashed again');
  ok((await checkPicture(s, 'idb:cave2', 'images/a.mov', blob, blob.size, sha, hash, clock)) === 'ok' && hashed === 3, 'another place the bytes are read from is checked on its own');
  ok((await checkPicture(s, 'idb:cave1', 'images/b.mov', blob, blob.size, sha, hash, clock)) === 'ok' && hashed === 4, 'another path is checked on its own');
}

{
  // a mismatch is never remembered
  const s = memory();
  const other = 'f'.repeat(64);
  ok((await checkPicture(s, 'idb:c', 'images/a.mov', blob, blob.size, other, hash)) === 'changed', 'another checksum: changed');
  const before = hashed;
  ok((await checkPicture(s, 'idb:c', 'images/a.mov', blob, blob.size, other, hash)) === 'changed' && hashed === before + 1, 'a changed file is hashed every time');
  ok(!recentlyVerified(s, verifiedKey('idb:c', 'images/a.mov', blob.size, other), Date.now()), 'never remembered as checked');
  const n = hashed;
  ok((await checkPicture(s, 'idb:c', 'images/a.mov', blob, blob.size + 1, sha, hash)) === 'changed' && hashed === n, 'a wrong size is changed without reading it');
  // a file remembered as matching that is now a different size is changed, and forgotten
  rememberVerified(s, verifiedKey('idb:c', 'images/z.mov', 99, sha), Date.now());
  ok((await checkPicture(s, 'idb:c', 'images/z.mov', blob, 99, sha, hash)) === 'changed', 'the size is always compared');
  // the cave expects another file now (a retake keeps the path's photo id but changes the checksum): checked afresh
  await checkPicture(s, 'idb:c', 'images/y.mov', blob, blob.size, sha, hash);
  const m = hashed;
  ok((await checkPicture(s, 'idb:c', 'images/y.mov', blob, blob.size, other, hash)) === 'changed' && hashed === m + 1, 'the expected checksum is part of what is remembered');
}

{
  // bounded, stale entries dropped, broken storage harmless
  const s = memory();
  const now = 2_000_000_000_000;
  rememberVerified(s, 'old', now - (VERIFIED_DAYS + 1) * DAY);
  for (let i = 0; i < VERIFIED_MAX + 50; i++) rememberVerified(s, `k${i}`, now - (VERIFIED_MAX + 50 - i));
  const kept = JSON.parse(s.m.get(VERIFIED_KEY)!);
  ok(Object.keys(kept).length === VERIFIED_MAX, `at most ${VERIFIED_MAX} kept (got ${Object.keys(kept).length})`);
  ok(!('old' in kept) && !('k0' in kept) && `k${VERIFIED_MAX + 49}` in kept, 'the oldest go first');
  s.setItem(VERIFIED_KEY, 'not json');
  ok(!recentlyVerified(s, 'k1', now), 'unreadable storage: nothing remembered');
  const throwing = { getItem: () => { throw new Error('blocked'); }, setItem: () => { throw new Error('blocked'); } };
  let threw = false;
  try {
    ok((await checkPicture(throwing as never, 'x', 'p', blob, blob.size, sha, hash)) === 'ok', 'blocked storage: still checked');
  } catch {
    threw = true;
  }
  ok(!threw, 'blocked storage never throws');
  ok((await checkPicture(null, 'x', 'p', blob, blob.size, sha, hash)) === 'ok', 'no storage: still checked');
}

if (bad) {
  console.log(`${bad} failed`);
  process.exit(1);
}
console.log('verified files: all passed');
