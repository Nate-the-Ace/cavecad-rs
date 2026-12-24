<script lang="ts">
  // Phone cave mode (spec docs/superpowers/specs/2026-12-23-phone-cave-mode-design.md; mockups in docs/prototypes/):
  // the only screen while a trip is on. Top bar: on the X1 phone the standing and next station; the views this phone
  // draws as words that switch the view (one view: just its name); the phone sync button; End. The sketch fills the rest
  // (PhoneSketch, tools only in a view this phone draws, no live strip: its Take shot is laser control, hidden here). The
  // X1 phone has the survey card along the bottom: the X1's state, the latest reading, the names, Previous and Next
  // station. No Shoot, laser, feature shot or sweep start (laser control is forthcoming). End needs a held press.
  import { onDestroy, untrack } from 'svelte';
  import { ChevronDown, ChevronLeft, ChevronRight, ChevronUp, LogOut } from '@lucide/svelte';
  import PhoneSketch from './PhoneSketch.svelte';
  import PhonePeerSync from './PhonePeerSync.svelte';
  import { available as peerAvailable } from '../lib/peer-link.svelte';
  import { cave } from '../lib/cave.svelte';
  import { phone } from '../lib/phone.svelte';
  import * as live from '../lib/survey.svelte';
  import { survey } from '../lib/survey.svelte';
  import { linkLabel, isLinked, sweepName } from '../lib/phone-survey';
  import { formatLength } from '../lib/units';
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

  // ---- the survey card (X1 phone) ----
  let open = $state(true);
  const linked = $derived(isLinked(survey.status));
  const r = $derived(survey.last);
  const deg = (v: number | null | undefined) => (v == null ? '—' : `${v.toFixed(1)}°`);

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

  <div class="sketch"><PhoneSketch {drawing} live={false} /></div>

  {#if caveMode.primary}
    <section class="card" class:closed={!open} aria-label="Survey">
      <button class="handle" aria-label={open ? 'Close the survey card' : 'Open the survey card'} onclick={() => (open = !open)}>
        {#if open}<ChevronDown size={18} />{:else}<ChevronUp size={18} />{/if}
      </button>
      <div class="pillrow">
        <span class="pill" class:ok={survey.status === 'connected'} class:lost={survey.status === 'lost'}><span class="dot"></span>{linkLabel(survey.status, survey.device)}</span>
        {#if !linked}<button class="small" onclick={() => live.connect('auto')}>Connect</button>{/if}
        {#if !open && r}<span class="mini">{formatLength(r.distance, cave.units, 2)} · {deg(r.azimuth)} · {deg(r.inclination)}</span>{/if}
      </div>
      {#if open}
        <div class="reading">
          <div><b>{r ? formatLength(r.distance, cave.units, 2) : '—'}</b><span>Tape</span></div>
          <div><b>{deg(r?.azimuth)}</b><span>Compass</span></div>
          <div><b>{deg(r?.inclination)}</b><span>Clino</span></div>
        </div>
        {#if survey.sweep}
          <div class="sweep"><span>{sweepName(survey.sweep.check.kind, survey.standard === 'manual')} at {survey.sweep.station} · {survey.sweep.check.shots} shots</span><button class="small" onclick={live.finishSweep}>Finish</button></div>
        {/if}
        {#if survey.message}<p class="msg">{survey.message}</p>{/if}
        <div class="dock">
          <button onclick={live.previousStation}><ChevronLeft size={18} /> Previous station</button>
          <button class="go" onclick={live.nextStation}>Next station {survey.state.to}<ChevronRight size={18} /></button>
        </div>
      {/if}
    </section>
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
  .card { flex: none; position: relative; display: flex; flex-direction: column; gap: 6px; padding: 14px var(--p-pad) var(--p-pad); background: var(--panel); border-top: 1px solid var(--line); }
  .card.closed { padding-top: 12px; }
  .handle { position: absolute; top: -1px; left: 50%; transform: translateX(-50%); width: 64px; height: 16px; padding: 0; border: 0; background: none; color: var(--muted); display: flex; align-items: center; justify-content: center; cursor: pointer; }
  .pillrow { display: flex; align-items: center; gap: var(--p-gap); }
  .pill { display: inline-flex; align-items: center; gap: 6px; font-size: var(--p-font-small); color: var(--muted); }
  .dot { width: 8px; height: 8px; border-radius: 50%; background: var(--muted); }
  .pill.ok .dot { background: var(--accent); }
  .pill.lost { color: var(--warn); }
  .pill.lost .dot { background: var(--warn); }
  .mini { margin-left: auto; font-size: var(--p-font-small); }
  .small { min-height: 32px; padding: 0 10px; border: 1px solid var(--line); border-radius: var(--p-radius); background: var(--panel-2); color: var(--text); cursor: pointer; }
  .reading { display: grid; grid-template-columns: repeat(3, 1fr); gap: var(--p-gap); }
  .reading div { display: flex; flex-direction: column; align-items: center; padding: 6px 0; border: 1px solid var(--line); border-radius: var(--p-radius); background: var(--panel-2); }
  .reading b { font-size: 22px; }
  .reading span { font-size: 11px; color: var(--muted); text-transform: uppercase; letter-spacing: 0.04em; }
  .sweep { display: flex; align-items: center; justify-content: space-between; gap: var(--p-gap); font-size: var(--p-font-small); }
  .msg { margin: 0; font-size: var(--p-font-small); color: var(--muted); }
  .dock { display: flex; gap: var(--p-gap); }
  .dock button { flex: 1; min-height: var(--p-hit); display: inline-flex; align-items: center; justify-content: center; gap: 4px; border: 1px solid var(--line); border-radius: var(--p-radius); background: var(--panel-2); color: var(--text); cursor: pointer; touch-action: manipulation; }
  .dock .go { background: var(--accent); border-color: var(--accent); color: var(--on-accent, #fff); font-weight: 600; }
  .veil { position: fixed; inset: 0; z-index: 50; background: rgba(0, 0, 0, 0.4); }
  .sheet { position: fixed; left: 0; right: 0; bottom: 0; z-index: 51; display: flex; flex-direction: column; gap: var(--p-gap); padding: var(--p-pad) var(--p-pad) calc(var(--p-pad) + env(safe-area-inset-bottom)); background: var(--panel); border-top: 1px solid var(--line); border-radius: 12px 12px 0 0; }
  .sheet > b { padding: 6px 4px; }
  .sheet button { min-height: var(--p-hit); border: 1px solid var(--line); border-radius: var(--p-radius); background: var(--panel-2); color: var(--text); cursor: pointer; touch-action: none; user-select: none; -webkit-user-select: none; }
  .hold { border-color: var(--warn) !important; color: var(--warn) !important; background: linear-gradient(to right, color-mix(in srgb, var(--warn) 30%, transparent) calc(var(--held) * 100%), var(--panel-2) 0) !important; font-weight: 600; }
</style>
