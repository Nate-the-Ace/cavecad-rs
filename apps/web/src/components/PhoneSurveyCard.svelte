<script lang="ts">
  // The survey card along the bottom of cave mode (spec docs/superpowers/specs/2026-12-23-phone-cave-mode-design.md,
  // "The card"). Open, live: the X1's state, the reading as three fields (Tape, Compass, Clino: the X1 fills them, or the
  // surveyor types a manual instrument's reading over them and Adds it; Nathan, 2026-12-23), At and Next, L R U D for
  // the standing station, Photo / Clip / Note there, held and stored shots, a sweep the X1 runs, and the dock: Previous
  // shot | Next station. Closed: one line. Looking back: Previous shot (ShotReview). No Shoot, laser, feature shot or
  // sweep start: every shot is taken with the X1's own button.
  import { untrack } from 'svelte';
  import { Check, ChevronDown, ChevronLast, ChevronLeft, ChevronRight, ChevronUp, X } from '@lucide/svelte';
  import ShotReview from './ShotReview.svelte';
  import CameraButton from './CameraButton.svelte';
  import NoteButton from './NoteButton.svelte';
  import LengthField from './LengthField.svelte';
  import { cave } from '../lib/cave.svelte';
  import * as live from '../lib/survey.svelte';
  import { survey } from '../lib/survey.svelte';
  import { isLinked, linkLabel, sweepName } from '../lib/phone-survey';
  import { formatLength, unitName } from '../lib/units';
  import { SIDES, SIDE_LETTER, angleText, type Side } from '../lib/notebook';
  import { review, latest, nextShot, previousShot, shotAt, tripShots } from '../lib/shot-review.svelte';
  import { parseAngle } from '../lib/cave-mode';
  import { flushWalls, pendingWalls, setWall, stationOf, wallsFor } from '../lib/pending-walls.svelte';

  /** `walls`: L R U D (Settings > Display; the X1's splays are the walls, so it is off unless asked for). `strip`: all of it in one row, for the iPad in the cave (components/PadCave.svelte, which shows the names). `icons`: no
   *  button text, closed up around the icons. */
  let { strip = false, icons = false, walls = true, phone = false, aim = null }: { strip?: boolean; icons?: boolean; walls?: boolean; phone?: boolean; aim?: { id: string; label: string } | null } = $props();

  let open = $state(true);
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

  // The reading's fields: filled by each shot the X1 sends, or typed over (a manual instrument's reading). While typed,
  // Add writes them as a shot from At to Next (Next left empty or `-`: a splay) through the survey session, as one step.
  let tape = $state<number | null>(survey.last?.distance ?? null);
  const angle = (v: number | null | undefined) => (v == null ? '' : String(+v.toFixed(1)));
  let compass = $state(angle(survey.last?.azimuth));
  let clino = $state(angle(survey.last?.inclination));
  let typed = $state(false);
  let typedError = $state('');
  function fromShot() {
    const last = survey.last;
    tape = last?.distance ?? null;
    compass = angle(last?.azimuth);
    clino = angle(last?.inclination);
  }
  // the fields hold only what was measured at the At station: a shot fills them, moving to another station clears them
  // (Nathan, 2026-12-23: the previous station's reading must not sit there)
  let shownN = survey.log.at(-1)?.n ?? 0;
  let shownAt = survey.state.from;
  $effect(() => {
    const n = survey.log.at(-1)?.n ?? 0;
    const at = survey.state.from;
    untrack(() => {
      const moved = at !== shownAt;
      const shot = n !== shownN;
      shownN = n;
      shownAt = at;
      if (typed) return;
      if (moved) clearFields();
      else if (shot) fromShot();
    });
  });
  function clearFields() {
    tape = null;
    compass = clino = '';
  }
  const markTyped = () => ((typed = true), (typedError = ''));
  const splay = $derived(!survey.state.to.trim() || survey.state.to.trim() === '-');
  function addTyped() {
    const az = parseAngle(compass, 0, 360);
    const inc = parseAngle(clino, -90, 90);
    if (tape === null || tape < 0 || az === undefined || inc === undefined) return void (typedError = 'Tape, compass and clino');
    survey.message = '';
    live.typedShot(survey.state.from, splay ? '' : survey.state.to, tape, az, inc);
    if (survey.message) return void (typedError = survey.message);
    typed = false;
    if (survey.state.from === shownAt) fromShot();
    else clearFields();
  }
  function cancelTyped() {
    typed = false;
    typedError = '';
    clearFields();
  }
  // Next station needs a reading in the fields and a Next name: typed, it is written as the leg (the names then move
  // on); from the X1, the shot is already written and the names move on. Empty fields: nothing to measure, so inactive.
  const hasReading = $derived(tape !== null && compass.trim() !== '' && clino.trim() !== '');
  const canMoveOn = $derived(hasReading && !!survey.state.to.trim() && survey.state.to.trim() !== '-' && survey.state.awaiting === null);
  function nextStation() {
    if (!canMoveOn) return;
    if (typed) addTyped();
    else live.nextStation();
  }
  const enterAdd = (e: KeyboardEvent) => e.key === 'Enter' && addTyped();
  const selectAll = (e: FocusEvent) => (e.target as HTMLInputElement | null)?.select?.();

  // L R U D of the At station, in any order: written when the station can hold them, else kept on this device until it
  // can (lib/pending-walls.svelte.ts). Never greyed out.
  // Looking back on the iPad (Nathan, 2026-12-31): the strip itself shows the old shot, marked; no panel over the Map
  const past = $derived.by(() => {
    void cave.version;
    return strip ? shotAt(review.shot) : null;
  });
  /** What is taken while looking back belongs to the shot on screen, not to where the surveyor stands now. */
  const pastStation = $derived.by(() => {
    const s = past && stationOf(past.from);
    return past && s ? { id: s.id, label: past.from } : undefined;
  });
  const newest = $derived(!!past && tripShots().at(-1) === review.shot);
  const pastTape = $derived(past?.distance == null ? ['—', ''] : [formatLength(past.distance, cave.units, 2).replace(/\s.*$/, ''), unitName(cave.units)]);
  const wallsAt = $derived(past ? past.from : survey.state.from);
  let wallInput = $state<Record<Side, number | null>>({ left: null, right: null, up: null, down: null });
  let shown: Record<Side, number | null> = { left: null, right: null, up: null, down: null };
  let waiting = $state(false);
  /** The station the fields belong to: what is typed is always written there, whatever has changed since. */
  let fieldsAt = '';
  function keepTyped() {
    for (const sd of SIDES) {
      if (wallInput[sd] === shown[sd]) continue;
      shown[sd] = wallInput[sd];
      setWall(fieldsAt, sd, wallInput[sd]);
    }
  }
  $effect(() => {
    void cave.version;
    void pendingWalls.by;
    const label = wallsAt;
    untrack(() => {
      keepTyped(); // a value typed in the same moment as another change is written before the fields are read again
      fieldsAt = label;
      flushWalls();
      const w = wallsFor(label);
      shown = { ...w.walls };
      wallInput = { ...w.walls };
      waiting = w.waiting;
    });
  });
  $effect(() => {
    void Object.values(wallInput);
    untrack(keepTyped);
  });

  const enter = (e: KeyboardEvent) => e.key === 'Enter' && (e.currentTarget as HTMLInputElement).blur();
</script>

{#snippet alerts()}
    {#if typed}
      <div class="row add">
        <span>{#if typedError}<span class="warn">{typedError}</span>{:else}{splay ? `Splay at ${survey.state.from}` : `${survey.state.from} → ${survey.state.to}`}{/if}</span>
        <button class="small go" onclick={addTyped}><Check size={16} /> Add</button>
        <button class="small" onclick={cancelTyped} aria-label="Put back the last shot's reading"><X size={16} /></button>
      </div>
    {/if}
{/snippet}
{#snippet waitingShots()}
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
{/snippet}

{#if strip}
<section class="pad" class:aimed={!!aim} class:icons class:one={!walls && !phone} class:phone aria-label="Survey">
  {#if past}
    {#if review.error}<div class="up"><p class="msg">{review.error}</p></div>{/if}
  {:else if typed || survey.status === 'lost' || survey.sweep || held || survey.stored.length || survey.message}
    <div class="up">
      {#if survey.status === 'lost'}<p class="amber" role="status">X1 link lost. Shots wait on the X1 until it is back.</p>{/if}
      {@render alerts()}{@render waitingShots()}
    </div>
  {/if}
  <div class="nums">
    {#if past}
      <span class="big past" role="group" aria-label="Tape"><b>{pastTape[0]}</b><i>{pastTape[1]}</i></span>
      <span class="big past" role="group" aria-label="Compass"><b>{angle(past.azimuth) || '—'}</b><i>°</i></span>
      <span class="big past" role="group" aria-label="Clino"><b>{angle(past.inclination) || '—'}</b><i>°</i></span>
    {:else}
    <span class="big" class:flash class:typed oninput={markTyped} onfocusin={selectAll}><LengthField id="strip-tape" live bind:value={tape} min={0} placeholder="—" name="Tape" /></span>
    <label class="big" class:flash class:typed><input bind:value={compass} inputmode="decimal" placeholder="—" oninput={markTyped} onfocus={selectAll} onkeydown={enterAdd} aria-label="Compass" /><i>°</i></label>
    <label class="big" class:flash class:typed><input bind:value={clino} inputmode="decimal" placeholder="—" oninput={markTyped} onfocus={selectAll} onkeydown={enterAdd} aria-label="Clino" /><i>°</i></label>
    {/if}
    {#if walls}{#each SIDES as s (s)}
      <span class="wall" class:waiting><LengthField id="strip-{s}" bind:value={wallInput[s]} min={0} prefix={SIDE_LETTER[s]} name="{s} wall at {wallsAt}" /></span>
    {/each}{/if}
  </div>
  <div class="acts">
    <CameraButton strip station={aim ?? pastStation} scope="notebook" mode="photo" label="Photo" />
    <CameraButton strip station={aim ?? pastStation} scope="notebook" mode="clip" label="Clip" />
    <NoteButton strip station={aim ?? pastStation} scope="notebook" />
    <button class="act" onclick={previousShot} disabled={past ? tripShots()[0] === review.shot : !survey.log.length && !cave.trip}><ChevronLeft size={20} /><span>Previous</span></button>
    {#if past && newest}<button class="next past" onclick={latest} aria-label="Latest">{#if !icons}Latest{/if}<ChevronLast size={24} /></button>
    {:else if past}<span class="ahead">
      <button class="next past" onclick={nextShot} title="Next shot" aria-label="Next shot"><ChevronRight size={24} /></button>
      <button class="next past" onclick={latest} title="Latest" aria-label="Latest"><ChevronLast size={24} /></button>
    </span>
    {:else}<button class="next" onclick={nextStation} disabled={!canMoveOn} aria-label="Next {survey.state.to}">{#if !icons}<span>Next</span>{/if}<span class="to">{survey.state.to}</span><ChevronRight size={20} /></button>{/if}
  </div>
</section>
{:else}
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
      <!-- the station names first: small boxes, Next filled with the likely next station -->
      <span class="stn">
        <input class="st" value={survey.state.from} oninput={(e) => live.setNames(e.currentTarget.value, survey.state.to)} onkeydown={enter} disabled={survey.state.awaiting !== null} maxlength="40" autocapitalize="characters" autocomplete="off" spellcheck="false" aria-label="Station you are at" />
        <ChevronRight size={16} />
        <input class="st" value={survey.state.to} placeholder="splay" oninput={(e) => live.setNames(survey.state.from, e.currentTarget.value)} onkeydown={enter} disabled={survey.state.awaiting !== null} maxlength="40" autocapitalize="characters" autocomplete="off" spellcheck="false" aria-label="Next station" />
      </span>
      <span class="pill" class:ok={survey.status === 'connected'} class:lost={survey.status === 'lost'} title={linkLabel(survey.status, survey.device)}><span class="dot"></span><span class="pl">{linkLabel(survey.status, survey.device)}</span></span>
      {#if !linked || survey.status === 'lost'}<button class="small" onclick={() => live.connect('auto')}>{survey.status === 'lost' ? 'Reconnect' : 'Connect'}</button>{/if}
    </div>
    {#if survey.status === 'lost'}<p class="amber" role="status">X1 link lost. Shots wait on the X1 until it is back.</p>{/if}
    <div class="reading" class:flash class:typed>
      <label class="tape" oninput={markTyped} onfocusin={selectAll}><LengthField id="card-tape" live bind:value={tape} min={0} placeholder="—" /><span>Tape</span></label>
      <label><input bind:value={compass} inputmode="decimal" placeholder="—" oninput={markTyped} onfocus={selectAll} onkeydown={enterAdd} aria-label="Compass" /><span>Compass</span></label>
      <label><input bind:value={clino} inputmode="decimal" placeholder="—" oninput={markTyped} onfocus={selectAll} onkeydown={enterAdd} aria-label="Clino" /><span>Clino</span></label>
    </div>
    {@render alerts()}
    {#if walls}<div class="lrud" class:waiting role="group" aria-label="Passage at {wallsAt || 'this station'}">
      {#each SIDES as s (s)}
        <span class="lr"><LengthField id="card-{s}" bind:value={wallInput[s]} min={0} prefix={SIDE_LETTER[s]} name="{s} wall at {wallsAt}" /></span>
      {/each}
    </div>{/if}
    <div class="media" aria-label="At {survey.standing || survey.state.from}">
      <span class="mb"><CameraButton scope="notebook" mode="photo" label="Photo" /></span>
      <span class="mb"><CameraButton scope="notebook" mode="clip" label="Clip" /></span>
      <span class="mb"><NoteButton scope="notebook" /></span>
    </div>
    {@render waitingShots()}
    <div class="dock">
      <button onclick={previousShot} disabled={!survey.log.length && !cave.trip}><ChevronLeft size={18} /> Previous shot</button>
      <button class="go" onclick={nextStation} disabled={!canMoveOn}>Next station {survey.state.to}<ChevronRight size={18} /></button>
    </div>
  {/if}
</section>
{/if}

<style>
  .card { flex: none; position: relative; display: flex; flex-direction: column; gap: 6px; padding: 14px var(--p-pad) var(--p-pad); background: var(--panel); border-top: 1px solid var(--line); }
  .card.closed { padding: 3px var(--p-pad); }
  .handle { position: absolute; top: -1px; left: 50%; transform: translateX(-50%); width: 64px; height: 16px; padding: 0; border: 0; background: none; color: var(--muted); display: flex; align-items: center; justify-content: center; cursor: pointer; }
  button { font: inherit; }
  .line { display: flex; align-items: center; gap: 6px; }
  .icon { min-width: 40px; min-height: 34px; padding: 0; border: 1px solid var(--line); border-radius: var(--p-radius); background: var(--panel-2); color: var(--text); display: inline-flex; align-items: center; justify-content: center; cursor: pointer; }
  .mini { flex: 1; min-width: 0; font-size: 15px; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; transition: color 0.3s; }
  .pillrow { display: flex; align-items: center; gap: var(--p-gap); }
  .stn { display: inline-flex; align-items: center; gap: 2px; flex: none; color: var(--muted); }
  .st { width: 4.5em; min-height: 34px; padding: 0 6px; font-size: 16px; font-weight: 600; text-align: center; }
  .pill { flex: 1; min-width: 0; }
  .pl { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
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
  .reading label { display: flex; flex-direction: column; align-items: center; padding: 2px 2px 4px; border: 1px solid var(--line); border-radius: var(--p-radius); background: var(--panel-2); transition: background 0.3s; min-width: 0; }
  .reading.flash label, .mini.flash { background: color-mix(in srgb, var(--accent) 25%, var(--panel-2)); }
  .reading.typed label { border-color: var(--accent); }
  .reading label > span { font-size: 11px; color: var(--muted); text-transform: uppercase; letter-spacing: 0.04em; }
  .reading input, .reading :global(input) { width: 100%; min-height: 34px; padding: 0 2px; border: 0; background: transparent; font-size: 22px; font-weight: 700; text-align: center; color: var(--text); }
  .reading .tape :global(.field) { display: flex; align-items: baseline; justify-content: center; width: 100%; min-width: 0; }
  .reading .tape :global(.unit) { flex: none; font-size: 12px; color: var(--muted); text-transform: none; letter-spacing: 0; }
  .add { padding: 0 2px; }
  input { font: inherit; font-size: 16px; min-height: var(--p-row); padding: 0 8px; border: 1px solid var(--line); border-radius: var(--p-radius); background: var(--panel-2); color: var(--text); box-sizing: border-box; min-width: 0; flex: 1; }
  .lrud { display: grid; grid-template-columns: repeat(4, 1fr); gap: var(--p-gap); }
  /* the letter and the unit inside each box: one bordered field per wall */
  .lr { display: flex; min-width: 0; }
  .lr :global(.field) { flex: 1; min-width: 0; min-height: var(--p-row); gap: 2px; padding: 0 6px; border: 1px solid var(--line); border-radius: var(--p-radius); background: var(--panel-2); box-sizing: border-box; }
  .lr :global(.box) { padding: 0; border: 0; background: none; gap: 4px; }
  .lr :global(.box i) { font-weight: 700; font-size: var(--p-font-small); }
  .lr :global(input) { min-width: 0; width: 100%; padding: 0; border: 0; background: none; font-size: 16px; }
  .lr :global(.unit) { font-size: 11px; }
  .lrud.waiting :global(.field) { border-color: var(--warn); }
  .media { display: grid; grid-template-columns: repeat(3, 1fr); gap: var(--p-gap); margin: -2px 0; }
  .mb { display: flex; }
  .mb :global(.cam), .mb :global(.note) { display: flex; flex: 1; }
  .mb :global(button) { flex: 1; min-height: 32px; height: 32px; padding: 0; margin: 0; }
  .row { display: flex; align-items: center; gap: var(--p-gap); font-size: var(--p-font-small); }
  .row > span { flex: 1; min-width: 0; }
  .warn { color: var(--warn); }
  .msg { margin: 0; font-size: var(--p-font-small); color: var(--muted); }
  .dock { display: flex; gap: var(--p-gap); }
  .dock button { flex: 1; min-height: var(--p-hit); display: inline-flex; align-items: center; justify-content: center; gap: 4px; border: 1px solid var(--line); border-radius: var(--p-radius); background: var(--panel-2); color: var(--text); cursor: pointer; touch-action: manipulation; }
  .dock button:disabled { opacity: 0.45; }

  /* the iPad's strip: one row lying down, two held upright; controls edge to edge, words as large as they fit */
  .pad { --p-gap: 6px; --p-pad: 6px; --p-row: 40px; --p-radius: 0px; --p-font: 16px; --p-font-small: 16px; --p-hit: 44px; position: relative; display: flex; border-bottom: 1px solid var(--line); } /* the line under the buttons: where they end above the home bar */
  .up { position: absolute; left: 0; bottom: 100%; width: min(460px, 100%); padding: 6px; display: flex; flex-direction: column; gap: 6px; box-sizing: border-box; background: var(--panel); border: 1px solid var(--line); }
  .up .small { min-height: 44px; min-width: 44px; justify-content: center; }
  .nums, .acts { display: flex; height: var(--bar, 48px); min-width: 0; }
  .nums { flex: 1; }
  .nums > *, .acts > :global(*) { border: 0; border-right: 1px solid var(--line); border-radius: 0; margin: 0; }
  .big, .wall { flex: 1 1 0; min-width: 0; display: flex; align-items: center; justify-content: center; }
  .big { flex-grow: 1.35; transition: background 0.3s; }
  .big.flash { background: color-mix(in srgb, var(--accent) 25%, var(--panel)); }
  .big.typed { box-shadow: inset 0 0 0 2px var(--accent); }
  .big.past { color: var(--warn); background: color-mix(in srgb, var(--warn) 14%, var(--panel)); }
  .big.past b { flex: 1; text-align: center; font-size: 24px; font-variant-numeric: tabular-nums; }
  .big.past i { padding-right: 4px; }
  /* one step, and all the way: together as wide as Next, so the strip never shifts */
  .ahead { display: flex; flex: none; width: 132px; border: 0; }
  .ahead .next { flex: 1; min-width: 0; padding: 0; }
  .ahead .next + .next { border-left: 2px solid var(--panel); }
  .next.past { background: var(--warn); color: var(--panel); }
  .big i { font-style: normal; font-size: 18px; color: var(--muted); }
  .pad input, .pad .big :global(input) { flex: 1; width: 100%; min-width: 0; min-height: 46px; padding: 0; border: 0; background: none; text-align: center; font-size: 24px; font-weight: 700; font-variant-numeric: tabular-nums; color: var(--text); }
  .pad .nums :global(.field) { flex: 1; min-width: 0; height: 100%; gap: 1px; padding: 0 4px; box-sizing: border-box; }
  .pad .wall :global(.box) { padding: 0; border: 0; background: none; gap: 2px; }
  .pad .wall :global(.box i) { font-size: 18px; }
  .pad .wall :global(input) { min-height: 46px; padding: 0; border: 0; background: none; text-align: center; font-size: 20px; font-weight: 600; }
  .pad .nums :global(.unit) { font-size: 13px; }
  .wall.waiting { box-shadow: inset 0 0 0 2px var(--warn); }
  .acts { flex: none; }
  .acts > :global(.cam), .acts > :global(.note) { display: flex; flex: 0 0 62px; }
  .acts > :global(.cam > button), .acts > :global(.note > button), .act { width: 62px; height: 48px; min-height: 0; padding: 0; margin: 0; border: 0; border-radius: 0; background: none; color: var(--text); display: flex; flex-direction: column; align-items: center; justify-content: center; gap: 1px; font-size: 14px; line-height: 15px; }
  .icons .acts > :global(.cam), .icons .acts > :global(.note) { flex-basis: 44px; }
  .icons .acts > :global(.cam > button), .icons .acts > :global(.note > button), .icons .act { position: relative; width: 44px; height: 44px; }
  .icons .acts > :global(.cam > button > span), .icons .acts > :global(.note > button > span), .icons .act span { position: absolute; width: 1px; height: 1px; overflow: hidden; clip-path: inset(50%); }
  .icons input, .icons .big :global(input), .icons .wall :global(input) { min-height: 42px; }
  .icons .next { min-width: 88px; }
  .icons .ahead { width: 88px; }
  .icons .ahead .next { min-width: 0; }
  .aimed .acts > :global(:is(.cam, .note) > button) { color: var(--accent); }
  /* the phone: the reading over the buttons, finger sized */
  .pad.phone { --bar: 44px; flex-direction: column; }
  .phone .nums { flex: none; height: 38px; border-bottom: 1px solid var(--line); }
  .phone .acts > :global(:is(.cam, .note)), .phone .acts > .act { flex: 1 1 0; height: 44px; }
  .phone .acts > :global(:is(.cam, .note) > button), .phone .acts > .act { flex: 1; width: auto; height: 44px; }
  .pad.phone .nums input, .pad.phone .big :global(input), .pad.phone .wall :global(input) { min-height: 34px; }
  .phone .next, .phone .ahead { flex: 2.2 1 0; min-width: 0; }
  .to:not(:first-child) { margin-left: 0.3em; }
  .to { min-width: 0; overflow: hidden; text-overflow: ellipsis; }
  .act:disabled { opacity: 0.4; }
  .next { min-width: 132px; padding: 0 8px; border: 0; background: var(--accent); color: var(--on-accent, #fff); font-size: 20px; font-weight: 700; display: inline-flex; align-items: center; justify-content: center; white-space: nowrap; }
  .next:disabled { opacity: 0.45; }
  @media (orientation: portrait) {
    .pad { flex-direction: column; }
    .nums { flex: none; border-bottom: 1px solid var(--line); }
    .acts > :global(.cam), .acts > :global(.note), .acts > .act { flex: 1 1 0; }
    .acts > :global(.cam > button), .acts > :global(.note > button) { flex: 1; width: auto; }
    .next { flex: 2; }
    .ahead { flex: 2 2 16px; } /* 16px: what Next's own padding adds to its share */
    .ahead .next { flex: 1; }
    .icons .acts > :global(.cam), .icons .acts > :global(.note), .icons .acts > .act { flex: 1 1 44px; }
    .icons .next, .icons .ahead { flex: 2 2 88px; }
    .icons .ahead .next { flex: 1; }
  }
  /* with no walls it all fits one row held upright too, on every iPad */
  @media (orientation: portrait) {
    .pad.one { flex-direction: row; }
    .one .nums { flex: 1; border-bottom: 0; }
    .one .acts > :global(.cam), .one .acts > :global(.note), .one .acts > .act { flex: 0 0 62px; }
    .one.icons .acts > :global(.cam), .one.icons .acts > :global(.note), .one.icons .acts > .act { flex: 0 0 44px; }
    .one .next, .one .ahead { flex: none; }
    /* widths as well as bases: Safari adds up the row from what is in the buttons, not from their flex basis */
    .one .acts > :global(.cam), .one .acts > :global(.note), .one .acts > .act { width: 62px; }
    .one .acts > :global(.cam > button), .one .acts > :global(.note > button) { flex: none; width: 62px; }
    .one.icons .acts > :global(.cam), .one.icons .acts > :global(.note), .one.icons .acts > .act { width: 44px; }
    .one.icons .acts > :global(.cam > button), .one.icons .acts > :global(.note > button) { width: 44px; }
  }
  /* no button text on the 11 and 13 inch held upright: one row. The walls leave their unit to the tape. */
  @media (orientation: portrait) and (min-width: 800px) {
    .pad.icons { flex-direction: row; }
    .icons .nums { flex: 1; border-bottom: 0; }
    .icons .big { flex-grow: 1.05; }
    .icons .big:first-child { flex-grow: 1.5; } /* 123.45 and its unit */
    .icons .nums :global(.field) { padding: 0 2px; }
    .icons .big :global(input), .icons .big input, .icons .big.past b { font-size: 22px; }
    .icons .wall :global(.unit) { display: none; }
    .icons .acts > :global(.cam), .icons .acts > :global(.note), .icons .acts > .act { flex: 0 0 44px; }
    .icons .next, .icons .ahead { flex: none; max-width: 132px; }
  }
</style>
