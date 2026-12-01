// Who may see what (lib/capabilities.ts), and the audit that keeps new panels and Handbook pages from leaking to free users.
// Run: npm run test:capabilities
import { readFileSync, readdirSync } from 'node:fs';
import { FREE_HANDBOOK, FREE_PANELS, MEMBER_ONLY_HANDBOOK, MEMBER_ONLY_PANELS, capabilitiesFor, pageAllowed, panelAllowed, panelKeysFromSource } from '../src/lib/capabilities.ts';

let failures = 0;
function check(what: string, ok: boolean) {
  if (!ok) failures += 1;
  console.log(`${ok ? 'ok  ' : 'FAIL'} ${what}`);
}
const has = (s: ReadonlySet<string>, ...c: string[]) => c.every((x) => s.has(x));

check('anonymous holds nothing', capabilitiesFor('anonymous', undefined).size === 0);
for (const p of ['loading', 'welcome', 'notice', 'not-invited', 'removed']) check(`${p} holds nothing`, capabilitiesFor(p, 'admin').size === 0);
check('a ready member: server and rooms', has(capabilitiesFor('ready', 'member'), 'server', 'rooms') && !capabilitiesFor('ready', 'member').has('admin'));
check('a ready admin adds admin', has(capabilitiesFor('ready', 'admin'), 'server', 'rooms', 'admin'));
check('offline member keeps server and rooms', has(capabilitiesFor('offline', 'member'), 'server', 'rooms'));
check('offline over 30 days: server only', capabilitiesFor('offline-expired', 'admin').has('server') && capabilitiesFor('offline-expired', 'admin').size === 1);

const none = capabilitiesFor('anonymous', undefined);
const member = capabilitiesFor('ready', 'member');
check('rooms panel is hidden from free users', !panelAllowed('rooms', none));
check('rooms panel is there for members', panelAllowed('rooms', member));
check('the map is for everyone', panelAllowed('map', none));
check('the rooms Handbook page is hidden from free users', !pageAllowed('rooms', none) && pageAllowed('rooms', member));

check('an unclassified panel is hidden from free users (fails closed)', !panelAllowed('brand-new', none) && panelAllowed('brand-new', member));
check('an unclassified handbook page is hidden from free users (fails closed)', !pageAllowed('brand-new', none) && pageAllowed('brand-new', member));

// The panel-key finder, proven on sample source: quoted keys, multi-line entries, component before title, conditional spreads.
const sample = `export const PANELS: Record<string, PanelDef> = {
  map: { title: 'Map', component: MapPanel },
  'cave-rooms': { title: 'Rooms', component: R },
  multi: {
    title: 'Multi',
    width: 3,
  },
  compfirst: { component: C, title: 'C' },
  "dq": {
    component: D,
    title: 'D' },
  ...(x ? { cond: { title: 'Cond', component: K } } : {}),
  notpanel: { width: 3, nested: { title: 'x' } },
};`;
const found = panelKeysFromSource(sample);
for (const k of ['map', 'cave-rooms', 'multi', 'compfirst', 'dq', 'cond']) check(`finder sees "${k}"`, found.includes(k));
check('finder ignores entries with no title of their own', !found.includes('notpanel'));

// The audit: every panel and every Handbook page is classified, and none twice.
const ws = readFileSync(new URL('../src/lib/workspace.svelte.ts', import.meta.url), 'utf8');
const panelKeys = panelKeysFromSource(ws);
check('found the panel registry', panelKeys.length >= 5);
check('found the conditional survey entry too', panelKeys.includes('survey'));
const known = new Set([...FREE_PANELS, ...MEMBER_ONLY_PANELS]);
for (const k of panelKeys) check(`panel "${k}" is classified (add it to FREE_PANELS or MEMBER_ONLY_PANELS)`, known.has(k));
for (const id of [...FREE_PANELS, ...MEMBER_ONLY_PANELS]) check(`classified panel "${id}" exists in PANELS`, panelKeys.includes(id));
check('no panel is in both lists', FREE_PANELS.every((p) => !MEMBER_ONLY_PANELS.includes(p)));

const pages = readdirSync(new URL('../src/handbook/pages/', import.meta.url)).filter((f) => f.endsWith('.md')).map((f) => f.slice(0, -3));
const knownPages = new Set([...FREE_HANDBOOK, ...MEMBER_ONLY_HANDBOOK]);
for (const p of pages) check(`handbook page "${p}" is classified`, knownPages.has(p));
for (const id of [...FREE_HANDBOOK, ...MEMBER_ONLY_HANDBOOK]) check(`classified handbook page "${id}" exists in pages/`, pages.includes(id));
check('no handbook page is in both lists', FREE_HANDBOOK.every((p) => !MEMBER_ONLY_HANDBOOK.includes(p)));

// :::member markers in the shipped pages: balanced (outside code fences), and no block links to a member-only page,
// because an offline-expired member sees the blocks (`server`) but not member-only pages (`rooms`).
for (const p of pages) {
  const text = readFileSync(new URL(`../src/handbook/pages/${p}.md`, import.meta.url), 'utf8').replace(/\r\n?/g, '\n');
  let inside = false, fence = false, balanced = true, linksMember = false;
  for (const line of text.split('\n')) {
    const t = line.trim();
    if (/^(```|~~~)/.test(t)) { fence = !fence; continue; }
    if (fence) continue;
    if (t === ':::member') { if (inside) balanced = false; inside = true; }
    else if (t === ':::') { if (!inside) balanced = false; inside = false; }
    else if (inside) for (const m of MEMBER_ONLY_HANDBOOK) if (line.includes(`](${m})`)) linksMember = true;
  }
  check(`handbook page "${p}" has balanced :::member markers`, balanced && !inside);
  check(`handbook page "${p}": no :::member block links to a member-only page`, !linksMember);
}

console.log(failures ? `${failures} failed` : 'capabilities: all passed');
process.exit(failures ? 1 : 0);
