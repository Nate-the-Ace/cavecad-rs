// What the ribbon (and the phone's settings strip) shows when one thing that has its own tab is picked: one entry per
// kind. Stations, legs, splays, photos and voice notes have none: they are drawn from the property registry (`lib/property-defs.ts`) like
// drawn objects (spec docs/superpowers/specs/2026-12-13-ribbon-registry-design.md). To give another pickable thing a
// tab of its own: add its kind to `PickKind` in `cave.svelte.ts`, make a component that draws the `part`s listed here
// (and edits through the engine as one undoable step in its panel's own history), and register it below. Prefer the
// registry: a setting that lives only in a tab of its own cannot be edited on several things at once.

import type { Component } from 'svelte';
import type { PickKind } from './cave.svelte';
import HaloTab from '../components/HaloTab.svelte';
import ViewframeTab from '../components/ViewframeTab.svelte';
import ScanTab from '../components/ScanTab.svelte';
import SectionGridTab from '../components/SectionGridTab.svelte';
import MeasureTab from '../components/MeasureTab.svelte';

export interface Inspector {
  /** The tab's name. */
  title: string;
  /** The tab's groups, each drawn by `component` given its `part` (and the picked `kind`). */
  groups: { name: string; part: string }[];
  component: Component<any>;
}

/** The picked kinds that have a tab of their own (stations, legs and splays come from the registry). */
export type InspectorKind = Exclude<PickKind, '' | 'station' | 'leg' | 'splay' | 'photo' | 'voice' | 'trip' | 'member' | 'scanpage'>;

export const INSPECTORS: Record<InspectorKind, Inspector> = {
  halo: { title: 'Rock halo', groups: [{ name: 'Rock halo', part: 'main' }], component: HaloTab },
  viewframe: { title: 'Viewframe', groups: [{ name: 'Scale', part: 'scale' }, { name: 'Frame', part: 'lock' }], component: ViewframeTab },
  // a grid of cross sections on sheets (picked by choosing one of its sheets in the Sheet panel)
  sectiongrid: {
    title: 'Section grid',
    groups: [
      { name: 'Sections', part: 'sections' },
      { name: 'Scale', part: 'scale' },
      { name: 'Paper', part: 'paper' },
      { name: 'Cell', part: 'cell' },
      { name: 'Grid', part: 'grid' },
    ],
    component: SectionGridTab,
  },
  // a placed scan: its settings in that view come from the property registry
  scan: { title: 'Scan', groups: [{ name: 'Scan', part: 'info' }, { name: 'Clean paper', part: 'clean' }, { name: 'Show', part: 'show' }], component: ScanTab },
  // a measurement saved on a clip: its words (its Note) come from the property registry
  measure: { title: 'Measurement', groups: [{ name: 'Measurement', part: 'info' }, { name: 'Words', part: 'Note' }], component: MeasureTab },
};

/** The tab of a picked kind, or none (a station, leg or splay, or nothing picked). */
export const inspectorFor = (kind: string): Inspector | undefined => (INSPECTORS as Record<string, Inspector>)[kind];
