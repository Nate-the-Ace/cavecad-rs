// The BIG page's content (lib/big.ts). Run: npm run test:big
import { BIG, shownLinks, type BigLink } from '../src/lib/big.ts';

let bad = 0;
const ok = (c: boolean, m: string) => { if (!c) { bad++; console.log('FAIL', m); } };

const sample: BigLink[] = [
  { label: 'A', url: 'https://a.example/' },
  { label: 'Empty', url: '' },
  { label: 'Spaces', url: '   ' },
  { label: 'B', url: 'https://b.example/', primary: true },
];
const shown = shownLinks(sample);
ok(shown.length === 2, 'links with no address are hidden');
ok(shown[0].label === 'A' && shown[1].label === 'B', 'the rest keep their order');

ok(BIG.links.length === 3, 'three links ship');
ok(BIG.links.every((l) => l.url.startsWith('https://')), 'every shipped link is https (open_url refuses anything else)');
ok(BIG.links[0].primary === true && BIG.links[0].label === 'Donate to the grotto', 'Donate comes first and is the primary button');
ok(BIG.links.filter((l) => l.primary).length === 1, 'only one primary button');
ok(BIG.title === 'Bloomington Indiana Grotto', 'the title');
ok(BIG.blurb.trim().length > 0, 'a blurb is set');

console.log(bad ? 'FAILED' : 'big ok');
process.exit(bad ? 1 : 0);
