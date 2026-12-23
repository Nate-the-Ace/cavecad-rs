// The choices the Sheets tab's Passage and Overlaps groups offer (spec docs/superpowers/specs/2026-12-23-sheet-passage-design.md).
// Engine-free so tests/mapstyle.check.ts can check them.

export type FillMode = 'none' | 'flat' | 'depth' | 'height';
export type Texture = 'none' | 'grain' | 'wash' | 'parchment' | 'linen' | 'grid' | 'rock';

export const FILL_MODES: [FillMode, string][] = [
  ['none', 'No fill'],
  ['flat', 'Flat tint'],
  ['depth', 'Depth wash'],
  ['height', 'Height colours'],
];

export const TEXTURES: [Texture, string][] = [
  ['none', 'No texture'],
  ['grain', 'Paper grain'],
  ['wash', 'Watercolour'],
  ['parchment', 'Parchment'],
  ['linen', 'Linen'],
  ['grid', 'Grid paper'],
  ['rock', 'Rock speckle'],
];

/** The eight compass points the shadow's light can come from, as degrees clockwise from the top (C6). */
export const LIGHT_DIRECTIONS: [number, string][] = [
  [315, 'Top left'],
  [0, 'Top'],
  [45, 'Top right'],
  [90, 'Right'],
  [135, 'Bottom right'],
  [180, 'Bottom'],
  [225, 'Bottom left'],
  [270, 'Left'],
];

/** The compass point nearest a stored light value (any number of degrees), so the select always shows one of the eight. */
export function nearestLight(deg: number): number {
  if (!Number.isFinite(deg)) return 315;
  const d = ((Math.round(deg / 45) * 45) % 360 + 360) % 360;
  return d;
}

/** Whether a fill mode is a wash that wants the sheet's key (Decision 4). */
export const isWash = (mode: string): boolean => mode === 'depth' || mode === 'height';
