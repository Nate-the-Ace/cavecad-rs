// The zip writer: reads its own output back (names, sizes, CRCs) and checks the real `unzip` accepts it.
import { execFileSync } from 'node:child_process';
import { mkdtempSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { crc32, zip } from '../src/lib/zip.ts';
import { unzip } from '../src/lib/unzip.ts';
import { planFiles, readPackage } from '../src/lib/handoff.ts';

let bad = 0;
const check = (ok: boolean, what: string) => {
  if (!ok) {
    bad++;
    console.error('FAIL', what);
  }
};

check(crc32(new TextEncoder().encode('123456789')) === 0xcbf43926, 'crc32 of the standard test string');
const files = [
  { name: 'feedback.txt', data: new TextEncoder().encode('Hello, caves — ünï') },
  { name: 'screenshot.png', data: Uint8Array.from({ length: 5000 }, (_, i) => (i * 7) & 255) },
  { name: 'empty.txt', data: new Uint8Array(0) },
];
const bytes = zip(files, new Date(2026, 9, 12, 8, 30, 10));
const v = new DataView(bytes.buffer);
check(v.getUint32(bytes.length - 22, true) === 0x06054b50, 'ends with the end-of-directory record');
check(v.getUint16(bytes.length - 22 + 10, true) === files.length, 'counts every file');
// walk the central directory
let at = v.getUint32(bytes.length - 22 + 16, true);
for (const f of files) {
  check(v.getUint32(at, true) === 0x02014b50, `central record for ${f.name}`);
  check(v.getUint32(at + 16, true) === crc32(f.data), `crc of ${f.name}`);
  check(v.getUint32(at + 24, true) === f.data.length, `size of ${f.name}`);
  const nameLen = v.getUint16(at + 28, true);
  check(new TextDecoder().decode(bytes.slice(at + 46, at + 46 + nameLen)) === f.name, `name of ${f.name}`);
  at += 46 + nameLen;
}
try {
  const dir = mkdtempSync(join(tmpdir(), 'zipcheck-'));
  writeFileSync(join(dir, 'a.zip'), bytes);
  const out = execFileSync('unzip', ['-t', join(dir, 'a.zip')], { encoding: 'utf8' });
  check(/No errors detected/.test(out), 'unzip -t accepts it');
} catch (e) {
  if ((e as NodeJS.ErrnoException).code !== 'ENOENT') check(false, `unzip -t: ${e}`);
  else console.log('(unzip not installed: skipped the outside check)');
}
// reading back: every entry's CRC-32 is checked; a damaged one is unproven, never written
{
  const photo = 'images/01J9Z8Q4V6W2X3Y4Z5A6B7C8D9.jpg';
  const bytes = zip([
    { name: 'Pit/Pit.cavecad', data: new TextEncoder().encode('cave') },
    { name: `Pit/${photo}`, data: new TextEncoder().encode('picture bytes') },
  ]);
  const good = await unzip(bytes);
  check(!!good && good.every((e) => e.crcOk), 'a sound zip reads back with every CRC matching');
  const hurt = bytes.slice();
  const at = [...hurt].findIndex((_, i) => new TextDecoder().decode(hurt.subarray(i, i + 7)) === 'picture');
  hurt[at] ^= 0xff; // one byte of the photo flipped (a stored entry: the bytes are as they are)
  const read = await unzip(hurt);
  check(!!read && read.find((e) => e.name.endsWith('.jpg'))?.crcOk === false && read.find((e) => e.name.endsWith('.cavecad'))?.crcOk === true, 'the damaged entry fails its CRC, the rest pass');
  const parts = read ? readPackage(read) : { error: 'unreadable' };
  check(!('error' in parts) && parts.files[0].damaged === true, 'the damaged file is marked');
  if (!('error' in parts)) {
    const plan = planFiles([], parts.files.map((f) => ({ path: f.path, size: f.data.length, sha256: 'x'.repeat(64), damaged: f.damaged })), null, 'Phone');
    check(plan.unproven.includes(photo) && plan.write.length === 0, 'a damaged file is unproven and never written');
    const listed = planFiles([], parts.files.map((f) => ({ path: f.path, size: f.data.length, sha256: 'x'.repeat(64), damaged: f.damaged })), [{ path: photo, size: 13, sha256: 'x'.repeat(64) }], 'Phone');
    check(listed.unproven.length === 1 && listed.missing.length === 0 && listed.write.length === 0, 'listed in the manifest: unproven once, not missing');
  }
}

if (bad) process.exit(1);
console.log('zip ok');
