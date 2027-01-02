<script lang="ts">
  // The phone's Note button (Survey action strip, beside Photo; Sketch bar). Tap to start and tap again to stop, or,
  // with Settings > Survey > Hold to talk, record while it is held. It records at the station stood at
  // (`survey.standing`) on the session's trip, saved as one undo step in `scope`. While recording it is a red Stop, and
  // the red bar (RecordingBar.svelte, shown by the phone shell) shows the station, the level and the time; surveying
  // keeps working. When it stops the note is saved and its sheet opens (VoiceNoteSheet.svelte, shown by the phone shell).
  import { Keeper } from '../lib/where';
  import { Mic, Square } from '@lucide/svelte';
  import type { Scope } from '../lib/engine';
  import { survey } from '../lib/survey.svelte';
  import { cave } from '../lib/cave.svelte';
  import { phonePrefs } from '../lib/phone-prefs.svelte';
  import { canRecord, cancelNote, recorder, retrySave, startNote, stopNote } from '../lib/recorder.svelte';
  import { MIN_HOLD_MS, pressAction } from '../lib/voice-files';

  // `station` (spec 2026-12-14-notebook-videos): records at that station instead (a picked station's slide-up on Sketch).
  let { scope, strip = false, station, label }: { scope: Scope; strip?: boolean; station?: { id: string; label: string }; label?: string } = $props();
  const at = $derived(station?.label ?? survey.standing);
  const able = canRecord();
  let downAt = 0;
  let held = false;
  let hint = $state('');
  let hintTimer: ReturnType<typeof setTimeout> | undefined;
  const say = (m: string) => {
    hint = m;
    clearTimeout(hintTimer);
    hintTimer = setTimeout(() => (hint = ''), 5000);
  };
  $effect(() => () => clearTimeout(hintTimer));

  async function act(phase: 'down' | 'up' | 'click') {
    const hold = phonePrefs.holdToTalk;
    if (phase === 'down') held = true;
    if (phase === 'up') held = false;
    const what = pressAction(hold, phase, recorder.on);
    if (what === 'start') {
      downAt = Date.now();
      const no = await startNote({ label: at, trip: cave.trip, scope, rerecord: '' });
      if (no) say(no);
      else if (hold && !held) {
        cancelNote(); // let go while the phone asked for the microphone
        say('Hold the button while you talk.');
      }
    } else if (what === 'stop') {
      if (hold && Date.now() - downAt < MIN_HOLD_MS) {
        cancelNote();
        say('Hold the button while you talk.');
      } else stopNote();
    }
  }
</script>

<span class="note" class:strip>
  <button
    class:rec={recorder.on}
    aria-pressed={recorder.on}
    aria-label={recorder.on ? 'Stop recording' : `Record a voice note at ${at || 'the station'}`}
    title={!able ? `${Keeper()} cannot record voice notes here` : phonePrefs.holdToTalk ? 'Hold while you talk' : recorder.on ? 'Stop recording' : station ? `Record a voice note at ${station.label}` : 'Record a voice note at the station you stand at'}
    disabled={!able || (!recorder.on && !at)}
    onclick={() => void act('click')}
    onpointerdown={(e) => {
      if (!phonePrefs.holdToTalk) return;
      e.currentTarget.setPointerCapture(e.pointerId);
      void act('down');
    }}
    onpointerup={() => void act('up')}
    onpointercancel={() => void act('up')}
    oncontextmenu={(e) => e.preventDefault()}
  >
    {#if recorder.on}<Square size={16} />{#if strip}<span>Stop</span>{/if}{:else}<Mic size={18} />{#if strip}<span>{label ?? 'Note'}</span>{/if}{/if}
  </button>
  {#if hint || (recorder.message && !recorder.on)}<span class="msg" role="status">{hint || recorder.message}{#if recorder.unsaved && !hint}<button class="retry" onclick={() => void retrySave()}>Retry</button>{/if}</span>{/if}
</span>

<style>
  .note { position: relative; display: inline-flex; flex: none; }
  .note.strip { flex: 1 1 0; min-width: 0; }
  .note button { min-width: var(--p-hit, 40px); min-height: var(--p-hit, 40px); display: inline-flex; align-items: center; justify-content: center; gap: 6px; touch-action: manipulation; user-select: none; -webkit-user-select: none; -webkit-touch-callout: none; cursor: pointer; }
  .note:not(.strip) button { padding: 0; border: 0; border-radius: var(--p-radius, 6px); background: none; color: var(--text); }
  .note.strip button { flex: 1; }
  .note button.rec { background: #d92d20; border-color: #d92d20; color: #fff; font-weight: 600; }
  .note button:disabled { opacity: 0.35; }
  .msg .retry { margin-left: 6px; min-height: 0; padding: 2px 8px; }
  .msg { position: absolute; bottom: 100%; right: 0; z-index: 5; width: max-content; max-width: 260px; padding: 4px 8px; border-radius: var(--sq, 6px); background: var(--panel); border: 1px solid var(--line); font-size: var(--small, 12px); }
</style>
