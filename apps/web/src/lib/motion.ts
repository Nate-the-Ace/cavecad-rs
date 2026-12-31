// How things move in the app on a phone or an iPad (Nathan, 2026-12-31; spec
// docs/superpowers/specs/2026-12-31-app-motion-design.md). Every move answers a tap or a shot, is short, and never holds
// anything up. With Reduce Motion on, things fade in place instead.
import { cubicOut } from 'svelte/easing';
import type { TransitionConfig } from 'svelte/transition';
import { isIOSDevice } from './deliver-file';
import { isDesktop } from './desktop';

/** A sheet or a card. */
export const SHEET_MS = 240;
/** A fade from one view to another. */
export const FADE_MS = 180;
/** The cave's picture growing into the drawing, and back. */
export const FLIGHT_MS = 450;

export const still = () => typeof matchMedia === 'function' && matchMedia('(prefers-reduced-motion: reduce)').matches;

/** The app itself on an iPhone or iPad: the computer and the website keep their look. */
export const inApp = () => isDesktop() && isIOSDevice(navigator.userAgent, navigator.platform ?? '', navigator.maxTouchPoints ?? 0);

const fading: TransitionConfig = { duration: FADE_MS, css: (t) => `opacity: ${t}` };

/** A sheet up from the bottom edge, and back down. */
export function up(_: Element): TransitionConfig {
  return still() ? fading : { duration: SHEET_MS, easing: cubicOut, css: (_t, u) => `transform: translateY(${u * 100}%)` };
}

/** The shade behind a sheet. */
export const shade = (_: Element): TransitionConfig => fading;

/** A menu down from the bar above it. Never clipped: a quick second tap must land on it while it still opens. */
export function down(_: Element): TransitionConfig {
  return still() ? fading : { duration: 160, easing: cubicOut, css: (t, u) => `opacity: ${t}; transform: translateY(${u * -12}px)` };
}

/**
 * A box at the top that opens out of the line that was tapped, and closes back into it (use with `in:` and `out:`). The
 * box itself only fades: moving it while it takes the keyboard makes iOS scroll the page after it. An empty stand-in
 * makes the journey.
 */
export function outOf(node: Element, line: () => Element | undefined, { direction }: { direction?: 'in' | 'out' | 'both' } = {}): TransitionConfig {
  const from = line()?.getBoundingClientRect();
  if (still() || !from) return fading;
  const to = node.getBoundingClientRect();
  const at = (r: DOMRect) => ({ left: `${r.left}px`, top: `${r.top}px`, width: `${r.width}px`, height: `${r.height}px` });
  const ghost = document.createElement('div');
  ghost.setAttribute('aria-hidden', 'true');
  ghost.style.cssText = 'position:fixed;z-index:81;pointer-events:none;box-sizing:border-box;background:var(--panel-2);border:1px solid var(--line)';
  document.body.append(ghost);
  const ends = direction === 'out' ? [at(to), at(from)] : [at(from), at(to)];
  const trip = ghost.animate([{ ...ends[0], opacity: 1 }, { ...ends[1], opacity: 1, offset: 0.85 }, { ...ends[1], opacity: 0 }], { duration: SHEET_MS + 40, easing: 'cubic-bezier(.4,0,.2,1)', fill: 'both' });
  void trip.finished.catch(() => undefined).then(() => ghost.remove());
  return direction === 'out' ? { duration: 80, css: (t) => `opacity: ${t}` } : { delay: 160, duration: 100, css: (t) => `opacity: ${t}` };
}

/** The two station names of the shot being taken: when the To station becomes the From, it slides across. */
export function stepNames(row: HTMLElement, names: { from: string; to: string }) {
  let was = names;
  return {
    update(now: { from: string; to: string }) {
      const stepped = now.from !== was.from && now.from === was.to;
      was = now;
      if (!stepped || still()) return;
      const [a, b] = row.querySelectorAll('input');
      if (!a || !b) return;
      const gap = b.offsetLeft - a.offsetLeft;
      const how = { duration: 320, easing: 'cubic-bezier(.65,0,.35,1)' };
      a.animate([{ transform: `translateX(${gap}px)` }, { transform: 'none' }], how);
      b.animate([{ transform: `translateX(${gap / 2}px)`, opacity: 0 }, { transform: 'none', opacity: 1 }], how);
    },
  };
}
