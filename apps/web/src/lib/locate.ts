// Where this device is, once, as exactly as it will say. The Mac app asks macOS itself (its web view cannot:
// apps/desktop/src-tauri/src/location.rs); everything else asks the browser or web view. Coordinates stay on the
// person's screen: never log them.
import { deviceLocationNative } from './desktop.ts';

export type Fix = { lat: number; lon: number; accuracy: number };

/** Why there is no position. `settings`: this Mac's Location settings can be opened (`openLocationSettingsNative`). */
export class NoFix extends Error {
  readonly why: 'denied' | 'nofix' | 'unsupported';
  readonly settings: boolean;
  constructor(why: 'denied' | 'nofix' | 'unsupported', settings = false) {
    super(why === 'denied' ? 'Location is off for CaveCAD' : why === 'nofix' ? 'No location found' : 'This device cannot say where it is');
    this.why = why;
    this.settings = settings;
  }
}

/** One position, or a `NoFix`. */
export async function devicePosition(): Promise<Fix> {
  try {
    const fix = await deviceLocationNative();
    if (fix) return fix;
  } catch (e) {
    const why = String(e instanceof Error ? e.message : e);
    if (why === 'denied') throw new NoFix('denied', true);
    if (why === 'nofix') throw new NoFix('nofix');
    // anything else: this system leaves it to the web view
  }
  if (typeof navigator === 'undefined' || !navigator.geolocation) throw new NoFix('unsupported');
  return new Promise((resolve, reject) => {
    navigator.geolocation.getCurrentPosition(
      (p) => resolve({ lat: p.coords.latitude, lon: p.coords.longitude, accuracy: p.coords.accuracy }),
      (e) => reject(new NoFix(e.code === 1 ? 'denied' : 'nofix')),
      { enableHighAccuracy: true, timeout: 30000, maximumAge: 0 },
    );
  });
}
