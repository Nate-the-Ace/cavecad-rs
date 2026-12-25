// The footer names the app's own version, never the engine's (lib/desktop.ts), and a browser, which has none, says only the name.
import { appLabel, appVersion } from '../src/lib/desktop.ts';

let bad = false;
const same = (got: unknown, want: unknown, m: string) => {
  if (got === want) return;
  bad = true;
  console.error('FAIL:', m, '- got', got, 'wanted', want);
};
const w = ((globalThis as { window?: unknown }).window = {} as { __TAURI_INTERNALS__?: { invoke: (cmd: string) => Promise<unknown> } });

same(await appVersion(), null, 'a browser has no app version');
same(appLabel(await appVersion()), 'CaveCAD', 'a browser says the name alone');

let asked = '';
w.__TAURI_INTERNALS__ = { invoke: async (cmd) => ((asked = cmd), '0.2.22') };
same(appLabel(await appVersion()), 'CaveCAD 0.2.22', 'the desktop app says its version');
same(asked, 'plugin:app|version', "it asks Tauri's own command");

w.__TAURI_INTERNALS__ = { invoke: () => Promise.reject(new Error('no')) };
same(appLabel(await appVersion()), 'CaveCAD', 'a refusal leaves the name');

if (bad) process.exit(1);
console.log('app-version: ok');
