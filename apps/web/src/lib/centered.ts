// Windows that slide up from the bottom on the phone stand in the middle of any larger screen (Nathan, 2026-12-31). They are
// taken out of the button or bar that opened them (whose styles would reach in and whose layer would hide them) and follow
// the part of the screen the on-screen keyboard leaves, so what is typed into stays in sight.
import { phone } from './phone.svelte';

/** `use:centered` on a window's wrapper: on anything but the phone it moves to the page itself (the window gives it the class `mid`). */
export function centered(node: HTMLElement): { destroy: () => void } {
  if (phone.on) return { destroy: () => {} };
  document.body.append(node);
  const view = window.visualViewport;
  const follow = () => {
    node.style.setProperty('--mid', `${(view?.offsetTop ?? 0) + (view?.height ?? innerHeight) / 2}px`);
    node.style.setProperty('--tall', `${(view?.height ?? innerHeight) - 24}px`);
  };
  follow();
  view?.addEventListener('resize', follow);
  view?.addEventListener('scroll', follow);
  return {
    destroy: () => {
      view?.removeEventListener('resize', follow);
      view?.removeEventListener('scroll', follow);
      node.remove();
    },
  };
}
