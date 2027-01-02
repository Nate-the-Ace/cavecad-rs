<script lang="ts">
  // Get ready: the door into phone cave mode (spec docs/superpowers/specs/2026-12-23-phone-cave-mode-design.md, Pre-trip;
  // mockup docs/prototypes/phone-roles-pretrip-mockup.html). The X1 phone steps through Cave, Trip, Team, Phones, Check;
  // a joining phone through Cave, Phones, Check. What each caver draws is written to the trip (cave-team MemberDraws),
  // so the Sync on the Phones step carries it to the other phones. Checks only warn: Start survey is never stopped.
  // No helper text (interface rules): labels, status and warnings only.
  import { untrack } from 'svelte';
  import { ArrowLeft, ArrowRight, Bluetooth, Check, Plus, Radio, RefreshCw, Search, Smartphone, TriangleAlert, X } from '@lucide/svelte';
  import CaveShelf from './CaveShelf.svelte';
  import CaveFacts from './CaveFacts.svelte';
  import { engine } from '../lib/engine';
  import { cave, changed } from '../lib/cave.svelte';
  import { whoIsHere } from '../lib/identity';
  import { peer, startPeer, stopPeer, syncPeers, available as peerAvailable } from '../lib/peer-link.svelte';
  import * as live from '../lib/survey.svelte';
  import { survey } from '../lib/survey.svelte';
  import { linkLabel, X1_WORDS, x1Tap, x1Word } from '../lib/phone-survey';
  import SteadyWords from './SteadyWords.svelte';
  import { dangers } from '../lib/danger.svelte';
  import { phone } from '../lib/phone.svelte';
  import { padCave, switchCave } from '../lib/pad-cave.svelte';
  import { shelf } from '../lib/shelf.svelte';
  import { caveMode, closeReady, crew, READY_STEPS, setKept, startCaveMode, type ReadyStep } from '../lib/cave-mode.svelte';
  import { prefixOf, checks, doubled, DRAW_NAME, DRAW_VIEW, DRAWS, firstNameProblem, guessHolder, joinDraws, nextName, startChoices, toggleDraw, type Draw } from '../lib/cave-mode';

  // an iPad goes into its own in-cave screen (PadCave)
  const pad = $derived(!phone.on);
  const here = $derived(pad ? 'This iPad' : 'This phone');
  const step = $derived<ReadyStep>(caveMode.ready ?? 'cave');
  const steps = $derived(caveMode.primary ? READY_STEPS : READY_STEPS.filter((s) => s.id === 'cave' || s.id === 'phones' || s.id === 'check'));
  const at = $derived(steps.findIndex((s) => s.id === step));
  const go = (s: ReadyStep) => {
    if (s !== 'cave' && s !== 'trip' && !make()) return;
    caveMode.ready = s;
  };

  // ---- what the engine says, read again whenever the cave changes ----
  let trips = $state<{ id: string; name: string; date: string; shots: number }[]>([]);
  let page = $state<{ name: string; date: string; prefix: string; start: string | null; start_label: string } | null>(null);
  let labels = $state<string[]>([]);
  let rows = $state<{ id: string; station: string; kinds: string[]; status: string }[]>([]);
  let cavers = $state<string[]>([]);
  $effect(() => {
    void cave.version;
    void cave.opened;
    const trip = caveMode.trip;
    untrack(() => {
      if (!cave.hasCave) return void ((trips = []), (page = null), (labels = []), (rows = []));
      trips = engine.notebookTrips();
      if (!trips.some((t) => t.id === trip)) setKept({ trip: trips.at(-1)?.id ?? '' });
      page = caveMode.trip ? engine.notebookPage(caveMode.trip) : null;
      rows = engine.stationRows(false);
      labels = rows.map((r) => r.station);
      cavers = engine.caverList().map((c) => c.name);
    });
  });
  const team = $derived.by(() => {
    void cave.version;
    return crew(caveMode.trip);
  });
  const twice = $derived(doubled(team));
  const leads = $derived(startChoices(rows));

  // ---- Cave ----
  let picking = $state(false);
  $effect(() => {
    void cave.opened;
    untrack(() => (picking = false));
  });
  /** The X1 button: picks this device, then connects (one button, so the row stays still). */
  function tapX1() {
    const does = x1Tap(caveMode.primary, survey.status);
    if (does === 'pick') setKept({ primary: true });
    else if (does === 'connect') void live.connect('auto');
  }

  // ---- Trip ----
  /** A new trip not made yet (the iPad's Start Trip): made on going on from here, so closing leaves nothing behind. */
  let draft = $state(caveMode.fresh && cave.hasCave ? blank() : null);
  function blank() {
    const d = new Date();
    return { name: `Trip ${engine.notebookTrips().length + 1}`, date: `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, '0')}-${String(d.getDate()).padStart(2, '0')}`, start: caveMode.from ? (engine.stationRows(false).find((r) => r.station === caveMode.from)?.id ?? '') : '', prefix: '' };
  }
  const shown = $derived(draft ? { ...draft, start_label: rows.find((r) => r.id === draft!.start)?.station ?? '' } : page);
  /** Makes the new trip as it was filled in. */
  function make(): boolean {
    if (!draft) return true;
    const d = $state.snapshot(draft);
    const made = engine.notebookNewTrip(d.name.trim() || 'Untitled trip');
    if (made.startsWith('error')) return false;
    engine.notebookSetTripField(made, 'date', d.date);
    if (d.start) engine.tripSetStart(made, d.start);
    if (d.prefix) engine.tripSetPrefix(made, d.prefix);
    setKept({ trip: made });
    caveMode.fresh = false;
    draft = null;
    changed();
    return true;
  }
  function choose(id: string) {
    draft = null;
    setKept({ trip: id, first: '' });
  }
  function newTrip() {
    if (pad) {
      draft ??= blank();
      return setKept({ first: '' });
    }
    const made = engine.notebookNewTrip(`Trip ${trips.length + 1}`);
    if (made.startsWith('error')) return;
    engine.notebookSetTripField(made, 'date', new Date().toISOString().slice(0, 10));
    setKept({ trip: made, first: '' });
    changed();
  }
  const field = (f: 'name' | 'date', v: string) => {
    if (draft) return void (draft[f] = v);
    if (!caveMode.trip || (page && page[f] === v)) return;
    engine.notebookSetTripField(caveMode.trip, f, v);
    changed();
  };
  function setStart(id: string) {
    if (draft) return void (draft.start = id);
    engine.tripSetStart(caveMode.trip, id);
    changed();
  }
  function setPrefix(p: string) {
    if (draft) {
      draft.prefix = p.trim();
      return setKept({ first: '' });
    }
    engine.tripSetPrefix(caveMode.trip, p.trim());
    setKept({ first: '' });
    changed();
  }
  // with no prefix, new names follow the start station's letters, or the trip's last station's (D10 gives D11)
  const lastOfTrip = $derived.by(() => {
    void cave.version;
    if (draft) return '';
    const rows = caveMode.trip ? (engine.notebookPage(caveMode.trip)?.rows ?? []) : [];
    return rows.filter((r) => r.kind === 'station').at(-1)?.label ?? '';
  });
  const suggested = $derived(nextName(shown?.prefix || (prefixOf(shown?.start_label || lastOfTrip) || (shown?.start || lastOfTrip ? '' : 'A')), labels));
  const first = $derived(caveMode.first || suggested);
  const firstProblem = $derived(caveMode.first ? firstNameProblem(caveMode.first, labels) : '');

  // ---- Team ----
  let adding = $state('');
  function addMember() {
    const n = adding.trim();
    if (!n || !caveMode.trip) return;
    if (!engine.tripAddMember(caveMode.trip, n).startsWith('error')) adding = '';
    changed();
  }
  function flip(caver: string, draws: Draw[], d: Draw) {
    engine.tripSetDraws(caveMode.trip, caver, joinDraws(toggleDraw(draws, d)));
    changed();
  }
  function remove(caver: string) {
    engine.tripRemoveMember(caveMode.trip, caver);
    if (caveMode.holder === caver) setKept({ holder: '' });
    changed();
  }

  // ---- Phones ----
  // who holds this phone: guessed from who is signed in, until chosen
  $effect(() => {
    const t = team;
    untrack(() => {
      if (!caveMode.holder || !t.some((m) => m.caver === caveMode.holder)) {
        const g = guessHolder(t, whoIsHere());
        if (g !== caveMode.holder) setKept({ holder: g });
      }
    });
  });
  const mine = $derived(team.find((m) => m.caver === caveMode.holder));
  const x1 = $derived<'connected' | 'connecting' | 'off'>(survey.status === 'connected' ? 'connected' : survey.status === 'connecting' || survey.status === 'lost' ? 'connecting' : 'off');
  const radio = peerAvailable();

  // ---- Check ----
  // every Danger already in the cave, listed before going in
  const marks = $derived.by(() => {
    void cave.version;
    return step === 'check' ? dangers() : [];
  });
  const warnings = $derived(
    checks({
      x1: caveMode.primary ? x1 : 'connected',
      team,
      holder: caveMode.holder,
      phones: peer.links.map((l) => ({ name: l.name, upToDate: l.same })),
      firstProblem: caveMode.primary ? firstProblem : '',
    }).filter((w) => caveMode.primary || w.key === 'holder' || w.key === 'team'),
  );

  function start() {
    setKept({ first: caveMode.primary && !firstProblem ? first : '' });
    startCaveMode(engine.caveId(), pad);
    if (pad) shelf.open = false;
    if (pad) void switchCave(true).then(() => (padCave.view = DRAW_VIEW[caveMode.view]));
    if (caveMode.primary) {
      live.syncToTrip();
      // the names Check showed: from the start station, or the trip's last, to the first new one; a trip with neither
      // begins at the first new one
      const f = caveMode.first;
      if (f && (page?.start || lastOfTrip)) {
        if (survey.state.to !== f) live.setNames(survey.state.from, f);
      } else if (f && survey.state.from !== f) {
        live.setNames(f, nextName(prefixOf(f), [...labels, f]));
      }
    }
  }

  const draws = (d: readonly Draw[]) => (d.length ? d.map((x) => DRAW_NAME[x]).join(' · ') : 'Photos and notes');
</script>

<div class="ready" role="dialog" aria-label="Get ready">
  <header>
    <button class="icon" aria-label="Close" onclick={closeReady}><X size={20} /></button>
    <b>Get ready</b>
    <span class="who">{caveMode.primary ? (pad ? 'Has the X1' : 'X1 phone') : 'Joining'}</span>
  </header>
  <nav class="steps" aria-label="Steps">
    {#each steps as s, i (s.id)}
      <button class:on={s.id === step} class:done={i < at} onclick={() => go(s.id)}>{#if i < at}<Check size={14} />{/if}{s.title}</button>
    {/each}
  </nav>

  <main>
    {#if step === 'cave'}
      <div class="seg" role="group" aria-label={here}>
        <button class:on={caveMode.primary} aria-label={caveMode.primary ? `Has the X1: ${x1Word(survey.status)}` : 'Has the X1'} onclick={tapX1}><Bluetooth size={18} /> <SteadyWords words={['Has the X1', ...X1_WORDS]} show={caveMode.primary ? x1Word(survey.status) : 'Has the X1'} /></button>
        <button class:on={!caveMode.primary} onclick={() => setKept({ primary: false })}><Smartphone size={18} /> Joins</button>
      </div>
      {#if cave.hasCave && !picking}
        <CaveFacts />
        <button class="other" onclick={() => (picking = true)}>Different Cave</button>
      {:else}
        <div class="shelf"><CaveShelf embedded /></div>
      {/if}
    {:else if step === 'trip'}
      <div class="list" role="radiogroup" aria-label="Trip">
        {#if pad}<button class="opt add" class:on={!!draft} role="radio" aria-checked={!!draft} onclick={newTrip}><Plus size={18} /> New trip</button>{/if}
        {#each [...trips].reverse() as t (t.id)}
          <button class="opt" role="radio" aria-checked={!draft && t.id === caveMode.trip} class:on={!draft && t.id === caveMode.trip} onclick={() => choose(t.id)}>
            <b>{t.name || 'Untitled trip'}</b><span>{t.date || 'no date'} · {t.shots} shots</span>
          </button>
        {/each}
        {#if !pad}<button class="opt add" onclick={newTrip}><Plus size={18} /> New trip</button>{/if}
      </div>
      {#if shown}
        <label class="row"><span class="lab">Name</span><input value={shown.name} onchange={(e) => field('name', e.currentTarget.value)} /></label>
        <label class="row"><span class="lab">Date</span><input type="date" value={shown.date} onchange={(e) => field('date', e.currentTarget.value)} /></label>
        <label class="row"><span class="lab">Start at</span>
          <select value={shown.start ?? ''} onchange={(e) => setStart(e.currentTarget.value)}>
            <option value="">—</option>
            {#if leads.leads.length}<optgroup label="Leads">{#each leads.leads as r (r.id)}<option value={r.id}>{r.station}</option>{/each}</optgroup>{/if}
            <optgroup label="Stations">{#each leads.others as r (r.id)}<option value={r.id}>{r.station}</option>{/each}</optgroup>
          </select>
        </label>
        <label class="row"><span class="lab">Prefix</span><input value={shown.prefix} maxlength="8" autocapitalize="characters" onchange={(e) => setPrefix(e.currentTarget.value)} /></label>
        <label class="row"><span class="lab">First new</span><input value={caveMode.first} placeholder={suggested} maxlength="40" oninput={(e) => setKept({ first: e.currentTarget.value.trim() })} /></label>
        {#if firstProblem}<p class="warn"><TriangleAlert size={16} /> {firstProblem}</p>{/if}
      {/if}
    {:else if step === 'team'}
      <div class="list">
        {#each team as m (m.caver)}
          <div class="member">
            <b>{m.name}</b>
            <div class="chips">
              {#each DRAWS as d (d)}
                <button class="chip" class:on={m.draws.includes(d)} class:twice={m.draws.includes(d) && twice.has(d)} aria-pressed={m.draws.includes(d)} onclick={() => flip(m.caver, m.draws, d)}>{DRAW_NAME[d]}</button>
              {/each}
            </div>
            <button class="icon" aria-label="Take {m.name} off the trip" onclick={() => remove(m.caver)}><X size={18} /></button>
          </div>
        {/each}
      </div>
      <form class="row" onsubmit={(e) => (e.preventDefault(), addMember())}>
        <input bind:value={adding} placeholder="Name" list="ready-cavers" aria-label="Add a caver" autocapitalize="words" />
        <datalist id="ready-cavers">{#each cavers as c (c)}<option value={c}></option>{/each}</datalist>
        <button type="submit" disabled={!adding.trim()}><Plus size={18} /> Add</button>
      </form>
    {:else if step === 'phones'}
      <div class="card">
        <span class="lab">{here}</span>
        <label class="row"><span class="lab">Held by</span>
          <select value={caveMode.holder} onchange={(e) => setKept({ holder: e.currentTarget.value })}>
            <option value="">—</option>
            {#each team as m (m.caver)}<option value={m.caver}>{m.name}</option>{/each}
          </select>
        </label>
        <span class="sub">{draws(mine?.draws ?? [])}</span>
      </div>
      {#if caveMode.primary}
        <div class="card">
          <span class="lab">X1</span>
          <span class="status" class:ok={x1 === 'connected'}>{linkLabel(survey.status, survey.device)}</span>
          <div class="row">
            <button onclick={() => live.connect('auto')} disabled={x1 !== 'off'}><Bluetooth size={18} /> Connect</button>
            {#if import.meta.env.DEV}<button onclick={() => live.connect('simulator')} disabled={x1 !== 'off'}>Simulator</button>{/if}
          </div>
        </div>
      {/if}
      <div class="card">
        <span class="lab">Phones</span>
        {#if !radio}
          <span class="sub">Phone app only</span>
        {:else if caveMode.primary}
          <div class="row">
            <button class:on={peer.mode === 'hub'} onclick={() => (peer.mode === 'hub' ? stopPeer() : startPeer('hub'))}><Radio size={18} /> {peer.mode === 'hub' ? 'Open' : 'Add phones'}</button>
            <button onclick={syncPeers} disabled={!peer.links.length || peer.syncing}><RefreshCw size={18} /> {peer.syncing ? 'Syncing' : 'Sync'}</button>
          </div>
          {#each peer.links as l (l.id)}
            <div class="entry"><b>{l.name}</b><span class:ok={l.same}>{#if l.same}<Check size={14} /> up to date{:else}behind{/if}</span></div>
          {/each}
          {#if peer.mode === 'hub' && !peer.links.length}<span class="sub">Waiting for phones</span>{/if}
        {:else}
          <div class="row">
            <button class:on={peer.mode === 'client'} onclick={() => (peer.mode === 'client' ? stopPeer() : startPeer('client'))}><Search size={18} /> {peer.mode === 'client' ? (peer.links.length ? 'Linked' : 'Looking') : 'Join'}</button>
          </div>
          {#if peer.links.length}<span class="sub" class:ok={peer.allSame}>{peer.allSame ? 'Up to date' : 'Copying the cave'}</span>{/if}
        {/if}
        {#if peer.error}<p class="warn"><TriangleAlert size={16} /> {peer.error}</p>{/if}
      </div>
    {:else}
      {#if warnings.length}
        <ul class="warnings">
          {#each warnings as w (w.key)}<li><TriangleAlert size={16} /> {w.text}</li>{/each}
        </ul>
      {:else}
        <p class="allok"><Check size={18} /> Ready</p>
      {/if}
      {#if marks.length}
        <ul class="dangers">
          {#each marks as d (d.id)}<li><TriangleAlert size={16} /> <b>Danger{d.near ? ` near ${d.near}` : ''}{d.hazard ? `: ${d.hazard}` : ''}</b>{d.note ? ` · ${d.note}` : ''}</li>{/each}
        </ul>
      {/if}
      <div class="card">
        <span class="lab">{here}</span>
        <b>{mine?.name ?? '—'}</b>
        <span class="sub">{draws(mine?.draws ?? [])}</span>
        {#if caveMode.primary && page}<span class="sub">{page.start_label || lastOfTrip || '—'} → {firstProblem ? '—' : first}</span>{/if}
      </div>
    {/if}
  </main>

  <footer>
    <button onclick={() => (at > 0 ? go(steps[at - 1].id) : closeReady())}><ArrowLeft size={18} /> {at > 0 ? 'Back' : 'Close'}</button>
    {#if step === 'check'}
      <button class="go" onclick={start} disabled={!cave.hasCave || !caveMode.trip}>Start survey</button>
    {:else}
      <button class="go" onclick={() => go(steps[at + 1].id)} disabled={!cave.hasCave || (step === 'trip' && !caveMode.trip && !draft)}>Next <ArrowRight size={18} /></button>
    {/if}
  </footer>
</div>

<style>
  .ready {
    position: absolute; inset: 0; z-index: 40; display: flex; flex-direction: column; background: var(--bg, var(--panel)); color: var(--text);
    padding: env(safe-area-inset-top) env(safe-area-inset-right) env(safe-area-inset-bottom) env(safe-area-inset-left); box-sizing: border-box;
  }
  header { display: flex; align-items: center; gap: var(--p-gap); min-height: var(--p-hit); padding: 0 var(--p-gap); border-bottom: 1px solid var(--line); background: var(--panel); flex: none; }
  header b { flex: 1; }
  .who { font-size: var(--p-font-small); color: var(--muted); padding-right: 6px; }
  .steps { display: flex; gap: 2px; padding: var(--p-gap); flex: none; overflow-x: auto; }
  .steps button { flex: 1 0 auto; min-height: 34px; padding: 0 8px; border: 1px solid var(--line); border-radius: var(--p-radius); background: var(--panel-2); color: var(--muted); font: inherit; font-size: var(--p-font-small); display: inline-flex; align-items: center; justify-content: center; gap: 3px; cursor: pointer; touch-action: manipulation; }
  .steps button.done { color: var(--text); }
  .steps button.on { border-color: var(--accent); color: var(--accent); font-weight: 600; }
  main { flex: 1; min-height: 0; overflow-y: auto; touch-action: pan-y; display: flex; flex-direction: column; gap: var(--p-gap); padding: var(--p-pad); }
  footer { display: flex; gap: var(--p-gap); padding: var(--p-pad); border-top: 1px solid var(--line); background: var(--panel); flex: none; }
  footer > button { flex: 1; }
  button { font: inherit; min-height: var(--p-row); padding: 0 10px; border: 1px solid var(--line); border-radius: var(--p-radius); background: var(--panel-2); color: var(--text); display: inline-flex; align-items: center; justify-content: center; gap: 5px; cursor: pointer; touch-action: manipulation; box-sizing: border-box; }
  button:disabled { opacity: 0.45; cursor: default; }
  button.on { border-color: var(--accent); color: var(--accent); }
  .go { background: var(--accent); border-color: var(--accent); color: var(--on-accent, #fff); font-weight: 600; }
  .icon { min-width: var(--p-hit); min-height: var(--p-hit); padding: 0; border: 0; background: none; }
  input, select { font: inherit; font-size: 16px; min-height: var(--p-row); padding: 0 8px; border: 1px solid var(--line); border-radius: var(--p-radius); background: var(--panel-2); color: var(--text); box-sizing: border-box; min-width: 0; flex: 1; }
  .seg { display: flex; gap: var(--p-gap); }
  .seg button { flex: 1; min-height: var(--p-hit); }
  .card { display: flex; flex-direction: column; gap: 6px; padding: 10px; border: 1px solid var(--line); border-radius: var(--p-radius); background: var(--panel); }
  .other { flex: none; position: sticky; bottom: 0; margin-top: auto; min-height: var(--p-hit); background: #d92d20; border-color: #d92d20; color: #fff; font-weight: 600; } /* the theme's red is too pale under white words */
  .lab { font-size: var(--p-font-small); color: var(--muted); min-width: 72px; }
  .sub { font-size: var(--p-font-small); color: var(--muted); }
  .ok { color: var(--accent); }
  .status { font-weight: 600; }
  .shelf { flex: 1; min-height: 320px; display: flex; }
  .row { display: flex; align-items: center; gap: var(--p-gap); }
  .row > button { flex: 1; }
  .list { display: flex; flex-direction: column; gap: var(--p-gap); }
  .opt { flex-direction: column; align-items: flex-start; gap: 0; padding: 6px 10px; min-height: 48px; text-align: left; }
  .opt span { font-size: var(--p-font-small); color: var(--muted); }
  .opt.add { flex-direction: row; align-items: center; justify-content: center; gap: 5px; }
  .member { display: flex; align-items: center; gap: var(--p-gap); padding: 4px 0 4px 6px; border-bottom: 1px solid var(--line); }
  .member b { flex: 1; min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .chips { display: flex; gap: 3px; flex: none; }
  .chip { min-height: 34px; padding: 0 8px; font-size: var(--p-font-small); border-radius: var(--p-radius); }
  .chip.on { background: var(--accent-bg, var(--panel-2)); }
  .chip.twice { border-color: var(--warn); color: var(--warn); }
  .entry { display: flex; justify-content: space-between; font-size: var(--p-font-small); padding: 4px 2px; border-bottom: 1px solid var(--line); }
  .entry span { display: inline-flex; align-items: center; gap: 3px; color: var(--muted); }
  .warn { margin: 0; color: var(--warn); font-size: var(--p-font-small); display: flex; align-items: center; gap: 4px; }
  .warnings { list-style: none; margin: 0; padding: 0; display: flex; flex-direction: column; gap: 4px; }
  .warnings li { display: flex; align-items: center; gap: 6px; padding: 8px 10px; border: 1px solid var(--warn); border-radius: var(--p-radius); color: var(--warn); }
  .dangers { list-style: none; margin: 0; padding: 0; display: flex; flex-direction: column; gap: 4px; }
  .dangers li { display: flex; align-items: center; gap: 6px; padding: 8px 10px; border: 1px solid var(--danger, #e5484d); border-radius: var(--p-radius); color: var(--danger, #e5484d); }
  .allok { margin: 0; display: flex; align-items: center; gap: 6px; padding: 10px; color: var(--accent); font-weight: 600; }
</style>
