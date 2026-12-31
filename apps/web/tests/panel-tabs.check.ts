// Run: npm run test:paneltabs
import assert from 'node:assert/strict';
import { readdirSync, readFileSync } from 'node:fs';
import { CONTEXT_ID, NO_CTX, contextTabs, keepsPanelTab, isRealSwitch, onActiveChange, onContextEnd, onContextStart, onPanelActive, onPanelLeave, PANEL_PREFIX, type Ctx, type TabState } from '../src/lib/panel-tabs.ts';

const P = (id: string) => PANEL_PREFIX + id;
const switchTo = (s: TabState, ctx: Ctx, from: string, to: string, busy = false, hasTab = true) => onActiveChange(s, ctx, { from, to, real: true, busy, hasTab });
const quietly = (s: TabState, from: string, to: string, hasTab = true) => onActiveChange(s, NO_CTX, { from, to, real: false, busy: false, hasTab })[0];

// listing: command, pick, panel, each only when present
assert.deepEqual(contextTabs({ command: '', pick: '', panel: null }), []);
assert.deepEqual(contextTabs({ command: 'Wall', pick: '', panel: { id: 'map', title: 'Map' } }).map((t) => t.label), ['Wall', 'Map']);
assert.deepEqual(contextTabs({ command: '', pick: 'Picked: wall', panel: { id: 'sheet', title: 'Sheet' } }).map((t) => t.id), [CONTEXT_ID, P('sheet')]);

// switching into a panel brings its tab to the front and remembers the fixed tab
let s: TabState = { active: 'Draw', before: 'Draw' };
let c: Ctx = NO_CTX;
[s] = switchTo(s, c, '', 'sheet');
assert.deepEqual(s, { active: P('sheet'), before: 'Draw' });
// into another panel: its tab comes to the front, the remembered fixed tab stays
[s] = switchTo(s, c, 'sheet', 'map');
assert.deepEqual(s, { active: P('map'), before: 'Draw' });
// a panel without a tab: back to the fixed tab
[s] = switchTo(s, c, 'map', 'console', false, false);
assert.equal(s.active, 'Draw');
// a running command in front keeps the front, and the panel switched into is remembered
[s, c] = switchTo({ active: CONTEXT_ID, before: 'Home' }, { back: 'Home', switched: '' }, 'map', 'notebook', true);
assert.equal(s.active, CONTEXT_ID);
assert.equal(c.switched, 'notebook');
// busy, but the person had moved off the command tab: a switch acts as usual
[s] = switchTo({ active: P('sheet'), before: 'Draw' }, { back: 'Draw', switched: '' }, 'sheet', 'map', true);
assert.equal(s.active, P('map'));
// leaving (panel closed) while its tab is in front: back to the fixed tab
assert.equal(onPanelLeave({ active: P('sheet'), before: 'View' }, 'sheet').active, 'View');
assert.equal(onPanelLeave({ active: 'Home', before: 'Home' }, 'sheet').active, 'Home');
// shown again (showPanel) while already active, with a fixed tab in front: its tab comes forward again
[s] = switchTo({ active: 'Home', before: 'Home' }, NO_CTX, 'notebook', 'notebook');
assert.deepEqual(s, { active: P('notebook'), before: 'Home' });
[s] = onPanelActive({ active: 'Home', before: 'Home' }, 'notebook', { busy: false, hasTab: true });
assert.equal(s.active, P('notebook'));

// not a real switch (layout loaded, a panel closed, a panel opened from View > Panels)
// the first activation after load only records the panel: the app opens on Home
assert.deepEqual(quietly({ active: 'Home', before: 'Home' }, '', 'map'), { active: 'Home', before: 'Home' });
// a panel closed while Home is in front: Home stays
assert.deepEqual(quietly({ active: 'Home', before: 'Home' }, 'sheet', 'map'), { active: 'Home', before: 'Home' });
// a panel closed while its tab was in front: the next active panel's tab takes its place
assert.equal(quietly({ active: P('sheet'), before: 'Draw' }, 'sheet', 'map').active, P('map'));
assert.equal(quietly({ active: P('sheet'), before: 'Draw' }, 'sheet', 'console', false).active, 'Draw');
assert.equal(quietly({ active: P('sheet'), before: 'Draw' }, 'sheet', '').active, 'Draw');
// opening a panel from View > Panels while on the View tab: View stays
assert.equal(quietly({ active: 'View', before: 'View' }, 'map', 'rooms').active, 'View');

// a page clicked in Scans leaves the Scans tab in front; the same page picked elsewhere, or a station, does not
assert.equal(keepsPanelTab(P('scans'), ['scanpage', 'scanpage']), true);
assert.equal(keepsPanelTab(P('scans'), ['scanpage', 'station']), false);
assert.equal(keepsPanelTab(P('scans'), []), false);
assert.equal(keepsPanelTab(P('map'), ['scanpage']), false);
assert.equal(keepsPanelTab('Home', ['scanpage']), false);

// the command or pick tab: where its end goes back to
const start = (st: TabState, cx: Ctx, wasOn = false) => onContextStart(st, cx, wasOn);
// Draw in front, Map active: start Wall, Escape: Draw
[s, c] = start({ active: 'Draw', before: 'Draw' }, NO_CTX);
assert.equal(s.active, CONTEXT_ID);
assert.equal(onContextEnd(s, c, 'map').active, 'Draw');
// the Map tab in front: pick, clear: the Map tab
[s, c] = start({ active: P('map'), before: 'Home' }, NO_CTX);
assert.deepEqual(onContextEnd(s, c, 'map'), { active: P('map'), before: 'Home' });
// ... but if the Map is no longer the active panel (no switch recorded): the fixed tab
assert.equal(onContextEnd(s, c, '').active, 'Home');
// Home in front, pick, switch into the Notebook during the pick, clear: the Notebook tab
[s, c] = start({ active: 'Home', before: 'Home' }, NO_CTX);
[s, c] = switchTo(s, c, 'map', 'notebook', true);
assert.equal(s.active, CONTEXT_ID);
assert.equal(onContextEnd(s, c, 'notebook').active, P('notebook'));
// switched into a panel without a tab during it: back to Home
[s, c] = start({ active: 'Home', before: 'Home' }, NO_CTX);
[s, c] = switchTo(s, c, 'map', 'console', true, false);
assert.equal(onContextEnd(s, c, '').active, 'Home');
// the person moved off the pick tab (clicked the Sheet tab): the pick ending leaves it there
[s, c] = start({ active: 'Home', before: 'Home' }, NO_CTX);
s = { ...s, active: P('sheet') };
assert.equal(onContextEnd(s, c, 'sheet').active, P('sheet'));
// a pick gives way to a command with its tab still in front: the end still goes back to the first tab
[s, c] = start({ active: 'Draw', before: 'Draw' }, NO_CTX);
[s, c] = start(s, c, true);
assert.equal(c.back, 'Draw');
assert.equal(onContextEnd(s, c, 'map').active, 'Draw');
// ... with the person on the Sheet tab when the command took over: back to the Sheet tab
[s, c] = start({ active: 'Draw', before: 'Draw' }, NO_CTX);
s = { ...s, active: P('sheet') };
[s, c] = start(s, c, true);
assert.equal(onContextEnd(s, c, 'sheet').active, P('sheet'));

// what counts as the person switching panels
assert.equal(isRealSwitch({ prev: 'map', next: 'notebook', prevOpen: true, pointerRecent: true }), true);
assert.equal(isRealSwitch({ prev: 'map', next: 'notebook', prevOpen: true, pointerRecent: false }), false); // View > Panels, a layout
assert.equal(isRealSwitch({ prev: 'map', next: 'notebook', prevOpen: false, pointerRecent: true }), false); // the Map was closed
assert.equal(isRealSwitch({ prev: 'map', next: 'map', prevOpen: true, pointerRecent: true }), false); // clicked again into the same panel
assert.equal(isRealSwitch({ prev: '', next: 'map', prevOpen: false, pointerRecent: true }), true);
assert.equal(isRealSwitch({ prev: 'map', next: '', prevOpen: true, pointerRecent: true }), false);

// every panel tab's group has a key, and no two share one (the ribbon keeps fold widths by key; names repeat: Show, Passage)
const dir = new URL('../src/components/tabs/', import.meta.url);
const keys: string[] = [];
for (const f of readdirSync(dir).filter((n) => n.endsWith('-tab.ts') || n.endsWith('-tabs.ts'))) {
  const src = readFileSync(new URL(f, dir), 'utf8');
  const named = (src.match(/\bname: /g) ?? []).length;
  const keyed = (src.match(/\bkey: /g) ?? []).length;
  assert.ok(keyed >= named, `${f}: a group without a key`);
  for (const m of src.matchAll(/\bkey: '([^']+)'/g)) keys.push(m[1]);
  // scans-tab builds its groups with group(name, part): the key is scans:<part>
  if (src.includes('key: `scans:${part}`')) for (const m of src.matchAll(/group\('[^']+', '([^']+)'\)/g)) keys.push(`scans:${m[1]}`);
}
assert.ok(keys.length > 20, 'the tab files were read');
assert.equal(new Set(keys).size, keys.length, `repeated group keys: ${keys.filter((k, i) => keys.indexOf(k) !== i)}`);
// a press into an inactive panel makes its GROUP active: a panel's setActive puts its content back into the group (taken
// out and appended), so the pressed button left the page and the first click did nothing
{
  const ws = readFileSync(new URL('../src/lib/workspace.svelte.ts', import.meta.url), 'utf8');
  const at = ws.indexOf('// A press inside a panel');
  const down = ws.slice(at, ws.indexOf("el.addEventListener('pointerdown', down, true);", at));
  assert.ok(at > 0 && down.length > 0, 'the press handler was found');
  assert.ok(down.includes('group.api.setActive()'), 'the press activates the group');
  assert.ok(!down.includes('panel.api.setActive()'), 'never the panel (it re-attaches the content and loses the click)');
}
// View > More brings every closed panel with a tab of its own back, Layers included
{
  const pg = readFileSync(new URL('../src/components/PanelsGroup.svelte', import.meta.url), 'utf8');
  assert.ok(pg.includes("'layers'"), 'View > More lists Layers');
}
console.log('panel tabs ok');
