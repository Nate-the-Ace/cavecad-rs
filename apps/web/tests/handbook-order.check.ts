// The phone's Handbook contents: in-cave pages first, every other page still listed once, groups that empty out dropped.
import { inCaveFirst, IN_CAVE_GROUP } from '../src/lib/handbook-order.ts';

let failed = 0;
const ok = (cond: boolean, what: string) => {
  console.log(`${cond ? 'ok' : 'FAIL'} ${what}`);
  if (!cond) failed += 1;
};

const p = (id: string) => ({ id });
const groups = [
  { name: 'Tasks', pages: [p('bringing-survey-data-in'), p('caves'), p('walls-from-clips')] },
  { name: 'Panels', pages: [p('map'), p('notebook'), p('sheet'), p('survey')] },
  { name: 'Instruments', pages: [p('cavway-x1')] },
];
const out = inCaveFirst(groups);
ok(out[0].name === IN_CAVE_GROUP, 'the in-cave group comes first');
ok(out[0].pages.map((x) => x.id).join() === 'survey,cavway-x1,notebook,map,walls-from-clips,caves', 'in-cave pages in surveying order');
ok(!out.some((g) => g.name === 'Instruments'), 'a group whose pages all moved up is dropped');
const ids = out.flatMap((g) => g.pages.map((x) => x.id));
ok(ids.length === 8 && new Set(ids).size === 8, 'every page listed exactly once');
ok(out.find((g) => g.name === 'Tasks')!.pages.map((x) => x.id).join() === 'bringing-survey-data-in', 'the rest keep their group and order');
ok(inCaveFirst([{ name: 'Panels', pages: [p('sheet')] }])[0].name === 'Panels', 'no in-cave pages: no empty group');

if (failed) {
  console.error(`${failed} failed`);
  process.exit(1);
}
