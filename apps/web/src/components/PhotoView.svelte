<script lang="ts">
  // The full view of a station's photos: swipe (or the arrow keys) between them, "1 of 3", the picture, its caption, its
  // station with heading and tilt, and the date (then the photo-by slot, empty until the trips plan names the
  // photographer). The footer is Edit · Share · ⋯: Edit opens the photo's sheet (its Station, and for a clip Trim and
  // Poster frame), Share hands the picture or clip on, and ⋯ holds Remove, which takes it out of the cave (Undo in the
  // Photos panel brings it back).
  import { untrack } from 'svelte';
  import { ChevronLeft, Ellipsis, Pencil, Share2, Trash2 } from '@lucide/svelte';
  import PhotoSheet from './PhotoSheet.svelte';
  import ClipOverlay from './ClipOverlay.svelte';
  import ClipDepth from './ClipDepth.svelte';
  import MediaPlayer from './MediaPlayer.svelte';
  import { changed } from '../lib/cave.svelte';
  import { engine } from '../lib/engine';
  import { photos } from '../lib/photos.svelte';
  import { depthBadge } from '../lib/depth-view';
  import { clipBox, clipElsewhere, facingShort, isClip, photoBy, photoDate, photoFileName, pictureNote, recentClips } from '../lib/photo-files';
  import { isDesktop } from '../lib/desktop';
  import { deliverFile } from '../lib/deliver-file';
  import { burnDirection } from '../lib/clip-burn';
  import { giveBackWarm, takeWarm } from '../lib/clip-warm';
  import { attachClip } from '../lib/media-play.svelte';
  import { clipLook } from '../lib/clip-play';
  import { shownTrack } from '../lib/media-span';

  /** `back` names where the back button returns to (the screen the viewer was opened from). */
  let { ids, start, onclose, back = 'Photos' }: { ids: string[]; start: string; onclose: () => void; back?: string } = $props();
  let at = $state(Math.max(0, untrack(() => ids.indexOf(start)))); // where it opens; then the swipes move it
  const list = $derived(ids.map((id) => photos.list.find((p) => p.id === id)).filter((p) => p !== undefined));
  const p = $derived(list[Math.min(at, list.length - 1)] ?? null);
  $effect(() => {
    photos.selected = p?.id ?? '';
  });
  $effect(() => {
    if (!list.length) onclose(); // the last one was removed
  });
  // The last few clips shown keep their players (each with its clip loaded): flipping to another photo hides and pauses a
  // clip's player instead of throwing it away, so flipping back shows it again at once instead of loading the clip anew.
  let kept = $state<string[]>([]);
  const players: Record<string, HTMLVideoElement> = $state({});
  const dims: Record<string, [number, number]> = $state({});
  // The clip's box is sized here (the largest rectangle of the clip's shape that fits the picture area), never by the
  // video itself: a box sized by its own video is circular, and WebKit shrank it to a tiny box that crowded the overlays.
  let picW = $state(0);
  let picH = $state(0);
  const box = $derived(clipBox(picW, picH, (p && dims[p.id]?.[0]) || 0, (p && dims[p.id]?.[1]) || 0));
  /** Puts the clip's player in its box: the warm one made when the clip was loaded (lib/clip-warm.ts, its opening
   *  already read, so it shows at once), else a new one; it is let go when the box goes. */
  function player(id: string) {
    return (box: HTMLDivElement) => {
      const url = photos.urls[id]!; // the one thing that remakes the player
      return untrack(() => mount(box, id, url));
    };
  }
  function mount(box: HTMLDivElement, id: string, url: string) {
    const v = (takeWarm(url) as HTMLVideoElement | null) ?? document.createElement('video');
    v.controls = false; // the bar under the picture is the scrubber (and the trim track after Trim)
    v.playsInline = true;
    v.muted = false;
    v.preload = 'auto';
    const sized = () => (dims[id] = [v.videoWidth, v.videoHeight]);
    if (v.readyState >= 1) sized();
    v.addEventListener('loadedmetadata', sized);
    if (v.getAttribute('src') !== url) v.src = url;
    box.appendChild(v);
    players[id] = v;
    // span, poster and mute, and the shared playhead (the ribbon's or strip's player shows where it is)
    const unfollow = attachClip(id, v, () => clipLook(photos.list.find((x) => x.id === id)));
    return () => {
      unfollow();
      v.removeEventListener('loadedmetadata', sized);
      v.pause();
      v.remove();
      giveBackWarm(url, v); // warm for the next time (or let go)
      if (players[id] === v) delete players[id];
    };
  }
  let editing = $state(false);
  let more = $state(false);
  let message = $state('');
  /** The trim handles are shown (Trim pressed) until Done, so a scrub never moves them by accident. */
  let trimming = $state(false);
  $effect(() => {
    void p?.id;
    trimming = false;
  });
  let downX: number | null = null;
  const go = (step: number) => (at = Math.min(list.length - 1, Math.max(0, at + step)));
  const said = (r: string) => (message = r === 'ok' ? '' : r.replace(/^error: /, ''));

  function remove() {
    more = false;
    if (!p) return;
    said(engine.photoRemove([p.id]));
    changed();
  }
  let asking = $state(false);
  let burning = $state('');
  const clipNow = $derived(!!p && p.seconds !== null && isClip(p.path));
  /** The clip shown now, playing in its kept player, or '' (a still, a missing clip, or a clip freed to another device). */
  const shownClip = $derived(p && clipNow && !clipElsewhere(p.path) && !pictureNote(photos.status[p.id], p.path, !!photos.urls[p.id]) ? p.id : '');
  $effect(() => {
    if (shownClip) kept = recentClips(untrack(() => kept), shownClip);
  });
  // The shown clip plays when it comes into view (from the start the first time, where it was paused after a flip back);
  // the others are paused while hidden. Only a change of clip starts playback, so a clip the person paused stays paused.
  let started = '';
  $effect(() => {
    const now = shownClip;
    for (const id of kept) {
      const v = players[id];
      if (!v) continue;
      if (id === now) {
        if (started !== now) {
          started = now;
          if (v.paused && !v.ended) v.play().catch(() => {}); // a refused play leaves the controls for a tap
        }
      } else if (!v.paused) v.pause();
    }
    if (!now) started = '';
  });
  /** Shares the clip: as kept, or a copy with its direction drawn in. */
  async function share(withDirection: boolean) {
    asking = false;
    if (!p) return;
    const url = photos.urls[p.id];
    if (!url) {
      message = 'The clip is not on this device.';
      return;
    }
    const clip = await (await fetch(url)).blob();
    const base = (p.caption || `clip-${p.station_label || 'station'}`).replace(/[^\w .-]+/g, '').trim() || 'clip';
    if (withDirection && photos.tracks[p.id]) {
      burning = 'Drawing the direction in… 0%';
      try {
        const out = await burnDirection(clip, shownTrack(photos.tracks[p.id]!, p), p.declination, (k) => (burning = `Drawing the direction in… ${Math.round(k * 100)}%`));
        await deliverFile(`${base} (direction).${out.ext}`, new Uint8Array(await out.blob.arrayBuffer()), out.blob.type);
      } catch (e) {
        message = e instanceof Error ? e.message : String(e);
      } finally {
        burning = '';
      }
      return;
    }
    const ext = photoFileName(p.path).split('.').pop() ?? 'mp4';
    await deliverFile(`${base}.${ext}`, new Uint8Array(await clip.arrayBuffer()), clip.type || (ext === 'mov' ? 'video/quicktime' : 'video/mp4'));
  }
  /** Shares a still picture as kept. */
  async function shareStill() {
    if (!p) return;
    const url = photos.urls[p.id];
    if (!url) {
      message = 'The photo is not on this device.';
      return;
    }
    const pic = await (await fetch(url)).blob();
    const name = photoFileName(p.path);
    const ext = name.includes('.') ? name.split('.').pop()! : 'jpg';
    const base = (p.caption || `photo-${p.station_label || 'station'}`).replace(/[^\w .-]+/g, '').trim() || 'photo';
    await deliverFile(`${base}.${ext}`, new Uint8Array(await pic.arrayBuffer()), pic.type || 'image/jpeg');
  }
  function askShare() {
    more = false;
    if (!clipNow) void shareStill();
    else if (isDesktop() && p && photos.tracks[p.id]) asking = true; // the apps: drawn in, or clean
    else void share(false); // the plain browser, or no track: the clean clip
  }
  function onKey(e: KeyboardEvent) {
    if (e.key === 'ArrowRight') go(1);
    else if (e.key === 'ArrowLeft') go(-1);
    else if (e.key === 'Escape') onclose();
    else if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === 'z') {
      e.preventDefault();
      if (e.shiftKey ? engine.redo('photos') : engine.undo('photos')) changed();
    }
  }
</script>

{#if p}
  <!-- svelte-ignore a11y_no_noninteractive_element_interactions: arrows, Escape and Ctrl/Cmd+Z; a swipe moves between photos -->
  <div
    class="full"
    role="dialog"
    aria-label="Photo {at + 1} of {list.length}"
    tabindex="-1"
    onkeydown={onKey}
    onpointerdown={(e) => (downX = e.clientX)}
    onpointerup={(e) => {
      if (downX !== null && Math.abs(e.clientX - downX) > 40) go(e.clientX < downX ? 1 : -1);
      downX = null;
    }}
  >
    <header>
      <button onclick={onclose}><ChevronLeft size={18} /> {back}</button>
      <span>{Math.min(at, list.length - 1) + 1} of {list.length}</span>
    </header>
    <div class="pic" bind:clientWidth={picW} bind:clientHeight={picH}>
      <!-- the kept clips' players: the shown one sized to the screen with its overlays, the others hidden and paused -->
      {#each kept as id (id)}
        {#if photos.urls[id]}
          <!-- a clip plays full screen with its sound; swipe on the caption area to move on -->
          <div class="vwrap" class:hidden={id !== shownClip} style:width="{box.w}px" style:height="{box.h}px">
            <!-- svelte-ignore a11y_media_has_caption: the surveyor's own recording -->
            <div class="player" {@attach player(id)}></div>
            {#if id === shownClip && p.id === id}
              {#if photos.tracks[id]}<ClipOverlay video={players[id] ?? null} track={shownTrack(photos.tracks[id]!, p)} declination={p.declination} />{/if}
              {#if photos.depth[id]}<ClipDepth video={players[id] ?? null} photo={id} info={photos.depth[id]!} />{/if}
            {/if}
          </div>
        {/if}
      {/each}
      {#if clipNow && clipElsewhere(p.path)}
        <div class="miss">{clipElsewhere(p.path)}</div>
      {:else if shownClip}
        <!-- shown by its kept player above -->
      {:else if !pictureNote(photos.status[p.id], p.path, !!photos.urls[p.id])}
        <img src={photos.urls[p.id]} alt={p.caption || 'Station photo'} draggable="false" />
      {:else}
        <div class="miss">{pictureNote(photos.status[p.id], p.path, !!photos.urls[p.id])}</div>
      {/if}
    </div>
    {#if shownClip}
      <div class="clipbar">
        <MediaPlayer subject={{ type: 'photo', id: p.id, data: p }} handles={trimming} />
        {#if trimming}<button class="trimdone" onclick={() => (trimming = false)}>Done</button>{/if}
      </div>
    {/if}
    <div class="text">
      {#if p.caption}<b>{p.caption}</b><br />{/if}
      {p.station_label || 'No station'} · {facingShort(p.shown_heading, p.shown_tilt)}<br />
      {#if photos.depth[p.id]}<span class="dim">{depthBadge(photos.depth[p.id]!.source)}</span><br />{/if}
      <span class="dim">{photoDate(p.taken_at)}{#if photoBy(p)}<span data-slot="photo-by"> · {photoBy(p)}</span>{/if}</span>
    </div>
    {#if message}<p class="msg" role="status">{message}</p>{/if}
    {#if asking}
      <div class="ask" role="dialog" aria-label="With direction drawn in?">
        <p>With direction drawn in?</p>
        <button onclick={() => void share(true)}>With direction</button>
        <button onclick={() => void share(false)}>Clean clip</button>
        <button onclick={() => (asking = false)}>Cancel</button>
      </div>
    {/if}
    {#if burning}<p class="msg" role="status">{burning}</p>{/if}
    {#if more}
      <div class="more" role="menu">
        <button role="menuitem" class="rm" onclick={remove}><Trash2 size={18} /> Remove</button>
      </div>
    {/if}
    <footer>
      <button onclick={() => ((more = false), (editing = true))}><Pencil size={18} /> Edit</button>
      <button onclick={askShare}><Share2 size={18} /> Share</button>
      <button class="dots" aria-label="More" aria-haspopup="menu" aria-expanded={more} onclick={() => (more = !more)}><Ellipsis size={20} /></button>
    </footer>
  </div>
  {#if editing}<PhotoSheet id={p.id} scope="photos" ontrim={shownClip ? () => ((editing = false), (trimming = true)) : undefined} onclose={() => (editing = false)} />{/if}
{/if}

<style>
  .full { position: fixed; inset: 0; z-index: 30; display: flex; flex-direction: column; background: #111; color: #fff; outline: none; touch-action: pan-y; }
  header { display: flex; justify-content: space-between; align-items: center; padding: calc(6px + env(safe-area-inset-top)) 10px 6px; font-size: var(--fs, 13px); }
  header button, footer button { min-height: 44px; display: inline-flex; align-items: center; gap: 4px; border: 0; background: none; color: #fff; font: inherit; cursor: pointer; }
  .pic { flex: 1; min-height: 0; display: grid; place-items: center; overflow: hidden; }
  .vwrap { position: relative; grid-area: 1 / 1; }
  .vwrap.hidden { display: none; }
  .pic > img, .pic > .miss { grid-area: 1 / 1; }
  .player { width: 100%; height: 100%; }
  .player :global(video) { display: block; width: 100%; height: 100%; object-fit: contain; user-select: none; }
  .pic img { max-width: 100%; max-height: 100%; object-fit: contain; user-select: none; }
  .miss { width: 80%; height: 50%; display: grid; place-items: center; border-radius: var(--sq, 8px); background: repeating-linear-gradient(135deg, #2a2a2a 0 6px, #333 6px 12px); color: #aaa; font-size: var(--small, 12px); }
  .text { padding: 12px; font-size: var(--small, 12px); line-height: 1.6; }
  .text b { font-size: 14px; }
  .dim { color: #aaa; }
  .more { align-self: flex-end; margin: 0 12px; padding: 4px; border-radius: var(--sq, 10px); background: #222; }
  .more button { min-height: 44px; display: flex; align-items: center; gap: 8px; padding: 0 14px; border: 0; background: none; font: inherit; cursor: pointer; }
  .msg { margin: 0 12px; font-size: var(--small, 12px); color: #ffb4a8; }
  .ask { margin: 0 12px; padding: 10px; border-radius: var(--sq, 10px); background: #222; display: flex; flex-wrap: wrap; gap: 8px; align-items: center; }
  .ask p { margin: 0; width: 100%; }
  .ask button { min-height: 40px; padding: 0 12px; }
  footer { display: flex; justify-content: space-around; padding: 10px 0 calc(18px + env(safe-area-inset-bottom)); font-size: var(--fs, 13px); }
  footer button { flex: 1; justify-content: center; }
  footer .dots { flex: none; min-width: 44px; }
  .rm { color: #ff6b5a; }
  .clipbar { display: flex; align-items: center; gap: 10px; padding: 8px 12px 0; }
  .clipbar :global(.track) { flex: 1; width: auto; }
  .clipbar :global(.mp) { flex: 1; }
  .clipbar :global(.time) { color: #aaa; }
  .trimdone { min-height: 40px; padding: 0 14px; border: 0; border-radius: var(--sq, 20px); background: #f5c542; color: #111; font: inherit; font-weight: 600; }
</style>
