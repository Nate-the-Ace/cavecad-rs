<script lang="ts">
  // The Notes panel, and on the phone Notebook > Notes. On the desktop with a station picked (on the Map, in Stations, or
  // by its microphone mark): that station's voice notes, Add audio files… and the panel's own Undo and Redo; recordings
  // dropped on the panel are added to that station. With nothing picked, and always on the phone: every note grouped by
  // station ("A4 · 2 notes"), newest first. Each row plays inline (one note at a time) and opens the note's sheet
  // (title, station, text where it applies, Remove). A missing recording names its file and cannot play.
  import type { Snippet } from 'svelte';
  import { Play, Plus, Square, Trash2 } from '@lucide/svelte';
  import PanelUndo from '../components/PanelUndo.svelte';
  import VoiceNoteSheet from '../components/VoiceNoteSheet.svelte';
  import { cave, changed, clearPick, setPick } from '../lib/cave.svelte';
  import { engine, type VoiceNoteInfo } from '../lib/engine';
  import { phone } from '../lib/phone.svelte';
  import { addNotes, playNote, voice } from '../lib/voice.svelte';
  import { groupNotes, noteMeta, noteTitle, shortNotePath } from '../lib/voice-files';

  let { compact = false, lead }: { compact?: boolean; lead?: Snippet } = $props();

  /** The station whose notes are shown ('' for every note): follows the picked station, kept while a note is picked. */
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
  const desk = $derived(!compact && !phone.on);
  const one = $derived(desk && !!at);
  const here = $derived(at ? voice.list.filter((n) => n.station === at) : []);
  const groups = $derived(groupNotes(voice.list));
  const picked = $derived(cave.picks.filter((p) => p.kind === 'voice').map((p) => p.id));
  let open = $state('');
  let input = $state<HTMLInputElement>();
  let message = $state('');

  async function add(files: FileList | File[] | null | undefined) {
    if (!files?.length) return;
    if (!at) {
      message = 'Pick a station first: a voice note is kept at a station.';
      return;
    }
    message = await addNotes([...files], { station: at, label: '', trip: '' }, 'notes'); // '': the trip that reached the station
  }
  function show(n: VoiceNoteInfo) {
    setPick('voice', n.id); // its Station, Text and title on the ribbon
    open = n.id;
  }
  function remove(ids: string[]) {
    const r = engine.noteRemove(ids);
    message = r === 'ok' ? '' : r.replace(/^error: /, '');
    clearPick();
    changed();
  }
  function onKey(e: KeyboardEvent) {
    if (!(e.ctrlKey || e.metaKey) || e.key.toLowerCase() !== 'z') return;
    e.preventDefault();
    if (e.shiftKey ? engine.redo('notes') : engine.undo('notes')) changed();
  }
  const missing = (n: VoiceNoteInfo) => voice.status[n.id] === 'missing' || !voice.urls[n.id];
</script>

{#snippet row(n: VoiceNoteInfo)}
  <div class="item">
    <button class="play" disabled={missing(n)} aria-label={voice.playing === n.id ? `Stop ${noteTitle(n)}` : `Play ${noteTitle(n)}`} onclick={() => playNote(n.id)}>
      {#if voice.playing === n.id}<Square size={12} />{:else}<Play size={12} />{/if}
    </button>
    <button class="txt" class:on={picked.includes(n.id)} onclick={() => show(n)}>
      <b>{noteTitle(n)}</b>
      <!-- noteMeta ends with the note-by slot (noteBy(), empty until the trips plan) -->
      <small>{missing(n) ? (voice.status[n.id] === 'loading' ? 'Loading…' : `${shortNotePath(n.path)} missing`) : noteMeta(n)}</small>
    </button>
  </div>
{/snippet}

<!-- svelte-ignore a11y_no_noninteractive_element_interactions: the panel takes Ctrl/Cmd+Z for its own history; recordings can be dropped on it -->
<div
  class="panel"
  class:compact
  role="region"
  aria-label="Notes"
  tabindex="-1"
  onkeydown={onKey}
  ondragover={(e) => e.preventDefault()}
  ondrop={(e) => {
    e.preventDefault();
    if (desk) void add(e.dataTransfer?.files);
  }}
>
  <div class="bar">
    {#if lead}{@render lead()}{/if}
    <span class="pt">Notes {#if one}<span>{atLabel} · {here.length}</span>{/if}</span>
    {#if one}<button onclick={() => (at = '')}>All</button>{/if}
    <span class="grow"></span>
    {#if picked.length}<button onclick={() => remove(picked)} title="Take the picked notes out of the cave (Undo brings them back)"><Trash2 size={15} /> Remove</button>{/if}
    <PanelUndo scope="notes" label="in Notes" />
  </div>
  {#if message || voice.message}<p class="msg" role="status">{message || voice.message}</p>{/if}
  <div class="body">
    {#if one}
      {#each here as n (n.id)}{@render row(n)}{:else}<p class="empty">No voice notes at {atLabel} yet.</p>{/each}
    {:else if !voice.list.length}
      <p class="empty">No voice notes yet. Press Note on the phone’s Survey or Sketch screen to record one at the station you stand at{#if desk}, or pick a station and add recordings with Add audio files{/if}.</p>
    {:else}
      {#each groups as g (g.key)}
        <div class="gh">{g.title}</div>
        {#each g.notes as n (n.id)}{@render row(n)}{/each}
      {/each}
    {/if}
    {#if desk}
      <button class="addf" disabled={voice.busy || !at} onclick={() => input?.click()} title={at ? `Add recordings to ${atLabel} (or drop them here)` : 'Pick a station first'}><Plus size={15} /> Add audio files…</button>
      <input bind:this={input} type="file" accept="audio/*,.m4a,.aac,.mp3,.wav,.ogg,.opus,.webm,.flac,.caf,.amr,.3gp" multiple hidden onchange={(e) => { void add(e.currentTarget.files); e.currentTarget.value = ''; }} />
    {/if}
  </div>
</div>
{#if open}<VoiceNoteSheet id={open} scope="notes" onremove={() => (open = '')} onclose={() => (open = '')} />{/if}

<style>
  .panel { position: relative; display: flex; flex-direction: column; height: 100%; min-height: 0; outline: none; }
  .bar { display: flex; align-items: center; gap: 6px; padding: 4px 6px; border-bottom: 1px solid var(--line); flex: none; }
  .bar button { display: inline-flex; align-items: center; gap: 4px; }
  .pt { font-size: 12px; font-weight: 600; white-space: nowrap; }
  .pt span { font-weight: 400; color: var(--muted); }
  .grow { flex: 1; }
  .msg { margin: 4px 8px; font-size: 12px; color: var(--muted); }
  .body { flex: 1; min-height: 0; overflow: auto; display: flex; flex-direction: column; }
  .gh { padding: 8px 12px 2px; font-size: 11px; font-weight: 600; color: var(--muted); }
  .item { display: flex; gap: 10px; align-items: center; padding: 6px 12px; border-bottom: 1px solid var(--line); }
  .play { width: 30px; height: 30px; flex: none; display: grid; place-items: center; border: 0; border-radius: 50%; background: var(--accent); color: #fff; cursor: pointer; }
  .play:disabled { background: var(--muted); opacity: 0.6; cursor: default; }
  .txt { flex: 1; min-width: 0; display: flex; flex-direction: column; align-items: flex-start; padding: 2px 0; border: 0; background: none; color: var(--text); font: inherit; text-align: left; cursor: pointer; }
  .txt.on b { color: var(--accent); }
  .txt b { font-size: 13px; font-weight: 600; max-width: 100%; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .txt small { font-size: 11px; color: var(--muted); }
  .addf { margin: 10px; min-height: 28px; display: inline-flex; align-items: center; justify-content: center; gap: 4px; font-size: 12px; }
  .empty { margin: 10px 12px; font-size: 12px; color: var(--muted); }
  .compact .bar { min-height: var(--p-hit, 40px); }
  .compact .item { min-height: var(--p-row, 44px); }
</style>
