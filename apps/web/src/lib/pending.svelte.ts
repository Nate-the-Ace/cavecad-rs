// A command that is waiting for its objects. A function that acts on a selection (Freeze, Join, Copy, Delete) can be
// started first and given its objects after, the way other CAD programs work: with nothing suitable selected it waits
// here, clicks add to the selection, and Enter or Space (or the command again) carries it out. With objects already
// selected it never waits. One command waits at a time; starting anything else, or Escape, drops it.
import { cave } from './cave.svelte';
import type { Shortcut } from './aliases.ts';

/** The command waiting for objects, or none (`shortcut` null). `ask` is what the cursor says while it waits. */
export const pending = $state<{ shortcut: Shortcut | null; name: string; ask: string; version: number }>({ shortcut: null, name: '', ask: '', version: 0 });

/** Starts waiting: `name` is the function's name, `ask` what it needs ("select the lines to join"). */
export function wait(shortcut: Shortcut, name: string, ask: string) {
  pending.shortcut = shortcut;
  pending.name = name;
  pending.ask = ask;
  pending.version = cave.version; // an edit made while it waits (the same job done from the ribbon, say) ends the wait
  cave.gathering = true;
}

/** Stops waiting (the command ran, was cancelled, or another took its place). */
export function stopWaiting() {
  pending.shortcut = null;
  pending.name = '';
  pending.ask = '';
  cave.gathering = false;
}
