// "Clean paper" for scans drawn in the Map, Profile and Section: keeps the pencil and black ink, drops the paper and
// the printed coloured grid, and makes the paper see-through. A colour mask: survey books are printed in a colour
// (cyan, blue, green) and sketched in pencil or black, so each pixel's darkening is split into a grey part (kept)
// and a part in the grid's own colour (dropped). Display only: the scan itself is never changed.
//
// Two kinds of scan need care (measured on real Truitt pages):
//  - flatbed: off-white paper, thin grid lines smeared by JPEG into nearly-grey dashes;
//  - phone-scanner apps: paper pushed to pure white, the grid made darker than the pencil, and sharpening that
//    leaves light coloured fringes along every line.
// So next to a printed grid pixel (coloured AND darker than paper; a fringe is coloured but nearly white) a mark
// must be clearly grey to count, while out on open paper faint pencil still counts.

/** How much to clean: 0 keeps the faintest pencil (and some grid), 1 removes the most (and some faint pencil). */
export const CLEAN_DEFAULT = 0.5;

/** The grey darkening a mark needs, on open paper and next to a grid line, for a strength. */
export function thresholds(strength: number): { open: number; nearGrid: number } {
  const s = Math.min(1, Math.max(0, strength));
  const open = 20 + 50 * s; // 45 at the default
  return { open, nearGrid: open + 45 };
}

/** The median of one channel over the image (sampled): most of a page is paper, so this is the paper's colour. */
function median(p: Uint8ClampedArray, ch: number): number {
  const h = new Uint32Array(256);
  let t = 0;
  for (let i = ch; i < p.length; i += 16) { h[p[i]]++; t++; }
  let a = 0;
  for (let v = 0; v < 256; v++) { a += h[v]; if (a > t / 2) return v; }
  return 255;
}

/**
 * Cleans RGBA pixels in place: every pixel becomes `ink` with an alpha for how much pencil or black ink is there.
 * Returns what it measured (paper colour, the grid's colour direction) for checks.
 */
export function cleanPixels(p: Uint8ClampedArray, w: number, h: number, strength: number, ink: [number, number, number]) {
  const n = w * h;
  const paper = [median(p, 0), median(p, 1), median(p, 2)];
  // the grid's colour: how clearly coloured pixels darken from paper, averaged
  let gr = 0, gg = 0, gb = 0, count = 0;
  const line = new Uint8Array(n);
  for (let k = 0, i = 0; k < n; k++, i += 4) {
    const r = p[i], g = p[i + 1], b = p[i + 2];
    const mx = Math.max(r, g, b), mn = Math.min(r, g, b), chroma = mx - mn;
    const lum = (r * 77 + g * 150 + b * 29) >> 8;
    if ((chroma > 35 && lum < 225) || (chroma > 18 && lum < 215)) line[k] = 1; // printed grid, not a light fringe
    if (chroma > 45) { gr += paper[0] - r; gg += paper[1] - g; gb += paper[2] - b; count++; }
  }
  let grid = count ? [gr / count, gg / count, gb / count] : [1, 0, 0];
  const len = Math.hypot(grid[0], grid[1], grid[2]) || 1;
  grid = grid.map((v) => v / len);
  // within 2 pixels of a grid pixel
  const near = new Uint8Array(n);
  for (let y = 0; y < h; y++) {
    for (let x = 0; x < w; x++) {
      if (!line[y * w + x]) continue;
      for (let dy = -2; dy <= 2; dy++) {
        const yy = y + dy;
        if (yy < 0 || yy >= h) continue;
        for (let dx = -2; dx <= 2; dx++) {
          const xx = x + dx;
          if (xx >= 0 && xx < w) near[yy * w + xx] = 1;
        }
      }
    }
  }
  // D = s*(1,1,1)/sqrt(3) + t*grid, solved for the grey part s
  const n3 = 1 / Math.sqrt(3);
  const ng = (grid[0] + grid[1] + grid[2]) * n3;
  const det = 1 - ng * ng || 1;
  const { open, nearGrid } = thresholds(strength);
  const span = 140;
  for (let k = 0, i = 0; k < n; k++, i += 4) {
    const d0 = paper[0] - p[i], d1 = paper[1] - p[i + 1], d2 = paper[2] - p[i + 2];
    const dn = (d0 + d1 + d2) * n3, dg = d0 * grid[0] + d1 * grid[1] + d2 * grid[2];
    const t = (dg - ng * dn) / det; // how much grid colour
    // a colour leaning away from the grid's (a warm sharpening fringe) is not made greyer by removing grid:
    // then only the darkening every channel shares counts as grey
    const s = t >= 0 ? (dn - ng * dg) / det : Math.min(d0, d1, d2) / n3;
    const v = Math.min(1, Math.max(0, (s - (near[k] ? nearGrid : open)) / span));
    p[i] = ink[0];
    p[i + 1] = ink[1];
    p[i + 2] = ink[2];
    p[i + 3] = Math.round(Math.pow(v, 0.75) * 255);
  }
  return { paper, grid };
}

/** An ink colour from a CSS colour (`#rgb`, `#rrggbb`, `rgb(r, g, b)`); dark grey if it cannot be read. */
export function inkOf(css: string): [number, number, number] {
  const c = css.trim();
  let m = /^#([0-9a-f]{3})$/i.exec(c);
  if (m) return [0, 1, 2].map((i) => parseInt(m![1][i] + m![1][i], 16)) as [number, number, number];
  m = /^#([0-9a-f]{6})/i.exec(c);
  if (m) return [0, 2, 4].map((i) => parseInt(m![1].slice(i, i + 2), 16)) as [number, number, number];
  const r = /rgba?\(\s*(\d+)[\s,]+(\d+)[\s,]+(\d+)/i.exec(c);
  if (r) return [+r[1], +r[2], +r[3]];
  return [25, 25, 25];
}
