// Has this browser been through the current landing page? Everyone is asked once, including people who used CaveCAD before
// this existed (they have no `cavecad.landed` key). Bump LANDING_VERSION to ask everyone again.
import { versionSeen } from './consent';

export const LANDING_VERSION = '1';
const KEY = 'cavecad.landed';
const read = (): string | null => {
  try {
    return localStorage.getItem(KEY);
  } catch {
    return null;
  }
};

export const landing = $state({ show: !versionSeen(read(), LANDING_VERSION) });

/** The visitor chose a path: this landing does not come back. */
export function finishLanding() {
  try {
    localStorage.setItem(KEY, LANDING_VERSION);
  } catch {
    /* shown again next visit */
  }
  landing.show = false;
}
