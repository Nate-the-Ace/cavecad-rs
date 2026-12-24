// The Notebook panel's contextual tab (spec 2026-12-23-panel-tabs); its bar keeps Undo and the trip chip.
import type { Group } from '../Ribbon.svelte';
import NotebookTab from './NotebookTab.svelte';
import RegistryGroup from '../RegistryGroup.svelte';
import { cave } from '../../lib/cave.svelte';
import { byGroup } from '../../lib/properties';
import { loadSubjects, sharedProps, type AnySubject } from '../../lib/property-defs';

/** The shown trip as a registry subject (read again after every change), or none. */
function tripSubjects(): AnySubject[] {
  void cave.version;
  if (!cave.trip) return [];
  try {
    return loadSubjects({ trips: [cave.trip] });
  } catch {
    return []; // the engine is not loaded yet
  }
}

/** The groups of the Notebook panel's tab: trip actions, the shown trip's registry settings (one group per registry group), and Go to. */
export const notebookTab = (): Group[] => {
  const subjects = tripSubjects();
  return [
    { name: 'Trip', key: 'notebook:trip', items: [], custom: NotebookTab, props: { part: 'trip' } },
    ...byGroup(sharedProps(subjects)).map((g) => ({
      name: g.group === 'Trip' ? 'Trip settings' : g.group,
      key: `notebook:reg:${g.group}`,
      items: [],
      custom: RegistryGroup,
      props: { part: g.group, subjects },
    })),
    { name: 'Go to', key: 'notebook:goto', items: [], custom: NotebookTab, props: { part: 'goto' } },
  ];
};
