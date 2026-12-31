<script lang="ts">
  // "Voice note at <station>": the sheet shown after a note is recorded (it is already saved) and when a note is opened in
  // Notes. Play it back, an optional Title, the Station (changeable), the Text where this device makes transcripts or the
  // note already has text (growing while the phone makes it, then editable), the note-by slot, Re-record (after a
  // recording) and Done; Remove when opened from Notes. Language and Transcribe again are folded under Transcript options. Title, station and text are written as edits in `scope`: the
  // same settings the property registry edits (lib/property-defs.ts), so nothing here is a setting of its own.
  import { shade, up } from '../lib/motion';
  import { centered } from '../lib/centered';
  import { phone } from '../lib/phone.svelte';
  import { ChevronRight, Play, Square } from '@lucide/svelte';
  import { cave, changed } from '../lib/cave.svelte';
  import { engine, type Scope } from '../lib/engine';
  import { playNote, stopPlaying, transcribeAgain, voice } from '../lib/voice.svelte';
  import { languageChoices } from '../lib/voice-props';
  import { clock, noteBy, shortNotePath } from '../lib/voice-files';

  let { id, scope, onrerecord, onremove, onclose }: { id: string; scope: Scope; onrerecord?: () => void; onremove?: () => void; onclose: () => void } = $props();
  /** The player's bars (heights in %), as in the mockup; the part played is drawn darker. */
  const BARS = [30, 60, 90, 50, 75, 35, 80, 55, 25, 65, 85, 40, 20, 70, 45, 60, 30, 75, 50, 35];
  const n = $derived(voice.list.find((x) => x.id === id) ?? null);
  let title = $state('');
  let text = $state('');
  let seeded = '';
  let seededText = '';
  $effect(() => {
    // the boxes start from the note (again when another note is shown, and when a transcript has just been written)
    if (n && seeded !== n.id) {
      seeded = n.id;
      title = n.title;
    }
    if (n && seededText !== `${n.id}|${n.text}`) {
      seededText = `${n.id}|${n.text}`;
      text = n.text;
    }
  });
  const making = $derived(voice.transcribing === id);
  /** Anything about a transcript only where this device makes them, or the note has text already. */
  const showText = $derived(!!n && (voice.speech || !!n.text || making));
  const missing = $derived(!!n && (voice.status[n.id] === 'missing' || !voice.urls[n.id]));
  const played = $derived(n && voice.playing === n.id && n.seconds ? Math.min(1, voice.position / n.seconds) : 0);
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

  function saveTitle() {
    if (!n || title.trim() === n.title) return;
    said(engine.setNoteTitle(n.id, title, scope));
    changed();
  }
  function saveText() {
    if (!n || making || text.trim() === n.text) return;
    said(engine.setNoteText(n.id, text, scope));
    changed();
  }
  function move(station: string) {
    if (!n || !station || station === n.station) return;
    said(engine.noteMove([n.id], station, scope));
    changed();
  }
  function leave(then: () => void) {
    saveTitle();
    saveText();
    stopPlaying();
    then();
  }
  function remove() {
    if (!n) return;
    stopPlaying();
    said(engine.noteRemove([n.id], scope));
    changed();
    onremove?.();
  }

  const sheet = (n: Element) => (phone.on ? up(n) : shade(n)); // on the computer it stands in the middle
</script>

{#if n}
  <div class:mid={!phone.on} use:centered>
  <div class="veil" transition:shade|global role="presentation" onclick={() => leave(onclose)}></div>
  <div class="sheet" transition:sheet|global role="dialog" aria-label="Voice note at {n.station_label}">
    <header>
      {#if onrerecord}<button class="ghost" onclick={() => leave(onrerecord)}>Re-record</button>{:else}<span></span>{/if}
      <b>Voice note at {n.station_label || 'no station'}</b>
      <button class="done" onclick={() => leave(onclose)}>Done</button>
    </header>
    <div class="player">
      <button class="play" disabled={missing} aria-label={voice.playing === n.id ? 'Stop' : 'Play'} onclick={() => playNote(n.id)}>
        {#if voice.playing === n.id}<Square size={14} />{:else}<Play size={14} />{/if}
      </button>
      <div class="bar" aria-hidden="true">{#each BARS as h, i (i)}<i class:p={i / BARS.length < played} style:height="{h}%"></i>{/each}</div>
      <span class="meta">{missing ? (voice.status[n.id] === 'loading' ? 'Loading…' : `${shortNotePath(n.path)} missing`) : clock(n.seconds)}</span>
    </div>
    <div class="two" class:one={phone.on}>
    <label class="f"><span>Title</span><input bind:value={title} placeholder={phone.on ? 'Title' : 'Optional'} onblur={saveTitle} onkeydown={(e) => e.key === 'Enter' && e.currentTarget.blur()} /></label>
    <label class="f">
      <span>Station</span>
      <select value={n.station ?? ''} onchange={(e) => move(e.currentTarget.value)}>
        {#if !n.station}<option value="">{n.station_label ? `Waiting for ${n.station_label}` : 'Pick a station'}</option>{/if}
        {#each stations as s (s.id)}<option value={s.id}>{s.label}</option>{/each}
      </select>
    </label>
    </div>
    {#if showText}
      <label class="f">
        <span>Text{#if making} <em>(being made on this device…)</em>{/if}</span>
        {#if making}
          <textarea readonly rows="3" value={voice.partial}></textarea>
        {:else}
          <textarea bind:value={text} rows="3" placeholder="What was said" onblur={saveText}></textarea>
        {/if}
      </label>
      <details class="opts">
        <summary><ChevronRight size={16} class="chev" /> Transcript options</summary>
      <label class="f">
        <span>Language</span>
        <select value={n.language} onchange={(e) => { said(engine.setNoteLanguage(n.id, e.currentTarget.value, scope)); changed(); }}>
          {#each languageChoices(navigator.language, voice.languages, [n.language]) as [v, label] (v)}<option value={v}>{label}</option>{/each}
        </select>
      </label>
      {#if voice.speech}<button class="again" disabled={making} onclick={async () => (message = await transcribeAgain(n.id, scope))}>Transcribe again</button>{/if}
      </details>
    {/if}
    <!-- the note-by slot: empty until the trips plan (Part E) fills noteBy() -->
    {#if noteBy(n)}<p class="meta by" data-slot="note-by">{noteBy(n)}</p>{/if}
    {#if onremove}<button class="rm" onclick={remove}>Remove</button>{/if}
    {#if message}<p class="msg" role="status">{message}</p>{/if}
  </div>
  </div>
{/if}

<style>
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
  .player { display: flex; align-items: center; gap: 10px; padding: 8px 10px; border: 1px solid var(--line); border-radius: var(--sq, 10px); background: var(--panel-2); }
  .play { width: 36px; height: 36px; flex: none; display: grid; place-items: center; border: 0; border-radius: 50%; background: var(--accent); color: #fff; cursor: pointer; }
  .play:disabled { background: var(--muted); opacity: 0.6; }
  .bar { flex: 1; height: 26px; display: flex; align-items: center; gap: 2px; }
  .bar i { flex: 1; background: var(--accent); opacity: 0.45; border-radius: var(--sq, 2px); }
  .bar i.p { opacity: 1; }
  .f { display: flex; flex-direction: column; gap: 4px; font-size: 12px; color: var(--muted); }
  .f input, .f select, .f textarea { min-height: 40px; font: inherit; font-size: 15px; color: var(--text); }
  .f em { font-style: normal; }
  .meta { margin: 0; font-size: 12px; color: var(--muted); white-space: nowrap; }
  .again { align-self: flex-start; min-height: 40px; padding: 0 12px; border: 1px solid var(--line); border-radius: var(--sq, 10px); background: var(--panel-2); color: var(--text); font: inherit; cursor: pointer; }
  .rm { align-self: flex-start; min-height: 40px; border: 0; background: none; color: #e5484d; font: inherit; cursor: pointer; }
  .msg { margin: 0; font-size: 12px; }
  .opts { display: flex; flex-direction: column; gap: 10px; }
  .opts[open] { padding-bottom: 2px; }
  .opts > :global(*:not(summary)) { margin-top: 10px; }
  .opts summary { min-height: 44px; display: flex; align-items: center; gap: 6px; font-size: 14px; color: var(--text); cursor: pointer; list-style: none; }
  .opts summary::-webkit-details-marker { display: none; }
  .opts :global(.chev) { transition: transform 0.15s; }
  .opts[open] :global(.chev) { transform: rotate(90deg); }
</style>
