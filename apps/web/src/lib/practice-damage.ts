// Damaging a cave file on purpose, the way real failures do: for the practice cave "Damaged Cave Test" (caves.ts), which
// people learn Repair on. Kept apart from the app (it only needs to read a database's pages) so it runs under node for
// tests. Nothing here is ever applied to a person's own cave.
import { opPages, pageSizeOf } from './sqlite-leaves.ts';

/** A small repeatable random source (mulberry32): the same seed damages a file the same way. */
export function randomFrom(seed: number): () => number {
  let a = seed >>> 0;
  return () => {
    a = (a + 0x6d2b79f5) >>> 0;
    let t = a;
    t = Math.imul(t ^ (t >>> 15), t | 1);
    t ^= t + Math.imul(t ^ (t >>> 7), t | 61);
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
  };
}

/**
 * Damages a cave file's database the way real failures do, at random. Not a tidy changed letter: what goes wrong on a
 * disk or in a crash is a stretch of bytes, and it lands where the file was being written, which is its newest part.
 * One of these, chosen by `random`, on one of the pages holding the most recent changes:
 *
 * - **a burst of garbage** (tens to a couple of hundred bytes): a bad write, a failing flash cell;
 * - **a lost sector**: 512 bytes read back as zeros;
 * - **a torn page**: the page was only partly written when the power went, and its tail is zeros.
 *
 * and, more often than not, **one flipped bit** somewhere else on those pages (memory or storage bit rot). Depending on
 * where it lands, changes come out damaged (their hash no longer matches), are gone altogether (the row's own header was
 * hit) or the page cannot be walked at all. Returns what was done, in a few words, for the console.
 */
export function damageLikeARealFailure(db: Uint8Array, random: () => number): string {
  const size = pageSizeOf(db);
  const pages = opPages(db);
  if (!pages.length) return 'nothing to damage';
  // the newest changes: the last page of the log, sometimes the one before it
  const pick = () => pages[Math.max(0, pages.length - 1 - (random() < 0.25 ? 1 : 0))].page * size;
  const within = (len: number) => Math.floor(random() * Math.max(1, size - len));
  const did: string[] = [];
  const kind = random();
  const start = pick();
  if (kind < 0.45) {
    const len = 24 + Math.floor(random() * 180);
    const at = start + within(len);
    for (let i = 0; i < len; i++) db[at + i] = Math.floor(random() * 256);
    did.push(`${len} bytes of garbage`);
  } else if (kind < 0.75) {
    const at = start + Math.floor(random() * (size / 512)) * 512;
    db.fill(0, at, at + 512);
    did.push('a 512-byte sector read back as zeros');
  } else {
    const from = start + Math.floor(size * (0.35 + random() * 0.5));
    db.fill(0, from, start + size);
    did.push(`the last ${start + size - from} bytes of a page never written`);
  }
  if (random() < 0.6) {
    const at = pick() + 8 + within(8);
    db[at] ^= 1 << Math.floor(random() * 8);
    did.push('one flipped bit');
  }
  return did.join(' and ');
}

/**
 * Garbles the middle of one text in the file: a short burst of garbage inside a value, as a bad write leaves it. The
 * change that held the text still reads as a change, but no longer as what was written, and too much of it is wrong for
 * the hash search. For a recording that shows a lost value being typed in again. The last place the text occurs is hit
 * (the newest change that wrote it). False when the text is not in the file.
 */
export function garbleText(db: Uint8Array, text: string, random: () => number): boolean {
  const want = new TextEncoder().encode(text);
  let at = -1;
  for (let i = db.length - want.length; i >= 0 && at < 0; i--) {
    let same = true;
    for (let k = 0; k < want.length && same; k++) same = db[i + k] === want[k];
    if (same) at = i;
  }
  if (at < 0 || want.length < 8) return false;
  const marks = '#@%&*+=?!';
  const from = at + Math.floor(want.length / 3);
  for (let k = 0; k < 5; k++) db[from + k] = marks.charCodeAt(Math.floor(random() * marks.length));
  return true;
}
