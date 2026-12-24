// The Layers panel's contextual tab (spec 2026-12-23-layers-design; mockup section 1d): Edit, New, States, Isolate,
// Show, Viewframe (only while a viewframe is active in the Sheet panel) and Filter. The panel keeps the filter box and
// the table.
import type { Group } from '../Ribbon.svelte';
import LayersTab from './LayersTab.svelte';
import { activeFrame } from '../../lib/layers.svelte';

/** The groups of the Layers panel's tab. */
export const layersTab = (): Group[] => {
  const frame = !!activeFrame(); // follows the sheet, the frame and the cave (a deleted or undone frame goes)
  return [
    { name: 'Edit', key: 'layers:edit', items: [], custom: LayersTab, props: { part: 'edit' } },
    { name: 'New', key: 'layers:new', items: [], custom: LayersTab, props: { part: 'new' } },
    { name: 'States', key: 'layers:states', items: [], custom: LayersTab, props: { part: 'states' } },
    { name: 'Isolate', key: 'layers:isolate', items: [], custom: LayersTab, props: { part: 'isolate' } },
    { name: 'Show', key: 'layers:show', items: [], custom: LayersTab, props: { part: 'show' } },
    ...(frame ? [{ name: 'Viewframe', key: 'layers:viewframe', items: [], custom: LayersTab, props: { part: 'viewframe' } }] : []),
    { name: 'Filter', key: 'layers:filter', items: [], custom: LayersTab, props: { part: 'filter' } },
  ];
};
