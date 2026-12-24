// Words said beside the cursor from outside the cursor box (components/DynamicInput.svelte shows them for a few
// seconds): a shortcut's Layer that the open cave does not have, for one.

/** The latest words to say beside the cursor; `n` counts them, so the same words said twice show twice. */
export const cursorNote = $state({ text: '', n: 0 });

/** Says `text` beside the cursor. */
export function sayAtCursor(text: string): void {
  cursorNote.text = text;
  cursorNote.n += 1;
}
