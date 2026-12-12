<script lang="ts">
  // The full view of a station's photos: swipe (or the arrow keys) between them, "1 of 3", the picture, its caption, its
  // station with heading and tilt, and the date (then the photo-by slot, empty until the trips plan names the
  // photographer). Edit opens the photo's sheet, Move to station picks another station, and Remove takes it out of the
  // cave (Undo in the Photos panel brings it back).
  import { untrack } from 'svelte';
  import { ChevronLeft } from '@lucide/svelte';
  import PhotoSheet from './PhotoSheet.svelte';
  import ClipOverlay from './ClipOverlay.svelte';
  import { cave, changed } from '../lib/cave.svelte';
  import { engine } from '../lib/engine';
  import { photos } from '../lib/photos.svelte';
  import { facingShort, isClip, photoBy, photoDate, shortPhotoPath } from '../lib/photo-files';

  let { ids, start, onclose }: { ids: string[]; start: string; onclose: () => void } = $props();
  let at = $state(Math.max(0, untrack(() => ids.indexOf(start)))); // where it opens; then the swipes move it
  const list = $derived(ids.map((id) => photos.list.find((p) => p.id === id)).filter((p) => p !== undefined));
  const p = $derived(list[Math.min(at, list.length - 1)] ?? null);
  $effect(() => {
    photos.selected = p?.id ?? '';
  });
  $effect(() => {
    if (!list.length) onclose(); // the last one was removed
  });
  const stations = $derived.by(() => {
    void cave.version;
    try {
      return engine.stationRows(cave.adjusted).map((r) => ({ id: r.id, label: r.station }));
    } catch {
      return [];
    }
  });
  let videoEl = $state<HTMLVideoElement | null>(null);
  let editing = $state(false);
  let moving = $state(false);
  let message = $state('');
  let downX: number | null = null;
  const go = (step: number) => (at = Math.min(list.length - 1, Math.max(0, at + step)));
  const said = (r: string) => (message = r === 'ok' ? '' : r.replace(/^error: /, ''));

  function move(station: string) {
    if (!p || !station) return;
    said(engine.photoMove([p.id], station));
    moving = false;
    changed();
  }
  function remove() {
    if (!p) return;
    said(engine.photoRemove([p.id]));
    changed();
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
      <button onclick={onclose}><ChevronLeft size={18} /> Photos</button>
      <span>{Math.min(at, list.length - 1) + 1} of {list.length}</span>
    </header>
    <div class="pic">
      {#if photos.urls[p.id] && photos.status[p.id] !== 'missing' && p.seconds !== null && isClip(p.path)}
        <!-- a clip plays full screen with its sound; swipe on the caption area to move on -->
        <!-- svelte-ignore a11y_media_has_caption: the surveyor's own recording -->
        <div class="vwrap">
          {#key p.id}<video bind:this={videoEl} src={photos.urls[p.id]} controls autoplay playsinline></video>{/key}
          {#if photos.tracks[p.id]}<ClipOverlay video={videoEl} track={photos.tracks[p.id]!} declination={p.declination} />{/if}
        </div>
      {:else if photos.urls[p.id] && photos.status[p.id] !== 'missing'}
        <img src={photos.urls[p.id]} alt={p.caption || 'Station photo'} draggable="false" />
      {:else}
        <div class="miss">{`${shortPhotoPath(p.path)} missing`}</div>
      {/if}
    </div>
    <div class="text">
      {#if p.caption}<b>{p.caption}</b><br />{/if}
      {p.station_label || 'No station'} · {facingShort(p.shown_heading, p.tilt)}<br />
      <span class="dim">{photoDate(p.taken_at)}{#if photoBy(p)}<span data-slot="photo-by"> · {photoBy(p)}</span>{/if}</span>
    </div>
    {#if moving}
      <select class="move" aria-label="Move to station" value={p.station ?? ''} onchange={(e) => move(e.currentTarget.value)}>
        <option value="" disabled>Move to station…</option>
        {#each stations as s (s.id)}<option value={s.id}>{s.label}</option>{/each}
      </select>
    {/if}
    {#if message}<p class="msg" role="status">{message}</p>{/if}
    <footer>
      <button onclick={() => (editing = true)}>Edit</button>
      <button onclick={() => (moving = !moving)}>Move to station</button>
      <button class="rm" onclick={remove}>Remove</button>
    </footer>
  </div>
  {#if editing}<PhotoSheet id={p.id} scope="photos" onclose={() => (editing = false)} />{/if}
{/if}

<style>
  .full { position: fixed; inset: 0; z-index: 30; display: flex; flex-direction: column; background: #111; color: #fff; outline: none; touch-action: pan-y; }
  header { display: flex; justify-content: space-between; align-items: center; padding: calc(6px + env(safe-area-inset-top)) 10px 6px; font-size: 13px; }
  header button, footer button { min-height: 40px; display: inline-flex; align-items: center; gap: 4px; border: 0; background: none; color: #fff; font: inherit; cursor: pointer; }
  .pic { flex: 1; min-height: 0; display: grid; place-items: center; }
  .vwrap { position: relative; display: grid; place-items: center; max-width: 100%; max-height: 100%; }
  .pic img, .pic video { max-width: 100%; max-height: 100%; object-fit: contain; user-select: none; }
  .miss { width: 80%; height: 50%; display: grid; place-items: center; border-radius: 8px; background: repeating-linear-gradient(135deg, #2a2a2a 0 6px, #333 6px 12px); color: #aaa; font-size: 12px; }
  .text { padding: 12px; font-size: 12px; line-height: 1.6; }
  .text b { font-size: 14px; }
  .dim { color: #aaa; }
  .move { margin: 0 12px; min-height: 40px; font: inherit; }
  .msg { margin: 0 12px; font-size: 12px; color: #ffb4a8; }
  footer { display: flex; justify-content: space-around; padding: 10px 0 calc(18px + env(safe-area-inset-bottom)); font-size: 13px; }
  footer .rm { color: #ff6b5a; }
</style>
