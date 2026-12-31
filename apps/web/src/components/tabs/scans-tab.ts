// The Scans panel's contextual tab (spec 2026-12-23-panel-tabs); the panel keeps Undo, Fit, finding a page and the list.
import type { Group } from '../Ribbon.svelte';
import ScansTab from './ScansTab.svelte';

const group = (name: string, part: string): Group => ({ name, key: `scans:${part}`, items: [], custom: ScansTab, props: { part } });

export const scansTab = (): Group[] => [group('Add', 'add'), group('Page', 'page'), group('Sketch', 'sketch'), group('List', 'list')];
