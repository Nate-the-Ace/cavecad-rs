// Wall guides from clips on the phone's sketchpad (spec 2026-12-12-clip-lidar, Decision 7), the pure part: the switch's
// option id, which station's guides show, and the options there (no ribbon on the phone: plan only, always snapped to;
// the height and slice are the person's own, set in Settings > Sketch). The live part is `followPhone` in
// clip-walls.svelte.ts, driven by PhoneSketch.svelte. Checked in tests/phoneguides.check.ts.

import type { WallOptions } from './clip-walls.ts';

/** The phone's switch "Wall guides from clips" (Settings > Sketch): an option id, on by default. */
export const PHONE_GUIDES = 'wallsPhone';

/** The station whose guides the phone's sketchpad shows: the standing station of the survey session, else the one
 *  picked, when the switch is on and that station has clips with depth; '' for none. */
export function phoneGuideStation(on: boolean, standing: string, picked: string, hasClips: (station: string) => boolean): string {
  if (!on) return '';
  const st = standing || picked;
  return st && hasClips(st) ? st : '';
}

/** The options on the phone: plan guides only, always snapped to, at the person's height and slice. */
export const phoneOptions = (o: WallOptions): WallOptions => ({ ...o, plan: true, profile: false, section: false, snap: true });
