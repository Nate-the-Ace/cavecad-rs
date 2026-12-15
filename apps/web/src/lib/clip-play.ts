// Keeps a video showing a clip to the clip's trim span, poster frame and mute (spec 2026-12-14-media-registry,
// decisions 1 to 3): it opens on the poster frame, plays only from In to Out and loops there, is silent when muted, and
// a seek outside the span lands back inside it. Every place a clip plays uses this (the Photos panel, the phone's
// viewer, the clip sheet, the settings strip); a thumbnail shows the poster frame (`posterFrame`). The file is never
// changed: exports and sync copies keep all of it, sound included.
import { inSpan, nextTime, type Span } from './media-span';

/** How a clip plays: its span, poster frame and mute (from the engine's PhotoInfo). */
export interface ClipLook {
  span: Span | null;
  poster: number | null;
  mute: boolean;
}

/** A photo's look; a photo not found plays whole, with its sound. */
export function clipLook(p: { span: Span | null; poster_at: number | null; mute: boolean } | undefined): ClipLook {
  return { span: p?.span ?? null, poster: p?.poster_at ?? null, mute: !!p?.mute };
}

/** Keeps `video` to the look `look()` gives now (read at each step, so an edit applies at once); `onTime` hears the
 *  playhead (seconds, playing). Gives the function that stops it. */
export function followSpan(video: HTMLVideoElement, look: () => ClipLook, onTime?: (t: number, playing: boolean) => void): () => void {
  let frame = 0;
  const tell = () => onTime?.(video.currentTime, !video.paused && !video.ended);
  const tick = () => {
    const l = look();
    video.muted = l.mute;
    if (l.span) {
      // read the clock once: WebKit's moves on between two reads, and comparing two reads seeked back every frame
      const now = video.currentTime;
      const n = nextTime(now, l.span);
      if (n !== now) video.currentTime = n;
    }
    tell();
    if (!video.paused && !video.ended) frame = requestAnimationFrame(tick);
  };
  const loaded = () => {
    const l = look();
    video.muted = l.mute;
    if (video.paused && l.poster !== null) video.currentTime = l.poster;
    tell();
  };
  const play = () => {
    cancelAnimationFrame(frame);
    const l = look();
    if (l.span && (video.currentTime < l.span[0] || video.currentTime >= l.span[1] - 0.05)) video.currentTime = l.span[0];
    tick();
  };
  const pause = () => {
    cancelAnimationFrame(frame);
    tell();
  };
  const ended = () => {
    const l = look();
    if (!l.span) return tell();
    video.currentTime = l.span[0];
    void video.play().catch(() => {});
  };
  const seeked = () => {
    const l = look();
    if (l.span && !inSpan(video.currentTime, l.span)) video.currentTime = Math.max(l.span[0], Math.min(l.span[1], video.currentTime));
    tell();
  };
  const on: [string, () => void][] = [['loadedmetadata', loaded], ['play', play], ['pause', pause], ['ended', ended], ['seeked', seeked]];
  for (const [k, f] of on) video.addEventListener(k, f);
  if (video.readyState >= 1) loaded();
  if (!video.paused) play();
  return () => {
    cancelAnimationFrame(frame);
    for (const [k, f] of on) video.removeEventListener(k, f);
  };
}

/** For a thumbnail's `{@attach}`: the video shows the poster frame `at` (null: its first frame). */
export function posterFrame(at: number | null) {
  return (video: HTMLVideoElement) => {
    const go = () => {
      if (at !== null && video.readyState >= 1) video.currentTime = at;
    };
    video.addEventListener('loadedmetadata', go);
    go();
    return () => video.removeEventListener('loadedmetadata', go);
  };
}
