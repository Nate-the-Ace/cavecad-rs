// Who a photo is credited to when its trip has several photographers (crates/cave-team `capture_photographer`): the one
// picked last on this device for that trip. This keeps that choice per trip in this browser only: a convenience, never
// cave data. Engine-free, checked in Node (tests/photos.check.ts).
const KEY = 'cavecad.photographer.';

/** The bit of `Storage` used here (a stand-in in tests). */
export type KeyStore = Pick<Storage, 'getItem' | 'setItem'>;

/** This browser's storage, or null where it is blocked. */
export function deviceStorage(): KeyStore | null {
  try {
    return localStorage;
  } catch {
    return null;
  }
}

/** The caver picked last for `trip` on this device, or ''. */
export function rememberedFor(store: KeyStore | null, trip: string): string {
  try {
    return (trip && store?.getItem(KEY + trip)) || '';
  } catch {
    return '';
  }
}

/** Remembers `caver` as the photographer picked for `trip` on this device. */
export function remember(store: KeyStore | null, trip: string, caver: string): void {
  try {
    if (trip && caver) store?.setItem(KEY + trip, caver);
  } catch {
    /* not remembered */
  }
}
