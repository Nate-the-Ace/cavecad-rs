<script lang="ts">
  // The one sheet between the phone's Cave Shelf and the cave (spec 2026-12-31-phone-simple-design): the trip, where a new
  // one starts, who holds this phone, what they draw, and which device has the X1. The iPad keeps Get ready's steps.
  import { untrack } from 'svelte';
  import { TriangleAlert } from '@lucide/svelte';
  import { engine } from '../lib/engine';
  import { cave, changed } from '../lib/cave.svelte';
  import { whoIsHere } from '../lib/identity';
  import { available, peer, startPeer } from '../lib/peer-link.svelte';
  import * as live from '../lib/survey.svelte';
  import { survey } from '../lib/survey.svelte';
  import { isLinked } from '../lib/phone-survey';
  import { dangers } from '../lib/danger.svelte';
  import { caveMode, closeReady, crew, setKept, startCaveMode, wasReady } from '../lib/cave-mode.svelte';
  import { DRAW_NAME, DRAWS, joinDraws, nextName, prefixOf, startChoices, toggleDraw, type Draw } from '../lib/cave-mode';

  const trips = $derived((void cave.version, void cave.opened, [...engine.notebookTrips()].reverse()));
  const rows = $derived((void cave.version, void cave.opened, engine.stationRows(false)));
  const starts = $derived(startChoices(rows));
  const cavers = $derived((void cave.version, engine.caverList().map((c) => c.name)));
  const marks = $derived((void cave.version, dangers()));
  const joining = peer.mode === 'client';

  /** The trip gone on with; '' a new one, made on Go in. */
  let trip = $state(untrack(() => (joining || wasReady() ? caveMode.trip : '')));
  $effect(() => {
    const t = caveMode.trip;
    if (peer.mode === 'client' && trips.some((x) => x.id === t)) untrack(() => (trip = t)); // the X1's device's trip came over
  });
  let start = $state('');
  $effect(() => {
    const all = [...starts.leads, ...starts.others];
    untrack(() => {
      if (!all.some((r) => r.id === start)) start = all[0]?.id ?? '';
    });
  });
  let me = $state(untrack(() => crew(caveMode.trip).find((m) => m.caver === caveMode.holder)?.name ?? whoIsHere() ?? ''));
  let draws = $state<Draw[]>(untrack(() => crew(caveMode.trip).find((m) => m.caver === caveMode.holder)?.draws ?? ['plan']));
  let problem = $state('');
  const linked = $derived(isLinked(survey.status));

  /** The trip gone on with, or the new one with its start. */
  function theTrip(): string {
    if (trip) return trip;
    const made = engine.notebookNewTrip(`Trip ${trips.length + 1}`);
    if (made.startsWith('error')) return '';
    engine.notebookSetTripField(made, 'date', new Date().toISOString().slice(0, 10));
    if (start) engine.tripSetStart(made, start);
    return made;
  }
  function goIn() {
    const id = theTrip();
    if (!id) return void (problem = 'The trip could not be made.');
    const name = me.trim();
    let holder = '';
    if (name) {
      const is = () => crew(id).find((m) => m.name.trim().toLowerCase() === name.toLowerCase());
      if (!is()) engine.tripAddMember(id, name);
      holder = is()?.caver ?? '';
      if (holder) engine.tripSetDraws(id, holder, joinDraws(draws));
    }
    setKept({ trip: id, holder, first: '' });
    if (draws.length) caveMode.view = draws[0];
    startCaveMode(engine.caveId());
    if (caveMode.primary) {
      live.syncToTrip();
      // a new trip goes from its start to the next free name; in a cave with no station it begins at A1
      if (!trip) {
        const labels = rows.map((r) => r.station);
        const from = rows.find((r) => r.id === start)?.station ?? 'A1';
        live.setNames(from, nextName(prefixOf(from), [...labels, from]));
      }
    }
    changed();
    if (available() && peer.mode !== (caveMode.primary ? 'hub' : 'client')) void startPeer(caveMode.primary ? 'hub' : 'client');
  }
</script>

<button class="veil" aria-label="Close" onclick={closeReady}></button>
<div class="sheet" role="dialog" aria-modal="true" aria-label="Go in">
  <h2>{cave.name}</h2>
  {#if marks.length}<div class="ln danger"><TriangleAlert size={20} /><b>{marks.length === 1 ? '1 Danger marked' : `${marks.length} Dangers marked`}</b></div>{/if}
  <label class="ln"><span>Trip</span>
    <select bind:value={trip} disabled={joining}>
      {#if !joining}<option value="">New trip</option>{/if}
      {#each trips as t (t.id)}<option value={t.id}>{t.name || 'Untitled trip'}{t.date ? ` · ${t.date}` : ''}</option>{/each}
    </select>
  </label>
  {#if !trip && rows.length}
    <label class="ln"><span>Start at</span>
      <select bind:value={start}>
        {#if starts.leads.length}<optgroup label="Leads">{#each starts.leads as r (r.id)}<option value={r.id}>{r.station}</option>{/each}</optgroup>{/if}
        <optgroup label="Stations">{#each starts.others as r (r.id)}<option value={r.id}>{r.station}</option>{/each}</optgroup>
      </select>
    </label>
  {/if}
  <label class="ln"><span>I am</span><input bind:value={me} placeholder="Name" list="goin-cavers" autocapitalize="words" autocomplete="off" /><datalist id="goin-cavers">{#each cavers as c (c)}<option value={c}></option>{/each}</datalist></label>
  <div class="ln"><span>I draw</span><div class="seg">{#each DRAWS as d (d)}<button class:on={draws.includes(d)} aria-pressed={draws.includes(d)} onclick={() => (draws = toggleDraw(draws, d))}>{DRAW_NAME[d]}</button>{/each}</div></div>
  {#if !joining}
    <div class="ln"><span>X1</span><div class="seg" role="radiogroup" aria-label="X1"><button role="radio" aria-checked={caveMode.primary} class:on={caveMode.primary} onclick={() => setKept({ primary: true })}>This phone</button><button role="radio" aria-checked={!caveMode.primary} class:on={!caveMode.primary} onclick={() => setKept({ primary: false })}>Another</button></div></div>
    {#if caveMode.primary}<div class="ln"><span></span>{#if linked}<b class="ok">Connected</b>{:else}<button class="con" onclick={() => void live.connect('auto')} disabled={survey.status === 'connecting'}>{survey.status === 'connecting' ? 'Connecting' : 'Connect'}</button>{/if}</div>{/if}
  {/if}
  {#if problem}<p role="alert">{problem}</p>{/if}
  <button class="go" onclick={goIn}>Go in</button>
</div>

<style>
  button, select, input { font: inherit; color: var(--text); border-radius: 0; touch-action: manipulation; }
  .veil { position: fixed; inset: 0; z-index: 60; border: 0; background: rgba(0, 0, 0, 0.6); }
  .sheet { position: fixed; left: 0; right: 0; bottom: 0; z-index: 61; max-height: 92%; overflow-y: auto; background: var(--panel); border-top: 2px solid var(--accent); padding-bottom: env(safe-area-inset-bottom); }
  h2 { margin: 0; padding: 14px 16px; font-size: 22px; }
  .ln { display: flex; align-items: center; gap: 12px; min-height: 58px; padding: 0 16px; border-top: 1px solid var(--line); font-size: 18px; }
  .ln > span { flex: none; min-width: 64px; color: var(--muted); }
  .ln select, .ln input { flex: 1; width: 0; min-width: 0; height: 44px; padding: 0 10px; border: 1px solid var(--line); background: var(--panel-2); font-weight: 600; }
  .seg { margin-left: auto; display: flex; border: 1px solid var(--line); }
  .seg button { min-height: 44px; padding: 0 13px; border: 0; background: none; color: var(--muted); }
  .seg button + button { border-left: 1px solid var(--line); }
  .seg .on { background: var(--accent); color: var(--on-accent, #fff); font-weight: 600; }
  .ok { margin-left: auto; color: var(--ok, #3fce7f); }
  .con { margin-left: auto; min-height: 44px; padding: 0 18px; border: 1px solid var(--accent); background: none; font-weight: 600; }
  .danger { color: var(--danger); }
  p { margin: 0; padding: 10px 16px; color: var(--warn); }
  .go { width: 100%; height: 64px; border: 0; background: var(--accent); color: var(--on-accent, #fff); font-size: 21px; font-weight: 700; }
</style>
