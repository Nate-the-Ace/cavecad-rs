<script lang="ts">
  import { numpad } from '../lib/numpad';
  // The Survey Notebook: one trip laid out the way a cave survey notes page is. Stations run down the
  // left with their passage dimensions (L R U D) beside them; each shot's tape, compass and clino
  // (foresight and backsight) sit on the line between the two stations. A gap is a chain breaking: the
  // station written after it is where the next shots start (a branch); a splay is `<station>.<n>`.
  // Compass cells hold what the compass read (magnetic); the trip's declination turns them into the true
  // bearings the survey keeps. The page is worked out from the survey every time and every cell is a real,
  // undoable edit of it (this panel has its own Undo and Redo).
  import { tick, untrack, type Snippet } from 'svelte';
  import { Plus, ScanLine, SlidersHorizontal, Trash2 } from '@lucide/svelte';
  import { openTripSheet } from '../lib/trip-sheet.svelte';
  import { showPanel } from '../lib/workspace.svelte';
  import { openContextMenu } from '../lib/context-menu.svelte';
  import { stationItems } from '../lib/context-items';
  import PanelUndo from '../components/PanelUndo.svelte';
  import NotebookSheet from '../components/NotebookSheet.svelte';
  import TeamField from '../components/TeamField.svelte';
  import { cave, changed, setPick, setPicks, type PickKind } from '../lib/cave.svelte';
  import { loadSubjects, writeById } from '../lib/property-defs';
  import { listClick } from '../lib/pick-run';
  import { deleteTripAsked } from '../lib/trip-actions';
  import { engine, loadEngine } from '../lib/engine';
  import { notebookDisplay } from '../lib/notebook-display.svelte';
  import { SIDES, SIDE_LETTER, angleText, lrudText, parseAngle, parseLrud, suggestNext, withSide, type NotebookPage, type NotebookRow, type Side, type TripChoice } from '../lib/notebook';
  import { formatLength, lengthText, parseLength, unitName } from '../lib/units';

  // `compact` is the phone layout (PhoneNotebook only): the same page, edits and logic, drawn on one screen as a
  // fixed two-row header, one bounded scrolling list and a fixed add bar. `lead` is the phone's Notebook | Stations
  // switch, drawn at the left of the first header row. Desktop and iPad never pass either.
  let { compact = false, lead }: { compact?: boolean; lead?: Snippet } = $props();
  /** The phone's sheet: the rarely used trip fields ('more'), or the note (and name) of the row at that index. */
  let sheet = $state<{ kind: 'more' } | { kind: 'row'; i: number } | null>(null);
  /** The phone sheet's team field: a name typed and not yet added is added when the sheet closes (never lost). */
  let moreTeam = $state<{ flush: () => boolean } | null>(null);
  function closeSheet() {
    if (sheet?.kind === 'more' && moreTeam && !moreTeam.flush()) return;
    sheet = null;
  }

  let ready = $state(false);
  let trips = $state<TripChoice[]>([]);
  let page = $state<NotebookPage | null>(null);
  let message = $state('');
  const sheetRow = $derived(sheet?.kind === 'row' ? (page?.rows[sheet.i] ?? null) : null);
  let from = $state('');
  let to = $state('');
  /** Bumped to redraw cells after a refused edit, so a rejected entry does not stay on screen. */
  let redraw = $state(0);
  loadEngine().then(() => (ready = true));

  $effect(() => {
    void cave.version;
    void cave.opened;
    void cave.trip;
    void ready;
    untrack(() => {
      if (!ready) return;
      trips = engine.notebookTrips();
      if (!trips.some((t) => t.id === cave.trip)) cave.trip = trips[0]?.id ?? '';
      // Cells are updated in place (not rebuilt) so the focus stays where it is and Tab goes to the next cell.
      page = cave.trip ? engine.notebookPage(cave.trip) : null;
      if (focusNewShot) {
        focusNewShot = false;
        void tick().then(() => {
          const tapes = document.querySelectorAll<HTMLInputElement>('.panel[aria-label="Survey notebook"] :is(tr.shot, .cshot) input[aria-label=Tape]');
          tapes[tapes.length - 1]?.focus();
          if (compact) tapes[tapes.length - 1]?.scrollIntoView({ block: 'nearest' });
        });
      }
    });
  });

  // The next shot starts where the page ends and goes to the next station in the sequence, the usual
  // case: both are filled in (and can be changed). A name typed in To is left alone.
  let toTyped = false;
  /** After a shot is added: put the cursor in its tape cell once the page has redrawn. */
  let focusNewShot = false;
  /** Which trip and last station From was worked out for: it is set again only when that changes (not on every redraw).
   * While the page has no rows, the trip's start and prefix count too, so setting them (on the trip sheet, by a sync or
   * by undo) moves From at once. */
  let fromKey = '';
  $effect(() => {
    const last = [...(page?.rows ?? [])].reverse().find((r) => r.kind === 'station');
    const key = `${page?.trip ?? ''}|${last?.label ?? ''}` + (last ? '' : `|${page?.start_label ?? ''}|${page?.prefix ?? ''}`);
    untrack(() => {
      if (key === fromKey) return;
      fromKey = key;
      // A new trip picked up from an open end starts there; a page with nothing on it otherwise starts at A1.
      // the trip's own start station (TripStartStation, set on the trip sheet or by a planned trip) when nothing was picked
      const hint = cave.tripFrom || page?.start_label || '';
      from = last?.label ?? (hint && page ? hint : page ? (page.prefix ? `${page.prefix}1` : 'A1') : '');
      toTyped = false;
      if (!last && cave.tripFrom && page) cave.tripFrom = ''; // used once
    });
  });
  $effect(() => {
    const f = from;
    void page; // taken names change when a shot is added
    void ready;
    untrack(() => {
      if (toTyped || !ready) return; // the engine may not be loaded yet
      const taken = new Set(engine.scanViewStations('map', false).map((s) => s.label));
      for (const r of page?.rows ?? []) taken.add(r.label);
      to = suggestNext(f, taken, page?.prefix ?? '');
    });
  });

  const units = $derived(cave.units);

  /** Runs an engine edit, shows what is wrong in plain words, and refreshes. */
  function run(result: string): boolean {
    const bad = result.startsWith('error');
    message = bad ? result.replace(/^error: /, '') : '';
    if (!bad) changed();
    else redraw += 1;
    return !bad;
  }

  type Which = 'distance' | 'az_fs' | 'az_bs' | 'inc_fs' | 'inc_bs';

  function reading(row: NotebookRow, which: Which, text: string) {
    if (!row.shot) return;
    let v: number | null | undefined;
    if (which === 'distance') {
      v = text.trim() === '' ? null : parseLength(text, units);
      if (v !== null && v !== undefined && v < 0) v = undefined;
    } else v = parseAngle(text, which.startsWith('az') ? 'compass' : 'clino');
    if (v === undefined) {
      message = which === 'distance' ? 'Not a length.' : which.startsWith('az') ? 'A compass reading is 0 to 360.' : 'A clino reading is -90 to 90.';
      redraw += 1;
      return;
    }
    run(engine.notebookSetReading(row.shot, which, v));
  }

  function side(row: NotebookRow, s: Side, text: string) {
    const target = row.shot ?? row.station;
    if (!target || !row.lrud) return;
    const p = parseLrud(text, units);
    if (p === undefined) {
      message = 'A dimension is a length, or P for open passage.';
      redraw += 1;
      return;
    }
    run(engine.notebookSetWalls(target, withSide(row.lrud, s, p.value, p.open)));
  }

  const note = (row: NotebookRow, text: string) => row.note_source && run(engine.notebookSetNote(row.note_source, text));
  const rename = (row: NotebookRow, text: string) => row.station && run(engine.notebookRenameStation(row.station, text));
  /** A header field: written through the trip's registry setting (one code path with the ribbon), its words shown after. */
  function through(id: string, v: string | number): boolean {
    if (!page) return false;
    const r = writeById(id, loadSubjects({ trips: [page.trip] }), v);
    const ok = run(r.result);
    if (ok && r.said) message = r.said;
    return ok;
  }
  const field = (f: 'name' | 'date' | 'instruments', text: string) => through(`trip.${f}`, text);

  function declination(text: string) {
    if (!page) return;
    const v = parseFloat(text);
    if (!Number.isFinite(v)) {
      message = 'Declination is degrees, east positive.';
      redraw += 1;
      return;
    }
    through('trip.declination', v);
  }

  function add(splay: boolean) {
    if (!page) return;
    const target = to.trim();
    if (run(engine.notebookAddShot(page.trip, from, splay ? '' : target, splay))) {
      toTyped = false;
      focusNewShot = true; // the page redraws, then the new shot's tape takes the cursor
    }
  }

  function newTrip() {
    const r = engine.notebookNewTrip(`Trip ${trips.length + 1}`);
    if (r.startsWith('error')) return void run(r);
    cave.trip = r;
    changed();
    openTripSheet(r);
  }

  /** Deletes the trip on screen with everything it owns, after a confirm that says what goes. One undo step. */
  function deleteTrip() {
    sheet = null;
    run(deleteTripAsked(cave.trip) || 'ok');
  }

  /** The desktop trip list (the chip opens it). */
  let listOpen = $state(false);
  /** Where a Shift-click run starts: the last trip clicked. */
  let anchor = '';
  const pickedTrips = $derived(new Set(cave.picks.filter((p) => p.kind === 'trip').map((p) => p.id)));
  /** Click turns the page and picks the trip; Shift-click picks a run; Ctrl/⌘-click adds or drops one (spec decision 8). */
  function tripClick(e: MouseEvent, id: string) {
    const toggle = e.metaKey || e.ctrlKey;
    const next = listClick(cave.picks, 'trip', trips.map((t) => t.id), anchor || cave.trip, id, { shift: e.shiftKey, toggle });
    if (!e.shiftKey) anchor = id;
    if (!e.shiftKey && !toggle) {
      cave.trip = id;
      listOpen = false;
    }
    setPicks(next as { kind: PickKind; id: string }[]);
  }

  function pick(row: NotebookRow) {
    if (row.kind === 'station' && row.station) setPick('station', row.station);
    else if ((row.kind === 'shot' || row.kind === 'splay') && row.shot) setPick(row.kind === 'splay' ? 'splay' : 'leg', row.shot);
  }

  function onKey(e: KeyboardEvent) {
    const t = e.target as HTMLElement;
    if (t.tagName === 'INPUT' || t.tagName === 'SELECT') return; // typing: leave the keys to the field
    if ((e.metaKey || e.ctrlKey) && e.key.toLowerCase() === 'z') {
      e.preventDefault();
      if (e.shiftKey ? engine.redo('notebook') : engine.undo('notebook')) changed();
    }
  }

  const enter = (e: KeyboardEvent) => e.key === 'Enter' && (e.currentTarget as HTMLInputElement).blur();

  /** The row of the page's last shot or splay: Enter in its readings goes on to the next shot. */
  const lastShotRow = $derived.by(() => {
    const rows = page?.rows ?? [];
    for (let i = rows.length - 1; i >= 0; i--) if (rows[i].kind === 'shot' || rows[i].kind === 'splay') return i;
    return -1;
  });
  /** Enter in a reading keeps it; in the last shot, once its tape, compass and clino are in, it also starts the next one (From and To are already filled in), so a page is typed without the mouse. */
  function enterReading(e: KeyboardEvent, i: number) {
    if (e.key !== 'Enter') return;
    (e.currentTarget as HTMLInputElement).blur(); // keeps the reading
    if (i !== lastShotRow || !cave.trip) return;
    void tick().then(() => {
      const row = engine.notebookPage(cave.trip)?.rows[i]; // read fresh: the panel redraws a moment later
      const done = !!row && row.distance !== null && (row.az_fs !== null || row.az_bs !== null) && (row.inc_fs !== null || row.inc_bs !== null);
      if (done && from.trim() && to.trim()) add(false);
    });
  }

  // Backsight columns show only when the trip takes backsights (a trip that has any is assumed to), so the
  // table fits half a screen; the Backsights box shows them for the page on screen.
  let backsightsSet = $state<Record<string, boolean>>({});
  const hasBacksights = $derived(!!page?.rows.some((r) => r.az_bs !== null || r.inc_bs !== null));
  const backsights = $derived(page ? hasBacksights || (backsightsSet[page.trip] ?? false) : false);
  /** A chain that restarts at a station already on this page above is a branch from it, not a start. */
  const branchRow = (i: number): boolean => {
    const rows = page?.rows ?? [];
    const label = rows[i]?.label;
    return !!label && rows.slice(0, i).some((r) => r.kind === 'station' && r.label === label);
  };
  /** How many columns the table has (two fewer without backsights). */
  const columns = $derived(backsights ? 13 : 11);
  /** The right-click menu on a row: a station's (with surveying on from it), or a shot's. */
  function rowMenu(e: MouseEvent, row: NotebookRow) {
    const t = e.target as HTMLElement;
    if (t.tagName === 'INPUT' && (t as HTMLInputElement).value) return; // a field with words keeps the browser's own menu (copy, paste)
    if (row.kind === 'station' && row.station) {
      e.preventDefault();
      pick(row);
      openContextMenu(e.clientX, e.clientY, [
        ...stationItems(row.station, row.label),
        {
          label: `Next shot from ${row.label}`,
          run: () => {
            from = row.label;
            void tick().then(() => document.querySelector<HTMLInputElement>('input[aria-label="Shot ends at"]')?.focus());
          },
        },
      ]);
    } else if ((row.kind === 'shot' || row.kind === 'splay') && row.shot) {
      e.preventDefault();
      pick(row);
      const shot = row.shot;
      openContextMenu(e.clientX, e.clientY, [
        { heading: row.kind === 'splay' ? 'Splay' : 'Shot' },
        { label: row.kind === 'splay' ? 'Splay details' : 'Shot details', run: () => setPick(row.kind === 'splay' ? 'splay' : 'leg', shot) },
        'separator',
        { label: 'Delete this shot', danger: true, run: () => run(engine.notebookRemoveShot(shot)) },
      ]);
    }
  }

  /** The phone's trip list: the choice that starts a new trip instead of turning to one. */
  const NEW_TRIP = 'new-trip'; // never a trip id (those are UUIDs)
  const tripLabel = (t: TripChoice) => `${t.index + 1}. ${t.name || 'Untitled trip'}${t.date ? ` (${t.date})` : ''}`;
  /** Phone: a closure's button closes the sheet it is in and brings its row into the list. */
  function showClosure(row: number) {
    sheet = null;
    void tick().then(() => closureRow(row));
  }

  const closureRow = (i: number) => document.getElementById(`nb-row-${i}`)?.scrollIntoView({ block: 'center' });
</script>

<!-- svelte-ignore a11y_no_noninteractive_element_interactions: the panel takes Ctrl/Cmd+Z for its own undo -->
<div class="panel" class:compact role="region" aria-label="Survey notebook" tabindex="-1" onkeydown={onKey}>
  {#if !compact}
  <div class="bar">
    <PanelUndo scope="notebook" label="in the notebook" />
    <div class="tripchip">
      <button class="chipbtn" aria-haspopup="listbox" aria-expanded={listOpen} title="Turn to another trip, or pick trips to change their settings together" onclick={() => (listOpen = !listOpen)}>{trips.find((t) => t.id === cave.trip) ? tripLabel(trips.find((t) => t.id === cave.trip)!) : 'No trip'} ▾</button>
      {#if listOpen}
        <div class="listveil" role="presentation" onclick={() => (listOpen = false)}></div>
        <div class="triplist" role="listbox" aria-label="Trips" aria-multiselectable="true" tabindex="-1" onkeydown={(e) => e.key === 'Escape' && (listOpen = false)}>
          {#each trips as t (t.id)}
            <button role="option" aria-selected={pickedTrips.has(t.id)} class:cur={t.id === cave.trip} class:picked={pickedTrips.has(t.id)} onclick={(e) => tripClick(e, t.id)}>{tripLabel(t)}</button>
          {/each}
          <hr />
          <button role="option" aria-selected="false" onclick={() => ((listOpen = false), newTrip())}>+ New trip</button>
        </div>
      {/if}
    </div>
    <button class="icon" title="Start a new trip (a new page)" aria-label="New trip" onclick={newTrip}><Plus size={15} /></button>
    <button class="icon" title={trips.length < 2 ? 'A cave needs at least one trip' : 'Delete this trip, its shots and what is drawn on them (Undo brings it back)'} aria-label="Delete trip" disabled={trips.length < 2 || !page} onclick={deleteTrip}><Trash2 size={15} /></button>
    <button class="icon" title="Trip settings in the ribbon: name, date, team, starting station and station prefix" aria-label="Trip settings" disabled={!page} onclick={() => page && setPick('trip', page.trip)}><SlidersHorizontal size={15} /></button>
    {#if page}
      <button class="scan" data-tour="notebook-scans" onclick={() => showPanel('scans')} title="Show this trip's scanned pages beside the notes"><ScanLine size={14} /> Scans</button>
      {#key redraw}
        <label>Name <input class="wide" value={page.name} maxlength="200" onchange={(e) => field('name', e.currentTarget.value)} onkeydown={enter} /></label>
        <label>Date <input class="date" value={page.date} placeholder="YYYY-MM-DD" onchange={(e) => field('date', e.currentTarget.value)} onkeydown={enter} /></label>
        <div class="teamcell">Team <TeamField trip={page.trip} /></div>
        <label>Instruments <input value={page.instruments} maxlength="200" onchange={(e) => field('instruments', e.currentTarget.value)} onkeydown={enter} /></label>
        <label title="Readings taken back from the far station. Shows the backsight columns; a trip that has any backsights shows them anyway."><input type="checkbox" checked={backsights} disabled={hasBacksights} onchange={(e) => page && (backsightsSet[page.trip] = e.currentTarget.checked)} /> Backsights</label>
        <label title="Magnetic declination, degrees east. Changing it turns every bearing in this trip; the compass cells keep what was read.">Decl. <input class="num" use:numpad={{ signed: true, enter: 'done' }} value={page.declination ?? ''} onchange={(e) => declination(e.currentTarget.value)} onkeydown={enter} />°</label>
      {/key}
    {/if}
    {#if message}<span class="msg" role="alert">{message}</span>{/if}
  </div>
  {:else}
    <div class="chead">
      <div class="r2">
        {@render lead?.()}
        <PanelUndo scope="notebook" label="in the notebook" />
        <!-- New trip is the list's last choice, so the trip's name keeps the room (as the desktop's trip list does) -->
        <select value={cave.trip} aria-label="Trip" onchange={(e) => {
          const v = e.currentTarget.value;
          if (v === NEW_TRIP) {
            e.currentTarget.value = cave.trip;
            newTrip();
          } else cave.trip = v;
        }}>
          {#each trips as t}<option value={t.id}>{tripLabel(t)}</option>{/each}
          <option value={NEW_TRIP}>+ New trip</option>
        </select>
        <button class="moreb" aria-haspopup="dialog" disabled={!page} onclick={() => (sheet = { kind: 'more' })}>More{#if page && !page.date}<span class="dot" aria-label="no date"></span>{/if}</button>
      </div>
      {#if message}
        <span class="msg" role="alert">{message}</span>
      {:else if page}
        <span class="sum" role="status"><b>{formatLength(page.totals.length, units, 1)}</b> · {page.totals.shots} shots · {page.totals.splays} splays{#if page.totals.warnings}<span class="warn"> · {page.totals.warnings} to check</span>{/if}</span>
      {/if}
    </div>
  {/if}

  {#if page && !compact}
    <div class="totals" role="status">
      <b>{formatLength(page.totals.length, units, 1)}</b> surveyed · {page.totals.shots} shots · {page.totals.splays} splays · {page.totals.stations} stations
      {#if page.totals.warnings}<span class="warn">· {page.totals.warnings} to check</span>{/if}
      {#if !page.date}<span class="warn" title="The trip's date sets its magnetic declination and goes into Compass, Walls and Survex exports (without one, Compass gets 1 1 1900). Type it in Date above.">· no date</span>{/if}
      {#if page.unit !== unitName(units)}<span class="note">Written in {page.unit === 'ft' ? 'feet' : 'metres'}</span>{/if}
    </div>
    <div class="scroll">
      <table>
        <thead>
          <tr>
            <th class="st">Station</th><th>Tape ({unitName(units)})</th><th>Az fs</th>{#if backsights}<th>Az bs</th>{/if}<th>Inc fs</th>{#if backsights}<th>Inc bs</th>{/if}<th>Total</th>
            {#each SIDES as s}<th class="lr" title={s}>{SIDE_LETTER[s]}</th>{/each}
            <th class="notes">Notes</th><th></th>
          </tr>
        </thead>
        {#key redraw}
          <tbody>
            {#each page.rows as r, i (i)}
              {#if r.kind === 'gap'}
                <tr id="nb-row-{i}" class="gap"><td colspan={columns}></td></tr>
              {:else if r.kind === 'station'}
                <tr id="nb-row-{i}" class="station" class:sel={cave.pick.kind === 'station' && cave.pick.id === r.station} onclick={() => pick(r)} oncontextmenu={(e) => rowMenu(e, r)}>
                  <td class="st"><input value={r.label} tabindex="-1" title="Click to rename the station (Tab skips it, so entry flows tape, compass, clino, then L R U D)" aria-label="Station name" maxlength="40" onchange={(e) => rename(r, e.currentTarget.value)} onkeydown={enter} />{#if r.anchor}{#if branchRow(i)}<span class="tag" title="The survey branches here from {r.label}, earlier on this page">branch</span>{:else}<span class="tag" title="Where a chain starts; nothing on this page arrives here">start</span>{/if}{/if}</td>
                  <td colspan={backsights ? 6 : 4}></td>
                  {#each SIDES as s}
                    <td class="lr">
                      {#if r.lrud && r.lrud_editable}
                        <input class="num" use:numpad={{ keys: ['P'], enter: 'done' }} value={lrudText(r.lrud[s], r.lrud[`${s}_open`], units)} aria-label="{s} of {r.label}" onchange={(e) => side(r, s, e.currentTarget.value)} onkeydown={enter} />
                      {:else if r.lrud}
                        <span class="ro" title="Recorded on another trip's page">{lrudText(r.lrud[s], r.lrud[`${s}_open`], units)}</span>
                      {/if}
                    </td>
                  {/each}
                  <td class="notes">{#if r.note_source}<input value={r.note} maxlength="400" aria-label="Note at {r.label}" onchange={(e) => note(r, e.currentTarget.value)} onkeydown={enter} />{/if}</td>
                  <td></td>
                </tr>
              {:else}
                <tr id="nb-row-{i}" class="shot" class:splay={r.kind === 'splay'} class:out={r.excluded} class:bad={r.warn !== ''} class:sel={(cave.pick.kind === 'leg' || cave.pick.kind === 'splay') && cave.pick.id === r.shot} title={r.warn} onclick={() => pick(r)} oncontextmenu={(e) => rowMenu(e, r)}>
                  <td class="st">{#if r.kind === 'splay'}<span class="splay-name">{r.label}</span>{/if}</td>
                  <td><input class="num" use:numpad={{ enter: 'done' }} value={r.distance === null ? '' : lengthText(r.distance, units)} aria-label="Tape" onchange={(e) => reading(r, 'distance', e.currentTarget.value)} onkeydown={(e) => enterReading(e, i)} /></td>
                  <td><input class="num" use:numpad={{ enter: 'done' }} value={angleText(r.az_fs)} aria-label="Compass foresight" onchange={(e) => reading(r, 'az_fs', e.currentTarget.value)} onkeydown={(e) => enterReading(e, i)} /></td>
                  {#if backsights}<td><input class="num" use:numpad={{ enter: 'done' }} value={angleText(r.az_bs)} aria-label="Compass backsight" onchange={(e) => reading(r, 'az_bs', e.currentTarget.value)} onkeydown={(e) => enterReading(e, i)} /></td>{/if}
                  <td><input class="num" use:numpad={{ signed: true, enter: 'done' }} value={angleText(r.inc_fs)} aria-label="Clino foresight" onchange={(e) => reading(r, 'inc_fs', e.currentTarget.value)} onkeydown={(e) => enterReading(e, i)} /></td>
                  {#if backsights}<td><input class="num" use:numpad={{ signed: true, enter: 'done' }} value={angleText(r.inc_bs)} aria-label="Clino backsight" onchange={(e) => reading(r, 'inc_bs', e.currentTarget.value)} onkeydown={(e) => enterReading(e, i)} /></td>{/if}
                  <td class="num total">{r.total === null ? '' : formatLength(r.total, units, 1)}</td>
                  <td colspan="4"></td>
                  <td class="notes">{#if r.kind === 'splay' && r.note_source}<input value={r.note} maxlength="400" aria-label="Note on {r.label}" onchange={(e) => note(r, e.currentTarget.value)} onkeydown={enter} />{/if}</td>
                  <td><button class="icon" tabindex="-1" title="Delete this shot" aria-label="Delete shot" onclick={(e) => { e.stopPropagation(); if (r.shot) run(engine.notebookRemoveShot(r.shot)); }}><Trash2 size={13} /></button></td>
                </tr>
              {/if}
            {:else}
              <tr><td colspan={columns} class="none">This trip has no shots yet. Open your scans, find the first line of the survey, and type its stations below (From and To), then press Enter: the shot appears here with its tape, compass and clino ready to fill in. Tab moves through them in the order the notes are written; Enter after the last reading starts the next shot.</td></tr>
            {/each}
          </tbody>
        {/key}
      </table>
    </div>
    <div class="add">
      <label>From <input class="st-in" bind:value={from} tabindex="-1" maxlength="40" aria-label="Shot starts at" /></label>
      <label>To <input class="st-in" bind:value={to} oninput={() => (toTyped = true)} maxlength="40" aria-label="Shot ends at" onkeydown={(e) => e.key === 'Enter' && add(false)} /></label>
      <button onclick={() => add(false)} disabled={!from.trim() || !to.trim()}>Add shot</button>
      <button onclick={() => add(true)} disabled={!from.trim()} title="A reading to a wall: no station at the far end">Add splay</button>
    </div>
    {#if page.closures.length}
      <div class="closures" aria-label="Loop closures">
        {#each page.closures as c}
          <button class="closure" onclick={() => closureRow(c.row)} title={c.path.join(' → ')}>
            {c.kind === 'loop' ? 'Loop' : 'Tie'} {c.path[0]}–{c.path[c.path.length - 1]}: {formatLength(c.horizontal, units, 2)} off in plan{c.percent === null ? '' : `, ${c.percent.toFixed(1)}% of ${formatLength(c.length, units, 0)}`}
          </button>
        {/each}
      </div>
    {/if}
  {:else if page}
    <div class="clist" class:nobs={!notebookDisplay.backsights}>
      <div class="colhead"><span>Tape</span><span>Az fs</span>{#if notebookDisplay.backsights}<span>Az bs</span>{/if}<span>Inc fs</span>{#if notebookDisplay.backsights}<span>Inc bs</span>{/if}<span></span></div>
      {#key redraw}
        {#each page.rows as r, i (i)}
          {#if r.kind === 'gap'}
            <div id="nb-row-{i}" class="cgap"></div>
          {:else if r.kind === 'station'}
            <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions: the cells inside take the keys -->
            <div id="nb-row-{i}" class="cst" class:sel={cave.pick.kind === 'station' && cave.pick.id === r.station} onclick={() => pick(r)}>
              <button class="stn" aria-label="Station {r.label}: name and note" onclick={() => (sheet = { kind: 'row', i })}>{r.label}{#if r.note}<span class="dot" aria-hidden="true"></span>{/if}</button>
              {#each SIDES as s}
                {#if r.lrud && r.lrud_editable}
                  <label class="c"><i>{SIDE_LETTER[s]}</i><input class="num" inputmode="text" value={lrudText(r.lrud[s], r.lrud[`${s}_open`], units)} aria-label="{s} of {r.label}" onchange={(e) => side(r, s, e.currentTarget.value)} onkeydown={enter} /></label>
                {:else if r.lrud}
                  <span class="c ro"><i>{SIDE_LETTER[s]}</i>{lrudText(r.lrud[s], r.lrud[`${s}_open`], units)}</span>
                {:else}
                  <span></span>
                {/if}
              {/each}
              <span></span>
            </div>
          {:else}
            <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions: the cells inside take the keys -->
            <div id="nb-row-{i}" class="cshot" class:splay={r.kind === 'splay'} class:out={r.excluded} class:bad={r.warn !== ''} class:sel={(cave.pick.kind === 'leg' || cave.pick.kind === 'splay') && cave.pick.id === r.shot} title={r.warn} onclick={() => pick(r)}>
              {#if r.kind === 'splay'}
                <button class="cl" aria-label="Splay {r.label}: note" disabled={!r.note_source} onclick={() => (sheet = { kind: 'row', i })}>{r.label}{#if r.note}<span class="dot" aria-hidden="true"></span>{/if}</button>
              {/if}
              <input class="num" inputmode="decimal" value={r.distance === null ? '' : lengthText(r.distance, units)} aria-label="Tape" onchange={(e) => reading(r, 'distance', e.currentTarget.value)} onkeydown={(e) => enterReading(e, i)} />
              <input class="num" inputmode="decimal" value={angleText(r.az_fs)} aria-label="Compass foresight" onchange={(e) => reading(r, 'az_fs', e.currentTarget.value)} onkeydown={(e) => enterReading(e, i)} />
              {#if notebookDisplay.backsights}<input class="num" inputmode="decimal" value={angleText(r.az_bs)} aria-label="Compass backsight" onchange={(e) => reading(r, 'az_bs', e.currentTarget.value)} onkeydown={(e) => enterReading(e, i)} />{/if}
              <input class="num" inputmode="text" value={angleText(r.inc_fs)} aria-label="Clino foresight" onchange={(e) => reading(r, 'inc_fs', e.currentTarget.value)} onkeydown={(e) => enterReading(e, i)} />
              {#if notebookDisplay.backsights}<input class="num" inputmode="text" value={angleText(r.inc_bs)} aria-label="Clino backsight" onchange={(e) => reading(r, 'inc_bs', e.currentTarget.value)} onkeydown={(e) => enterReading(e, i)} />{/if}
              <button class="del" tabindex="-1" aria-label="Delete shot" onclick={(e) => { e.stopPropagation(); if (r.shot) run(engine.notebookRemoveShot(r.shot)); }}><Trash2 size={16} /></button>
            </div>
          {/if}
        {:else}
          <p class="none">No shots yet. Type From and To below, then Add.</p>
        {/each}
      {/key}
    </div>
    <div class="cadd">
      <label class="c"><i>From</i><input class="stin" bind:value={from} maxlength="40" aria-label="Shot starts at" autocapitalize="characters" autocomplete="off" /></label>
      <label class="c"><i>To</i><input class="stin" bind:value={to} oninput={() => (toTyped = true)} maxlength="40" aria-label="Shot ends at" autocapitalize="characters" autocomplete="off" onkeydown={(e) => e.key === 'Enter' && add(false)} /></label>
      <button class="go" onclick={() => add(false)} disabled={!from.trim() || !to.trim()}>Add</button>
      <button onclick={() => add(true)} disabled={!from.trim()} aria-label="Add splay">Splay</button>
    </div>
    <NotebookSheet open={sheet !== null} title={sheet?.kind === 'more' ? 'This trip' : sheetRow ? `${sheetRow.kind === 'splay' ? 'Splay' : 'Station'} ${sheetRow.label}` : ''} onclose={closeSheet}>
      {#if sheet?.kind === 'more'}
        {#key redraw}
          <label class="fld">Name <input value={page.name} maxlength="200" onchange={(e) => field('name', e.currentTarget.value)} onkeydown={enter} /></label>
          <div class="two">
            <label class="fld">Date <input placeholder="YYYY-MM-DD" value={page.date} onchange={(e) => field('date', e.currentTarget.value)} onkeydown={enter} /></label>
            <label class="fld">Declination ° <input inputmode="text" value={page.declination ?? ''} onchange={(e) => declination(e.currentTarget.value)} onkeydown={enter} /></label>
          </div>
          <div class="fld">Team <TeamField bind:this={moreTeam} trip={page.trip} popup /></div>
          <label class="fld">Instruments <input value={page.instruments} maxlength="200" onchange={(e) => field('instruments', e.currentTarget.value)} onkeydown={enter} /></label>
        {/key}
        {#if page.closures.length}
          <div class="closures" aria-label="Loop closures">
            {#each page.closures as c}
              <button class="closure" onclick={() => showClosure(c.row)}>
                {c.kind === 'loop' ? 'Loop' : 'Tie'} {c.path[0]}–{c.path[c.path.length - 1]}: {formatLength(c.horizontal, units, 2)} off{c.percent === null ? '' : `, ${c.percent.toFixed(1)}%`}
              </button>
            {/each}
          </div>
        {/if}
        <button class="nxt" disabled={trips.length < 2} onclick={deleteTrip}>Delete trip</button>
        {#if message}<span class="msg" role="alert">{message}</span>{/if}
      {:else if sheetRow}
        {#key redraw}
          {#if sheetRow.kind === 'station' && sheetRow.station}
            <label class="fld">Name <input value={sheetRow.label} maxlength="40" aria-label="Station name" onchange={(e) => rename(sheetRow, e.currentTarget.value)} onkeydown={enter} /></label>
          {/if}
          {#if sheetRow.note_source}
            <label class="fld">Note <input value={sheetRow.note} maxlength="400" aria-label="Note at {sheetRow.label}" onchange={(e) => note(sheetRow, e.currentTarget.value)} onkeydown={enter} /></label>
          {/if}
        {/key}
        {#if sheetRow.kind === 'station'}
          <button class="nxt" onclick={() => { from = sheetRow.label; sheet = null; }}>Next shot from {sheetRow.label}</button>
        {/if}
        {#if message}<span class="msg" role="alert">{message}</span>{/if}
      {/if}
    </NotebookSheet>
  {:else}
    <p class="none">Open a cave to see its notebook.</p>
  {/if}
</div>

<style>
  .tripchip { position: relative; }
  .chipbtn { font: inherit; padding: 2px 10px; border: 1px solid var(--line); border-radius: 999px; background: var(--panel-2); color: var(--text); cursor: pointer; max-width: 22em; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .listveil { position: fixed; inset: 0; z-index: 40; }
  .triplist { position: absolute; z-index: 41; top: 100%; left: 0; margin-top: 2px; min-width: 260px; max-height: 60vh; overflow-y: auto; display: flex; flex-direction: column; padding: 4px; background: var(--panel); border: 1px solid var(--line); border-radius: 8px; box-shadow: 0 6px 18px rgba(0, 0, 0, 0.3); }
  .triplist button { text-align: left; font: inherit; padding: 4px 8px; border: 0; border-radius: 6px; background: none; color: var(--text); cursor: pointer; }
  .triplist button:hover { background: var(--panel-2); }
  .triplist button.cur { font-weight: 600; }
  .triplist button.picked { background: var(--accent-bg); color: var(--accent); }
  .triplist hr { width: 100%; border: 0; border-top: 1px solid var(--line); margin: 4px 0; }
  .panel { display: flex; flex-direction: column; height: 100%; background: var(--panel); color: var(--text); font-size: 13px; outline: none; }
  .bar { display: flex; flex-wrap: wrap; align-items: center; gap: 8px; padding: 6px 10px; border-bottom: 1px solid var(--line); }
  .bar label { display: inline-flex; align-items: center; gap: 4px; color: var(--muted); font-size: 12px; }
  input, select { font: inherit; font-size: 12px; padding: 3px 6px; border: 1px solid var(--line); border-radius: var(--radius); background: var(--panel-2); color: var(--text); min-width: 0; }
  .wide { width: 150px; }
  .date { width: 100px; }
  input.num { width: 4.6em; text-align: right; }
  .msg { color: var(--danger); font-size: 12px; }
  .totals { padding: 4px 10px; border-bottom: 1px solid var(--line); font-size: 12px; }
  .totals .warn { color: var(--warn); }
  .note { color: var(--muted); font-size: 11px; margin-left: 8px; }
  .scroll { flex: 1; overflow: auto; }
  table { border-collapse: collapse; width: 100%; }
  th { position: sticky; top: 0; background: var(--panel); text-align: left; font-weight: 600; font-size: 11px; color: var(--muted); padding: 4px 4px; border-bottom: 1px solid var(--line); }
  td { padding: 1px 3px; }
  td.st, th.st { min-width: 110px; }
  td.st input { width: 80px; font-weight: 600; }
  td.notes input { width: 100%; }
  th.lr, td.lr { text-align: center; }
  tr.station td { background: var(--panel-2); border-top: 1px solid var(--line); }
  tr.shot td { padding-top: 0; }
  tr.shot.splay { color: var(--muted); }
  tr.shot.out { text-decoration: line-through; opacity: 0.6; }
  tr.shot.bad td.total { color: var(--warn); }
  tr.shot.bad input { border-color: var(--warn); }
  tr.gap td { height: 10px; background: repeating-linear-gradient(135deg, transparent 0 4px, var(--line) 4px 5px); }
  tr.sel td { outline: 1px solid var(--accent); outline-offset: -1px; }
  .splay-name { display: inline-block; margin-left: 22px; padding-left: 8px; border-left: 2px solid var(--line); }
  .splay-name, .tag { font-size: 11px; color: var(--muted); margin-left: 4px; }
  .ro { color: var(--muted); font-size: 12px; }
  .total { color: var(--muted); font-size: 12px; text-align: right; white-space: nowrap; }
  .add { display: flex; flex-wrap: wrap; align-items: center; gap: 8px; padding: 6px 10px; border-top: 1px solid var(--line); }
  .add label { display: inline-flex; align-items: center; gap: 4px; color: var(--muted); font-size: 12px; }
  .st-in { width: 90px; }
  .closures { display: flex; flex-wrap: wrap; gap: 6px; padding: 4px 10px 8px; border-top: 1px solid var(--line); max-height: 90px; overflow: auto; }
  .closure { padding: 2px 8px; border-radius: 999px; border: 1px solid var(--line); background: none; color: var(--text); cursor: pointer; font-size: 12px; }
  .none { padding: 14px; color: var(--muted); }
  button.scan { display: inline-flex; align-items: center; gap: 4px; font: inherit; font-size: 12px; padding: 3px 8px; border: 1px solid var(--line); border-radius: var(--radius); background: var(--panel-2); color: var(--text); cursor: pointer; }
  button.icon { background: none; border: none; color: var(--muted); cursor: pointer; padding: 2px; }
  button.icon:hover { color: var(--text); }
  button.icon:disabled { opacity: 0.35; cursor: default; }

  /* Phone layout: only when PhoneNotebook passes `compact`. Fixed header and add bar, one scrolling list between. */
  .panel.compact { position: relative; overflow: hidden; font-size: 14px; }
  .compact input, .compact select { font-size: 16px; height: 40px; box-sizing: border-box; padding: 0 6px; }
  .compact button { min-height: 40px; touch-action: manipulation; }
  .chead { display: flex; flex-direction: column; gap: 2px; padding: var(--p-gap, 4px) var(--p-pad, 6px); border-bottom: 1px solid var(--line); flex: none; }
  .r2 { display: flex; align-items: center; gap: var(--p-gap, 4px); }
  .r2 select { flex: 1; min-width: 0; }
  .r2 :global(button.moreb) { width: auto; }
  .r2 :global(button) { flex: none; width: 40px; height: 40px; padding: 0; display: inline-flex; align-items: center; justify-content: center; border: 1px solid var(--line); border-radius: var(--p-radius, 8px); background: var(--panel-2); color: var(--text); }
  .r2 :global(button:disabled), .compact button:disabled { opacity: 0.4; }
  button.moreb, .cadd button, button.nxt { flex: none; position: relative; padding: 0 12px; border: 1px solid var(--line); border-radius: var(--p-radius, 8px); background: var(--panel-2); color: var(--text); font: inherit; }
  .dot { display: inline-block; width: 7px; height: 7px; border-radius: 50%; background: var(--warn); margin-left: 4px; vertical-align: middle; }
  .sum, .chead .msg { flex: none; min-width: 0; font-size: 13px; color: var(--muted); white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .sum b { color: var(--text); }
  .sum .warn { color: var(--warn); }
  .chead .msg { color: var(--danger); }
  .clist { flex: 1; min-height: 0; overflow-y: auto; overflow-x: hidden; overscroll-behavior: contain; touch-action: pan-y; -webkit-overflow-scrolling: touch; padding: 0 var(--p-pad, 6px); }
  .colhead, .cshot { display: grid; grid-template-columns: repeat(5, minmax(0, 1fr)) 40px; gap: 3px; align-items: center; }
  .nobs .colhead, .nobs .cshot { grid-template-columns: repeat(3, minmax(0, 1fr)) 40px; }
  .colhead { position: sticky; top: 0; z-index: 2; background: var(--panel); padding: 3px 0; font-size: 11px; font-weight: 600; color: var(--muted); text-align: center; border-bottom: 1px solid var(--line); }
  .cst { display: grid; grid-template-columns: repeat(5, minmax(0, 1fr)) 40px; gap: 3px; align-items: center; margin-top: var(--p-gap, 4px); padding: 2px 0; background: var(--panel-2); border-top: 1px solid var(--line); }
  .cst .stn { width: 100%; padding: 0 4px; font-weight: 600; text-align: left; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; background: none; border: 0; color: var(--text); font: inherit; font-weight: 600; }
  .c { position: relative; display: block; min-width: 0; }
  .c i { position: absolute; left: 4px; top: 50%; transform: translateY(-50%); font-style: normal; font-size: 11px; color: var(--muted); pointer-events: none; }
  .c input { width: 100%; }
  .cst .c input.num { padding-left: 14px; padding-right: 3px; }
  .cshot input.num { width: 100%; text-align: center; padding: 0 2px; }
  .cst input.num { text-align: right; }
  .compact .ro.c { text-align: right; font-size: 14px; line-height: 40px; padding-right: 3px; }
  .cshot { padding: 1px 0; }
  .cshot .cl { grid-column: 1 / -1; min-height: 24px; justify-self: start; border: 0; background: none; color: var(--muted); font: inherit; font-size: 12px; padding: 0 4px; border-left: 2px solid var(--line); }
  .compact .cshot .cl { min-height: 24px; }
  .cshot .del { width: 40px; padding: 0; display: inline-grid; place-items: center; border: 0; background: none; color: var(--muted); }
  .cgap { height: 10px; background: repeating-linear-gradient(135deg, transparent 0 4px, var(--line) 4px 5px); margin: 2px 0; }
  .cshot.sel, .cst.sel { outline: 1px solid var(--accent); outline-offset: -1px; }
  .cshot.out { text-decoration: line-through; opacity: 0.6; }
  .cshot.bad input { border-color: var(--warn); }
  .cadd { display: grid; grid-template-columns: 1fr 1fr auto auto; align-items: center; gap: var(--p-gap, 4px); padding: var(--p-gap, 4px) var(--p-pad, 6px); border-top: 1px solid var(--line); background: var(--panel); flex: none; }
  .cadd .c i { top: 9px; transform: none; font-size: 10px; }
  .cadd .c input { padding-top: 10px; }
  .cadd button.go { background: var(--accent); border-color: var(--accent); color: #fff; font-weight: 600; }
  .compact .closures { max-height: none; padding: 0; border: 0; }
  .compact .closure { min-height: 40px; }
  .fld { display: flex; flex-direction: column; gap: 2px; font-size: 12px; color: var(--muted); min-width: 0; }
  .fld input { width: 100%; }
  .two { display: grid; grid-template-columns: 1fr 1fr; gap: var(--p-gap, 4px); }
  .compact .none { padding: var(--p-pad, 6px); }
  .teamcell { display: inline-flex; align-items: center; gap: 4px; }
</style>
