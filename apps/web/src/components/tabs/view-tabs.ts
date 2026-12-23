// The Profile and Cross Section panels' contextual tabs (spec 2026-12-23-panel-tabs); their bars keep the list, Undo and Fit.
import type { Group } from '../Ribbon.svelte';
import ProfileTab from './ProfileTab.svelte';
import SectionTab from './SectionTab.svelte';

/** The groups of the Profile panel's tab: which run, and what shows. */
export const profileTab = (): Group[] => [
  { name: 'Run', key: 'profile:run', items: [], custom: ProfileTab, props: { part: 'run' } },
  { name: 'Show', key: 'profile:show', items: [], custom: ProfileTab, props: { part: 'show' } },
];

/** The groups of the Cross Section panel's tab: which station, and what shows. */
export const sectionTab = (): Group[] => [
  { name: 'Station', key: 'section:station', items: [], custom: SectionTab, props: { part: 'station' } },
  { name: 'Show', key: 'section:show', items: [], custom: SectionTab, props: { part: 'show' } },
];
