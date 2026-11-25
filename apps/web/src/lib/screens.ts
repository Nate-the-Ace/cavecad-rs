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
