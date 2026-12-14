<script lang="ts">
  // The trip sheet: a trip's name, date, team, starting station and station prefix, on the phone (Survey > More > Trip:
  // New trip, Edit trip) and the desktop (the cave shelf's New trip, the Notebook's new-trip and Trip settings buttons).
  // Every change is one undo step in the Notebook's history, written through the trip's registry settings (lib/trip-props.ts).
  // Picking a trip (the Notebook's Trip settings, the phone's Edit trip) shows the same settings in the ribbon or the strip;
  // this sheet stays for a new trip. With a prefix (B) the next-station suggestion starts at B1
  // and counts from there, so teams surveying offline from one tie-in never hand out the same names; the next free letter
  // is offered, and another trip that already uses the prefix is named in a warning (a warning only: a team may be
  // carrying on another's line on purpose). The free letter only knows the trips this device has seen, so two phones
  // offline offer the same one: the sheet always says to agree letters before the teams split up. A new trip's team
  // starts empty: nothing is pre-filled. A trip planned here on the desktop ("Team B, from A7, prefix B") reaches a
  // phone with the cave when it is synced.
  import { untrack } from 'svelte';
  import TeamField from './TeamField.svelte';
  import { cave, changed } from '../lib/cave.svelte';
  import { engine } from '../lib/engine';
  import { suggestNext } from '../lib/notebook';
  import { phone } from '../lib/phone.svelte';
  import { loadSubjects, writeById } from '../lib/property-defs';
  import { closeTripSheet, tripSheet } from '../lib/trip-sheet.svelte';

  const page = $derived.by(() => {
    void cave.version;
    try {
      return tripSheet.trip ? engine.notebookPage(tripSheet.trip) : null;
    } catch {
      return null;
    }
  });
  const stations = $derived.by(() => {
    void cave.version;
    try {
      return engine.stationRows(cave.adjusted).map((r) => ({ id: r.id, label: r.station }));
    } catch {
      return [];
    }
  });
  let prefix = $state('');
  let teamField = $state<{ flush: () => boolean } | null>(null);
  /** Closes the sheet, adding a team member typed and not yet added first (kept open if that failed: it says why). */
  function finish() {
    if (teamField && !teamField.flush()) return;
    closeTripSheet();
  }
  let message = $state('');
  $effect(() => {
    void tripSheet.trip;
    untrack(() => {
      prefix = page?.prefix ?? '';
      message = '';
    });
  });
  const clashes = $derived.by(() => {
    void cave.version;
    try {
      return tripSheet.trip && prefix.trim() ? engine.tripPrefixClashes(tripSheet.trip, prefix) : [];
    } catch {
      return [];
    }
  });
  /** The letter to offer: no other trip uses it as a prefix and no station name starts with it. */
  const freeLetter = $derived.by(() => {
    void cave.version;
    try {
      return tripSheet.trip ? engine.tripNextPrefix(tripSheet.trip) : '';
    } catch {
      return '';
    }
  });
  /** Whether the prefix typed can be kept (crates/cave-team `check_prefix`): letters, digits, - and _, at most 8, not
   * ending in a digit. Stored in capitals. */
  const prefixOk = $derived(/^[A-Za-z0-9_-]{0,7}[A-Za-z_-]$/.test(prefix.trim()));
  /** The first station the prefix gives from the trip's start (the rule of lib/notebook.ts `suggestNext`); none while
   * the prefix cannot be kept. */
  const nextStation = $derived(prefix.trim() && prefixOk ? suggestNext(page?.start_label || 'A1', new Set(stations.map((s) => s.label)), prefix.trim().toUpperCase()) : '');

  function run(r: string): boolean {
    const bad = r.startsWith('error');
    message = bad ? r.replace(/^error: /, '') : '';
    if (!bad) changed();
    return !bad;
  }
  /** Each field writes through the trip's registry setting (one code path with the ribbon); a prefix or start change
   * on the open trip makes the Survey take it up at once (lib/property-defs.ts `follow`). */
  const through = (id: string, v: string): boolean => !!page && run(writeById(id, loadSubjects({ trips: [page.trip] }), v).result);
  const field = (f: 'name' | 'date', text: string) => through(`trip.${f}`, text);
  function setPrefix(text: string) {
    if (through('trip.prefix', text)) prefix = text.trim().toUpperCase();
  }
  const setStart = (id: string) => through('trip.start', id);
</script>

{#if page}
  <div class="veil" role="presentation" onclick={finish}></div>
  <div class="sheet" class:phone={phone.on} role="dialog" aria-label="Trip">
    <header><b>Trip</b><button class="done" onclick={finish}>Done</button></header>
    <label class="row"><span class="lab">Name</span><input value={page.name} maxlength="200" onchange={(e) => field('name', e.currentTarget.value)} /></label>
    <label class="row"><span class="lab">Date</span><input type="date" value={page.date} onchange={(e) => field('date', e.currentTarget.value)} /></label>
    <div class="row"><span class="lab">Team</span><TeamField bind:this={teamField} trip={page.trip} popup /></div>
    <label class="row"><span class="lab">Start</span>
      <select value={page.start ?? ''} onchange={(e) => setStart(e.currentTarget.value)} aria-label="Starting station">
        <option value="">Not set</option>
        {#each stations as s (s.id)}<option value={s.id}>{s.label}</option>{/each}
      </select>
    </label>
    <div class="row"><span class="lab">Prefix</span>
      <input class="short" value={prefix} maxlength="8" placeholder={freeLetter || 'B'} autocapitalize="characters" autocomplete="off" oninput={(e) => (prefix = e.currentTarget.value)} onchange={(e) => setPrefix(e.currentTarget.value)} aria-label="Station prefix" />
      {#if !prefix.trim() && freeLetter}<button class="use" onclick={() => setPrefix(freeLetter)}>Use {freeLetter}</button>{/if}
    </div>
    {#if freeLetter}
      <!-- The free letter is worked out from the trips this device has seen: two phones offline both offer the same one. -->
      <p class="hint agree">Agree letters with the other teams before you split up: this {phone.on ? 'phone' : 'device'} only knows the trips it has synced.</p>
    {/if}
    <p class="hint">{prefix.trim() ? (nextStation ? `Next station ${nextStation}. Each team gets its own letter.` : 'Letters and digits, up to 8, not ending in a digit (B, LS).') : 'With a prefix (B, or LS for Lower Stream), each team names its own stations (B1, B2, …), so two teams never use the same names.'}</p>
    {#if clashes.length}
      <p class="warn" role="alert">
        {clashes.join(', ')} already {clashes.length === 1 ? 'uses' : 'use'} {prefix.trim()}. Both trips would name their stations {prefix.trim()}1, {prefix.trim()}2, …, so the same name would mean two different stations. Pick another letter, unless this trip carries on that line.
        {#if freeLetter}<button class="use" onclick={() => setPrefix(freeLetter)}>Use {freeLetter}?</button>{/if}
      </p>
    {/if}
    {#if message}<p class="warn" role="status">{message}</p>{/if}
  </div>
{/if}

<style>
  .veil { position: fixed; inset: 0; z-index: 60; background: rgba(0, 0, 0, 0.4); }
  .sheet {
    position: fixed; z-index: 61; top: 12vh; left: 50%; transform: translateX(-50%); width: min(460px, calc(100vw - 32px));
    display: flex; flex-direction: column; gap: 8px; padding: 12px; box-sizing: border-box;
    background: var(--panel); color: var(--text); border: 1px solid var(--line); border-radius: 10px; box-shadow: 0 10px 30px rgba(0, 0, 0, 0.35);
  }
  .sheet.phone {
    top: auto; bottom: 0; left: 0; right: 0; transform: none; width: auto; max-height: 85vh; overflow-y: auto;
    padding: var(--p-pad) var(--p-pad) calc(var(--p-pad) + env(safe-area-inset-bottom)); gap: var(--p-gap); border-radius: 12px 12px 0 0;
  }
  header { display: flex; align-items: center; justify-content: space-between; }
  .row { display: flex; gap: 8px; align-items: center; }
  .row > :not(.lab) { flex: 1 1 auto; min-width: 0; }
  .lab { flex: 0 0 56px; color: var(--muted); font-size: 12px; }
  input, select { font: inherit; padding: 4px 6px; border: 1px solid var(--line); border-radius: 6px; background: var(--panel-2); color: var(--text); box-sizing: border-box; }
  .phone input, .phone select { min-height: var(--p-row); font-size: var(--p-font-input); }
  .done { min-width: 72px; background: var(--accent); border: 1px solid var(--accent); color: var(--on-accent, #fff); font-weight: 600; border-radius: 6px; padding: 4px 10px; cursor: pointer; }
  .hint { margin: 0; font-size: 12px; color: var(--muted); }
  .warn { margin: 0; font-size: 12px; color: var(--warn); }
  .row > input.short { flex: 0 0 80px; }
  .use { font: inherit; font-size: 12px; padding: 3px 8px; border: 1px solid var(--accent); border-radius: 6px; background: none; color: var(--accent); cursor: pointer; }
</style>
