// The phone app's tabs. Add a tab by registering a screen here: the host app builds its tab bar from
// `screenList()`, which the web sends it at start-up, so no native code changes. A screen is a Svelte
// component shown full-screen; it brings its own toolbar.
import type { Component } from 'svelte';
import { Registry, type Plugin } from './plugin.ts';

export interface ScreenPlugin extends Plugin {
  readonly title: string;
  /** A semantic icon name the host maps to its own symbol: survey, sketch, notebook, caves, more. */
  readonly icon: string;
  /** Tab order, low first. */
  readonly order: number;
  /** False for screens only the desktop shows. */
  readonly phone: boolean;
  readonly component: Component;
}

export const SCREENS = new Registry<ScreenPlugin>('screens', 1);

/** The screens the phone shows, in tab order. */
export const screenList = (): ScreenPlugin[] => SCREENS.list().filter((s) => s.phone).sort((a, b) => a.order - b.order);

// A screen can ask the shell to show another (a tap on the Survey status pill opens Settings). The shell owns the
// current screen and listens here; it also tells the host (`app.screenChanged`) so the native tab row follows.
const switchers = new Set<(id: string) => void>();
/** Shows screen `id` (ignored when the shell is not listening or has no such screen). */
export const showScreen = (id: string): void => { for (const f of switchers) f(id); };
/** The shell's side: called on every `showScreen`. Returns the function that stops listening. */
export function onShowScreen(f: (id: string) => void): () => void {
  switchers.add(f);
  return () => { switchers.delete(f); };
}
