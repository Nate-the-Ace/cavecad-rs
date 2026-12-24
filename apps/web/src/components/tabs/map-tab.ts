// The Map panel's contextual tab (spec 2026-12-23-panel-tabs): what shows, the passage and its colour, the look,
// clips, the surface (when the cave has surface data) and the view, with the Map's Undo and Redo, Locate entrance and
// Snap. What shows kind by kind and trip by trip is the Layers panel's. The desktop has no Map menu (the phone keeps one, components/Viewport3D.svelte).
import type { Group } from '../Ribbon.svelte';
import MapTab from './MapTab.svelte';
import { layerLooksItem } from './view-tabs';
import { engine } from '../../lib/engine';
import { cave, changed, haloOn, option, setOption, setPick } from '../../lib/cave.svelte';
import { anyFrozen, thawAll } from '../../lib/freeze-apply';
import { surface } from '../../lib/surface.svelte';
import { PenTool, Layers, Mountain, SlidersHorizontal, Eye, Box, Cylinder, ScanLine, Route, ArrowDownWideNarrow } from '@lucide/svelte';

/** The groups of the Map panel's tab; Surface only while the cave has surface data. */
export const mapTab = (): Group[] => [
  { name: 'Edit', key: 'map:edit', items: [], custom: MapTab, props: { part: 'edit' } },
  { name: 'Tools', key: 'map:tools', items: [], custom: MapTab, props: { part: 'tools' } },
  { name: 'Show', key: 'map:show', items: [], custom: MapTab, props: { part: 'show' } },
  { name: 'Sketches', key: 'map:sketches', items: [], custom: MapTab, props: { part: 'sketches' } },
  {
    name: 'Passage', key: 'map:passage',
    items: [
      { label: 'Void', icon: Box, title: 'The cave void: the survey passage joined with what clips measured', run: () => setOption('passage3d', 'void'), pressed: () => option<string>('passage3d', 'void') === 'void' },
      { label: 'Survey tube', icon: Cylinder, title: 'The passage from the survey only', run: () => setOption('passage3d', 'tube'), pressed: () => option<string>('passage3d', 'void') === 'tube' },
    ],
  },
  {
    name: '3D colour', key: 'map:3d-colour',
    items: [
      { label: 'Surface', icon: Layers, title: 'Floor, wall and ceiling', run: () => setOption('color3d', 'surface'), pressed: () => option<string>('color3d', 'surface') === 'surface' },
      { label: 'Source', icon: ScanLine, title: 'What shaped each part: clips, drawn sections, LRUD, filled in', run: () => setOption('color3d', 'source'), pressed: () => option<string>('color3d', 'surface') === 'source' },
      { label: 'Trip', icon: Route, title: 'One colour per trip', run: () => setOption('color3d', 'trip'), pressed: () => option<string>('color3d', 'surface') === 'trip' },
      { label: 'Depth', icon: ArrowDownWideNarrow, title: 'Shallow to deep', run: () => setOption('color3d', 'depth'), pressed: () => option<string>('color3d', 'surface') === 'depth' },
    ],
  },
  {
    name: 'Look', key: 'map:look',
    items: [
      { label: 'Ink style', icon: PenTool, title: 'Ink style: every line drawn as if inked by hand (wobble, thick and thin, tapered ends). Changes only the picture, on screen and on printed sheets', run: () => setOption('handInk', !option('handInk', false)), pressed: () => option('handInk', false) },
      layerLooksItem(),
      { label: 'Depth shading', icon: Layers, title: 'Depth shading: the passage floor is washed darker the deeper it lies, from the survey itself, with a key in the corner. Seen on the Map from the top', run: () => setOption('depthShade', !option('depthShade', false)), pressed: () => option('depthShade', false) },
      { label: 'Rock halo', icon: Mountain, title: 'Rock halo: kept in the cave, so everyone sees the same (one undo step in Settings)', run: () => (engine.setHalo('show', haloOn() ? 0 : 1), changed()), pressed: () => haloOn() },
      { label: 'Halo settings', icon: SlidersHorizontal, run: () => setPick('halo', 'halo'), pressed: () => cave.pick.kind === 'halo' },
      { label: 'Thaw all', icon: Eye, title: 'Thaw all: show every layer and trip that Freeze (or the Layers panel) has hidden', run: thawAll, disabled: () => !anyFrozen() },
    ],
  },
  { name: 'Clips', key: 'map:clips', items: [], custom: MapTab, props: { part: 'clips' } },
  ...(surface.layers !== null ? [{ name: 'Surface', key: 'map:surface', items: [], custom: MapTab, props: { part: 'surface' } }] : []),
  { name: 'View', key: 'map:view', items: [], custom: MapTab, props: { part: 'view' } },
];
