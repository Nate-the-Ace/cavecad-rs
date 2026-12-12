<script lang="ts">
  // A trip's team as chips (the trip sheet and the Notebook's trip header). Typing suggests known cavers: this cave's
  // first, the ones on recent trips first and not those already on the trip, then cavers from the other caves on this
  // device (lib/caver-index.ts), each with its cave's name in grey. Tap picks one; the arrow keys choose one for Enter.
  // Enter with none chosen adds a caver whose name is exactly what was typed, else the typed text as a new caver (never a
  // suggestion that only starts with it: Enter on "Ana" is not Ana Ruiz). Text typed and not yet added is added when the
  // sheet's Done is tapped (`flush`), so it is never lost. A name nobody has is offered as "Add …" and makes a new caver
  // in this cave; a name from another cave makes a caver here
  // with that name (the same id, if the caves were ever synced). × takes that person off this trip. Tapping a chip opens
  // that person's role on the trip: Instruments, Book, Sketch, Point, Photographer (a photo taken on the trip is theirs),
  // or another typed in (MemberRole is free text; "photo" typed in is kept as photographer).
  // A trip whose team is only written (an older cave) shows grey chips; its first change makes them cavers. Each change
  // is one undo step in `scope`.
  import { X } from '@lucide/svelte';
  import { cave, changed } from '../lib/cave.svelte';
  import { engine, type Scope } from '../lib/engine';
  import { allCavers, enterChoice, nameKey, suggestCavers, type CaverSuggestion, type IndexedCave } from '../lib/caver-index';
  import { shelf } from '../lib/shelf.svelte';

  let { trip, scope = 'notebook' }: { trip: string; scope?: Scope } = $props();

  /** The trip sheet's five roles (crates/cave-team `ROLES`); any other is typed ("photo" is kept as photographer). */
  const ROLES = ['instruments', 'book', 'sketch', 'point', 'photographer'];
  const ROLE_LABEL: Record<string, string> = { instruments: 'Instruments', book: 'Book', sketch: 'Sketch', point: 'Point', photographer: 'Photographer' };
  /** The caver whose role panel is open ('' for none). */
  let editing = $state('');
  let typed = $state('');
  let focused = $state(false);
  /** The suggestion chosen with the arrow keys (-1: none; Enter then adds what was typed). */
  let active = $state(-1);
  let message = $state('');
  let others = $state<IndexedCave[]>([]);
  allCavers()
    .then((c) => (others = c))
    .catch(() => {});

  const team = $derived.by(() => {
    void cave.version;
    try {
      return trip ? engine.tripTeam(trip) : [];
    } catch {
      return [];
    }
  });
  const here = $derived.by(() => {
    void cave.version;
    try {
      return engine.caverList();
    } catch {
      return [];
    }
  });
  const onTrip = $derived(new Set(team.map((m) => nameKey(m.name))));
  const editingMember = $derived(team.find((m) => m.caver === editing) ?? null);
  /** The rows under the field: the suggestions, and "Add …" for a typed name nobody has yet. */
  const rows = $derived.by<CaverSuggestion[]>(() => {
    if (!focused) return [];
    const list = suggestCavers(typed, here, others, onTrip, shelf.currentId);
    const key = nameKey(typed);
    if (key && !onTrip.has(key) && !list.some((s) => s.key === key)) list.push({ name: typed.trim(), key, from: '', isNew: true });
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
  function add(name: string) {
    if (name.trim()) done(engine.tripAddMember(trip, name.trim(), scope));
  }
  /** A suggestion picked: one of this cave's cavers goes on by id (a renamed caver, or two that share a name, are never
   * mixed up by matching names); a name from another cave or a new one by name. */
  function pick(r: CaverSuggestion) {
    if (r.id) done(engine.tripAddCaver(trip, r.id, scope));
    else add(r.name);
  }
  /** Adds what was typed (an exact name match, else a new caver). */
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
  const remove = (caver: string) => done(engine.tripRemoveMember(trip, caver, scope));
  function setRole(role: string) {
    if (editingMember) done(engine.tripSetRole(trip, editingMember.caver, role.trim(), scope));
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
    } else if (e.key === 'Backspace' && !typed && team.length) {
      remove(team[team.length - 1].caver);
    } else if (e.key === 'Escape') {
      typed = '';
      e.currentTarget.blur();
    }
  }
</script>

<div class="team">
  {#each team as m (m.caver)}
    <span class="chip" class:written={m.written} class:open={editing === m.caver} title={m.written ? 'Written on the trip; becomes a caver of this cave when the team is changed' : 'Role on this trip'}>
      <button class="who" onclick={() => (editing = editing === m.caver ? '' : m.caver)}>{m.name}{#if m.role}<span class="role"> · {m.role}</span>{/if}</button>
      <button class="x" aria-label="Take {m.name} off this trip" onclick={() => remove(m.caver)}><X size={12} /></button>
    </span>
  {/each}
  {#if editingMember}
    <div class="roles" role="group" aria-label="Role of {editingMember.name}">
      <b>{editingMember.name}</b>
      <div class="four">
        {#each ROLES as r (r)}
          <button class:on={editingMember.role === r} aria-pressed={editingMember.role === r} onclick={() => setRole(editingMember.role === r ? '' : r)}>{ROLE_LABEL[r]}</button>
        {/each}
      </div>
      <input
        value={ROLES.includes(editingMember.role) ? '' : editingMember.role}
        placeholder="Other: rigging, survey lead…"
        aria-label="Another role"
        onchange={(e) => setRole(e.currentTarget.value)}
      />
      <div class="end">
        <button
          onclick={() => {
            remove(editingMember.caver);
            editing = '';
          }}>Remove from trip</button
        >
        <button class="ok" onclick={() => (editing = '')}>Done</button>
      </div>
    </div>
  {/if}
  <input
    value={typed}
    oninput={(e) => {
      typed = e.currentTarget.value;
      active = -1;
    }}
    onfocus={() => (focused = true)}
    onblur={() => (focused = false)}
    onkeydown={key}
    placeholder={team.length ? 'Add someone' : 'Who was on the trip?'}
    aria-label="Add a team member"
    autocomplete="off"
    autocapitalize="words"
  />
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
  .chip { display: inline-flex; align-items: center; gap: 2px; padding: 1px 2px 1px 8px; border-radius: 999px; background: var(--panel-2); border: 1px solid var(--line); font-size: 12px; white-space: nowrap; }
  .chip.written { color: var(--muted); border-style: dashed; }
  .chip.open { border-color: var(--accent); }
  .chip .who { padding: 0; border: 0; background: none; color: inherit; font: inherit; cursor: pointer; }
  .chip .role { color: var(--muted); }
  .chip .x { display: inline-grid; place-items: center; width: 18px; height: 18px; padding: 0; border: 0; border-radius: 50%; background: transparent; color: inherit; cursor: pointer; }
  .roles { flex-basis: 100%; display: flex; flex-direction: column; gap: 6px; padding: 8px; border: 1px solid var(--line); border-radius: 8px; background: var(--panel); }
  .roles .four { display: grid; grid-template-columns: repeat(3, 1fr); gap: 4px; }
  .roles button { font: inherit; padding: 6px 4px; border: 1px solid var(--line); border-radius: 6px; background: var(--panel-2); color: var(--text); cursor: pointer; }
  .roles button.on, .roles button.ok { background: var(--accent); border-color: var(--accent); color: #fff; }
  .roles .end { display: flex; justify-content: space-between; gap: 6px; }
  .list li.head { padding: 4px 8px 2px; font-size: 10px; text-transform: uppercase; letter-spacing: 0.06em; color: var(--muted); cursor: default; }
  input { flex: 1 1 120px; min-width: 100px; font: inherit; }
  .list { position: absolute; z-index: 70; top: 100%; left: 0; right: 0; margin: 2px 0 0; padding: 2px 0; list-style: none; max-height: 220px; overflow-y: auto; background: var(--panel); border: 1px solid var(--line); border-radius: 6px; box-shadow: 0 4px 14px rgba(0, 0, 0, 0.25); }
  .list li { display: flex; justify-content: space-between; gap: 8px; padding: 6px 8px; cursor: pointer; font-size: 13px; }
  .list li.on { background: var(--accent); color: #fff; }
  .from { color: var(--muted); font-size: 11px; }
  .list li.on .from { color: inherit; opacity: 0.8; }
  .msg { flex-basis: 100%; font-size: 11px; color: var(--warn); }
</style>
