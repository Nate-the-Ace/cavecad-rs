// Which way this page is laid out: the desktop workspace (ribbon + dockview), or the phone app's one-panel shell.
export type ShellMode = 'desktop' | 'app';

/** `?shell=app` selects the app shell (the host app loads the bundle with it); anything else is the desktop layout. */
export function shellMode(search: string = typeof location === 'undefined' ? '' : location.search): ShellMode {
  return new URLSearchParams(search).get('shell') === 'app' ? 'app' : 'desktop';
}
