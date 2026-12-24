<script lang="ts">
  // The survey card along the bottom of cave mode (spec docs/superpowers/specs/2026-12-23-phone-cave-mode-design.md,
  // "The card"). Open, live: the X1's state, the latest reading (it flashes when a shot lands), At and Next, L R U D for
  // the standing station, Photo / Clip / Note there, held and stored shots, a sweep the X1 runs, and the dock: Previous
  // shot | Next station. Closed: one line. Looking back: Previous shot (ShotReview). No Shoot, laser, feature shot or
  // sweep start: every shot is taken with the X1's own button.
  import { untrack } from 'svelte';
  import { Check, ChevronDown, ChevronLeft, ChevronRight, ChevronUp, Keyboard, X } from '@lucide/svelte';
  import ShotReview from './ShotReview.svelte';
  import PhoneTypeShot from './PhoneTypeShot.svelte';
  import CameraButton from './CameraButton.svelte';
  import NoteButton from './NoteButton.svelte';
  import LengthField from './LengthField.svelte';
  import { cave } from '../lib/cave.svelte';
  import * as live from '../lib/survey.svelte';
  import { survey } from '../lib/survey.svelte';
  import { isLinked, linkLabel, sweepName } from '../lib/phone-survey';
  import { formatLength } from '../lib/units';
  import { SIDES, SIDE_LETTER, angleText, type Side } from '../lib/notebook';
  import { review, previousShot } from '../lib/shot-review.svelte';

  let open = $state(true);
  let typing = $state(false);
  const linked = $derived(isLinked(survey.status));
  const r = $derived(survey.last);
  const what = $derived(survey.log.at(-1)?.label ?? '');
  const deg = (v: number | null | undefined) => (v == null ? '—' : `${angleText(+v.toFixed(1))}°`);
  const dist = (m: number) => formatLength(m, cave.units, 2);
  const held = $derived(survey.held[0] ?? null);
  const manual = $derived(survey.standard === 'manual');

  // the reading flashes when a shot lands
  let flash = $state(false);
  let lastN = survey.log.at(-1)?.n ?? 0;
  $effect(() => {
    const n = survey.log.at(-1)?.n ?? 0;
    untrack(() => {
      if (n === lastN) return;
      lastN = n;
      flash = true;
      setTimeout(() => (flash = false), 600);
    });
  });

  // L R U D at the standing station: typed values go to the notebook; a refused one goes back to what it holds
  let wallInput = $state<Record<Side, number | null>>({ left: null, right: null, up: null, down: null });
  let wallStation = $state<string | null>(null);
  let fromEngine: Record<Side, number | null> = { left: null, right: null, up: null, down: null };
  $effect(() => {
    void cave.version;
    const w = survey.standingWalls;
    untrack(() => {
      wallStation = w?.station ?? null;
      fromEngine = w ? { left: w.left, right: w.right, up: w.up, down: w.down } : { left: null, right: null, up: null, down: null };
      wallInput = { ...fromEngine };
    });
  });
  $effect(() => {
    const typed = { ...wallInput };
    untrack(() => {
      if (wallStation === null) return;
      for (const s of SIDES) {
        if (typed[s] === fromEngine[s]) continue;
        if (!live.setStandingWall(s, typed[s])) wallInput = { ...fromEngine };
        break;
      }
    });
  });

  const enter = (e: KeyboardEvent) => e.key === 'Enter' && (e.currentTarget as HTMLInputElement).blur();
</script>

<section class="card" class:closed={!open} aria-label="Survey">
  {#if open}
    <button class="handle" aria-label="Close the survey card" onclick={() => (open = false)}><ChevronDown size={18} /></button>
  {/if}

  {#if !open}
    <div class="line">
      <button class="icon" onclick={previousShot} aria-label="Previous shot"><ChevronLeft size={18} /></button>
      <span class="pill" class:ok={survey.status === 'connected'} class:lost={survey.status === 'lost'}><span class="dot"></span></span>
      <span class="mini" class:flash>{#if review.shot}Looking back{:else if r}{dist(r.distance)} · {deg(r.azimuth)} · {deg(r.inclination)}{#if what} · {what}{/if}{:else}{survey.state.from || '—'} → {survey.state.to || '—'}{/if}</span>
      <button class="icon" onclick={() => (open = true)} aria-label="Open the survey card"><ChevronUp size={18} /></button>
    </div>
  {:else if review.shot}
    <ShotReview compact />
  {:else}
    <div class="pillrow">
      <span class="pill" class:ok={survey.status === 'connected'} class:lost={survey.status === 'lost'}><span class="dot"></span>{linkLabel(survey.status, survey.device)}</span>
      {#if !linked || survey.status === 'lost'}<button class="small" onclick={() => live.connect('auto')}>{survey.status === 'lost' ? 'Reconnect' : 'Connect'}</button>{/if}
    </div>
    {#if survey.status === 'lost'}<p class="amber" role="status">X1 link lost. Shots wait on the X1 until it is back.</p>{/if}
    <div class="reading" class:flash>
      <div><b>{r ? dist(r.distance) : '—'}</b><span>Tape</span></div>
      <div><b>{deg(r?.azimuth)}</b><span>Compass</span></div>
      <div><b>{deg(r?.inclination)}</b><span>Clino</span></div>
    </div>
    <div class="names">
      <label class="nm"><span>At</span><input value={survey.state.from} oninput={(e) => live.setNames(e.currentTarget.value, survey.state.to)} onkeydown={enter} disabled={survey.state.awaiting !== null} maxlength="40" autocapitalize="characters" autocomplete="off" spellcheck="false" aria-label="Station you are at" /></label>
      <label class="nm"><span>Next</span><input value={survey.state.to} oninput={(e) => live.setNames(survey.state.from, e.currentTarget.value)} onkeydown={enter} disabled={survey.state.awaiting !== null} maxlength="40" autocapitalize="characters" autocomplete="off" spellcheck="false" aria-label="Next station" /></label>
    </div>
    <div class="lrud" role="group" aria-label="Passage at {wallStation ?? 'this station'}">
      {#each SIDES as s (s)}
        <span class="lr"><b>{SIDE_LETTER[s]}</b>{#if wallStation}<LengthField id="card-{s}" bind:value={wallInput[s]} min={0} />{:else}<input class="none" disabled aria-label={SIDE_LETTER[s]} />{/if}</span>
      {/each}
    </div>
    <div class="media" aria-label="At {survey.standing || survey.state.from}">
      <span class="mb"><CameraButton scope="notebook" mode="photo" label="Photo" /></span>
      <span class="mb"><CameraButton scope="notebook" mode="clip" label="Clip" /></span>
      <span class="mb"><NoteButton scope="notebook" /></span>
    </div>
    {#if survey.sweep}
      <div class="row"><span><b>{sweepName(survey.sweep.check.kind, manual)}</b> at {survey.sweep.station} · {survey.sweep.check.shots} shots</span><button class="small go" onclick={live.finishSweep}><Check size={16} /> Finish</button></div>
    {/if}
    {#if held}
      <div class="row">
        <span>{#if held.reject}<span class="warn">{held.reject}</span>{:else}Write as <b>{held.text}</b>?{/if}</span>
        <button class="small go" onclick={live.accept} disabled={held.reject !== null}><Check size={16} /></button>
        <button class="small" onclick={live.discard} aria-label="Discard"><X size={16} /></button>
      </div>
    {/if}
    {#if survey.stored.length}
      <div class="row">
        <span>{survey.stored.length} stored shot{survey.stored.length === 1 ? '' : 's'}</span>
        <button class="small go" onclick={live.addStored}>Add at {survey.standing || survey.state.from}</button>
        <button class="small" onclick={live.discardStored} aria-label="Discard stored shots"><X size={16} /></button>
      </div>
    {/if}
    {#if survey.message}<p class="msg">{survey.message}</p>{/if}
    <div class="dock">
      <button class="type" onclick={() => (typing = true)} aria-label="Type a shot"><Keyboard size={18} /> Type</button>
      <button onclick={previousShot} disabled={!survey.log.length && !cave.trip}><ChevronLeft size={18} /> Previous shot</button>
      <button class="go" onclick={live.nextStation} disabled={survey.state.mode === 'splay' || survey.state.awaiting !== null}>Next station {survey.state.to}<ChevronRight size={18} /></button>
    </div>
  {/if}
</section>
{#if typing}<PhoneTypeShot onclose={() => (typing = false)} />{/if}

<style>
  .card { flex: none; position: relative; display: flex; flex-direction: column; gap: 6px; padding: 14px var(--p-pad) var(--p-pad); background: var(--panel); border-top: 1px solid var(--line); }
  .card.closed { padding: 3px var(--p-pad); }
  .handle { position: absolute; top: -1px; left: 50%; transform: translateX(-50%); width: 64px; height: 16px; padding: 0; border: 0; background: none; color: var(--muted); display: flex; align-items: center; justify-content: center; cursor: pointer; }
  button { font: inherit; }
  .line { display: flex; align-items: center; gap: 6px; }
  .icon { min-width: 40px; min-height: 34px; padding: 0; border: 1px solid var(--line); border-radius: var(--p-radius); background: var(--panel-2); color: var(--text); display: inline-flex; align-items: center; justify-content: center; cursor: pointer; }
  .mini { flex: 1; min-width: 0; font-size: 15px; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; transition: color 0.3s; }
  .pillrow { display: flex; align-items: center; gap: var(--p-gap); }
  .pill { display: inline-flex; align-items: center; gap: 6px; font-size: var(--p-font-small); color: var(--muted); }
  .dot { width: 8px; height: 8px; border-radius: 50%; background: var(--muted); }
  .pill.ok .dot { background: var(--accent); }
  .pill.lost { color: var(--warn); }
  .pill.lost .dot { background: var(--warn); }
  .small { min-height: 32px; padding: 0 10px; border: 1px solid var(--line); border-radius: var(--p-radius); background: var(--panel-2); color: var(--text); cursor: pointer; display: inline-flex; align-items: center; gap: 4px; }
  .small.go, .dock .go { background: var(--accent); border-color: var(--accent); color: var(--on-accent, #fff); font-weight: 600; }
  .small:disabled { opacity: 0.45; }
  .amber { margin: 0; padding: 6px 8px; border: 1px solid var(--warn); border-radius: var(--p-radius); color: var(--warn); font-size: var(--p-font-small); }
  .reading { display: grid; grid-template-columns: repeat(3, 1fr); gap: var(--p-gap); }
  .reading div { display: flex; flex-direction: column; align-items: center; padding: 4px 0; border: 1px solid var(--line); border-radius: var(--p-radius); background: var(--panel-2); transition: background 0.3s; }
  .reading.flash div, .mini.flash { background: color-mix(in srgb, var(--accent) 25%, var(--panel-2)); }
  .reading b { font-size: 22px; }
  .reading span { font-size: 11px; color: var(--muted); text-transform: uppercase; letter-spacing: 0.04em; }
  .names { display: flex; gap: var(--p-gap); }
  .nm { flex: 1; display: flex; align-items: center; gap: 4px; min-width: 0; }
  .nm span { font-size: var(--p-font-small); color: var(--muted); }
  input { font: inherit; font-size: 16px; min-height: var(--p-row); padding: 0 8px; border: 1px solid var(--line); border-radius: var(--p-radius); background: var(--panel-2); color: var(--text); box-sizing: border-box; min-width: 0; flex: 1; }
  .lrud { display: grid; grid-template-columns: repeat(4, 1fr); gap: var(--p-gap); }
  .lr { display: flex; align-items: center; gap: 2px; min-width: 0; }
  .lr b { font-size: var(--p-font-small); color: var(--muted); }
  .lr :global(input) { min-width: 0; width: 100%; }
  .none { opacity: 0.4; }
  .media { display: grid; grid-template-columns: repeat(3, 1fr); gap: var(--p-gap); }
  .mb { display: flex; }
  .mb :global(button) { flex: 1; min-height: var(--p-row); }
  .row { display: flex; align-items: center; gap: var(--p-gap); font-size: var(--p-font-small); }
  .row > span { flex: 1; min-width: 0; }
  .warn { color: var(--warn); }
  .msg { margin: 0; font-size: var(--p-font-small); color: var(--muted); }
  .dock { display: flex; gap: var(--p-gap); }
  .dock button { flex: 1; min-height: var(--p-hit); display: inline-flex; align-items: center; justify-content: center; gap: 4px; border: 1px solid var(--line); border-radius: var(--p-radius); background: var(--panel-2); color: var(--text); cursor: pointer; touch-action: manipulation; }
  .dock button:disabled { opacity: 0.45; }
  .dock .type { flex: 0 0 auto; padding: 0 10px; }
</style>
