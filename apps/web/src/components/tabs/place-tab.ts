// The Trim & Place panel's contextual tab (spec 2026-12-31-trim-and-place-design).
import type { Group } from '../Ribbon.svelte';
import PlaceTab from './PlaceTab.svelte';

const group = (name: string, part: string): Group => ({ name, key: `place:${part}`, items: [], custom: PlaceTab, props: { part } });

export const placeTab = (): Group[] => [group('Pages', 'pages'), group('Sketch', 'sketch'), group('List', 'list')];
