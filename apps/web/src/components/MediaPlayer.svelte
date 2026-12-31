<script lang="ts">
  // The player of a picked clip or voice note (spec 2026-12-14-media-registry): Play/Pause, a scrubber and the time; for a
  // clip the trim track (the span lit, the poster frame marked) with In and Out handles when `handles` is on, for a voice
  // note its waveform. A clip plays where it is shown (lib/media-play.svelte.ts: the Photos panel on the desktop, the
  // viewer or `picture` here on the phone); a voice note in lib/voice.svelte.ts's player. A handle let go writes the trim
  // as one undo step in the Photos panel's history. `mini` is just the Play button; `ribbon` is the narrow desktop variant
  // (a 150 px track with the time under it). Fits the ribbon's two short rows.
  import { Pause, Play } from '@lucide/svelte';
  import { changed } from '../lib/cave.svelte';
  import { engine, type PhotoInfo, type VoiceNoteInfo } from '../lib/engine';
  import { attachClip, media, seekClip, toggleClip } from '../lib/media-play.svelte';
  import { clipLook } from '../lib/clip-play';
  import { clipTimeText, dragTrim, type Span } from '../lib/media-span';
  import { photos } from '../lib/photos.svelte';
  import { playNote, seekNote, voice } from '../lib/voice.svelte';
  import type { PhotoSubject, VoiceSubject } from '../lib/property-defs';

  let { subject, handles = false, picture = false, mini = false, ribbon = false }: { subject: PhotoSubject | VoiceSubject; handles?: boolean; picture?: boolean; mini?: boolean; ribbon?: boolean; part?: string; measure?: boolean } = $props();

  /** The waveform's bars (heights in %), as the voice-note sheet draws them. */
  const BARS = [30, 60, 90, 50, 75, 35, 80, 55, 25, 65, 85, 40, 20, 70, 45, 60, 30, 75, 50, 35];
  const clip = $derived(subject.type === 'photo' ? (subject.data as PhotoInfo) : null);
  const note = $derived(subject.type === 'voice' ? (subject.data as VoiceNoteInfo) : null);
  const len = $derived((clip ? clip.seconds : note?.seconds) ?? 0);
  const span = $derived<Span>(clip?.span ?? [0, len]);
  const playing = $derived(clip ? media.clip === clip.id && media.playing : voice.playing === subject.id);
  const t = $derived(clip ? (media.clip === clip.id ? media.t : (clip.poster_at ?? span[0])) : voice.playing === subject.id ? voice.position : 0);
  let drag = $state<{ which: 'in' | 'out'; span: Span } | null>(null);
  const shown = $derived(drag?.span ?? span);
  const pct = (x: number) => `${len > 0 ? (x / len) * 100 : 0}%`;
  let track = $state<HTMLDivElement>();
  let message = $state('');

  function toggle() {
    if (clip) toggleClip(clip.id);
    else playNote(subject.id);
  }
  const timeAt = (e: PointerEvent) => {
    const r = track!.getBoundingClientRect();
    return ((e.clientX - r.left) / Math.max(1, r.width)) * len;
  };
  function seek(x: number) {
    const at = Math.max(span[0], Math.min(span[1], x));
    if (clip) seekClip(clip.id, at);
    else seekNote(subject.id, at);
  }
  function scrub(e: PointerEvent) {
    e.stopPropagation(); // the phone's viewer swipes between photos: a scrub is not a swipe
    seek(timeAt(e));
  }
  function keys(e: KeyboardEvent) {
    if (e.key === 'ArrowLeft' || e.key === 'ArrowRight') {
      e.preventDefault();
      seek(t + (e.key === 'ArrowLeft' ? -1 : 1));
    }
  }
  function grab(which: 'in' | 'out', e: PointerEvent) {
    e.stopPropagation();
    (e.currentTarget as HTMLElement).setPointerCapture(e.pointerId);
    drag = { which, span };
  }
  function move(e: PointerEvent) {
    if (!drag || !clip) return;
    e.stopPropagation();
    drag = { which: drag.which, span: dragTrim(drag.span, drag.which, timeAt(e), len) };
  }
  function letGo(e: PointerEvent) {
    if (!drag || !clip) return;
    e.stopPropagation();
    const [a, b] = drag.span;
    drag = null;
    const r = engine.photoSetTrim(clip.id, a <= 0 ? null : a, b >= len ? null : b);
    message = r === 'ok' ? '' : r.replace(/^error: /, '');
    changed();
  }
  /** The small picture on the phone's strip: registered like any view of the clip. */
  const attachPicture = (id: string) => (v: HTMLVideoElement) => attachClip(id, v, () => clipLook(photos.list.find((p) => p.id === id)));
</script>

<div class="mp" class:mini class:ribbon>
  {#if picture && clip && photos.urls[clip.id]}
    <!-- svelte-ignore a11y_media_has_caption: the surveyor's own recording -->
    <video class="pic" src={photos.urls[clip.id]} playsinline preload="metadata" {@attach attachPicture(clip.id)}></video>
  {/if}
  <div class="row">
    <button class="play" aria-label={playing ? 'Pause' : 'Play'} title={clip && !picture ? 'Play in the Photos panel' : ''} onclick={toggle}>
      {#if playing}<Pause size={16} />{:else}<Play size={16} />{/if}
    </button>
    {#if !mini}
      <div class="tt">
      <div class="track" bind:this={track} role="slider" tabindex="0" aria-label="Playhead" aria-valuemin={span[0]} aria-valuemax={span[1]} aria-valuenow={t} onpointerdown={scrub} onpointermove={move} onpointerup={letGo} onkeydown={keys}>
        {#if note}
          <span class="wave">{#each BARS as h, i (i)}<i style:height="{h}%" class:on={len > 0 && (i + 0.5) / BARS.length <= t / len}></i>{/each}</span>
        {/if}
        {#if clip}
          <span class="lit" style:left={pct(shown[0])} style:width={pct(shown[1] - shown[0])}></span>
          {#if clip.poster_at !== null}<span class="poster" style:left={pct(clip.poster_at)} title="Poster frame"></span>{/if}
          {#if handles}
            <span class="h" style:left={pct(shown[0])} role="slider" tabindex="-1" aria-label="Trim In" aria-valuenow={shown[0]} onpointerdown={(e) => grab('in', e)}></span>
            <span class="h" style:left={pct(shown[1])} role="slider" tabindex="-1" aria-label="Trim Out" aria-valuenow={shown[1]} onpointerdown={(e) => grab('out', e)}></span>
          {/if}
        {/if}
        <span class="head" style:left={pct(t)}></span>
      </div>
      <span class="time">{clipTimeText(t)} / {clipTimeText(len)}</span>
      </div>
    {/if}
  </div>
  {#if message}<span class="msg" role="alert">{message}</span>{/if}
</div>

<style>
  .mp { display: flex; flex-direction: column; justify-content: center; gap: 4px; height: 100%; font-size: var(--small, 12px); }
  .row { display: flex; align-items: center; gap: 8px; }
  .play { width: 30px; height: 30px; flex: none; display: grid; place-items: center; border: 0; border-radius: 50%; background: var(--accent); color: #fff; cursor: pointer; }
  .track { position: relative; width: 220px; height: 26px; border-radius: var(--sq, 6px); background: var(--panel-2); border: 1px solid var(--line); cursor: pointer; touch-action: none; }
  .wave { position: absolute; inset: 3px; display: flex; align-items: center; gap: 2px; }
  .wave i { flex: 1; background: var(--accent); opacity: 0.4; border-radius: var(--sq, 2px); }
  .wave i.on { opacity: 1; }
  .lit { position: absolute; top: 0; bottom: 0; background: var(--accent-bg); border-left: 2px solid #f5c542; border-right: 2px solid #f5c542; box-sizing: border-box; }
  .poster { position: absolute; top: 2px; bottom: 2px; width: 3px; margin-left: -1px; background: #3b82f6; border-radius: var(--sq, 2px); }
  .h { position: absolute; top: -3px; bottom: -3px; width: 12px; margin-left: -6px; background: #f5c542; border-radius: var(--sq, 3px); cursor: ew-resize; }
  .head { position: absolute; top: -2px; bottom: -2px; width: 2px; margin-left: -1px; background: var(--text); pointer-events: none; }
  .time { color: var(--muted); white-space: nowrap; font-variant-numeric: tabular-nums; }
  .pic { width: 100%; max-height: 28vh; object-fit: contain; border-radius: var(--sq, 8px); background: #111; }
  .tt { display: contents; }
  .mini .row { gap: 0; }
  .ribbon .row { gap: 6px; }
  .ribbon .tt { display: flex; flex-direction: column; gap: 2px; }
  .ribbon .track { width: 150px; height: 24px; }
  .ribbon .time { font-size: var(--small, 10px); line-height: 1; }
  .msg { color: var(--danger); font-size: var(--small, 11px); }
</style>
