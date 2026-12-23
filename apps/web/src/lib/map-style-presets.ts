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
  /** Words kinds: type family, italic, case, letter spacing (em) and size (pt). */
  font?: string;
  italic?: boolean;
  case?: string;
  spacing?: number;
  sizePt?: number;
  /** Line kinds: tapered ends, paper mm. */
  taperMm?: number;
}

/** The pseudo-kind `engine.mapStyleParts()` files the sheet look under: `{ 'fill.mode': 'flat', ... }`, stored text. */
export const SHEET_KIND = 'sheet';

/** The pseudo-kind the page look (title block, north arrow, scale bar styles) is filed under: `{ title: 'banner' }`. */
export const PAGE_KIND = 'page';

/** A cave's style as the Style group holds it: preset, paper and each changed kind's own parts (and, under
 * `SHEET_KIND` and `PAGE_KIND`, the sheet and page looks' parts by name). */
export interface PanelStyle {
  preset: string;
  paper: string;
  kinds: Record<string, KindParts | Record<string, string>>;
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
  const out: [string, string, string][] = [];
  for (const [kind, parts] of Object.entries(s.kinds)) {
    if (kind === SHEET_KIND || kind === PAGE_KIND) {
      for (const [part, v] of Object.entries(parts)) if (typeof v === 'string') out.push([kind, part, v]);
      continue;
    }
    const k = parts as KindParts;
    if (k.color) out.push([kind, 'color', k.color]);
    if (k.mm !== undefined) out.push([kind, 'weight', String(k.mm)]);
    if (k.opacity !== undefined) out.push([kind, 'opacity', String(k.opacity)]);
    if (k.linetype) out.push([kind, 'linetype', k.linetype]);
    if (k.mask !== undefined) out.push([kind, 'mask', k.mask ? '1' : '0']);
    if (k.maskScale !== undefined) out.push([kind, 'maskscale', String(k.maskScale)]);
    if (k.font) out.push([kind, 'font', k.font]);
    if (k.italic !== undefined) out.push([kind, 'italic', k.italic ? '1' : '0']);
    if (k.case) out.push([kind, 'case', k.case]);
    if (k.spacing !== undefined) out.push([kind, 'spacing', String(k.spacing)]);
    if (k.sizePt !== undefined) out.push([kind, 'size', String(k.sizePt)]);
    if (k.taperMm !== undefined) out.push([kind, 'taper', String(k.taperMm)]);
  }
  return { name, base: s.preset, paper: s.paper, parts: out };
}

/** `list` with `p` kept: one of the same name is replaced. */
export function upsertOwnPreset(list: OwnPreset[], p: OwnPreset): OwnPreset[] {
  return [...list.filter((q) => q.name !== p.name), p];
}
