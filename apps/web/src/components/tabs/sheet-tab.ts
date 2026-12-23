// The Sheet panel's contextual tab (spec 2026-12-23-panel-tabs): its settings; Paper, Scale, Print and Save are in the panel's bar.
import type { Group } from '../Ribbon.svelte';
import SheetGroup from '../SheetGroup.svelte';
import MapStyleGroup from '../MapStyleGroup.svelte';

/** The groups of the Sheet panel's tab: the title block, which pieces show, Map Style and the section grid. */
export const sheetTab = (): Group[] => [
  { name: 'Title block', items: [], custom: SheetGroup, props: { part: 'title' } },
  { name: 'Show', items: [], custom: SheetGroup, props: { part: 'pieces' } },
  { name: 'Style', items: [], custom: MapStyleGroup, props: { part: 'style' } },
  { name: 'Kind', items: [], custom: MapStyleGroup, props: { part: 'kind' } },
  { name: 'Passage', items: [], custom: MapStyleGroup, props: { part: 'passage' } },
  { name: 'Overlaps', items: [], custom: MapStyleGroup, props: { part: 'overlaps' } },
  { name: 'Page', items: [], custom: MapStyleGroup, props: { part: 'page' } },
  { name: 'Ink', items: [], custom: MapStyleGroup, props: { part: 'ink' } },
  { name: 'Section grid', items: [], custom: SheetGroup, props: { part: 'sections' } },
];
