// The Profile and Cross Section panels' contextual tabs (spec 2026-12-23-panel-tabs); their bars keep the list, Undo and Fit.
import type { Group, Item } from '../Ribbon.svelte';
import ProfileTab from './ProfileTab.svelte';
import SectionTab from './SectionTab.svelte';
import { option, setOption } from '../../lib/cave.svelte';
import { Palette } from '@lucide/svelte';

/** The Layer looks switch (a device setting, off by default), in the Look group of the Map, Profile and Cross Section:
 *  on, the working views draw each thing in its layer's look; sheets always do. */
export const layerLooksItem = (): Item => ({
  label: 'Layer looks',
  icon: Palette,
  title: "Layer looks: every line in its layer's colour, weight, linetype and transparency, as on sheets (on this device)",
  run: () => setOption('layerLooks', !option('layerLooks', false)),
  pressed: () => option('layerLooks', false),
});

/** The groups of the Profile panel's tab: which run, what shows, and the look. */
export const profileTab = (): Group[] => [
  { name: 'Run', key: 'profile:run', items: [], custom: ProfileTab, props: { part: 'run' } },
  { name: 'Show', key: 'profile:show', items: [], custom: ProfileTab, props: { part: 'show' } },
  { name: 'Look', key: 'profile:look', items: [layerLooksItem()] },
];

/** The groups of the Cross Section panel's tab: which station, what shows, and the look. */
export const sectionTab = (): Group[] => [
  { name: 'Station', key: 'section:station', items: [], custom: SectionTab, props: { part: 'station' } },
  { name: 'Show', key: 'section:show', items: [], custom: SectionTab, props: { part: 'show' } },
  { name: 'Look', key: 'section:look', items: [layerLooksItem()] },
];
