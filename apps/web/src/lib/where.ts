// The words for where CaveCAD keeps things: a browser says "this browser", the app never does (it is not one). It names
// the device instead. Every sentence that says where a cave is kept takes its words from here.
import { isIOSDevice } from './deliver-file.ts';

/** `iPhone`, `iPad`, `computer` (or `device` for any other phone or tablet), from what the web view says. Pure, for tests. */
export function deviceName(userAgent: string, platform: string, maxTouchPoints: number): string {
  if (/iPhone|iPod/.test(userAgent)) return 'iPhone';
  if (isIOSDevice(userAgent, platform, maxTouchPoints)) return 'iPad';
  return /Android/i.test(userAgent) ? 'device' : 'computer';
}

const inApp = (): boolean => typeof window !== 'undefined' && !!(window as unknown as { __TAURI_INTERNALS__?: { invoke?: unknown } }).__TAURI_INTERNALS__?.invoke;
const device = (): string => (typeof navigator === 'undefined' ? 'computer' : deviceName(navigator.userAgent, navigator.platform ?? '', navigator.maxTouchPoints ?? 0));

/** `in this browser`, or in the app `on this iPad`. */
export const inHere = (): string => (inApp() ? `on this ${device()}` : 'in this browser');
/** Who keeps it: `this browser`, or in the app `CaveCAD`. */
export const keeper = (): string => (inApp() ? 'CaveCAD' : 'this browser');
/** `keeper()` at the start of a sentence. */
export const Keeper = (): string => (inApp() ? 'CaveCAD' : 'This browser');

/**
 * The same place inside the app's Documents folder as it is now. An iPhone or iPad gives the app a new container (a new
 * path) when it is installed again or updated, and moves the files along, so a remembered full path goes stale. `null`
 * for a path that is not in an app container, or is already right. Pure, for tests.
 */
export function movedWithApp(path: string, documents: string): string | null {
  const rest = /\/Containers\/Data\/Application\/[0-9A-Fa-f-]{36}\/Documents\/(.+)$/.exec(path)?.[1];
  if (!rest || !/\/Containers\/Data\/Application\//.test(documents)) return null;
  const now = `${documents.replace(/\/+$/, '')}/${rest}`;
  return now === path ? null : now;
}
