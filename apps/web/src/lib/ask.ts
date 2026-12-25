// Asking a yes-or-no question before something is done. This is the only door: never call `confirm` anywhere else
// (tests/ask.check.ts holds it). In a browser `window.confirm` waits and gives true or false; in the desktop and tablet
// app Tauri's dialog plugin replaces it with one that gives a promise, and `if (confirm(...))` on a promise is always
// yes, so the thing was done before the person had answered.

/** Asks `question` and waits for the answer. True only when the person said OK; a question that could not be shown is a no. */
export async function ask(question: string): Promise<boolean> {
  try {
    return (await (window.confirm(question) as boolean | Promise<boolean>)) === true;
  } catch {
    return false;
  }
}
