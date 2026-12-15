// A plot scale typed by a person (spec 2026-12-14-sheets-frames-registry decision 13). Engine-free.

/** The range a frame's scale may take, as the N of 1:N (`cave_sheet::sheetset::RATIO_RANGE`). */
export const RATIO_RANGE: [number, number] = [10, 100_000];

/** Feet of cave per inch of paper for a typed scale: `1:240`, `1:1,200` or `240` (paper to ground), or `1" = 20 ft`,
 * `1 in = 20 ft`, `1 in = 6 m`. Null for anything else, or a scale outside 1:10 to 1:100 000. */
export function parseScale(text: string): number | null {
  const t = text.trim().toLowerCase().replace(/\s+/g, ' ').replace(/[”″]/g, '"').replace(/[’′]/g, "'");
  let n: number | null = null;
  const num = (d: string) => Number(d.replace(/,/g, ''));
  let m = t.match(/^(?:1 ?: ?)?(\d{1,3}(?:,\d{3})+(?:\.\d+)?|\d+(?:\.\d+)?)$/);
  if (m) n = num(m[1]);
  else if ((m = t.match(/^1 ?(?:"|in|inch|inches) ?= ?(\d{1,3}(?:,\d{3})+(?:\.\d+)?|\d+(?:\.\d+)?) ?(ft|feet|foot|'|m|metres?|meters?)$/))) {
    const feetPerInch = num(m[1]) * (m[2].startsWith('m') ? 1 / 0.3048 : 1);
    n = feetPerInch * 12;
  }
  if (n === null || !Number.isFinite(n) || n < RATIO_RANGE[0] || n > RATIO_RANGE[1]) return null;
  return n / 12;
}
