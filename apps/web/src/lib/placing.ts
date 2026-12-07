// A point placed from a grip's menu follows the pointer until a click puts it down. The view that is placing it says
// so here, so Escape can drop it from anywhere: after a click on the menu the keyboard is no longer on the view, and
// the view's own key handling would never hear it. Plain module (no stores): the line editor is checked on its own.

let cancel: (() => void) | null = null;

/** Says a point is being placed (`drop` lets go of it, saving nothing), or with null that none is any more. */
export function setPlacement(drop: (() => void) | null): void {
  cancel = drop;
}

/** Drops the point being placed, if there is one. Returns true if there was. */
export function cancelPlacement(): boolean {
  const drop = cancel;
  if (!drop) return false;
  cancel = null;
  drop();
  return true;
}
