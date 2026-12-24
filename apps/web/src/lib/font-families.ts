// The CSS stacks of the four type families (spec 2026-12-23-sheet-words-ink-design W2): families every computer has,
// no font files. One map for every place words are set (symbols.ts notes and leaders, curve-text.ts passage names).

export const FONT_FAMILY: Readonly<Record<'sans' | 'serif' | 'mono' | 'cond', string>> = {
  sans: 'system-ui, sans-serif',
  serif: "Georgia, 'Times New Roman', serif",
  mono: 'ui-monospace, Menlo, Consolas, monospace',
  cond: "'Arial Narrow', 'Helvetica Neue Condensed', sans-serif-condensed, sans-serif", // sheets only (a word's Condensed type)
};

/** The canvas `font` shorthand. Small capitals go in the shorthand itself: setting `font` resets `fontVariantCaps`. */
export function fontShorthand(px: number, family: string, opts: { italic?: boolean; smallCaps?: boolean; bold?: boolean } = {}): string {
  return `${opts.italic ? 'italic ' : ''}${opts.smallCaps ? 'small-caps ' : ''}${opts.bold ? 'bold ' : ''}${px}px ${family}`;
}
