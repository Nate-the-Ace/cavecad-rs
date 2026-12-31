// No panel opens another, and nothing rearranges the panels by itself (Nathan, 2026-12-31): where panels go is the
// person's own choice, kept in View > Saved layouts. Run: npm run test:panelsstayput
//
// Every place that may open a panel is listed here with what the person pressed to ask for that panel by name (or by
// its own mark). A new caller fails this check: add it only when the press asks for the panel or starts a command done in it, never as a side effect.
import assert from 'node:assert/strict';
import { readdirSync, readFileSync } from 'node:fs';

const SRC = new URL('../src/', import.meta.url);
const files = (readdirSync(SRC, { recursive: true }) as string[]).filter((f) => /\.(svelte|ts)$/.test(f)).map((f) => f.replaceAll('\\', '/'));

/** file: how many calls it makes, and what asks for them. */
const ASKED: Record<string, [number, string]> = {
  'App.svelte': [1, 'following a link to a shared pattern'],
  'panels/MapPanel.svelte': [1, "the live strip's button for the Survey panel"],
  'components/Ribbon.svelte': [4, 'the Rooms, Chat and Symbols buttons, and Pick entrance, which is done on the Map'],
  'components/Viewport3D.svelte': [2, "a station's camera or microphone mark"],
  'components/SheetGroup.svelte': [1, "New grid, in the Sheet panel's own tab"],
  'components/PickActions.svelte': [6, 'buttons named for the panel or what it shows, and Pick stations and Work inside, which are done in the Sheet panel'],
  'components/PhoneObjectSettings.svelte': [1, 'the Section button (phone)'],
  'components/tabs/ScansTab.svelte': [1, 'the Notebook button'],
  'components/tabs/NotebookTab.svelte': [1, 'the Scans button'],
  'components/tabs/PlaceTab.svelte': [1, 'the Scans button'],
  'components/tabs/LayersTab.svelte': [3, "the Layers button, and New layer and New group in the Layers panel's own tab"],
  'lib/context-items.ts': [2, 'Show on the map and Cross section here, in the right-click menu'],
  'lib/pattern-focus.svelte.ts': [1, 'Edit pattern…'],
  'lib/media-play.svelte.ts': [1, 'View, or Play on a clip shown nowhere'],
  'lib/pad-cave.svelte.ts': [1, 'the In cave switch, which is worked on the Map'],
  'lib/handbook-open.ts': [1, 'a Handbook link'],
  'lib/tour-ui.ts': [5, "the tutorial, on its own arrangement (the person's comes back after)"],
  'lib/handbook-shot.ts': [1, 'the Handbook picture tool'],
};

const opened: Record<string, number> = {};
for (const f of files) {
  if (f === 'lib/workspace.svelte.ts') continue; // where it is written
  const code = readFileSync(new URL(f, SRC), 'utf8').replace(/^\s*(\/\/|\*|\/\*\*).*$/gm, '');
  const n = code.match(/\bshowPanel\(/g)?.length ?? 0;
  if (n) opened[f] = n;
  // a whole arrangement is laid out by the View tab's Layout buttons only
  if (f !== 'components/Ribbon.svelte') assert.ok(!/\b(workLayout|surveyLayout|resetLayout)\(/.test(code) || f === 'lib/run-function.ts', `${f} rearranges the panels`);
}
assert.deepEqual(opened, Object.fromEntries(Object.entries(ASKED).map(([f, [n]]) => [f, n])));

// no reaction to a change of state opens a panel: only a press does
for (const f of files.filter((x) => x.startsWith('panels/') || x.startsWith('components/'))) {
  const code = readFileSync(new URL(f, SRC), 'utf8');
  for (const m of code.matchAll(/^( *)\$effect\(\(\) => \{\n([\s\S]*?)^\1\}\);/gm)) assert.ok(!m[2].includes('showPanel('), `${f} opens a panel from an effect`);
}
console.log('panels stay put: ok');
