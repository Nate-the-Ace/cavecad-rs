// The Sheet panel's contextual tab (spec 2026-12-23-panel-tabs): its settings; Paper, Scale, Print and Save are in the panel's bar.
import type { Group } from '../Ribbon.svelte';
import SheetGroup from '../SheetGroup.svelte';
import MapStyleGroup from '../MapStyleGroup.svelte';

/** The groups of the Sheet panel's tab: the title block, which pieces show, Map Style and the section grid (each kind's
 *  look is its layer's: the Layers panel and a picked layer). */
export const sheetTab = (): Group[] => [
  { name: 'Title block', key: 'sheet:title-block', items: [], custom: SheetGroup, props: { part: 'title' } },
  { name: 'Show', key: 'sheet:show', items: [], custom: SheetGroup, props: { part: 'pieces' } },
  { name: 'Style', key: 'sheet:style', items: [], custom: MapStyleGroup, props: { part: 'style' } },
  { name: 'Passage', key: 'sheet:passage', items: [], custom: MapStyleGroup, props: { part: 'passage' } },
  { name: 'Overlaps', key: 'sheet:overlaps', items: [], custom: MapStyleGroup, props: { part: 'overlaps' } },
  { name: 'Page', key: 'sheet:page', items: [], custom: MapStyleGroup, props: { part: 'page' } },
  { name: 'Ink', key: 'sheet:ink', items: [], custom: MapStyleGroup, props: { part: 'ink' } },
  { name: 'Section grid', key: 'sheet:section-grid', items: [], custom: SheetGroup, props: { part: 'sections' } },
];
