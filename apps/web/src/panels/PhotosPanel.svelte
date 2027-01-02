<script lang="ts">
  // The Photos panel. On the desktop with a station picked (on the Map, in Stations, or by its camera mark): that
  // station's photos as a large picture, its caption and meta line (facing, tilt, date, the photo-by slot), a strip of
  // thumbnails, Add photos… and the panel's own Undo and Redo; pictures dropped on the panel are added to that station.
  // With nothing picked, and always on the phone (Notebook > Photos): every photo grouped by station ("A4 · 3 photos"),
  // a missing picture as a striped tile naming its file. A photo opens in the full view (swipe between a station's
  // photos; Edit (caption, station), Share, More › Remove). A picked photo's Station and caption are also on the ribbon (registry).
  // `kind` (spec 2026-12-14-notebook-videos): 'stills' is the Photos panel, 'clips' the Videos panel (VideosPanel), which
  // lists every clip as a row (poster, length, caption, meta, LiDAR / estimated depth and trim tags) instead of tiles.
  import { untrack, type Snippet } from 'svelte';
  import { Camera, ImagePlus, Images, Play, Plus, Trash2, Video } from '@lucide/svelte';
  import PanelUndo from '../components/PanelUndo.svelte';
  import CameraButton from '../components/CameraButton.svelte';
  import PhotoView from '../components/PhotoView.svelte';
  import ClipOverlay from '../components/ClipOverlay.svelte';
  import ClipDepth from '../components/ClipDepth.svelte';
  import { rangeText } from '../lib/clip-track';
  import { cave, changed, clearPick, setPick } from '../lib/cave.svelte';
  import { engine, type PhotoInfo } from '../lib/engine';
  import { phone } from '../lib/phone.svelte';
  import { addPhotos, photos } from '../lib/photos.svelte';
  import { clipPlaceNote, depthBadge, measureListLine } from '../lib/depth-view';
  import { clipElsewhere, clipLength, groupPhotos, isClip, isClipInfo, isStill, photoFileName, photoMeta, pictureNote } from '../lib/photo-files';
  import { attachClip, media } from '../lib/media-play.svelte';
  import { clipLook, posterFrame } from '../lib/clip-play';
  import { clipTimeText, inSpan, shownTrack } from '../lib/media-span';

  let { compact = false, lead, kind = 'stills' }: { compact?: boolean; lead?: Snippet; kind?: 'stills' | 'clips' } = $props();
  const clips = $derived(kind === 'clips');
  /** True for an item this panel lists (a clip in Videos, a still in Photos). */
  const mine = (p: PhotoInfo) => (kind === 'clips' ? isClipInfo(p) : isStill(p));
  const listed = $derived(photos.list.filter(mine));
  const totalText = $derived(clipLength(listed.reduce((s, p) => s + (p.seconds ?? 0), 0)));

  /** The station whose photos are shown large ('' for every photo): follows the picked station, kept while a photo is picked. */
  let at = $state('');
  $effect(() => {
    const picks = cave.picks;
    const s = picks.find((p) => p.kind === 'station')?.id;
    if (s) at = s;
    else if (!picks.length) at = '';
  });
  const atLabel = $derived.by(() => {
    void cave.version;
    try {
      return at ? (engine.stationDetail(at, cave.adjusted)?.label ?? '') : '';
    } catch {
      return '';
    }
  });
  const wide = $derived(!compact && !phone.on && !!at);
  const here = $derived(at ? listed.filter((p) => p.station === at) : []);
  let sel = $state('');
  const current = $derived(here.find((p) => p.id === sel) ?? here[0] ?? null);
  /** True when `id` is an item of this panel's kind (on the desktop Photos and Videos can both be open: each leaves the
   * other's selection and sweep alone). */
  const isMine = (id: string): boolean => {
    const p = photos.list.find((x) => x.id === id);
    return !!p && mine(p);
  };
  $effect(() => {
    if (!wide) return;
    const id = current?.id ?? '';
    untrack(() => {
      if (id) photos.selected = id;
      else if (photos.selected && isMine(photos.selected)) photos.selected = '';
    });
  });
  const groups = $derived(groupPhotos(listed));
  const picked = $derived(cave.picks.filter((p) => p.kind === 'photo' && isMine(p.id)).map((p) => p.id));
  let view = $state<{ ids: string[]; start: string } | null>(null);
  let bigVideo = $state<HTMLVideoElement | null>(null);
  $effect(() => {
    void current?.id;
    // the sweep ends when another photo (or none) is shown here; the other panel's sweep is left alone
    return () => {
      if (photos.playing && isMine(photos.playing.id)) photos.playing = null;
    };
  });
  // the ribbon's Play or View asked for a photo or clip: show its station large with it first (a photo with no station
  // opens in the full view)
  $effect(() => {
    const id = media.show;
    const p = id ? photos.list.find((x) => x.id === id) : undefined;
    if (!p || !mine(p)) return; // the other kind's panel shows it
    untrack(() => {
      if (p.station && !compact && !phone.on) {
        at = p.station;
        sel = p.id;
      } else view = { ids: [p.id], start: p.id };
      media.show = '';
    });
  });
  // the large clip keeps to its span, poster and mute, and is the playhead the ribbon's player shows
  $effect(() => {
    const v = bigVideo;
    const c = current;
    if (!v || !c || !clipOf(c)) return;
    return attachClip(c.id, v, () => clipLook(photos.list.find((x) => x.id === c.id)));
  });
  let input: HTMLInputElement;
  let message = $state('');
  /** The phone's + menu: open, and the box holding the camera's own (hidden) button, which Take photo presses. */
  let adding = $state(false);
  let camWrap = $state<HTMLSpanElement | null>(null);
  function takeHere() {
    adding = false;
    camWrap?.querySelector<HTMLButtonElement>('.cam > button')?.click(); // in the same tap: the camera opens only from a press
  }

  async function add(files: FileList | File[] | null | undefined) {
    if (!files?.length) return;
    files = [...files].filter((f) => (clips ? f.type.startsWith('video/') || /\.(mp4|mov)$/i.test(f.name) : !f.type.startsWith('video/') && !/\.(mp4|mov)$/i.test(f.name)));
    if (!files.length) return void (message = clips ? 'Only clips can be dropped on Videos; drop pictures on Photos.' : 'Only pictures can be dropped on Photos; drop clips on Videos.');
    message = (await addPhotos([...files], { station: at, label: '', trip: '' }, 'photos') /* '': the trip that reached the station */).message;
  }
  function show(id: string) {
    sel = id;
    setPick('photo', id); // its Station and caption on the ribbon
  }
  function open(p: PhotoInfo, ids: string[]) {
    if (!compact && !phone.on && p.station) {
      at = p.station; // the desktop shows the station large, this photo first
      show(p.id);
    } else view = { ids, start: p.id };
  }
  function remove(ids: string[]) {
    const r = engine.photoRemove(ids);
    message = r === 'ok' ? '' : r.replace(/^error: /, '');
    clearPick();
    changed();
  }
  function onKey(e: KeyboardEvent) {
    if (!(e.ctrlKey || e.metaKey) || e.key.toLowerCase() !== 'z') return;
    e.preventDefault();
    if (e.shiftKey ? engine.redo('photos') : engine.undo('photos')) changed();
  }
  /** The placeholder naming the file when the picture is not shown (loading, missing or changed), or ''. */
  const note = (p: PhotoInfo) => pictureNote(photos.status[p.id], p.path, !!photos.urls[p.id]);
  const missing = (p: PhotoInfo) => note(p) !== '';
  const clipOf = (p: PhotoInfo) => p.seconds !== null && isClip(p.path);
</script>

{#snippet tile(p: PhotoInfo, ids: string[])}
  <button class="tile" class:miss={missing(p)} title={p.caption || photoFileName(p.path)} onclick={() => open(p, ids)}>
    {#if !missing(p) && clipOf(p)}<video src={photos.urls[p.id]} muted playsinline preload="metadata" {@attach posterFrame(p.poster_at)}></video>
    {:else if !missing(p)}<img src={photos.urls[p.id]} alt={p.caption || 'Station photo'} loading="lazy" />{/if}
    {#if clipOf(p)}<span class="v"><Play size={10} /> {clipLength(p.seconds ?? 0)}</span>{/if}
    <b>{clipOf(p) && clipElsewhere(p.path) ? clipElsewhere(p.path) : missing(p) ? note(p) : p.caption}</b>
  </button>
{/snippet}

<svelte:window onpointerdown={(e) => { if (adding && !camWrap?.contains(e.target as Node)) adding = false; }} />

<!-- svelte-ignore a11y_no_noninteractive_element_interactions: the panel takes Ctrl/Cmd+Z for its own history; pictures can be dropped on it -->
<div
  class="panel"
  class:compact
  role="region"
  aria-label={clips ? 'Videos' : 'Photos'}
  tabindex="-1"
  onkeydown={onKey}
  ondragover={(e) => e.preventDefault()}
  ondrop={(e) => {
    e.preventDefault();
    void add(e.dataTransfer?.files);
  }}
>
  <div class="bar strip">
    {#if lead}{@render lead()}{/if}
    <span class="pt">{clips ? 'Videos' : 'Photos'} {#if at}<span>{atLabel} · {here.length}</span>{:else if clips && listed.length}<span>{listed.length} {listed.length === 1 ? 'clip' : 'clips'} · {totalText} total</span>{/if}</span>
    {#if at}<button onclick={() => (at = '')}>All</button>{/if}
    <span class="grow"></span>
    {#if picked.length}<button onclick={() => remove(picked)} title="Take the picked photos out of the cave (Undo brings them back)"><Trash2 size={15} /> Remove</button>{/if}
    {#if phone.on}
      <!-- one +: take one here (then choose its station, spec 2026-12-14-notebook-videos) or choose from the library. The
           camera's own button is hidden; the menu presses it, so its ask flow, messages and sheet stay its own. -->
      <span class="addwrap" bind:this={camWrap}>
        {#if clips}<CameraButton scope="photos" mode="clip" ask strip label="Record clip" />
        {:else}<CameraButton scope="photos" mode="photo" ask strip label="Take photo" />{/if}
        <button class="plus" aria-label={clips ? 'Add a clip' : 'Add a photo'} aria-haspopup="menu" aria-expanded={adding} disabled={photos.busy} onclick={() => (adding = !adding)}><Plus size={20} /></button>
        {#if adding}
          <div class="addmenu" role="menu">
            <button role="menuitem" onclick={takeHere}>{#if clips}<Video size={18} /> Record clip{:else}<Camera size={18} /> Take photo{/if}</button>
            <button role="menuitem" onclick={() => { adding = false; input.click(); }}><Images size={18} /> Choose from library</button>
          </div>
        {/if}
      </span>
    {:else if !clips}<button disabled={photos.busy} onclick={() => input.click()} title="Add pictures to the picked station (or drop them here)"><ImagePlus size={15} /> Add photos…</button>{/if}
    <PanelUndo scope="photos" label="in Photos" />
    <input bind:this={input} type="file" accept={clips ? 'video/*,.mov,.mp4' : 'image/*,.heic,.heif'} multiple hidden onchange={(e) => { void add(e.currentTarget.files); e.currentTarget.value = ''; }} />
  </div>
  {#if message || photos.message}<p class="msg" role="status">{message || photos.message}</p>{/if}
  <div class="body">
    {#if wide}
      {#if current}
        <button class="big" class:miss={missing(current)} ondblclick={() => (view = { ids: here.map((p) => p.id), start: current.id })} title="Double-click for the full view">
          {#if clipOf(current) && clipElsewhere(current.path)}<span>{clipElsewhere(current.path)}</span>
          {:else if !missing(current) && clipOf(current)}<!-- svelte-ignore a11y_media_has_caption: the surveyor's own recording --><div class="vwrap">{#key current.id}<video bind:this={bigVideo} src={photos.urls[current.id]} controls playsinline preload="metadata"></video>{/key}{#if photos.tracks[current.id]}<ClipOverlay video={bigVideo} track={shownTrack(photos.tracks[current.id]!, current)} declination={current.declination} onaim={(h, t) => (photos.playing = { id: current.id, heading: h, tilt: t, t: bigVideo?.currentTime ?? 0 })} />{/if}{#if photos.depth[current.id]}<ClipDepth video={bigVideo} photo={current.id} info={photos.depth[current.id]!} />{/if}</div>
          {:else if !missing(current)}<img src={photos.urls[current.id]} alt={current.caption || 'Station photo'} />{:else}<span>{note(current)}</span>{/if}
        </button>
        <div class="cap2">{#if current.caption}<b>{current.caption}</b><br />{/if}<span class="meta">{photoMeta(current)}</span>{#if photos.depth[current.id]}<span class="meta"> · {depthBadge(photos.depth[current.id]!.source)}</span>{/if}{#if clipPlaceNote(photos.place[current.id])}<span class="meta"> · {clipPlaceNote(photos.place[current.id])}</span>{/if}</div>
        {#if clipOf(current) && photos.tracks[current.id]}<p class="meta">{rangeText(shownTrack(photos.tracks[current.id]!, current), current.declination)}</p>{/if}
          {#if photos.depth[current.id]}
            <!-- a measurement outside the trim span stays in the cave, unseen, until the span is widened again -->
            {@const measures = (void cave.version, engine.measureList(current.id).filter((m) => inSpan(m.at, current.span)))}
            {#if measures.length}
              <div class="meas">
                <span class="meta">Measurements saved:</span>
                {#each measures as m (m.id)}
                  <button class="mline" class:on={cave.picks.some((k) => k.kind === 'measure' && k.id === m.id)} onclick={() => { if (bigVideo) bigVideo.currentTime = m.at; setPick('measure', m.id); }}>
                    {measureListLine(m.label, engine.depthMeasure(current.id, m.at, m.a, m.b), m.at, cave.units)}
                  </button>
                {/each}
                {#if cave.picks.some((k) => k.kind === 'measure')}<button class="mline rm" onclick={() => { const r = engine.measureRemove(cave.picks.filter((k) => k.kind === 'measure').map((k) => k.id)); if (r !== 'ok') photos.message = r.replace(/^error: /, ''); clearPick(); changed(); }}>Remove the picked measurement</button>{/if}
              </div>
            {/if}
          {/if}
        <div class="strip2">
          {#each here as p (p.id)}
            <button class="th" class:on={p.id === current.id} class:miss={missing(p)} aria-label={p.caption || photoFileName(p.path)} onclick={() => show(p.id)}>
              {#if !missing(p) && clipOf(p)}<video src={photos.urls[p.id]} muted playsinline preload="metadata" {@attach posterFrame(p.poster_at)}></video><span class="v"><Play size={10} /></span>
              {:else if !missing(p)}<img src={photos.urls[p.id]} alt="" loading="lazy" />{/if}
            </button>
          {/each}
        </div>
      {:else}
        <p class="empty">No {clips ? 'clips' : 'photos'} at {atLabel}</p>
      {/if}
    {:else if !listed.length}
      <p class="empty">No {clips ? 'clips' : 'photos'}</p>
    {:else if clips}
      <div class="vlist">
        {#each groups as g (g.key)}
          <p class="grp"><b>{g.title.split(' · ')[0]}</b> · {g.photos.length} {g.photos.length === 1 ? 'clip' : 'clips'}</p>
          {#each g.photos as p (p.id)}
            <button class="vrow" onclick={() => open(p, g.photos.map((x) => x.id))}>
              <span class="thumb" class:miss={missing(p)}>{#if !missing(p) && !clipElsewhere(p.path)}<video src={photos.urls[p.id]} muted playsinline preload="metadata" {@attach posterFrame(p.poster_at)}></video>{/if}<span class="len">{clipLength(p.seconds ?? 0)}</span></span>
              <span class="meta2"><b>{p.caption || (p.station ? 'Untitled clip' : 'Not placed yet')}</b>{clipElsewhere(p.path) || (missing(p) ? note(p) : photoMeta(p))}<br />
                {#if photos.depth[p.id]}<span class="tag" class:lidar={photos.depth[p.id]!.source === 'lidar'}>{photos.depth[p.id]!.source === 'lidar' ? 'LiDAR' : 'Estimated depth'}</span>{/if}
                {#if p.span && (p.span[0] > 0 || p.span[1] < (p.seconds ?? 0))}<span class="tag trim">Trimmed {clipTimeText(p.span[0])}–{clipTimeText(p.span[1])}</span>{/if}
              </span>
            </button>
          {/each}
        {/each}
      </div>
    {:else}
      {#each groups as g (g.key)}
        <div class="gh">{g.title}</div>
        <div class="grid">{#each g.photos as p (p.id)}{@render tile(p, g.photos.map((x) => x.id))}{/each}</div>
      {/each}
    {/if}
  </div>
</div>
{#if view}<PhotoView ids={view.ids} start={view.start} back={clips ? 'Videos' : 'Photos'} onclose={() => (view = null)} />{/if}

<style>
  .panel { position: relative; display: flex; flex-direction: column; height: 100%; min-height: 0; outline: none; }
  .bar { display: flex; align-items: center; gap: 6px; padding: 4px 6px; border-bottom: 1px solid var(--line); flex: none; }
  .bar button { display: inline-flex; align-items: center; gap: 4px; }
  .bar :global(.cam.strip) { flex: none; }
  .bar :global(.cam.strip > button) { padding: 0 12px; }
  /* the button's message opens below it here: the bar is at the top of the panel */
  .bar :global(.cam .msg) { bottom: auto; top: 100%; left: auto; right: 0; }
  .addwrap { position: relative; display: inline-flex; }
  .addwrap :global(.cam > button) { display: none; }
  .plus { min-width: 44px; min-height: 44px; justify-content: center; padding: 0; }
  .addmenu { position: absolute; top: 100%; right: 0; z-index: 6; display: flex; flex-direction: column; min-width: 200px; padding: 4px; background: var(--panel); border: 1px solid var(--line); border-radius: var(--sq, 10px); box-shadow: 0 4px 14px rgba(0, 0, 0, 0.18); }
  .addmenu button { min-height: 44px; display: flex; align-items: center; gap: 10px; padding: 0 12px; border: 0; background: none; color: var(--text); font: inherit; text-align: left; cursor: pointer; }
  .pt { font-size: var(--small, 12px); font-weight: 600; white-space: nowrap; }
  .pt span { font-weight: 400; color: var(--muted); }
  .grow { flex: 1; }
  .msg { margin: 4px 8px; font-size: var(--small, 12px); color: var(--muted); }
  .body { flex: 1; min-height: 0; overflow: auto; padding: 8px; display: flex; flex-direction: column; gap: 8px; }
  .gh { font-size: var(--small, 12px); font-weight: 600; color: var(--muted); margin-top: 4px; }
  .grid { display: grid; grid-template-columns: repeat(auto-fill, minmax(96px, 1fr)); gap: 6px; }
  .tile { position: relative; aspect-ratio: 1; padding: 0; border: 0; border-radius: var(--sq, 6px); overflow: hidden; background: #3d342b; cursor: pointer; }
  .tile img, .tile video, .th video { width: 100%; height: 100%; object-fit: cover; display: block; pointer-events: none; }
  .v { position: absolute; top: 3px; right: 4px; display: inline-flex; align-items: center; gap: 2px; padding: 0 4px; border-radius: var(--sq, 3px); font-size: var(--small, 10px); background: rgba(0, 0, 0, 0.6); color: #fff; }
  .th { position: relative; }
  .tile b { position: absolute; left: 4px; right: 4px; bottom: 3px; font-size: var(--small, 10px); color: #fff; text-shadow: 0 1px 2px #000; text-align: left; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .miss { background: repeating-linear-gradient(135deg, #e5e7eb 0 6px, #f3f4f6 6px 12px); }
  .tile.miss b { color: var(--muted); text-shadow: none; white-space: normal; }
  .big { width: 100%; height: 220px; padding: 0; border: 0; border-radius: var(--sq, 6px); overflow: hidden; background: #1e1a16; cursor: zoom-in; display: grid; place-items: center; color: var(--muted); font-size: var(--small, 12px); }
  .vwrap { position: relative; width: 100%; height: 100%; }
  .meas { display: flex; flex-direction: column; gap: 2px; }
  .mline { text-align: left; border: 0; background: none; padding: 2px 0; font: inherit; font-size: var(--small, 12px); color: var(--text); cursor: pointer; }
  .mline:hover { text-decoration: underline; }
  .mline.on { font-weight: 600; }
  .mline.rm { color: var(--muted); }
  .big img, .big video { width: 100%; height: 100%; object-fit: contain; }
  .cap2 { font-size: var(--small, 12px); }
  .meta { margin: 0; font-size: var(--small, 12px); color: var(--muted); }
  .strip2 { display: flex; gap: 4px; flex-wrap: wrap; }
  .th { width: 46px; height: 46px; padding: 0; border: 0; border-radius: var(--sq, 5px); overflow: hidden; background: #3d342b; cursor: pointer; }
  .th img { width: 100%; height: 100%; object-fit: cover; }
  .th.on { outline: 2px solid var(--accent); }
  .empty { font-size: var(--small, 12px); color: var(--muted); }
  .compact .bar { min-height: var(--p-hit, 40px); }
  .vlist { display: flex; flex-direction: column; }
  .grp { margin: 8px 4px 2px; font-size: var(--small, 12px); color: var(--muted); }
  .grp b { color: var(--text); }
  .vrow { display: flex; gap: 10px; align-items: center; min-height: 64px; padding: 6px; border: 0; border-radius: var(--sq, 10px); background: none; color: var(--text); font: inherit; text-align: left; cursor: pointer; }
  .vrow + .vrow { border-top: 1px solid var(--line); border-radius: 0; }
  .thumb { position: relative; flex: none; width: 112px; aspect-ratio: 16 / 10; border-radius: var(--sq, 8px); overflow: hidden; background: #111; }
  .thumb video { width: 100%; height: 100%; object-fit: cover; display: block; pointer-events: none; }
  .len { position: absolute; right: 4px; bottom: 4px; padding: 1px 5px; border-radius: var(--sq, 4px); background: rgb(0 0 0 / 0.6); color: #fff; font-size: var(--small, 11px); }
  .meta2 { min-width: 0; font-size: var(--small, 12px); color: var(--muted); }
  .meta2 b { display: block; color: var(--text); font-size: 14px; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .tag { display: inline-block; margin: 3px 4px 0 0; padding: 0 5px; border-radius: var(--sq, 4px); font-size: var(--small, 10px); font-weight: 600; background: #8892a0; color: #111; }
  .tag.lidar { background: #2fb36d; color: #062; }
  .tag.trim { background: #f5c542; color: #111; }
</style>
