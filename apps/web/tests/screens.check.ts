import { shellMode } from '../src/lib/shell.ts';
import { rowsOf, samplesOf } from '../src/lib/native-shelf.ts';
import { SCREENS, screenList } from '../src/lib/screens.ts';

let bad = 0;
const ok = (c: boolean, m: string) => { if (!c) { bad++; console.log('FAIL', m); } };
ok(shellMode('?shell=app') === 'app', 'the app shell is chosen by ?shell=app');
ok(shellMode('?x=1&shell=app') === 'app', 'wherever it is in the query');
ok(shellMode('') === 'desktop' && shellMode('?shell=other') === 'desktop', 'anything else is the desktop');

const stub = { id: 'stub-b', apiVersion: 1, title: 'B', icon: 'more', order: 20, phone: true, component: null as never };
SCREENS.register({ ...stub, id: 'stub-a', title: 'A', order: 10 });
SCREENS.register(stub);
SCREENS.register({ ...stub, id: 'stub-desk', phone: false, order: 1 });
const ids = screenList().filter((s) => s.id.startsWith('stub')).map((s) => s.id);
ok(ids.join() === 'stub-a,stub-b', 'phone screens are listed by order, desktop-only ones left out');
const rows = rowsOf([{ id: '1', name: 'Pitfall', source: '', favorite: true, updated: 0, summary: null }], 'Pitfall');
ok(rows[0].openNow === true && rows[0].favorite === true && rows[0].id === '1', 'a shelf record becomes a host row, marked open when its name is the open cave');
ok(rowsOf([{ id: '1', name: 'A', source: '', favorite: false, updated: 0, summary: null }], 'B')[0].openNow === false, 'not open now when another cave is open');
const sm = samplesOf([{ id: 'pitfall', title: 'Pitfall Cave (4 trips, 5 loops)' }]);
ok(sm[0].id === 'sample:pitfall' && sm[0].name === 'Pitfall Cave' && sm[0].subtitle === 'Sample', 'samples are listed as sample:<id> rows');
process.exit(bad ? 1 : 0);
