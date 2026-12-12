// The Handbook shown on top of everything on the phone (components/QuickRef.svelte): opened from the user popup's
// Handbook button at the contents. The phone shell draws it once; closed when `open` is false.

export const quickRef = $state<{ open: boolean; page: string; list: boolean }>({ open: false, page: '', list: false });

/** Shows the Handbook full screen on the phone: at its contents, or at `page`. */
export function openQuickRef(page?: string) {
  quickRef.page = page ?? '';
  quickRef.list = !page;
  quickRef.open = true;
}

/** Closes it. */
export function closeQuickRef() {
  quickRef.open = false;
}
