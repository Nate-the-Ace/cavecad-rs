// The phone's one menu for screens and views (spec 2026-12-14-phone-screen-menu). Run: npm run test:screenmenu
import { menuRows, buttonText, goTo, type MenuInput } from '../src/lib/screen-menu.ts';

let failures = 0;
function check(what: string, ok: boolean) {
  if (!ok) failures += 1;
  console.log(`${ok ? 'ok  ' : 'FAIL'} ${what}`);
}

const base: MenuInput = {
  tab: 'notebook',
  sketch: 'map',
  notebook: 'notebook',
  settings: '',
  sections: [
    { id: 'connection', label: 'Connection' },
    { id: 'survey', label: 'Survey' },
    { id: 'about', label: 'About' },
  ],
  gated: false,
  caveName: 'Pitfall Cave',
  unsaved: true,
  linked: false,
  device: '',
  sectionStation: 'A7',
  counts: { shots: 14, stations: 71, photos: 12, videos: 4, notes: 0, cavers: 5 },
};

const rows = menuRows(base);
check('order', rows.map((r) => r.id).join(',') === 'caves,survey,map,profile,section,sheets,notebook,stations,photos,videos,notes,cavers,settings:connection,settings:survey,settings:about');
check('groups', rows.filter((r) => r.group === 'Sketch').length === 3 && rows.filter((r) => r.group === 'Notebook').length === 6 && rows.filter((r) => r.group === 'Settings').length === 3);
check('caves and survey have no group', !rows[0].group && !rows[1].group);
check('sheets: no group, its own icon', rows.find((r) => r.id === 'sheets')?.group === undefined && rows.find((r) => r.id === 'sheets')?.icon === 'sheet');
check('the shot list is called Shots', rows.find((r) => r.id === 'notebook')?.label === 'Shots');
check('one current row: Shots', rows.filter((r) => r.current).map((r) => r.id).join() === 'notebook');
check('caves detail: name, unsaved dot', rows[0].detail === 'Pitfall Cave' && rows[0].dot === 'unsaved');
check('survey detail: no instrument, hollow dot', rows[1].detail === 'no instrument' && rows[1].dot === 'link');
const on = menuRows({ ...base, linked: true, device: 'DistoX2' });
check('survey detail: the device, green dot', on[1].detail === 'DistoX2' && on[1].dot === 'link-on');
check('section detail: station', rows.find((r) => r.id === 'section')?.detail === 'A7');
check('counts on notebook views', rows.find((r) => r.id === 'stations')?.detail === '71' && rows.find((r) => r.id === 'notebook')?.detail === '14');
check('a zero count is shown', rows.find((r) => r.id === 'notes')?.detail === '0');
const noCounts = menuRows({ ...base, counts: {}, sectionStation: '' });
check('a missing count is blank', noCounts.find((r) => r.id === 'photos')?.detail === undefined);
check('no station: section has no detail', noCounts.find((r) => r.id === 'section')?.detail === undefined);

const sk = menuRows({ ...base, tab: 'sketch', sketch: 'profile' });
check('sketch profile is current', sk.filter((r) => r.current).map((r) => r.id).join() === 'profile');
const st = menuRows({ ...base, tab: 'settings', settings: 'survey' });
check('a settings section is current', st.filter((r) => r.current).map((r) => r.id).join() === 'settings:survey');
const stale = menuRows({ ...base, tab: 'settings', settings: 'gone' });
check('an unknown section falls back to the first', stale.filter((r) => r.current).map((r) => r.id).join() === 'settings:connection');
const sh = menuRows({ ...base, tab: 'sheets' });
check('sheets is current', sh.filter((r) => r.current).map((r) => r.id).join() === 'sheets');
const cv = menuRows({ ...base, tab: 'caves' });
check('caves is current', cv.filter((r) => r.current).map((r) => r.id).join() === 'caves');

const gated = menuRows({ ...base, gated: true });
check('gate: only caves open', gated.filter((r) => !r.locked).map((r) => r.id).join(',') === 'caves');
check('gate: caves is current whatever was chosen', gated.filter((r) => r.current).map((r) => r.id).join() === 'caves');

check('button: caves', JSON.stringify(buttonText({ ...base, tab: 'caves' })) === JSON.stringify({ screen: 'Caves', icon: 'folder' }));
check('button: survey', JSON.stringify(buttonText({ ...base, tab: 'survey' })) === JSON.stringify({ screen: 'Survey', icon: 'target' }));
check('button: sheets', JSON.stringify(buttonText({ ...base, tab: 'sheets' })) === JSON.stringify({ screen: 'Sheets', icon: 'sheet' }));
check('button: sketch map', JSON.stringify(buttonText({ ...base, tab: 'sketch', sketch: 'map' })) === JSON.stringify({ screen: 'Sketch', view: 'Map', icon: 'map' }));
check('button: notebook shots', JSON.stringify(buttonText(base)) === JSON.stringify({ screen: 'Notebook', view: 'Shots', icon: 'list' }));
check('videos row: film icon, its count', rows.find((r) => r.id === 'videos')?.icon === 'film' && rows.find((r) => r.id === 'videos')?.detail === '4');
check('button: notebook videos', JSON.stringify(buttonText({ ...base, notebook: 'videos' })) === JSON.stringify({ screen: 'Notebook', view: 'Videos', icon: 'film' }));
check('button: settings about', JSON.stringify(buttonText({ ...base, tab: 'settings', settings: 'about' })) === JSON.stringify({ screen: 'Settings', view: 'About', icon: 'gear' }));
check('button: settings, nothing chosen: first section', buttonText({ ...base, tab: 'settings' }).view === 'Connection');
check('button: gated shows caves', buttonText({ ...base, gated: true }).screen === 'Caves');

check('go: a view row', JSON.stringify(goTo('profile')) === JSON.stringify({ show: 'profile' }));
check('go: a settings row', JSON.stringify(goTo('settings:about')) === JSON.stringify({ show: 'settings', section: 'about' }));
check('go: sheets', JSON.stringify(goTo('sheets')) === JSON.stringify({ show: 'sheets' }));
check('go: caves', JSON.stringify(goTo('caves')) === JSON.stringify({ show: 'caves' }));

if (failures) {
  console.log(`${failures} failed`);
  process.exit(1);
}
