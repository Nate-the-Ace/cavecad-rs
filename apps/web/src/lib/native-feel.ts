// Small things only a phone app can do. Silent no-ops in a browser.
import { capability } from './native.ts';

export type HapticKind = 'shot' | 'success' | 'warning';

/** A tap under the finger: a shot was taken, a save worked, something needs a look. */
export const haptic = (kind: HapticKind): void => capability('haptics').send('tap', { kind });

/** Keeps the screen on (true) or lets it sleep again (false). */
export const keepAwake = (on: boolean): void => capability('keepAwake').send('set', { on });
