// Warms clips before anyone opens them. WebKit takes about a second to read a clip's opening the first time a page
// hands that clip to a player (measured with cavecad://selftest/clip-sync: 1.2 s to the first metadata in a bare
// player, then 65 ms for the real full view), and forgets it again a few seconds after that player is let go. So each
// clip's opening is read quietly, one clip at a time, in a player that is never shown, and the newest few clips keep
// that player (paused, its opening frames loaded), which the full view takes over (takeWarm) instead of starting cold.

/** What warming needs of a player (an HTMLVideoElement has it all). */
export interface WarmPlayer {
  muted: boolean;
  preload: string;
  currentTime: number;
  src: string;
  onloadedmetadata: ((e: Event) => void) | null;
  onerror: ((e: Event | string) => void) | null;
  removeAttribute(name: string): void;
  load(): void;
}

/** How many clips keep their warm player; older ones are let go. */
export const KEEP_WARM = 3;

const warmed = new Set<string>();
const held: { url: string; v: WarmPlayer }[] = [];

function release(v: WarmPlayer): void {
  v.onloadedmetadata = v.onerror = null;
  v.removeAttribute('src');
  v.load();
}
let queue: Promise<void> = Promise.resolve();

/** Reads the metadata of each clip URL not warmed yet, one after another; resolves when these are done. */
export function warmClips(urls: string[], make: () => WarmPlayer = () => document.createElement('video'), timeoutMs = 5000): Promise<void> {
  const fresh = [...new Set(urls)].filter((u) => u && !warmed.has(u));
  for (const u of fresh) warmed.add(u);
  for (const url of fresh) {
    queue = queue.then(
      () =>
        new Promise<void>((done) => {
          const v = make();
          const finish = () => {
            clearTimeout(stop);
            v.onloadedmetadata = v.onerror = null;
            held.push({ url, v });
            while (held.length > KEEP_WARM) release(held.shift()!.v);
            done();
          };
          const stop = setTimeout(finish, timeoutMs);
          v.muted = true;
          v.preload = 'auto'; // the opening frames too, so the first picture is ready when the clip is opened
          v.onloadedmetadata = finish;
          v.onerror = finish;
          v.src = url;
        }),
    );
  }
  return queue;
}

/** Hands over the clip's warm player (its metadata already read), or null: the caller owns it from then on and lets it
 *  go itself. A clip handed over is not warmed again while its URL lives. */
export function takeWarm(url: string): WarmPlayer | null {
  const at = held.findIndex((h) => h.url === url);
  return at >= 0 ? held.splice(at, 1)[0].v : null;
}

/** Takes back a player handed over by takeWarm (paused and muted), to be handed over again next time. */
export function giveBackWarm(url: string, v: WarmPlayer): void {
  if (!warmed.has(url) || held.some((h) => h.url === url)) return release(v); // revoked meanwhile, or warm again already
  v.muted = true;
  v.currentTime = 0; // the next opening starts from the beginning, its first frames ready
  held.push({ url, v });
  while (held.length > KEEP_WARM) release(held.shift()!.v);
}

/** Forgets a clip URL (revoked), so a new URL for it is warmed again. */
export function forgetWarm(url: string): void {
  warmed.delete(url);
  const at = held.findIndex((h) => h.url === url);
  if (at >= 0) release(held.splice(at, 1)[0].v);
}
