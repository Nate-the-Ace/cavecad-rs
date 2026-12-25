// Cleaned pictures, kept by page and look. One page can be drawn at several strengths at once (its plan sketch in the Map, its
// profile sketch in the Profile): with one kept per page each would push the other out and both be made again for ever.

/** How long a picture nobody asks for is kept once a page has more than `SPARE` (ms). */
const KEEP_MS = 30_000;
/** How many a page keeps however long ago they were asked for. */
const SPARE = 2;

export class CleanCache<T> {
  private readonly pages = new Map<string, Map<string, { v: T; asked: number }>>();
  private readonly drop: (v: T) => void;
  private readonly now: () => number;
  /** `drop` lets go of a picture (its address); `now` is a clock in ms. */
  constructor(drop: (v: T) => void, now: () => number) {
    this.drop = drop;
    this.now = now;
  }
  /** The picture of `path` in this look, if there is one. */
  get(path: string, key: string): T | undefined {
    const e = this.pages.get(path)?.get(key);
    if (e) e.asked = this.now();
    return e?.v;
  }
  /** Keeps one, letting go of the page's oldest that nobody has asked for lately. */
  set(path: string, key: string, v: T) {
    const page = this.pages.get(path) ?? new Map<string, { v: T; asked: number }>();
    this.pages.set(path, page);
    const at = this.now();
    page.set(key, { v, asked: at });
    const old = [...page].filter(([, e]) => at - e.asked > KEEP_MS).sort((a, b) => a[1].asked - b[1].asked);
    for (const [k, e] of old) {
      if (page.size <= SPARE) break;
      page.delete(k);
      this.drop(e.v);
    }
  }
  /** Lets go of every picture of a page. */
  forget(path: string) {
    for (const e of this.pages.get(path)?.values() ?? []) this.drop(e.v);
    this.pages.delete(path);
  }
  /** Lets go of all of them. */
  clear() {
    for (const path of [...this.pages.keys()]) this.forget(path);
  }
}
