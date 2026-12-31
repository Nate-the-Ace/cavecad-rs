<script lang="ts">
  // The phone in the cave (spec docs/superpowers/specs/2026-12-31-phone-simple-design.md; mockup
  // docs/prototypes/phone-simple-mockup.html): the only screen while a trip is on. On top the names, the view, Undo and
  // the way out (held, so a bump never ends a trip); the sketch with four tools down one side; the reading and Photo,
  // Video, Audio, Previous shot and Next station below. What is tapped on the sketch opens as a card over its bottom.
  // The card, the strip and the symbol shelf are the iPad's own (PadProps, PhoneSurveyCard, PadShelf).
  import { onDestroy, untrack } from 'svelte';
  import { ChevronDown, ChevronRight, Mountain, Undo2 } from '@lucide/svelte';
  import PhoneSketch from './PhoneSketch.svelte';
  import PhoneSurveyCard from './PhoneSurveyCard.svelte';
  import PhoneTripStatus from './PhoneTripStatus.svelte';
  import PhoneTools from './PhoneTools.svelte';
  import PadProps from './PadProps.svelte';
  import CameraButton from './CameraButton.svelte';
  import NoteButton from './NoteButton.svelte';
  import RecordingBar from './RecordingBar.svelte';
  import { recorder } from '../lib/recorder.svelte';
  import { cave, changed, option } from '../lib/cave.svelte';
  import { engine } from '../lib/engine';
  import { phone } from '../lib/phone.svelte';
  import * as live from '../lib/survey.svelte';
  import { showWalls, survey } from '../lib/survey.svelte';
  import { down, shade, stepNames } from '../lib/motion';
  import { followSurvey } from '../lib/survey-motion.svelte';
  import { caveMode, endCaveMode, showView } from '../lib/cave-mode.svelte';
  import { DRAWS, DRAW_NAME, DRAW_VIEW, SWITCH_HOLD_MS } from '../lib/cave-mode';
  import { review, revise, shotAt } from '../lib/shot-review.svelte';

  // the trip is the open one again after a restart in cave mode
  $effect(() => {
    const t = caveMode.trip;
    untrack(() => {
      if (t && cave.trip !== t) cave.trip = t;
      if (caveMode.primary) live.syncToTrip();
    });
  });

  const view = $derived(caveMode.view);
  $effect(() => {
    const v = view;
    untrack(() => {
      if (phone.sketch !== DRAW_VIEW[v]) phone.sketch = DRAW_VIEW[v];
    });
  });

  // ---- Out of cave: held, so a bump never ends the trip ----
  let held = $state(0);
  let holdTimer: ReturnType<typeof setInterval> | null = null;
  function holdStart() {
    const t0 = Date.now();
    holdTimer = setInterval(() => {
      held = Math.min(1, (Date.now() - t0) / SWITCH_HOLD_MS);
      if (held >= 1) {
        holdEnd();
        endCaveMode();
      }
    }, 30);
  }
  function holdEnd() {
    if (holdTimer) clearInterval(holdTimer);
    holdTimer = null;
    held = 0;
  }
  onDestroy(holdEnd);

  /** `away`: the bars are out of sight (going in or coming out). */
  let { away = false }: { away?: boolean } = $props();
  followSurvey(() => caveMode.view === 'plan');

  let choosing = $state(false);
  const left = $derived(option('toolsLeft', false));
  const canUndo = $derived.by(() => {
    void cave.version;
    return engine.editState(DRAW_VIEW[view]).undo;
  });
  /** The station whose card is open: the camera, video and mic below work on it instead of the one stood at. */
  let aim = $state<{ id: string; label: string } | null>(null);
  const undo = () => engine.undo(DRAW_VIEW[view]) && changed();

  // looking back with Previous shot: the names are the old shot's, and a change renames that shot
  const past = $derived.by(() => {
    void cave.version;
    return caveMode.primary ? shotAt(review.shot) : null;
  });
  const pastTo = $derived(past && !past.splay ? past.to : '');
  function rename(e: Event, end: 'from' | 'to') {
    const el = e.currentTarget as HTMLInputElement;
    const name = el.value.trim() === '-' ? '' : el.value.trim();
    if (!past) return void live.setNames(end === 'from' ? name : survey.state.from, end === 'from' ? survey.state.to : name);
    const was = end === 'from' ? past.from : pastTo;
    if (name !== was && !revise(end === 'from' ? name : past.from, end === 'from' ? pastTo : name)) el.value = was;
  }
  const enter = (e: KeyboardEvent) => e.key === 'Enter' && (e.currentTarget as HTMLInputElement).blur();
</script>

<div class="cm" class:away>
  <div class="top">
    {#if caveMode.primary}
      <span class="names" class:past={!!past} use:stepNames={{ from: survey.state.from, to: survey.state.to }}>
        <input class="at" value={past ? past.from : survey.state.from} onchange={(e) => rename(e, 'from')} onkeydown={enter} disabled={!past && survey.state.awaiting !== null} maxlength="40" autocapitalize="characters" autocomplete="off" spellcheck="false" aria-label="From" />
        <ChevronRight size={16} />
        <input value={past ? pastTo : survey.state.to} placeholder="splay" onchange={(e) => rename(e, 'to')} onkeydown={enter} disabled={!past && survey.state.awaiting !== null} maxlength="40" autocapitalize="characters" autocomplete="off" spellcheck="false" aria-label="To" />
      </span>
    {:else}<b class="cavename">{cave.name}</b>{/if}
    <button class="view" aria-haspopup="menu" aria-expanded={choosing} aria-label="View: {DRAW_NAME[view]}" onclick={() => (choosing = !choosing)}>{DRAW_NAME[view]}<ChevronDown size={18} /></button>
    <button class="sq" aria-label="Undo" disabled={!canUndo} onclick={undo}><Undo2 size={24} /></button>
    <button class="sq out" aria-label="Hold: out of cave" style:--held={held} onpointerdown={holdStart} onpointerup={holdEnd} onpointerleave={holdEnd} onpointercancel={holdEnd} oncontextmenu={(e) => e.preventDefault()} onclick={(e) => e.detail === 0 && endCaveMode()}><Mountain size={24} /></button>
  </div>

  <PhoneTripStatus />
  <div class="sketch">
    <div class="flight-room"><PhoneSketch live={false} caveBar /></div>
    <PhoneTools {left} />
    <div class="props"><PadProps docked bind:aim /></div>
    {#if recorder.on}<div class="rec"><RecordingBar slim /></div>{/if}
    {#if choosing}
      <button class="scrim" transition:shade aria-label="Close" onclick={() => (choosing = false)}></button>
      <div class="views" role="menu" transition:down>
        {#each DRAWS as v (v)}<button role="menuitemradio" aria-checked={v === view} class:on={v === view} onclick={() => (showView(v), (choosing = false))}>{DRAW_NAME[v]}</button>{/each}
      </div>
    {/if}
  </div>

  <div class="foot">
    {#if caveMode.primary}<PhoneSurveyCard strip phone {aim} icons walls={showWalls()} />{:else}
      <div class="media" class:aimed={!!aim} role="group" aria-label="At {aim?.label || survey.standing || survey.state.from || 'the standing station'}">
        <CameraButton scope="notebook" mode="photo" strip station={aim ?? undefined} label="Photo" />
        <CameraButton scope="notebook" mode="clip" strip station={aim ?? undefined} label="Video" />
        <NoteButton scope="notebook" strip station={aim ?? undefined} />
      </div>
    {/if}
  </div>
</div>

<style>
  .cm { display: flex; flex-direction: column; height: 100%; min-height: 0; user-select: none; -webkit-user-select: none; }
  button { font: inherit; color: var(--text); border-radius: 0; touch-action: manipulation; cursor: pointer; }
  .top { display: flex; flex: none; height: calc(44px + env(safe-area-inset-top)); box-sizing: border-box; padding-top: env(safe-area-inset-top); background: var(--panel); border-bottom: 1px solid var(--line); }
  .top > button { border: 0; border-left: 1px solid var(--line); }
  .top, .foot, .sketch > :global(.tools) { transition: transform 0.28s cubic-bezier(0.22, 1, 0.36, 1), opacity 0.18s; }
  .away .top { transform: translateY(-100%); }
  .away .foot { transform: translateY(calc(100% + env(safe-area-inset-bottom))); }
  .away .sketch > :global(.tools), .away .props { opacity: 0; }
  .flight-room { height: 100%; }
  @media (prefers-reduced-motion: reduce) { .top, .foot, .sketch > :global(.tools) { transition: none; } }
  .names { flex: 1; overflow: hidden; min-width: 0; display: flex; align-items: center; color: var(--muted); }
  .names input { flex: 1; width: 0; min-width: 0; height: 100%; padding: 0; border: 0; border-radius: 0; background: none; font: inherit; font-size: 21px; text-align: center; color: var(--muted); }
  .names .at { font-weight: 700; color: var(--text); }
  .names.past input { color: var(--warn); }
  .cavename { flex: 1; min-width: 0; padding: 0 10px; font-size: 19px; line-height: 44px; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .view { flex: none; padding: 0 6px 0 10px; display: inline-flex; align-items: center; gap: 4px; background: none; font-size: 18px; font-weight: 600; }
  .sq { flex: none; width: 46px; padding: 0; display: grid; place-items: center; background: none; }
  .sq:disabled { opacity: 0.35; }
  .out { touch-action: none; -webkit-touch-callout: none; background: linear-gradient(to right, var(--accent) calc(var(--held) * 100%), transparent 0); }
  .sketch { flex: 1; min-height: 0; position: relative; }
  .props { position: absolute; inset: 0; z-index: 34; pointer-events: none; }
  .aimed :global(:is(.cam, .note) > button) { color: var(--accent); }
  .rec { position: absolute; left: 0; right: 0; bottom: 0; z-index: 35; }
  .scrim { position: absolute; inset: 0; z-index: 36; border: 0; background: none; }
  .views { position: absolute; right: 92px; top: 0; z-index: 37; min-width: 140px; background: var(--panel); border: 1px solid var(--line); border-top: 0; }
  .views button { display: block; width: 100%; height: 48px; padding: 0 14px; border: 0; background: none; text-align: left; font-size: 18px; }
  .views button + button { border-top: 1px solid var(--line); }
  .views .on { color: var(--accent); font-weight: 600; }
  .foot { flex: none; background: var(--panel); border-top: 1px solid var(--line); }
  .media { display: flex; }
  .media > :global(*) { flex: 1; display: flex; }
  .media > :global(* + *) { border-left: 1px solid var(--line); }
  .media :global(button) { flex: 1; min-height: 44px; border: 0; border-radius: 0; background: none; color: var(--text); font: inherit; font-size: 17px; font-weight: 600; display: inline-flex; align-items: center; justify-content: center; gap: 8px; }
</style>
