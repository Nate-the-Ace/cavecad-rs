// The Scans panel's contextual tab (spec 2026-12-23-panel-tabs); the panel keeps Undo, Find a scan, the page tree
// and its folder line, and the trim and align bars.
import type { Group } from '../Ribbon.svelte';
import ScansTab from './ScansTab.svelte';
import { scansView, workable } from '../../lib/scans-view.svelte';

const group = (name: string, part: string): Group => ({ name, key: `scans:${part}`, items: [], custom: ScansTab, props: { part } });

/** The groups of the Scans panel's tab; Matches only while the survey moved under the page on show (as the panel showed it). */
export const scansTab = (): Group[] => [
  group('Add', 'add'),
  group('Tools', 'tools'),
  group('Place', 'place'),
  group('List', 'list'),
  ...(workable() && scansView.drifted ? [group('Matches', 'matches')] : []),
  group('Go to', 'goto'),
];
