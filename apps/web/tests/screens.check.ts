import { shellMode } from '../src/lib/shell.ts';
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
process.exit(bad ? 1 : 0);
