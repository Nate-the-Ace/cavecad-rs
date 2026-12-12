// What the ribbon shows when something in the survey is picked: one entry per kind of pickable thing.
// To make another thing (a drawn feature, a trip, ...) pickable: add its kind to `PickKind` in
// `cave.svelte.ts`, make a component that draws the `part`s listed here (and edits through the engine as
// one undoable step in its panel's own history), and register it below. The ribbon builds the tab from it.

import type { Component } from 'svelte';
import type { PickKind } from './cave.svelte';
import StationTab from '../components/StationTab.svelte';
import ShotTab from '../components/ShotTab.svelte';
import HaloTab from '../components/HaloTab.svelte';
import ViewframeTab from '../components/ViewframeTab.svelte';
import ScanTab from '../components/ScanTab.svelte';
import SectionGridTab from '../components/SectionGridTab.svelte';
import PhotoTab from '../components/PhotoTab.svelte';
import VoiceNoteTab from '../components/VoiceNoteTab.svelte';
import MeasureTab from '../components/MeasureTab.svelte';

export interface Inspector {
  /** The tab's name. */
  title: string;
  /** The tab's groups, each drawn by `component` given its `part` (and the picked `kind`). */
  groups: { name: string; part: string }[];
  component: Component<any>;
}

const shot = (title: string): Inspector => ({
  title,
  groups: [
    { name: title, part: 'info' },
    { name: 'Measured', part: 'reading' },
    { name: 'Note and flags', part: 'note' },
    { name: 'Mark', part: 'mark' },
  ],
  component: ShotTab,
});

export const INSPECTORS: Record<Exclude<PickKind, ''>, Inspector> = {
  station: {
    title: 'Station',
    groups: [
      { name: 'Station', part: 'info' },
      { name: 'Passage (LRUD)', part: 'walls' },
      { name: 'Notes', part: 'notes' },
      { name: 'Mark', part: 'mark' },
    ],
    component: StationTab,
  },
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
  leg: shot('Survey leg'),
  splay: shot('Splay'),
  // a placed scan: its settings in that view come from the property registry
  scan: { title: 'Scan', groups: [{ name: 'Scan', part: 'info' }, { name: 'Clean paper', part: 'clean' }, { name: 'Show', part: 'show' }], component: ScanTab },
  // a station photo: its Station and caption come from the property registry
  photo: { title: 'Photo', groups: [{ name: 'Photo', part: 'info' }, { name: 'Station', part: 'Photo' }, { name: 'Caption', part: 'Note' }], component: PhotoTab },
  // a voice note: its Station, Text (where it applies) and title (its Note) come from the property registry
  voice: { title: 'Voice note', groups: [{ name: 'Voice note', part: 'info' }, { name: 'Station and text', part: 'Voice note' }, { name: 'Title', part: 'Note' }], component: VoiceNoteTab },
  // a measurement saved on a clip: its words (its Note) come from the property registry
  measure: { title: 'Measurement', groups: [{ name: 'Measurement', part: 'info' }, { name: 'Words', part: 'Note' }], component: MeasureTab },
};
