<script lang="ts">
  // Typed shots (Nathan, 2026-12-23; mockup docs/prototypes/phone-manual-entry-mockup.html, option B): readings taken on
  // a manual instrument, typed in on the phone. From and To start as the survey's At and Next; a To left empty or `-`
  // is a splay (the naming scheme says so, no switch). Tape in the cave's units (LengthField), compass and clino in
  // degrees, backsights optional, and L R U D at the From station. Add writes the shot through the survey session (as
  // an instrument's shot: one step, the names move on after a leg), clears the readings and stays open for the next.
  import { untrack } from 'svelte';
  import { X } from '@lucide/svelte';
  import LengthField from './LengthField.svelte';
  import * as live from '../lib/survey.svelte';
  import { survey } from '../lib/survey.svelte';
  import { SIDES, SIDE_LETTER, type Side } from '../lib/notebook';
  import { parseAngle } from '../lib/cave-mode';

  let { onclose }: { onclose: () => void } = $props();

  let from = $state(survey.state.from);
  let to = $state(survey.state.to);
  let tape = $state<number | null>(null);
  let compass = $state('');
  let clino = $state('');
  let backCompass = $state('');
  let backClino = $state('');
  let walls = $state<Record<Side, number | null>>({ left: null, right: null, up: null, down: null });
  let error = $state('');
  let added = $state(0);

  // the names follow the survey (they move on after each leg)
  $effect(() => {
    const f = survey.state.from;
    const t = survey.state.to;
    untrack(() => {
      from = f;
      to = t;
    });
  });

  const splay = $derived(!to.trim() || to.trim() === '-');

  function add() {
    error = '';
    const az = parseAngle(compass, 0, 360);
    const inc = parseAngle(clino, -90, 90);
    const baz = backCompass.trim() ? parseAngle(backCompass, 0, 360) : null;
    const binc = backClino.trim() ? parseAngle(backClino, -90, 90) : null;
    const anyWall = SIDES.some((s) => walls[s] !== null);
    const anyShot = tape !== null || compass.trim() || clino.trim();
    if (!anyShot && !anyWall) return void (error = 'Type a reading');
    if (anyShot && (tape === null || tape < 0 || az === undefined || inc === undefined)) return void (error = 'Tape, compass and clino');
    if (baz === undefined || binc === undefined) return void (error = 'Backsight out of range');
    // L R U D belong to the From station: it is where the surveyor stands
    if (from.trim() && from.trim() !== survey.state.from) live.setNames(from.trim(), survey.state.to);
    for (const s of SIDES) if (walls[s] !== null) live.setStandingWall(s, walls[s]);
    if (anyShot) {
      survey.message = '';
      live.typedShot(from.trim(), splay ? '' : to.trim(), tape as number, az as number, inc as number, baz, binc);
      if (survey.message) return void (error = survey.message);
    }
    added += 1;
    tape = null;
    compass = clino = backCompass = backClino = '';
    walls = { left: null, right: null, up: null, down: null };
  }
  const enter = (e: KeyboardEvent) => e.key === 'Enter' && add();
</script>

<div class="veil" role="presentation" onclick={onclose}></div>
<div class="sheet" role="dialog" aria-label="Type a shot">
  <header>
    <b>Type a shot</b>
    {#if added}<span class="n">{added} added</span>{/if}
    <button class="x" aria-label="Close" onclick={onclose}><X size={20} /></button>
  </header>
  <div class="names">
    <label><span>From</span><input bind:value={from} maxlength="40" autocapitalize="characters" autocomplete="off" spellcheck="false" /></label>
    <label><span>To</span><input bind:value={to} placeholder="splay" maxlength="40" autocapitalize="characters" autocomplete="off" spellcheck="false" /></label>
    <span class="kind">{splay ? 'Splay' : 'Leg'}</span>
  </div>
  <div class="grid3">
    <label><span>Tape</span><LengthField id="typed-tape" bind:value={tape} min={0} /></label>
    <label><span>Compass</span><input bind:value={compass} inputmode="decimal" onkeydown={enter} aria-label="Compass" /></label>
    <label><span>Clino</span><input bind:value={clino} inputmode="decimal" onkeydown={enter} aria-label="Clino" /></label>
  </div>
  <div class="grid3">
    <label><span>Back compass</span><input bind:value={backCompass} inputmode="decimal" placeholder="—" onkeydown={enter} /></label>
    <label><span>Back clino</span><input bind:value={backClino} inputmode="decimal" placeholder="—" onkeydown={enter} /></label>
    <span></span>
  </div>
  <div class="lrud" role="group" aria-label="L R U D at {from || 'the From station'}">
    {#each SIDES as s (s)}
      <label class="lr"><b>{SIDE_LETTER[s]}</b><LengthField id="typed-{s}" bind:value={walls[s]} min={0} /></label>
    {/each}
  </div>
  {#if error}<p class="warn">{error}</p>{/if}
  <div class="dock">
    <button onclick={onclose}>Close</button>
    <button class="go" onclick={add}>Add</button>
  </div>
</div>

<style>
  .veil { position: fixed; inset: 0; z-index: 50; background: rgba(0, 0, 0, 0.4); }
  .sheet { position: fixed; left: 0; right: 0; bottom: 0; z-index: 51; display: flex; flex-direction: column; gap: 6px; padding: var(--p-pad) var(--p-pad) calc(var(--p-pad) + env(safe-area-inset-bottom)); background: var(--panel); color: var(--text); border-top: 1px solid var(--line); border-radius: 12px 12px 0 0; }
  header { display: flex; align-items: center; gap: 8px; padding-left: 4px; }
  header b { flex: 1; }
  .n { font-size: var(--p-font-small); color: var(--muted); }
  .x { min-width: 40px; min-height: 36px; border: 0; background: none; color: var(--muted); display: inline-flex; align-items: center; justify-content: center; }
  label { display: flex; flex-direction: column; gap: 2px; min-width: 0; }
  label > span { font-size: 11px; color: var(--muted); text-transform: uppercase; letter-spacing: 0.04em; }
  input, label :global(input) { font: inherit; font-size: 16px; min-height: var(--p-row); padding: 0 8px; border: 1px solid var(--line); border-radius: var(--p-radius); background: var(--panel-2); color: var(--text); box-sizing: border-box; min-width: 0; width: 100%; }
  .names { display: grid; grid-template-columns: 1fr 1fr auto; gap: var(--p-gap); align-items: end; }
  .kind { font-size: var(--p-font-small); color: var(--accent); padding-bottom: 10px; min-width: 40px; }
  .grid3 { display: grid; grid-template-columns: repeat(3, 1fr); gap: var(--p-gap); }
  .lrud { display: grid; grid-template-columns: repeat(4, 1fr); gap: var(--p-gap); }
  .lr { flex-direction: row; align-items: center; gap: 2px; }
  .lr b { font-size: var(--p-font-small); color: var(--muted); }
  .warn { margin: 0; color: var(--warn); font-size: var(--p-font-small); }
  .dock { display: flex; gap: var(--p-gap); }
  .dock button { flex: 1; min-height: var(--p-hit); border: 1px solid var(--line); border-radius: var(--p-radius); background: var(--panel-2); color: var(--text); font: inherit; cursor: pointer; touch-action: manipulation; }
  .dock .go { background: var(--accent); border-color: var(--accent); color: var(--on-accent, #fff); font-weight: 600; }
</style>
