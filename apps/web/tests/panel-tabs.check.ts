// Run: npm run test:paneltabs
import assert from 'node:assert/strict';
import { contextTabs, onPanelActive, onPanelLeave, PANEL_PREFIX, type TabState } from '../src/lib/panel-tabs.ts';

// listing: command, pick, panel, each only when present
assert.deepEqual(contextTabs({ command: '', pick: '', panel: null }), []);
assert.deepEqual(contextTabs({ command: 'Wall', pick: '', panel: { id: 'map', title: 'Map' } }).map((t) => t.label), ['Wall', 'Map']);
assert.deepEqual(contextTabs({ command: '', pick: 'Picked: wall', panel: { id: 'sheet', title: 'Sheet' } }).map((t) => t.id), ['\u0000command', `${PANEL_PREFIX}sheet`]);

// clicking into a panel brings its tab to the front and remembers the fixed tab
let s: TabState = { active: 'Draw', before: 'Draw' };
s = onPanelActive(s, 'sheet', { commandRunning: false, hasTab: true });
assert.equal(s.active, `${PANEL_PREFIX}sheet`);
assert.equal(s.before, 'Draw');
// into another panel: its tab comes to the front, the remembered fixed tab stays
s = onPanelActive(s, 'map', { commandRunning: false, hasTab: true });
assert.equal(s.active, `${PANEL_PREFIX}map`);
assert.equal(s.before, 'Draw');
// a panel without a tab: back to the fixed tab
s = onPanelActive(s, 'console', { commandRunning: false, hasTab: false });
assert.equal(s.active, 'Draw');
// a running command keeps the front
s = { active: '\u0000command', before: 'Home' };
s = onPanelActive(s, 'map', { commandRunning: true, hasTab: true });
assert.equal(s.active, '\u0000command');
// a pick in front keeps it too (no flicker), and the fixed tab to go back to is kept
s = { active: '\u0000command', before: 'Draw' };
s = onPanelActive(onPanelLeave(s, 'console'), 'sheet', { commandRunning: true, hasTab: true });
assert.deepEqual(s, { active: '\u0000command', before: 'Draw' });
// leaving (panel closed) while its tab is in front: back to the fixed tab
s = { active: `${PANEL_PREFIX}sheet`, before: 'View' };
assert.equal(onPanelLeave(s, 'sheet').active, 'View');
// leaving while a fixed tab is in front: stays
assert.equal(onPanelLeave({ active: 'Home', before: 'Home' }, 'sheet').active, 'Home');
// shown again (showPanel) while already active, with a fixed tab in front: its tab comes forward again
s = onPanelActive({ active: 'Home', before: 'Home' }, 'notebook', { commandRunning: false, hasTab: true });
assert.equal(s.active, `${PANEL_PREFIX}notebook`);
assert.equal(s.before, 'Home');
console.log('panel tabs ok');
