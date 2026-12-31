<script lang="ts">
  // Phone cave mode (spec docs/superpowers/specs/2026-12-23-phone-cave-mode-design.md; mockups in docs/prototypes/):
  // the only screen while a trip is on. Top bar: on the X1 phone the standing and next station; the views this phone
  // draws as words that switch the view (one view: just its name); the phone sync button; End. The sketch fills the rest
  // (PhoneSketch, tools only in a view this phone draws, no live strip: its Take shot is laser control, hidden here). The
  // X1 phone has the survey card along the bottom: the X1's state, the latest reading, the names, Previous and Next
  // station. No Shoot, laser, feature shot or sweep start (laser control is forthcoming). End needs a held press.
  import { onDestroy, untrack } from 'svelte';
  import { ChevronRight, LogOut, TriangleAlert } from '@lucide/svelte';
  import PhoneSketch from './PhoneSketch.svelte';
  import PhoneSurveyCard from './PhoneSurveyCard.svelte';
  import PhoneTripStatus from './PhoneTripStatus.svelte';
  import CameraButton from './CameraButton.svelte';
  import NoteButton from './NoteButton.svelte';
  import { markDangerAt } from '../lib/danger.svelte';
  import PhonePeerSync from './PhonePeerSync.svelte';
  import { available as peerAvailable } from '../lib/peer-link.svelte';
  import { cave } from '../lib/cave.svelte';
  import { phone } from '../lib/phone.svelte';
  import * as live from '../lib/survey.svelte';
  import { showWalls, survey } from '../lib/survey.svelte';
    import { caveMode, crew, endCaveMode, showView } from '../lib/cave-mode.svelte';
  import { DRAW_NAME, DRAW_VIEW, HOLD_MS, viewsOf, type Draw } from '../lib/cave-mode';

  // the trip is the open one again after a restart in cave mode
  $effect(() => {
    const t = caveMode.trip;
    untrack(() => {
      if (t && cave.trip !== t) cave.trip = t;
      if (caveMode.primary) live.syncToTrip();
    });
  });

  const mine = $derived.by(() => {
    void cave.version;
    return crew(caveMode.trip).find((m) => m.caver === caveMode.holder)?.draws ?? [];
  });
  const views = $derived(viewsOf(mine));
  const view = $derived<Draw>(views.includes(caveMode.view) ? caveMode.view : views[0]);
  $effect(() => {
    const v = view;
    untrack(() => {
      if (phone.sketch !== DRAW_VIEW[v]) phone.sketch = DRAW_VIEW[v];
    });
  });
  const drawing = $derived(mine.includes(view));

  // ---- End trip: held, so a bump never ends it ----
  let ending = $state(false);
  let held = $state(0);
  let holdTimer: ReturnType<typeof setInterval> | null = null;
  function holdStart() {
    const t0 = Date.now();
    holdTimer = setInterval(() => {
      held = Math.min(1, (Date.now() - t0) / HOLD_MS);
      if (held >= 1) {
        holdEnd();
        ending = false;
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
</script>

<div class="cm">
  <div class="top">
    {#if caveMode.primary}
      <span class="names" aria-label="At {survey.state.from || '—'}, next {survey.state.to || '—'}"><b>{survey.state.from || '—'}</b><ChevronRight size={14} /><span>{survey.state.to || '—'}</span></span>
    {/if}
    <div class="vtabs" role="tablist" aria-label="View">
      {#if views.length === 1}
        <span class="vone">{DRAW_NAME[views[0]]}</span>
      {:else}
        {#each views as v (v)}
          <button role="tab" aria-selected={v === view} class:on={v === view} onclick={() => showView(v)}>{DRAW_NAME[v]}</button>
        {/each}
      {/if}
    </div>
    {#if peerAvailable()}<PhonePeerSync />{/if}
    <button class="end" onclick={() => (ending = true)} aria-label="End trip"><LogOut size={18} /> End</button>
  </div>

  <PhoneTripStatus />
  <div class="sketch"><PhoneSketch {drawing} live={false} caveBar /></div>

  {#if caveMode.primary}<PhoneSurveyCard walls={showWalls()} />{:else if !mine.length}
    <!-- a phone that draws nothing: Photo, Clip, Note and Danger at the standing station -->
    <div class="mediabar" aria-label="At {survey.standing || survey.state.from || 'the standing station'}">
      <span class="mb"><CameraButton scope="notebook" mode="photo" label="Photo" /></span>
      <span class="mb"><CameraButton scope="notebook" mode="clip" label="Clip" /></span>
      <span class="mb"><NoteButton scope="notebook" /></span>
      <button class="dangerbtn" onclick={() => markDangerAt(survey.standing || survey.state.from)} disabled={!(survey.standing || survey.state.from)}><TriangleAlert size={18} /> Danger</button>
    </div>
  {/if}

  {#if ending}
    <div class="veil" role="presentation" onclick={() => (ending = false)}></div>
    <div class="sheet" role="dialog" aria-label="End trip">
      <b>End trip</b>
      <button
        class="hold"
        style:--held={held}
        onpointerdown={holdStart}
        onpointerup={holdEnd}
        onpointerleave={holdEnd}
        onpointercancel={holdEnd}
        oncontextmenu={(e) => e.preventDefault()}>Hold to end trip</button>
      <button onclick={() => (ending = false)}>Back to survey</button>
    </div>
  {/if}
</div>

<style>
  .cm { display: flex; flex-direction: column; height: 100%; min-height: 0; }
  .top { display: flex; align-items: center; gap: var(--p-gap); flex: none; height: calc(46px + env(safe-area-inset-top)); box-sizing: border-box; padding: env(safe-area-inset-top) 6px 0; background: var(--panel); border-bottom: 1px solid var(--line); }
  .names { display: inline-flex; align-items: center; gap: 2px; font-size: 15px; white-space: nowrap; flex: none; }
  .names span { color: var(--muted); }
  .vtabs { flex: 1; min-width: 0; display: flex; gap: 2px; overflow-x: auto; }
  .vtabs button { min-height: 36px; padding: 0 8px; border: 0; border-radius: var(--p-radius); background: none; color: var(--muted); font: inherit; font-weight: 600; cursor: pointer; touch-action: manipulation; }
  .vtabs button.on { color: var(--accent); background: var(--accent-bg, var(--panel-2)); }
  .vone { font-weight: 600; padding: 0 6px; }
  button { font: inherit; }
  .end { flex: none; display: inline-flex; align-items: center; gap: 4px; min-height: var(--p-row); padding: 0 10px; border: 1px solid var(--line); border-radius: var(--p-radius); background: var(--panel-2); color: var(--text); cursor: pointer; touch-action: manipulation; }
  .sketch { flex: 1; min-height: 0; }
  .mediabar { flex: none; display: grid; grid-template-columns: repeat(4, 1fr); gap: var(--p-gap); padding: var(--p-pad) var(--p-pad) calc(var(--p-pad) + env(safe-area-inset-bottom)); background: var(--panel); border-top: 1px solid var(--line); }
  .mb { display: flex; }
  .mb :global(button) { flex: 1; min-height: 56px; }
  .dangerbtn { min-height: 56px; border: 1px solid var(--danger, #e5484d); border-radius: var(--p-radius); background: var(--panel-2); color: var(--danger, #e5484d); font-weight: 600; display: inline-flex; align-items: center; justify-content: center; gap: 4px; cursor: pointer; }
  .dangerbtn:disabled { opacity: 0.45; }
  .veil { position: fixed; inset: 0; z-index: 50; background: rgba(0, 0, 0, 0.4); }
  .sheet { position: fixed; left: 0; right: 0; bottom: 0; z-index: 51; display: flex; flex-direction: column; gap: var(--p-gap); padding: var(--p-pad) var(--p-pad) calc(var(--p-pad) + env(safe-area-inset-bottom)); background: var(--panel); border-top: 1px solid var(--line); border-radius: 12px 12px 0 0; }
  .sheet > b { padding: 6px 4px; }
  .sheet button { min-height: var(--p-hit); border: 1px solid var(--line); border-radius: var(--p-radius); background: var(--panel-2); color: var(--text); cursor: pointer; touch-action: none; user-select: none; -webkit-user-select: none; }
  .hold { border-color: var(--warn) !important; color: var(--warn) !important; background: linear-gradient(to right, color-mix(in srgb, var(--warn) 30%, transparent) calc(var(--held) * 100%), var(--panel-2) 0) !important; font-weight: 600; }
</style>
