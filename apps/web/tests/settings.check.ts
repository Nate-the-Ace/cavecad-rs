import { SETTINGS_SECTIONS, settingsSections } from '../src/lib/settings-sections.ts';
import { onShowScreen, showScreen } from '../src/lib/screens.ts';

let bad = 0;
const ok = (c: boolean, m: string) => { if (!c) { bad++; console.log('FAIL', m); } };
const stub = { apiVersion: 1, component: null as never };
SETTINGS_SECTIONS.register({ ...stub, id: 'about', label: 'About', order: 90 });
SETTINGS_SECTIONS.register({ ...stub, id: 'connection', label: 'Connection', order: 10 });
ok(settingsSections().map((s) => s.id).join() === 'connection,about', 'sections are listed by order, not registration');
SETTINGS_SECTIONS.register({ ...stub, id: 'account', label: 'Account', order: 50 }); // a later module's section
ok(settingsSections().map((s) => s.id).join() === 'connection,account,about', 'a later registration slots in by its order');
ok(SETTINGS_SECTIONS.register({ ...stub, apiVersion: 2, id: 'future', label: 'F', order: 1 }) === false && settingsSections().length === 3, 'a section for another api version is refused');

const seen: string[] = [];
const off = onShowScreen((id) => seen.push(id));
showScreen('settings');
off();
showScreen('survey');
ok(seen.join() === 'settings', 'showScreen reaches the shell while it listens, and not after it stops');
process.exit(bad ? 1 : 0);
