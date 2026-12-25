// How many of a ribbon group's extra buttons fit in the room the ribbon has left (tests/ribbon-groups.check.ts).

/**
 * How many of the extra buttons (each `widths` wide, `gap` between buttons) can be shown in `spare` pixels beside a More button
 * `more` wide that is already counted in the group's width. When all of them fit, the More button goes and gives its room back.
 */
export function extraThatFit(widths: number[], gap: number, more: number, spare: number): number {
  const all = widths.reduce((n, w) => n + w + gap, 0);
  if (all <= spare + more + gap) return widths.length;
  let used = 0;
  let n = 0;
  while (n < widths.length && used + widths[n] + gap <= spare) used += widths[n++] + gap;
  return n;
}
