<script lang="ts">
  // A trip's team as chips: one trip (the Trip sheet, the Notebook's trip header) or several picked trips at once (the
  // ribbon and the phone strip, spec 2026-12-14-trips-scans-registry decision 13). With several, everyone on any of them
  // shows; one on only some is dashed with "2 of 3" and a + that adds them to the rest; × takes them off every picked
  // trip that has them; typing adds to all; a role that differs reads "various". Every change goes through the registry's
  // `trip.team` (lib/trip-props.ts), one undo step in the Notebook's history.
  // Typing suggests known cavers: this cave's first, the ones on recent trips first and not those already on every
  // picked trip, then cavers from the other caves on this device (lib/caver-index.ts), each with its cave's name in grey.
  // Tap picks one; the arrow keys choose one for Enter. Enter with none chosen adds a caver whose name is exactly what
  // was typed, else the typed text as a new caver (never a suggestion that only starts with it). Text typed and not yet
  // added is added when the sheet's Done is tapped (`flush`).
  // A chip click picks that member (Shift/Ctrl adds), so the ribbon shows their Role (decision 14); with `popup` (the
  // Trip sheet, the phone) it opens their role instead: Instruments, Book, Sketch, Point, Photographer, or another typed
  // in, written through the registry's `member.role`. `compact` (the ribbon) keeps the typing field behind "+ Add".
  // A trip whose team is only written (an older cave) shows grey chips; its first change makes them cavers.
  import { Plus, X } from '@lucide/svelte';
  import { cave, changed, setPicks, togglePick } from '../lib/cave.svelte';
  import { engine } from '../lib/engine';
  import { allCavers, enterChoice, nameKey, suggestCavers, type CaverSuggestion, type IndexedCave } from '../lib/caver-index';
  import { shelf } from '../lib/shelf.svelte';
  import { addToAll, removeFromAll, teamChips, type TeamChip } from '../lib/properties';
  import { loadSubjects, propById, writeById } from '../lib/property-defs';
  import { ROLE_LABELS, memberId, roleLabel } from '../lib/trip-props';

  let { trip = '', trips = [], popup = false, compact = false }: { trip?: string; trips?: string[]; popup?: boolean; compact?: boolean } = $props();

  const ids = $derived(trips.length ? trips : trip ? [trip] : []);
  const teamProp = propById('trip.team');
  /** The caver whose role panel is open ('' for none). */
  let editing = $state('');
  let typed = $state('');
  let focused = $state(false);
  /** The suggestion chosen with the arrow keys (-1: none; Enter then adds what was typed). */
  let active = $state(-1);
  let message = $state('');
  /** Compact: the typing field is open. */
  let adding = $state(false);
  let others = $state<IndexedCave[]>([]);
  allCavers()
    .then((c) => (others = c))
    .catch(() => {});

  const subjects = $derived.by(() => {
    void cave.version;
    try {
      return loadSubjects({ trips: ids });
    } catch {
      return [];
    }
  });
  const chips = $derived(teamChips(subjects, teamProp));
  const here = $derived.by(() => {
    void cave.version;
    try {
      return engine.caverList();
    } catch {
      return [];
    }
  });
  /** Not suggested: those already on every picked trip. */
  const onAll = $derived(new Set(chips.filter((c) => c.on === c.of).map((c) => nameKey(c.name))));
  const editingChip = $derived(chips.find((c) => c.caver === editing) ?? null);
  const rows = $derived.by<CaverSuggestion[]>(() => {
    if (!focused) return [];
    const list = suggestCavers(typed, here, others, onAll, shelf.currentId);
    const key = nameKey(typed);
    if (key && !onAll.has(key) && !list.some((s) => s.key === key)) list.push({ name: typed.trim(), key, from: '', isNew: true });
    return list;
  });

  function done(r: string) {
    const bad = r.startsWith('error');
    message = bad ? r.replace(/^error: /, '') : '';
    if (!bad) {
      typed = '';
      active = -1;
      changed();
    }
  }
  /** One change to every picked trip: one undo step. */
  const all = (fn: () => string) => done(engine.editGroup(fn));
  function add(name: string) {
    if (name.trim()) all(() => addToAll(subjects, teamProp, { name: name.trim() }));
  }
  /** A suggestion picked: one of this cave's cavers goes on by id; a name from another cave or a new one by name. */
  function pick(r: CaverSuggestion) {
    if (r.id) {
      const caver = r.id;
      all(() => addToAll(subjects, teamProp, { caver }));
    } else add(r.name);
  }
  function addTyped() {
    const c = enterChoice(typed, here, others, shelf.currentId);
    if (c) pick(c);
  }
  /** Adds text typed and not yet added (the trip sheet's Done calls it). False when that failed: the reason is shown. */
  export function flush(): boolean {
    if (!typed.trim()) return true;
    addTyped();
    return !message;
  }
  const remove = (caver: string) => all(() => removeFromAll(subjects, teamProp, caver));
  const addToRest = (c: TeamChip) => all(() => addToAll(subjects, teamProp, c.written ? { name: c.name } : { caver: c.caver, name: c.name }));
  /** The members a chip stands for: that caver on every picked trip that has them. */
  const membersOf = (caver: string): string[] => subjects.filter((s) => teamProp.team!.list(s).some((m) => m.caver === caver)).map((s) => memberId(s.id, caver));
  function setRole(role: string) {
    if (!editingChip) return;
    done(writeById('member.role', loadSubjects({ members: membersOf(editingChip.caver) }), role.trim()).result);
  }
  function chipClick(e: MouseEvent, c: TeamChip) {
    if (popup) {
      editing = editing === c.caver ? '' : c.caver;
      return;
    }
    const m = membersOf(c.caver);
    if (e.shiftKey || e.metaKey || e.ctrlKey) {
      // a chip spanning several trips: all of its members go, or (none picked yet) all come
      const picked = new Set(cave.picks.filter((p) => p.kind === 'member').map((p) => p.id));
      const any = m.some((id) => picked.has(id));
      for (const id of m) if (picked.has(id) === any) togglePick('member', id);
    }
    else setPicks(m.map((id) => ({ kind: 'member' as const, id })));
  }
  function key(e: KeyboardEvent & { currentTarget: HTMLInputElement }) {
    if (e.key === 'ArrowDown' && rows.length) {
      e.preventDefault();
      active = active < 0 ? 0 : (active + 1) % rows.length;
    } else if (e.key === 'ArrowUp' && rows.length) {
      e.preventDefault();
      active = active < 0 ? rows.length - 1 : (active - 1 + rows.length) % rows.length;
    } else if (e.key === 'Enter') {
      e.preventDefault();
      if (active >= 0 && rows[active]) pick(rows[active]);
      else addTyped();
    } else if (e.key === 'Backspace' && !typed && chips.length && ids.length === 1) {
      remove(chips[chips.length - 1].caver);
    } else if (e.key === 'Escape') {
      typed = '';
      adding = false;
      e.currentTarget.blur();
    }
  }
</script>

<div class="team" class:compact>
  {#each chips as c (c.caver)}
    {@const part = c.on < c.of}
    <span class="chip" class:written={c.written} class:part class:open={editing === c.caver} title={part ? `On ${c.on} of ${c.of} picked trips` : c.written ? 'Written on the trip; becomes a caver of this cave when the team is changed' : popup ? 'Role on this trip' : 'Pick them to set their role (Shift adds)'}>
      <button class="who" onclick={(e) => chipClick(e, c)}>{c.name}{#if c.role === null}<span class="role"> · various</span>{:else if c.role}<span class="role"> · {roleLabel(c.role)}</span>{/if}{#if part}<span class="role"> {c.on} of {c.of}</span>{/if}</button>
      {#if part}<button class="x" aria-label="Put {c.name} on the other picked trips too" title="Add to the rest" onclick={() => addToRest(c)}><Plus size={12} /></button>{/if}
      <button class="x" aria-label="Take {c.name} off {ids.length > 1 ? 'these trips' : 'this trip'}" onclick={() => remove(c.caver)}><X size={12} /></button>
    </span>
  {/each}
  {#if popup && editingChip}
    <div class="roles" role="group" aria-label="Role of {editingChip.name}">
      <b>{editingChip.name}</b>
      <div class="four">
        {#each ROLE_LABELS as [r, label] (r)}
          <button class:on={editingChip.role === r} aria-pressed={editingChip.role === r} onclick={() => setRole(editingChip.role === r ? '' : r)}>{label}</button>
        {/each}
      </div>
      <input value={editingChip.role === null || ROLE_LABELS.some(([r]) => r === editingChip.role) ? '' : editingChip.role} placeholder={editingChip.role === null ? 'various' : 'Other: rigging, survey lead…'} aria-label="Another role" onchange={(e) => setRole(e.currentTarget.value)} />
      <div class="end">
        <button
          onclick={() => {
            remove(editingChip.caver);
            editing = '';
          }}>Remove from {ids.length > 1 ? 'these trips' : 'trip'}</button
        >
        <button class="ok" onclick={() => (editing = '')}>Done</button>
      </div>
    </div>
  {/if}
  {#if !compact || adding}
    <input
      value={typed}
      oninput={(e) => {
        typed = e.currentTarget.value;
        active = -1;
      }}
      onfocus={() => (focused = true)}
      onblur={() => {
        focused = false;
        if (compact && !typed.trim()) adding = false;
      }}
      onkeydown={key}
      placeholder={chips.length ? (ids.length > 1 ? 'Add to all' : 'Add someone') : 'Who was on the trip?'}
      aria-label="Add a team member"
      autocomplete="off"
      autocapitalize="words"
    />
  {:else}
    <button class="add" onclick={() => (adding = true)}><Plus size={12} /> {ids.length > 1 ? 'Add to all' : 'Add'}</button>
  {/if}
  {#if rows.length}
    <ul class="list" role="listbox" aria-label="Known cavers">
      {#each rows as r, i (r.key + '|' + r.from)}
        {#if i === 0 && !r.from && !r.isNew}<li class="head" role="presentation">This cave</li>{/if}
        {#if r.from && (i === 0 || !rows[i - 1].from)}<li class="head" role="presentation">Other caves</li>{/if}
        <li
          role="option"
          aria-selected={i === active}
          class:on={i === active}
          onpointerdown={(e) => {
            e.preventDefault(); // keeps the field focused
            pick(r);
          }}
        >
          {r.isNew ? `Add “${r.name}” as a new caver` : r.name}{#if r.from}<span class="from">{r.from}</span>{:else if r.trips}<span class="from">{r.trips} {r.trips === 1 ? 'trip' : 'trips'}</span>{/if}
        </li>
      {/each}
    </ul>
  {/if}
  {#if message}<span class="msg" role="alert">{message}</span>{/if}
</div>

<style>
  .team { position: relative; display: flex; flex-wrap: wrap; align-items: center; gap: 4px; min-width: 200px; }
  .chip { display: inline-flex; align-items: center; gap: 2px; padding: 1px 2px 1px 8px; border-radius: var(--sq, 999px); background: var(--panel-2); border: 1px solid var(--line); font-size: var(--small, 12px); white-space: nowrap; }
  .chip.written { color: var(--muted); border-style: dashed; }
  .chip.open { border-color: var(--accent); }
  .chip .who { padding: 0; border: 0; background: none; color: inherit; font: inherit; cursor: pointer; }
  .chip .role { color: var(--muted); }
  .chip .x { display: inline-grid; place-items: center; width: 18px; height: 18px; padding: 0; border: 0; border-radius: 50%; background: transparent; color: inherit; cursor: pointer; }
  .roles { flex-basis: 100%; display: flex; flex-direction: column; gap: 6px; padding: 8px; border: 1px solid var(--line); border-radius: var(--sq, 8px); background: var(--panel); }
  .roles .four { display: grid; grid-template-columns: repeat(3, 1fr); gap: 4px; }
  .roles button { font: inherit; padding: 6px 4px; border: 1px solid var(--line); border-radius: var(--sq, 6px); background: var(--panel-2); color: var(--text); cursor: pointer; }
  .roles button.on, .roles button.ok { background: var(--accent); border-color: var(--accent); color: #fff; }
  .roles .end { display: flex; justify-content: space-between; gap: 6px; }
  .list li.head { padding: 4px 8px 2px; font-size: var(--small, 10px); text-transform: uppercase; letter-spacing: 0.06em; color: var(--muted); cursor: default; }
  input { flex: 1 1 120px; min-width: 100px; font: inherit; padding: 3px 6px; border: 1px solid var(--line); border-radius: var(--sq, 6px); }
  .list { position: absolute; z-index: 70; top: 100%; left: 0; right: 0; margin: 2px 0 0; padding: 2px 0; list-style: none; max-height: 220px; overflow-y: auto; background: var(--panel); border: 1px solid var(--line); border-radius: var(--sq, 6px); box-shadow: 0 4px 14px rgba(0, 0, 0, 0.25); }
  .list li { display: flex; justify-content: space-between; gap: 8px; padding: 6px 8px; cursor: pointer; font-size: var(--fs, 13px); }
  .list li.on { background: var(--accent); color: #fff; }
  .from { color: var(--muted); font-size: var(--small, 11px); }
  .list li.on .from { color: inherit; opacity: 0.8; }
  .msg { flex-basis: 100%; font-size: var(--small, 11px); color: var(--warn); }
  .chip.part { border-style: dashed; }
  .team.compact { flex-wrap: wrap; align-content: center; max-height: calc(var(--ribbon-body) - 2px); max-width: 360px; overflow: hidden; }
  .add { display: inline-flex; align-items: center; gap: 2px; font: inherit; font-size: var(--small, 12px); padding: 1px 8px; border: 1px dashed var(--line); border-radius: var(--sq, 999px); background: none; color: var(--muted); cursor: pointer; }
</style>
