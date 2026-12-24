// How freely the Map's view moves (Nathan, 2026-12-23): three states, one setting kept on this device (`mapHold`).
// Free turns every way; Pinned stays a flat plan seen from above (pan, zoom and the two-finger twist); Locked only pans
// and zooms. The old two-state `mapLock` is read when there is no `mapHold` yet, and kept in step for older readers.
import { Lock, Pin, Rotate3d } from '@lucide/svelte';
import { option, setOption } from './cave.svelte';

export type ViewHold = 'free' | 'pin' | 'lock';

export const HOLDS: { id: ViewHold; name: string; title: string; icon: typeof Lock }[] = [
  { id: 'free', name: 'Free', title: 'The view turns every way', icon: Rotate3d },
  { id: 'pin', name: 'Pinned', title: 'A flat plan from above: pan, zoom and twist with two fingers, never tipped into 3D', icon: Pin },
  { id: 'lock', name: 'Locked', title: 'Pan and zoom only: nothing turns', icon: Lock },
];

/** The view's hold now (reactive where options are). */
export function viewHold(): ViewHold {
  const v = option<string>('mapHold', '');
  if (v === 'free' || v === 'pin' || v === 'lock') return v;
  return option('mapLock', false) ? 'lock' : 'free';
}

export function setViewHold(h: ViewHold): void {
  setOption('mapHold', h);
  setOption('mapLock', h === 'lock');
}
