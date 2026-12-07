import { JOURNAL_ROWS, journalDrop, journalTail, type JournalKey } from '../src/lib/journal.ts';

let bad = 0;
const ok = (c: boolean, m: string) => { if (!c) { bad++; console.log('FAIL', m); } };

// a cave of `n` changes: an edit of two changes each, by one editor
const image = (n: number, head = n) => {
  const ops = Array.from({ length: n }, (_, i) => [i + 1, '7', String(i + 1), String(i - (i % 2) + 1), 'set', 'StationLabel', 'A', 1, `{"v":{"Text":"s${i}"}}`, 'ab'.repeat(32), null]);
  const txns = Array.from({ length: Math.ceil(n / 2) }, (_, k) => ['7', String(2 * k + 1), 'draw', '', 'map', null, null, null, 2, null]);
  return JSON.stringify({ meta: { cave_id: 'c1', name: 'Cave' }, users: [['u', 'member', 'N', '', '']], actors: [['7', 'u', 'N', 'd', 1, 2]], txns, ops, checkpoints: [[n, n, 'cd'.repeat(32), 1]], quarantine: [['x', 'y']], snapshot: [1, '{}', 0, ''], head });
};
type Img = { meta: Record<string, string>; users: unknown[]; actors: unknown[]; txns: (string | number | null)[][]; ops: (string | number | null)[][]; checkpoints: unknown[]; quarantine: unknown[]; snapshot: unknown; head: number };
const read = (t: { image: string } | null) => JSON.parse(t!.image) as Img;

// the first entry of a cave: all of a small cave
{
  const t = journalTail(image(10), null);
  ok(!!t && t.to === 10 && t.count === 10, 'a new cave is journaled whole');
  const j = read(t);
  ok(j.ops.length === 10 && j.txns.length === 5, 'with the edits its changes belong to');
  ok(j.meta.cave_id === 'c1' && j.users.length === 1 && j.actors.length === 1, 'and what says which cave it is and who made the changes');
  ok(j.checkpoints.length === 0 && j.quarantine.length === 0 && j.snapshot === null, "none of the file's other tables: a journal entry is not a cave file");
}
// later entries: only what the save added
{
  const t = journalTail(image(14), 10);
  ok(!!t && t.count === 4 && t.to === 14, 'a later save adds only its own changes');
  const j = read(t);
  ok(j.ops.map((r) => r[0]).join() === '11,12,13,14' && j.txns.map((x) => x[1]).join() === '11,13', 'those rows, and their two edits only');
  ok(journalTail(image(14), 14) === null, 'a save that added nothing writes nothing');
}
// a large cave met for the first time: its newest changes only
{
  const t = journalTail(image(JOURNAL_ROWS + 500), null);
  ok(!!t && t.count === JOURNAL_ROWS && Number(read(t).ops[0][0]) === 501, 'a large cave is journaled from its newest changes, not whole');
}
// the cave went back (an earlier copy was opened and worked on): the journal goes on from where the cave is
{
  const t = journalTail(image(120), 300);
  ok(!!t && t.to === 120 && t.count === 50, 'a cave behind its journal starts again with its newest changes');
  const next = journalTail(image(123), t!.to);
  ok(!!next && next.count === 3, 'and then adds what each save adds, as before');
}
// the head counts even when the newest rows were pruned or the image says less than the rows do
ok(journalTail(image(6, 2), null)!.to === 6, "the newest change's number is the rows', when the image's head is behind");

// dropping old entries: about JOURNAL_ROWS changes are kept, and never fewer
{
  const keys = (counts: number[]): JournalKey[] => counts.map((c, i) => ['c', i + 1, 100 * (i + 1), c]);
  ok(journalDrop(keys([10, 20, 30])).length === 0, 'a short journal drops nothing');
  const full = keys([800, 800, 800, 800]);
  const drop = journalDrop(full);
  ok(drop.length === 1 && drop[0][1] === 1, `the oldest entry goes once the rest still hold ${JOURNAL_ROWS}`);
  ok(journalDrop(keys([5000])).length === 0 && journalDrop(keys([3000, 3000])).length === 1, 'the newest entry is never dropped');
  const many = keys(Array.from({ length: 300 }, () => 10));
  const left = many.length - journalDrop(many).length;
  ok(left === JOURNAL_ROWS / 10, 'many small entries: exactly enough are kept');
}

if (bad) process.exit(1);
console.log('journal ok');
