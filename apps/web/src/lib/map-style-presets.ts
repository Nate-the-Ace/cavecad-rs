// The caver's own Map Style presets, kept under cavecad.styles and following the account like cavecad.aliases: read
// from stored text (junk reads as none; an entry's keys a version does not know are carried, never dropped), made from
// the cave's own changes, and kept by name. Engine-free so the checks run in node (tests/mapstyle.check.ts).

export interface OwnPreset {
  name: string;
  base: string;
  paper?: string;
  parts: [string, string, string][];
  [extra: string]: unknown;
}

/** A kind's own changes, as `engine.mapStyleParts()` gives them. */
export interface KindParts {
  color?: string;
  mm?: number;
  opacity?: number;
  linetype?: string;
  mask?: boolean;
  maskScale?: number;
}

/** A cave's style as the Style group holds it: preset, paper and each changed kind's own parts. */
export interface PanelStyle {
  preset: string;
  paper: string;
  kinds: Record<string, KindParts>;
}

export const STYLES_KEY = 'cavecad.styles';

const isPart = (p: unknown): p is [string, string, string] => Array.isArray(p) && p.length === 3 && p.every((x) => typeof x === 'string');

/** The presets kept in `text`; anything that is not a preset is left out, and a preset's junk parts with it. */
export function readOwnPresets(text: string | null): OwnPreset[] {
  let v: unknown;
  try {
    v = JSON.parse(text ?? '[]');
  } catch {
    return [];
  }
  if (!Array.isArray(v)) return [];
  const out: OwnPreset[] = [];
  for (const p of v) {
    if (!p || typeof p !== 'object' || Array.isArray(p)) continue;
    const o = p as Record<string, unknown>;
    if (typeof o.name !== 'string' || typeof o.base !== 'string' || !Array.isArray(o.parts)) continue;
    const kept: OwnPreset = { ...o, name: o.name, base: o.base, parts: o.parts.filter(isPart) };
    if (o.paper !== undefined && typeof o.paper !== 'string') delete kept.paper;
    out.push(kept);
  }
  return out;
}

/** The cave's style as an own preset named `name`: its base preset, paper and every part it changed. */
export function ownPresetFrom(name: string, s: PanelStyle): OwnPreset {
  const parts: [string, string, string][] = [];
  for (const [kind, k] of Object.entries(s.kinds)) {
    if (k.color) parts.push([kind, 'color', k.color]);
    if (k.mm !== undefined) parts.push([kind, 'weight', String(k.mm)]);
    if (k.opacity !== undefined) parts.push([kind, 'opacity', String(k.opacity)]);
    if (k.linetype) parts.push([kind, 'linetype', k.linetype]);
    if (k.mask !== undefined) parts.push([kind, 'mask', k.mask ? '1' : '0']);
    if (k.maskScale !== undefined) parts.push([kind, 'maskscale', String(k.maskScale)]);
  }
  return { name, base: s.preset, paper: s.paper, parts };
}

/** `list` with `p` kept: one of the same name is replaced. */
export function upsertOwnPreset(list: OwnPreset[], p: OwnPreset): OwnPreset[] {
  return [...list.filter((q) => q.name !== p.name), p];
}
