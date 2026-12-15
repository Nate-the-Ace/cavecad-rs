// The playhead of the picked clip (spec 2026-12-14-media-registry): one state the ribbon's player, the Photos panel's
// large picture, the phone's viewer and the settings strip share. A view that shows a clip registers its video
// (`attachClip`), which keeps it to the clip's span, poster and mute (lib/clip-play.ts) and reports where it is. Play
// on a clip no view shows asks the Photos panel to show it and opens that panel (decision 9); it plays once its picture
// is up. A voice note plays in lib/voice.svelte.ts's one player (`voice.playing`, `voice.position`). The Map's aim line
// follows `photos.playing`, which the clip overlay sets as the picture plays.
import { showPanel } from './workspace.svelte';
import { followSpan, type ClipLook } from './clip-play';
import { photos } from './photos.svelte';
import { isClipInfo } from './photo-files';

export const media = $state({
  /** The photo or clip the Photos panel is asked to show ('' when none is waiting). */
  show: '',
  /** The clip to play as soon as a view shows it (''). */
  autoplay: '',
  /** The clip whose video last reported, where it is (seconds) and whether it plays. */
  clip: '',
  t: 0,
  playing: false,
});

/** The video showing each clip, by photo id (the newest view to register wins). */
const players = new Map<string, HTMLVideoElement>();

/** Registers a video showing clip `id`; gives the function that lets it go. */
export function attachClip(id: string, video: HTMLVideoElement, look: () => ClipLook): () => void {
  players.set(id, video);
  const stop = followSpan(video, look, (t, playing) => {
    if (players.get(id) !== video) return;
    media.clip = id;
    media.t = t;
    media.playing = playing;
  });
  if (media.autoplay === id) {
    media.autoplay = '';
    void video.play().catch(() => {});
  }
  return () => {
    stop();
    if (players.get(id) !== video) return;
    players.delete(id);
    if (media.clip === id) media.playing = false;
  };
}

/** Asks the panel of its kind (Videos for a clip, Photos for a still) to show `id` large, opening it if it is closed. */
export function showClip(id: string): void {
  media.show = id;
  const p = photos.list.find((x) => x.id === id);
  showPanel(p && isClipInfo(p) ? 'videos' : 'photos');
}

/** Plays or pauses clip `id` where it is shown; shown nowhere, the panel of its kind (Videos for a clip, via `showClip`) shows it and it plays there. */
export function toggleClip(id: string): void {
  const v = players.get(id);
  if (v) {
    if (v.paused) void v.play().catch(() => {});
    else v.pause();
    return;
  }
  media.autoplay = id;
  showClip(id);
}

/** Moves clip `id`'s playhead to `t` seconds (where it is shown). */
export function seekClip(id: string, t: number): void {
  const v = players.get(id);
  if (!v) return;
  v.currentTime = t;
  media.clip = id;
  media.t = t;
}
