// The list of functions a shortcut can run, each with the options a shortcut may preset. Built here from what the
// engine and the app already list (line types, fills, symbols, panels, each command's options), so nothing is named
// twice. Pure: the caller hands in those lists (`functions.svelte.ts` gathers them from the running app).
//
// PROVISIONAL HOME: the drawing functions and their options are to move into the Rust engine (one catalogue for every
// client); this file then keeps only the app's own functions (panels, files, views). Ids must not change in the move.

import type { FunctionDef, FunctionOption } from './aliases.ts';
import type { OptionDef } from './commands.ts';

/** What the catalogue is built from. */
export interface CatalogSource {
  /** The line types by ribbon group, as the engine lists them (text and the note with a leader among them). */
  lineGroups: { name: string; tools: { key: string; label: string }[] }[];
  fills: { key: string; label: string }[];
  /** The caver's own fills, by name. */
  customFills: string[];
  symbols: { key: string; name: string; category: string }[];
  panels: { id: string; title: string }[];
  /** A running command's options (`optionsFor` in commands.ts). */
  optionsFor: (command: string) => OptionDef[];
  /** A range option's value in words, in the units on screen. */
  show: (def: OptionDef, value: number) => string;
}

/** Options that belong to this device's hardware: a shortcut follows the account, so it never sets them. */
const DEVICE_OPTIONS = new Set(['finger', 'pressure', 'penButtonErases']);

/** Line "types" that are functions of their own (they ask for words, not just a stroke). */
const OWN_FUNCTION = new Set(['text', 'callout']);

/** The 26 directions the view cube offers are too many to name here: the six faces and the home view. */
const DIRECTIONS = [
  { value: 'top', label: 'Top (plan)' },
  { value: 'bottom', label: 'Bottom' },
  { value: 'north', label: 'From the north' },
  { value: 'south', label: 'From the south' },
  { value: 'east', label: 'From the east' },
  { value: 'west', label: 'From the west' },
];

/** The catalogue: every function a shortcut can run. */
export function buildCatalog(src: CatalogSource): FunctionDef[] {
  const preset = (command: string, rename: Record<string, string> = {}): FunctionOption[] =>
    src
      .optionsFor(command)
      .filter((o) => !DEVICE_OPTIONS.has(o.id))
      .map((o): FunctionOption => {
        const label = rename[o.id] ?? o.label;
        if (o.kind === 'range') return { id: o.id, label, hint: o.hint, kind: 'range', min: o.min, max: o.max, step: o.step, show: (v) => src.show(o, v) };
        if (o.kind === 'toggle') return { id: o.id, label, hint: o.hint, kind: 'toggle' };
        return { id: o.id, label, hint: o.hint, kind: 'text', placeholder: o.placeholder };
      });

  const lineTypes = src.lineGroups.flatMap((g) => g.tools.filter((t) => !OWN_FUNCTION.has(t.key)).map((t) => ({ value: t.key, label: t.label, group: g.name })));
  const has = (key: string) => src.lineGroups.some((g) => g.tools.some((t) => t.key === key));
  const fn = (id: string, label: string, group: string, hint: string, options: FunctionOption[] = []): FunctionDef => ({ id, label, group, hint, options });
  /** Which layer what is drawn goes on (spec 2026-12-23-layers-design): a name, since a shortcut follows the account into every cave. */
  const layer: FunctionOption = { id: 'layer', label: 'Layer', hint: 'The layer what is drawn goes on, by name. A cave without that layer puts it on its usual one.', kind: 'text', placeholder: 'Layer name' };

  const draw: FunctionDef[] = [
    fn('draw.line', 'Line', 'Draw', 'Draw a line in the Map, Profile or Cross Section. With no type set it draws the type used last.', [
      { id: 'type', label: 'Type', hint: 'What the line is: a wall, a ledge, a pit edge, ...', kind: 'choice', choices: lineTypes },
      layer,
      ...preset(lineTypes[0]?.value ?? 'wall'),
    ]),
    ...(has('text') ? [fn('draw.text', 'Text', 'Draw', 'Place words in a view.', [layer, ...preset('text', { symbolSize: 'Size' })])] : []),
    ...(has('callout') ? [fn('draw.callout', 'Note with leader', 'Draw', 'Place a note with a leader line to what it is about.', [layer, ...preset('callout', { label: 'Note', symbolSize: 'Size' })])] : []),
    fn('draw.fill', 'Area fill', 'Draw', 'Draw all the way round an area to fill it. With no fill set it uses the one used last.', [
      {
        id: 'fill',
        label: 'Fill',
        hint: 'What the ground is: sand, clay, water, ...',
        kind: 'choice',
        choices: [...src.fills.map((f) => ({ value: f.key, label: f.label })), ...src.customFills.map((name) => ({ value: `pat:${name}`, label: name, group: 'Your fills' }))],
      },
      layer,
      ...preset('fill-'),
    ]),
    fn('draw.symbol', 'Symbol', 'Draw', 'Place a symbol. With no symbol set it places the one used last.', [
      { id: 'symbol', label: 'Symbol', hint: 'Which symbol to place', kind: 'choice', choices: src.symbols.map((s) => ({ value: s.key, label: s.name, group: s.category })) },
      layer,
      ...preset('sym-'),
    ]),
    fn('draw.brush', 'Brush', 'Draw', 'Drag through a passage on the Map to strew rock where you swept.', [
      { id: 'rock', label: 'Rock', hint: 'What the brush strews', kind: 'choice', choices: [{ value: 'blocks', label: 'Boulders' }, { value: 'debris', label: 'Rubble' }] },
      ...preset('brush-'),
    ]),
    fn('draw.clip-walls', 'Walls from clips', 'Draw', 'Wall guides at the picked station from its clips with depth, in the Map, Profile and Cross Section, to snap to or to make into wall lines.', preset('clipWalls')),
  ];

  const edit: FunctionDef[] = [
    fn('edit.eraser', 'Eraser', 'Edit', 'Rub out parts of what is drawn.', preset('eraser')),
    fn('edit.trim', 'Trim', 'Edit', 'Cut a line back to where it crosses another.', preset('trim')),
    fn('edit.join', 'Join', 'Edit', 'Make one line of the selected lines that meet end to end.'),
    fn('edit.freeze', 'Freeze', 'Edit', 'Hide everything of the selected type in every view, like freezing a layer. The same switch as its tick box in the Show list of the Map tab.'),
    fn('edit.copy', 'Copy', 'Edit', 'Copy what is selected.'),
    fn('edit.paste', 'Paste', 'Edit', 'Paste what was copied.'),
    fn('edit.delete', 'Delete', 'Edit', 'Delete what is selected.'),
    fn('edit.select-all', 'Select all', 'Edit', 'Select everything drawn in the panel in use.'),
    fn('edit.undo', 'Undo', 'Edit', 'Undo the last change in the panel in use.'),
    fn('edit.redo', 'Redo', 'Edit', 'Redo what was undone in the panel in use.'),
    fn('edit.done', 'Done', 'Edit', 'Finish the tool that is running.'),
    fn('edit.cancel', 'Cancel', 'Edit', 'Put the running tool down, or drop the selection.'),
    fn('edit.repeat', 'Repeat last', 'Edit', 'Run the last function again.'),
  ];

  const toggle = (id: string, label: string, hint: string): FunctionDef =>
    fn(id, label, 'View', hint, [{ id: 'on', label: 'Turn', hint: 'Set it on or off. With nothing set, the shortcut switches it.', kind: 'toggle' }]);
  const view: FunctionDef[] = [
    fn('view.zoom-extents', 'Zoom to the whole cave', 'View', 'Fit the whole cave in the Map.'),
    fn('view.look', 'Look from', 'View', 'Turn the Map to look from a direction.', [{ id: 'direction', label: 'Direction', kind: 'choice', choices: DIRECTIONS }]),
    fn('view.units', 'Units', 'View', 'What lengths are shown and typed in. With nothing set, the shortcut switches between them.', [
      { id: 'units', label: 'Units', kind: 'choice', choices: [{ value: 'metric', label: 'Metric' }, { value: 'imperial', label: 'Imperial' }] },
    ]),
    toggle('snap.toggle', 'Object snap', 'Picked points snap to what is drawn.'),
    toggle('view.ink', 'Ink style', 'Every line drawn as if inked by hand.'),
    toggle('view.layer-looks', 'Layer looks', "Every line in its layer's look, as on sheets."),
    toggle('view.depth-shade', 'Depth shading', 'The passage floor washed darker the deeper it lies.'),
    toggle('view.halo', 'Rock halo', 'The rock around the passage.'),
    toggle('view.lock', 'Lock view', 'Keep the Map from turning: pan and zoom only.'),
    toggle('view.pin', 'Pin to plan', 'Keep the Map a flat plan: pan, zoom and twist, never tipped into 3D.'),
    fn('view.thaw-all', 'Thaw all', 'View', 'Show every type that Freeze or the Show list has hidden.'),
    fn('view.reset-layout', 'Reset panel layout', 'View', 'Put the panels back where they started.'),
  ];

  const panels: FunctionDef[] = src.panels.map((p) => fn(`panel.${p.id}`, p.title, 'Panels', `Show or hide the ${p.title} panel.`));

  const file: FunctionDef[] = [
    fn('file.caves', 'Caves', 'File', 'Open the Cave Shelf.'),
    fn('file.new', 'New cave', 'File', 'Start a cave from nothing.'),
    fn('file.open', 'Open', 'File', 'Open a CaveCAD file.'),
    fn('file.save-copy', 'Save a copy', 'File', 'Save a copy of the cave as a CaveCAD file wherever you choose.'),
    fn('file.folder', 'Folder', 'File', 'Give the cave a folder on this computer, or show the one it has.'),
    fn('file.surface', 'Surface Data', 'File', 'Download the aerial photo and ground elevation above the cave.'),
    fn('app.aliases', 'Aliases and shortcuts', 'File', 'Open this window.'),
  ];

  return [...draw, ...edit, ...view, ...panels, ...file];
}

/** The catalogue's groups, in the order the editor lists them. */
export const GROUP_ORDER = ['Draw', 'Edit', 'View', 'Panels', 'File'];
