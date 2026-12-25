// Escape belongs to CaveCAD in the desktop app. macOS takes a window out of full screen when Escape comes back from
// the page unused, and most of what Escape does here (let go of the selection, end a command, close a menu) never
// said it had used the key. It is claimed once, before anything else hears it, whether or not there was something to
// end: leaving full screen is the green button's and Ctrl+Cmd+F's.
import { isDesktop } from './desktop.ts';

type Keys = Pick<EventTarget, 'addEventListener' | 'removeEventListener'>;

/** A search box with words in it empties itself on Escape: that is the web view's own doing, and it uses the key. */
const clearsItself = (t: EventTarget | null): boolean => {
  const box = t as Partial<HTMLInputElement> | null;
  return box?.type === 'search' && !!box.value;
};

/** Claims Escape from the window (desktop app only). Returns how to stop. Call once, before the app is drawn. */
export function keepEscape(on: Keys = window): () => void {
  if (!isDesktop()) return () => {};
  const claim = (event: Event) => {
    const e = event as KeyboardEvent;
    if (e.key !== 'Escape' || e.isComposing || clearsItself(e.target)) return;
    e.preventDefault();
    // what the app's own listeners ask is whether one of THEM used the key, so that stays theirs to say
    let used = false;
    Object.defineProperty(e, 'defaultPrevented', { configurable: true, get: () => used });
    e.preventDefault = () => void (used = true);
  };
  on.addEventListener('keydown', claim, true);
  return () => on.removeEventListener('keydown', claim, true);
}
