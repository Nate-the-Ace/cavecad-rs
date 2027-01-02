<script lang="ts">
  // "Photo at <station>": the sheet shown after a photo is taken (it is already saved) and from the full view's Edit.
  // The picture, an optional Caption, the Station (changeable), the heading line (true: the measured magnetic heading
  // plus the declination at the station) and tilt. Retake (when offered) replaces the picture of this same photo; Done
  // closes it, back to surveying. Caption and station are written as edits in `scope`: the same settings the property
  // registry edits (lib/property-defs.ts), so nothing here is a setting of its own. For a clip: Poster frame makes the
  // frame shown in the sheet's player the poster (the registry's Poster), and Trim (when the viewer offers `ontrim`)
  // closes the sheet and shows the trim handles under the viewer's picture.
  import { shade, up } from '../lib/motion';
  import { centered } from '../lib/centered';
  import { phone } from '../lib/phone.svelte';
  import { Image as ImageIcon, Scissors } from '@lucide/svelte';
  import { cave, changed } from '../lib/cave.svelte';
  import { engine, type Scope } from '../lib/engine';
  import { photos } from '../lib/photos.svelte';
  import { rangeText } from '../lib/clip-track';
  import { clipLook, followSpan } from '../lib/clip-play';
  import { correctedMagnetic, shownTrack } from '../lib/media-span';
  import { depthBadge, placeWords } from '../lib/depth-view';
  import { survey } from '../lib/survey.svelte';
  import PhotoByPicker from './PhotoByPicker.svelte';
  import { loadSubjects, writeById } from '../lib/property-defs';
  import { clipElsewhere, clipLength, clipTranscriptSlot, facingLine, isClip, photoBy, pictureNote, sizeText } from '../lib/photo-files';

  let { id, scope, onretake, ontrim, onclose }: { id: string; scope: Scope; onretake?: () => void; ontrim?: () => void; onclose: () => void } = $props();
  let player = $state<HTMLVideoElement | null>(null);
  /** The sheet's clip keeps to its span, poster and mute. */
  const follow = (pid: string) => (v: HTMLVideoElement) => followSpan(v, () => clipLook(photos.list.find((x) => x.id === pid)));
  const p = $derived(photos.list.find((x) => x.id === id) ?? null);
  const clip = $derived(!!p && p.seconds !== null && isClip(p.path));
  /** Words heard in the clip, offered as its caption (the clipTranscriptSlot hook: '' until the voice notes plan). */
  const heard = $derived(p && clip ? clipTranscriptSlot(p) : '');
  let caption = $state('');
  let seeded = '';
  $effect(() => {
    // the box starts from the photo's caption (again when another photo is shown)
    if (p && seeded !== p.id) {
      seeded = p.id;
      caption = p.caption;
    }
  });
  const stations = $derived.by(() => {
    void cave.version;
    try {
      return engine.stationRows(cave.adjusted).map((r) => ({ id: r.id, label: r.station }));
    } catch {
      return [];
    }
  });
  let message = $state('');
  const said = (r: string) => (message = r === 'ok' ? '' : r.replace(/^error: /, ''));

  function saveCaption() {
    if (!p || caption.trim() === p.caption) return;
    said(engine.setPhotoCaption(p.id, caption, scope));
    changed();
  }
  function move(station: string) {
    if (!p || !station || station === p.station) return;
    said(engine.photoMove([p.id], station, scope));
    changed();
  }
  /** The frame the sheet's player shows becomes the clip's poster (through the registry's Poster, one undo step). */
  function setPoster() {
    if (!p || !player) return;
    said(writeById('clip.poster', loadSubjects({ photos: [p.id] }), player.currentTime).result);
    changed();
  }
  function done() {
    saveCaption();
    onclose();
  }

  const sheet = (n: Element) => (phone.on ? up(n) : shade(n)); // on the computer it stands in the middle
</script>

{#if p}
  <div class:mid={!phone.on} use:centered>
  <div class="veil" transition:shade|global role="presentation" onclick={done}></div>
  <div class="sheet" transition:sheet|global role="dialog" aria-label="{clip ? 'Clip' : 'Photo'} at {p.station_label}">
    <header>
      {#if onretake}<button class="ghost" onclick={onretake}>Retake</button>{:else}<span></span>{/if}
      <b>{clip ? 'Clip' : 'Photo'} at {p.station_label || 'no station'}</b>
      <button class="done" onclick={done}>Done</button>
    </header>
    {#if photos.place[p.id]}
      {@const pw = placeWords(photos.place[p.id]!, survey.standing || p.station_label)}
      <p class="meta"><b>{pw.head}</b>{#if pw.sub}<br />{pw.sub}{/if}</p>
      {#each pw.extra as line}<p class="meta warn">{line}</p>{/each}
    {/if}
    {#if clip && clipElsewhere(p.path)}
      <div class="miss">{clipElsewhere(p.path)}</div>
    {:else if !pictureNote(photos.status[p.id], p.path, !!photos.urls[p.id]) && clip}
      <!-- svelte-ignore a11y_media_has_caption: the clip is the surveyor's own recording; its caption is the field below -->
      <video bind:this={player} src={photos.urls[p.id]} controls playsinline preload="metadata" {@attach follow(p.id)}></video>
      <span class="dur">{clipLength(p.seconds ?? 0)} · {sizeText(p.size)}</span>
      {#if photos.depth[p.id]}<span class="badge">{depthBadge(photos.depth[p.id]!.source)}</span>{/if}
    {:else if !pictureNote(photos.status[p.id], p.path, !!photos.urls[p.id])}
      <img src={photos.urls[p.id]} alt={p.caption || 'Station photo'} />
    {:else}
      <div class="miss">{pictureNote(photos.status[p.id], p.path, !!photos.urls[p.id])}</div>
    {/if}
    <div class="two" class:one={phone.on}>
    <label class="f">
      <span>Caption</span>
      <input bind:value={caption} placeholder={phone.on ? 'Caption' : 'Optional'} onblur={saveCaption} onkeydown={(e) => e.key === 'Enter' && e.currentTarget.blur()} />
      <!-- the clipTranscriptSlot hook: the voice notes plan (Part F) fills clipTranscriptSlot(); nothing shows until then -->
      {#if heard}<button class="offer" data-slot="clip-transcript" onclick={() => (caption = heard)}>Use the words heard: “{heard}”</button>{/if}
    </label>
    <label class="f">
      <span>Station</span>
      <select value={p.station ?? ''} onchange={(e) => move(e.currentTarget.value)}>
        {#if !p.station}<option value="">{p.station_label ? `Waiting for ${p.station_label}` : 'Pick a station'}</option>{/if}
        {#each stations as s (s.id)}<option value={s.id}>{s.label}</option>{/each}
      </select>
      {#if photos.place[p.id]?.by_cards}<span class="meta">{placeWords(photos.place[p.id]!, survey.standing || p.station_label).stationNote}</span>{/if}
    </label>
    </div>
    {#if clip && !clipElsewhere(p.path) && !pictureNote(photos.status[p.id], p.path, !!photos.urls[p.id])}
      <div class="clipacts">
        {#if ontrim}<button onclick={() => (saveCaption(), ontrim())}><Scissors size={18} /> Trim</button>{/if}
        <button onclick={setPoster}><ImageIcon size={18} /> Poster frame</button>
      </div>
    {/if}
    <p class="meta">{clip && photos.tracks[p.id] ? rangeText(shownTrack(photos.tracks[p.id]!, p), p.declination) : facingLine(correctedMagnetic(p), p.declination, p.shown_tilt, clip)}</p>
    <!-- the photo-by slot: empty until the trips plan (Part E) fills photoBy() -->
    {#if photoBy(p)}<p class="meta by" data-slot="photo-by">{photoBy(p)}</p>{/if}
    <PhotoByPicker {p} {scope} />
    {#if message}<p class="msg" role="status">{message}</p>{/if}
  </div>
  </div>
{/if}

<style>
  .badge { align-self: flex-start; font-size: 11px; padding: 1px 6px; border-radius: var(--sq, 8px); background: var(--panel-2); color: var(--muted); }
  .warn { color: var(--warn, #a15c00); }
  .veil { position: fixed; inset: 0; background: rgba(0, 0, 0, 0.35); z-index: 40; }
  .sheet { position: fixed; left: 0; right: 0; bottom: 0; z-index: 41; max-height: 88%; overflow: auto; display: flex; flex-direction: column; gap: 10px; padding: 12px 14px calc(16px + env(safe-area-inset-bottom)); background: var(--panel); border-radius: var(--sq, 14px 14px 0 0); box-shadow: 0 -4px 18px rgba(0, 0, 0, 0.2); max-width: 560px; margin: 0 auto; }
  .mid > .veil { z-index: 70; }
  .mid > .sheet { z-index: 71; top: var(--mid); bottom: auto; transform: translateY(-50%); max-height: min(88%, var(--tall)); width: min(560px, calc(100% - 24px)); box-sizing: border-box; padding-bottom: 14px; border: 1px solid var(--line); border-radius: 0; }
  .two { display: contents; }
  .two.one { display: flex; align-items: flex-start; border: 1px solid var(--line); }
  .one .f { flex: 1; min-width: 0; }
  .one .f + .f { flex: none; max-width: 40%; border-left: 1px solid var(--line); }
  .one .f > span:first-child { position: absolute; width: 1px; height: 1px; overflow: hidden; clip-path: inset(50%); }
  .one :is(input, select) { width: 100%; height: 44px; padding: 0 12px; border: 0; border-radius: 0; background: var(--panel-2); font-size: 17px; }
  header { display: flex; justify-content: space-between; align-items: center; }
  header button { min-height: 40px; padding: 0 10px; border: 0; background: none; color: var(--accent); font: inherit; cursor: pointer; }
  header .done { font-weight: 700; }
  img, video { width: 100%; max-height: 40vh; object-fit: contain; border-radius: var(--sq, 8px); background: #111; }
  .dur { align-self: flex-end; margin-top: -6px; font-size: var(--small, 12px); color: var(--muted); }
  .offer { align-self: flex-start; border: 0; background: none; color: var(--accent); font: inherit; font-size: var(--small, 12px); padding: 2px 0; cursor: pointer; text-align: left; }
  .miss { height: 140px; display: grid; place-items: center; border-radius: var(--sq, 8px); background: repeating-linear-gradient(135deg, var(--panel-2) 0 6px, var(--panel) 6px 12px); color: var(--muted); font-size: var(--small, 12px); }
  .f { display: flex; flex-direction: column; gap: 4px; font-size: var(--small, 12px); color: var(--muted); }
  .f input, .f select { min-height: 40px; font: inherit; font-size: 15px; color: var(--text); }
  .meta { margin: 0; font-size: var(--small, 12px); color: var(--muted); }
  .msg { margin: 0; font-size: var(--small, 12px); }
  .clipacts { display: flex; gap: 8px; }
  .clipacts button { flex: 1; min-height: 44px; display: inline-flex; align-items: center; justify-content: center; gap: 6px; font: inherit; cursor: pointer; }
</style>
