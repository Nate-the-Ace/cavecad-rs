// The device-wide caver index (lib/caver-index.ts): the ranking that orders team suggestions, and what is kept per cave.
import { enterChoice, indexEntry, nameKey, suggestCavers, type HereCaver, type IndexedCave } from '../src/lib/caver-index.ts';

let bad = 0;
const ok = (c: boolean, m: string) => {
  if (!c) {
    bad++;
    console.log('FAIL', m);
  }
};

ok(nameKey(' Ana  Ruiz ') === 'anaruiz', 'a name key ignores case and spaces (as crates/cave-team name_key)');

const here: HereCaver[] = [
  { id: 'c1', name: 'Ana Ruiz', last: '2026-05-01', trips: 3 },
  { id: 'c2', name: 'Ben Ott', last: '2026-11-02', trips: 1 },
  { id: null, name: 'Nathan', last: '', trips: 0 },
];
const others: IndexedCave[] = [
  { cave: 'k1', caveName: 'Fingerprint Cave', cavers: [{ name: 'ana ruiz', last: '2025-01-01' }, { name: 'Dana Lee', last: '2025-03-01' }] },
  { cave: 'k2', caveName: 'Plumbline Pit', cavers: [{ name: 'Dan Ott', last: '2026-01-01' }] },
  { cave: 'here', caveName: 'Pitfall Cave', cavers: [{ name: 'Old Name', last: '2020-01-01' }] },
];

const all = suggestCavers('', here, others, new Set(), 'here');
ok(all.map((s) => s.name).join() === 'Ben Ott,Ana Ruiz,Nathan,Dan Ott,Dana Lee', `this cave first by last trip, then other caves (got ${all.map((s) => s.name).join()})`);
ok(all.find((s) => s.name === 'Dana Lee')?.from === 'Fingerprint Cave', "another cave's caver carries that cave's name");
ok(all.find((s) => s.name === 'Ben Ott')?.from === '', "this cave's caver carries no cave name");
ok(all.find((s) => s.name === 'Ben Ott')?.id === 'c2', "this cave's caver is picked by its id (a renamed caver is not matched by name)");
ok(all.find((s) => s.name === 'Nathan')?.id === undefined && all.find((s) => s.name === 'Dana Lee')?.id === undefined, 'an editor with no caver, and another cave\'s caver, carry no id');
ok(!all.some((s) => s.name === 'Old Name'), "this cave's own index entry is never read (the cave itself is)");
const da = suggestCavers('da', here, others, new Set(), 'here');
ok(da.map((s) => s.name).join() === 'Dan Ott,Dana Lee', `typing matches the start of a name or a word (got ${da.map((s) => s.name).join()})`);
const ott = suggestCavers('ott', here, others, new Set(['benott']), 'here');
ok(ott.map((s) => s.name).join() === 'Dan Ott', 'someone already on this trip is not suggested');
ok(suggestCavers('', here, others, new Set(), 'here', 2).length === 2, 'the list is cut to the limit');

// Enter with no suggestion chosen by the arrow keys: an exact name, else the typed text (never a longer suggestion)
ok(enterChoice('ana', here, others, 'here')?.isNew === true && enterChoice('ana', here, others, 'here')?.name === 'ana', 'Enter on "ana" adds ana, not Ana Ruiz');
ok(enterChoice(' ben  OTT ', here, others, 'here')?.id === 'c2', "an exact name (case and spaces ignored) is this cave's caver, by id");
const dana = enterChoice('dana lee', here, others, 'here');
ok(dana?.name === 'Dana Lee' && dana.from === 'Fingerprint Cave' && !dana.id, "an exact name from another cave keeps that cave's spelling");
ok(enterChoice('Old Name', here, others, 'here')?.isNew === true, "this cave's own index entry is not read for Enter either");
ok(enterChoice('Nathan', here, others, 'here')?.isNew === true, 'an editor with no caver is added as a new caver by name');
ok(enterChoice('   ', here, others, 'here') === null, 'nothing typed adds nothing');

const e = indexEntry('k9', 'Stairstep Cave', [
  { id: 'c1', name: 'Ana Ruiz', last: '2026-01-01', trips: 1 },
  { id: null, name: 'ana ruiz', last: '', trips: 0 },
  { id: 'c3', name: '  ', last: '', trips: 0 },
]);
ok(e.cave === 'k9' && e.caveName === 'Stairstep Cave' && e.cavers.length === 1 && e.cavers[0].name === 'Ana Ruiz', 'the index keeps one entry per name, none empty');
const editorsOnly = indexEntry('k8', 'Plumbline Pit', [{ id: null, name: 'Laptop', last: '', trips: 0 }, { id: null, name: 'Nathan', last: '', trips: 0 }]);
ok(editorsOnly.cavers.length === 0, 'someone who only edited the cave (a device name too) is not kept as a caver');

console.log(bad ? 'FAILED' : 'caverindex ok');
if (bad) process.exit(1);
