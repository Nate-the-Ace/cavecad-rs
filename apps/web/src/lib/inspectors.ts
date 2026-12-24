// What the ribbon (and the phone's settings strip) shows when one thing that has its own tab is picked: one entry per
// kind. Stations, legs, splays, photos, voice notes, trips, members, scan pages, placed scans, viewframes, section grids, sheets and the rock halo have none (only a measurement, and what is picked on a sheet, keep a tab of their own): they are drawn from the property registry (`lib/property-defs.ts`) like
// drawn objects (spec docs/superpowers/specs/2026-12-13-ribbon-registry-design.md). To give another pickable thing a
// tab of its own: add its kind to `PickKind` in `cave.svelte.ts`, make a component that draws the `part`s listed here
// (and edits through the engine as one undoable step in its panel's own history), and register it below. Prefer the
// registry: a setting that lives only in a tab of its own cannot be edited on several things at once.

import type { Component } from 'svelte';
import type { PickKind } from './cave.svelte';
import MeasureTab from '../components/MeasureTab.svelte';
import SheetPickTab from '../components/SheetPickTab.svelte';

export interface Inspector {
  /** The tab's name. */
  title: string;
  /** The tab's groups, each drawn by `component` given its `part` (and the picked `kind`). */
  groups: { name: string; part: string }[];
  component: Component<any>;
}

/** The picked kinds that have a tab of their own (stations, legs and splays come from the registry). */
export type InspectorKind = Exclude<PickKind, '' | 'station' | 'leg' | 'splay' | 'photo' | 'voice' | 'trip' | 'member' | 'scanpage' | 'scan' | 'halo' | 'viewframe' | 'sectiongrid' | 'sheet' | 'layer'>;

export const INSPECTORS: Record<InspectorKind, Inspector> = {
  // a measurement saved on a clip: its words (its Note) come from the property registry
  measure: { title: 'Measurement', groups: [{ name: 'Measurement', part: 'info' }, { name: 'Words', part: 'Note' }], component: MeasureTab },
  // lines, symbols and words picked on a sheet in the Sheet panel (Map Style redirect R4): only their own Look, and Done.
  // One pick stands for all of them (lib/sheet-pick.svelte.ts), so the tab is this one whatever the count.
  sheetlines: { title: 'Picked on sheet', groups: [{ name: 'Look', part: 'Look' }, { name: 'Command', part: 'done' }], component: SheetPickTab },
};

/** The tab of a picked kind, or none (a station, leg or splay, or nothing picked). */
export const inspectorFor = (kind: string): Inspector | undefined => (INSPECTORS as Record<string, Inspector>)[kind];
