<script lang="ts">
  // The Aliases window: every function of the app on the left, the shortcuts of the chosen one on the right. A person
  // gives a function letters to type (L, WALL) or keys to press, and may set some of its options to start with (Line
  // with Type = Wall). Changes are kept as they are made and follow the account (lib/aliases.svelte.ts).
  import { inHere } from '../lib/where';
  import { Search, X, Plus, Undo2 } from '@lucide/svelte';
  import { untrack } from 'svelte';
  import { aliases, putShortcut, removeShortcut, resetAliases, restoreShortcut } from '../lib/aliases.svelte';
  import { comboLabel, describe, effective, newId, normalizeAlias, normalizeTyped, removedDefaults, type FunctionDef, type Shown } from '../lib/aliases.ts';
  import { buildCatalog, GROUP_ORDER } from '../lib/function-catalog.ts';
  import { optionsFor } from '../lib/commands.ts';
  import { cave } from '../lib/cave.svelte';
  import { engine, loadEngine } from '../lib/engine';
  import { fillDefs } from '../lib/fills';
  import { PANELS } from '../lib/workspace.svelte';
  import { account } from '../lib/account.svelte';
  import { signedInPhase } from '../lib/gates';
  import { capabilitiesFor, panelAllowed } from '../lib/capabilities';
  import AliasRow from './AliasRow.svelte';

  const mac = typeof navigator !== 'undefined' && /Mac|iPhone|iPad/.test(navigator.platform);
  /** Functions whose shortcuts name one this version does not have are listed under this. */
  const UNKNOWN = 'Not in this version';

  let catalog = $state.raw<FunctionDef[]>([]);
  $effect(() => {
    if (!aliases.open) return;
    void cave.version; // the caver's own fills change with the cave
    const units = cave.units;
    const caps = capabilitiesFor(account.phase, account.member?.role);
    loadEngine().then(() => {
      catalog = buildCatalog({
        lineGroups: engine.drawToolGroups(),
        fills: fillDefs(),
        customFills: engine.patternLibrary().fills.map((f) => f.name),
        symbols: engine.symbols(),
        panels: Object.entries(PANELS).filter(([id]) => panelAllowed(id, caps)).map(([id, p]) => ({ id, title: p.title })),
        optionsFor,
        show: (def, v) => (def.kind === 'range' ? def.show(v, units) : String(v)),
      });
    });
  });

  const list = $derived(effective(aliases.stored));
  const byFn = $derived.by(() => {
    const m = new Map<string, Shown[]>();
    for (const s of list) m.set(s.fn, [...(m.get(s.fn) ?? []), s]);
    // a person's own come first (newest on top, right under the Add button), then CaveCAD's in their shipped order
    for (const [fn, rows] of m) m.set(fn, [...rows.filter((s) => s.origin === 'mine').reverse(), ...rows.filter((s) => s.origin !== 'mine')]);
    return m;
  });
  /** The catalogue, and after it any function a kept shortcut names that this version does not have. */
  const functions = $derived.by(() => {
    if (!catalog.length) return [];
    const have = new Set(catalog.map((f) => f.id));
    const missing = [...byFn.keys()].filter((id) => !have.has(id)).map((id): FunctionDef => ({ id, label: id, group: UNKNOWN, hint: 'A shortcut kept from a newer version of CaveCAD. It is carried as it is and runs again where that function exists.', options: [] }));
    return [...catalog, ...missing];
  });

  let query = $state('');
  let show = $state<'all' | 'set' | 'mine'>('all');
  let selected = $state('draw.line');
  /** The shortcut added a moment ago: its alias field takes the typing. */
  let fresh = $state('');
  let confirmReset = $state(false);
  let searchBox = $state<HTMLInputElement>();

  const words = (f: FunctionDef, mine: Shown[]) =>
    [f.label, f.group, ...mine.map((s) => s.alias), ...mine.map((s) => comboLabel(s.keys, mac)), ...mine.map((s) => describe(s, catalog))].join(' ').toLowerCase();
  const visible = $derived.by(() => {
    const q = query.trim().toLowerCase();
    const typed = normalizeAlias(query);
    return functions.filter((f) => {
      const mine = byFn.get(f.id) ?? [];
      if (show === 'set' && !mine.length) return false;
      if (show === 'mine' && !mine.some((s) => s.origin !== 'default') && !removedDefaults(aliases.stored).some((r) => r.fn === f.id)) return false;
      return !q || words(f, mine).includes(q) || (!!typed && mine.some((s) => s.alias.startsWith(typed)));
    });
  });
  const groups = $derived([...GROUP_ORDER, UNKNOWN].map((g) => ({ name: g, items: visible.filter((f) => f.group === g) })).filter((g) => g.items.length));
  const current = $derived(functions.find((f) => f.id === selected));
  const rows = $derived(byFn.get(selected) ?? []);
  const gone = $derived(removedDefaults(aliases.stored).filter((s) => s.fn === selected));
  const changes = $derived(aliases.stored.mine.length + aliases.stored.removed.length);
  const member = $derived(signedInPhase(account.phase));

  // the function shown stays one that is listed: a search that hides it moves to the first match
  $effect(() => {
    if (visible.length && !visible.some((f) => f.id === selected)) selected = visible[0].id;
  });

  $effect(() => {
    if (!aliases.open) return;
    untrack(() => {
      query = '';
      show = 'all';
      confirmReset = false;
      fresh = '';
    });
    queueMicrotask(() => searchBox?.focus());
  });

  function add() {
    const id = newId(list, list.length + 1);
    putShortcut({ id, fn: selected, alias: '', keys: '', options: {} });
    fresh = id;
  }

  function close() {
    // one added and never given an alias or keys runs nothing: it is not kept
    for (const s of aliases.stored.mine) if (s.id.startsWith('u.') && !s.alias && !s.keys) removeShortcut(s.id);
    aliases.open = false;
  }

  function onkeydown(e: KeyboardEvent) {
    if (e.key === 'Escape') {
      e.stopPropagation();
      if (query && document.activeElement === searchBox) query = '';
      else close();
    }
  }
</script>

{#if aliases.open}
  <div class="veil" role="presentation" onclick={close}>
    <div class="box" role="dialog" aria-modal="true" aria-label="Aliases and shortcuts" tabindex="-1" onclick={(e) => e.stopPropagation()} {onkeydown}>
      <header>
        <h2>Aliases and shortcuts</h2>
        <span class="grow"></span>
        <button class="x" onclick={close} aria-label="Close"><X size={18} /></button>
      </header>

      <div class="body">
        <aside>
          <div class="find">
            <Search size={15} />
            <input bind:this={searchBox} type="search" placeholder="Find a function or an alias" aria-label="Find a function or an alias" bind:value={query} />
          </div>
          <div class="seg" role="group" aria-label="Which functions to list">
            <button class:pressed={show === 'all'} aria-pressed={show === 'all'} onclick={() => (show = 'all')}>All</button>
            <button class:pressed={show === 'set'} aria-pressed={show === 'set'} onclick={() => (show = 'set')}>With shortcuts</button>
            <button class:pressed={show === 'mine'} aria-pressed={show === 'mine'} onclick={() => (show = 'mine')}>Changed by you</button>
          </div>
          <div class="list" role="listbox" aria-label="Functions">
            {#each groups as g (g.name)}
              <div class="group">{g.name}</div>
              {#each g.items as f (f.id)}
                {@const mine = byFn.get(f.id) ?? []}
                <button class="fn" class:on={f.id === selected} role="option" aria-selected={f.id === selected} onclick={() => ((selected = f.id), (fresh = ''))}>
                  <span class="label">{f.label}</span>
                  <span class="chips">
                    {#each mine.slice(0, 4) as s (s.id)}
                      {#if s.alias}<span class="chip" class:mine={s.origin !== 'default'}>{s.alias}</span>{/if}
                      {#if s.keys}<span class="chip key" class:mine={s.origin !== 'default'}>{comboLabel(s.keys, mac)}</span>{/if}
                    {/each}
                    {#if mine.length > 4}<span class="more">+{mine.length - 4}</span>{/if}
                  </span>
                </button>
              {/each}
            {:else}
              <p class="empty">{catalog.length ? 'Nothing matches' : 'Loading…'}</p>
            {/each}
          </div>
        </aside>

        <section>
          {#if current}
            <div class="head">
              <div>
                <div class="crumb">{current.group}</div>
                <h3 title={current.hint || undefined}>{current.label}</h3>
                {#if current.group !== UNKNOWN}<p class="hint byname" title="Typing the full name then Space or Enter always runs it">Full name <b>{normalizeTyped(current.label)}</b>{#if list.some((s) => s.alias === normalizeTyped(current.label) && s.fn !== current.id)} <span class="warn">An alias spelled the same runs something else, and wins.</span>{/if}</p>{/if}
              </div>
              <button class="go" onclick={add}><Plus size={15} /> Add a shortcut</button>
            </div>
            <div class="cards">
              {#each rows as s (s.id)}
                <AliasRow shortcut={s} fn={current.group === UNKNOWN ? undefined : current} {list} {catalog} {mac} focus={s.id === fresh} />
              {:else}
                <p class="empty">No shortcuts</p>
              {/each}
              {#each gone as s (s.id)}
                <p class="gone">
                  You removed CaveCAD's shortcut <b>{[s.alias, comboLabel(s.keys, mac)].filter(Boolean).join(' / ')}</b> ({describe(s, catalog)}).
                  <button class="take" onclick={() => restoreShortcut(s.id)}><Undo2 size={13} /> Put it back</button>
                </p>
              {/each}
            </div>
          {/if}
        </section>
      </div>

      <footer>
        <span class="sync">{member ? 'Kept with your account' : `Kept ${inHere()}`}</span>
        <span class="grow"></span>
        {#if confirmReset}
          <span class="ask">Forget your {changes} {changes === 1 ? 'change' : 'changes'} and go back to CaveCAD's own set?</span>
          <button class="danger" onclick={() => (resetAliases(), (confirmReset = false))}>Reset</button>
          <button onclick={() => (confirmReset = false)}>Keep them</button>
        {:else}
          <button disabled={!changes} onclick={() => (confirmReset = true)}>Reset all…</button>
          <button class="go" onclick={close}>Done</button>
        {/if}
      </footer>
    </div>
  </div>
{/if}

<style>
  .veil { position: fixed; inset: 0; background: rgba(0, 0, 0, 0.5); display: grid; place-items: center; z-index: 50; }
  .box { width: min(1000px, 96vw); height: min(700px, 92vh); background: var(--panel); color: var(--text); border: 1px solid var(--line); border-radius: var(--sq, 10px); display: flex; flex-direction: column; outline: none; overflow: hidden; }
  header { display: flex; align-items: stretch; flex: none; height: 38px; padding: 0 0 0 14px; border-bottom: 1px solid var(--line); background: var(--bg); }
  h2 { margin: 0; align-self: center; font-size: 16px; }
  .grow { flex: 1; }
  .x { display: grid; place-items: center; width: 38px; padding: 0; border: 0; border-left: 1px solid var(--line); background: none; color: var(--muted); cursor: pointer; }
  .x:hover { background: var(--panel-2); color: var(--text); }
  .body { flex: 1; min-height: 0; display: grid; grid-template-columns: minmax(260px, 340px) 1fr; }
  aside { display: flex; flex-direction: column; border-right: 1px solid var(--line); min-height: 0; background: var(--panel); }
  .find { display: flex; align-items: center; gap: 8px; flex: none; height: 38px; padding: 0 12px; border-bottom: 1px solid var(--line); background: var(--field); color: var(--muted); }
  .find input { flex: 1; min-width: 0; font: inherit; font-size: var(--fs, 13px); padding: 6px 0; border: 0; outline: none; background: none; color: var(--text); }
  .find:focus-within { box-shadow: inset 0 0 0 2px var(--accent); }
  .seg { display: flex; flex: none; height: calc(var(--row) + 4px); border-bottom: 1px solid var(--line); }
  .seg button { flex: 1 1 auto; font-size: var(--fs); padding: 0 6px; border: 0; background: none; color: var(--muted); cursor: pointer; white-space: nowrap; }
  .seg button + button { border-left: 1px solid var(--line); }
  .seg button.pressed { background: var(--accent); color: var(--on-accent); font-weight: 600; }
  .list { flex: 1; overflow-y: auto; }
  .group { position: sticky; top: 0; z-index: 1; padding: 5px 12px; border-bottom: 1px solid var(--line); font-size: 13px; font-weight: 500; color: var(--muted); background: var(--bg); }
  .fn { display: flex; align-items: center; gap: 8px; width: 100%; min-height: calc(var(--row) + 2px); padding: 0 12px; border: 0; border-bottom: 1px solid var(--line); background: none; color: var(--text); font-size: var(--fs); text-align: left; cursor: pointer; }
  .fn:hover { background: var(--panel-2); }
  .fn.on { background: var(--accent-bg); color: var(--text-strong); box-shadow: var(--lit); }
  .label { flex: none; max-width: 60%; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .chips { flex: 1; min-width: 0; display: flex; justify-content: flex-end; gap: 3px; overflow: hidden; }
  .chip { flex: none; font-family: var(--mono); font-size: var(--small, 11px); padding: 0 5px; border: 1px solid var(--line); border-radius: var(--sq, 4px); background: var(--panel); color: var(--text); line-height: 17px; }
  .chip.key { color: var(--muted); }
  .chip.mine { border-color: var(--accent); }
  .more { flex: none; font-size: var(--small, 11px); color: var(--muted); line-height: 19px; }
  section { min-width: 0; min-height: 0; display: flex; flex-direction: column; }
  .head { display: flex; align-items: stretch; justify-content: space-between; gap: 12px; padding: 0 0 0 14px; border-bottom: 1px solid var(--line); }
  .crumb { padding-top: 8px; font-size: 13px; color: var(--muted); }
  h3 { margin: 1px 0 3px; font-size: 18px; color: var(--text-strong); }
  .hint { margin: 0; font-size: var(--fs, 13px); color: var(--muted); max-width: 46em; }
  .byname { margin-top: 4px; font-size: var(--small, 12px); }
  .byname b { font-family: var(--mono); color: var(--text); }
  .warn { color: var(--warn); }
  .cards { flex: 1; overflow-y: auto; display: flex; flex-direction: column; }
  .empty { margin: 8px 12px; font-size: var(--fs, 13px); color: var(--muted); }
  .gone { margin: 0; font-size: var(--small, 12px); color: var(--muted); display: flex; align-items: center; gap: 8px; flex-wrap: wrap; }
  .gone b { font-family: var(--mono); color: var(--text); }
  footer { display: flex; align-items: stretch; flex: none; height: 38px; padding-left: 14px; border-top: 1px solid var(--line); }
  .sync, .ask { font-size: var(--small, 12px); color: var(--muted); }
  .ask { color: var(--text); }
  button { font: inherit; }
  footer button, .go, .take { display: inline-flex; align-items: center; justify-content: center; gap: 6px; padding: 0 16px; border: 0; border-left: 1px solid var(--line); background: none; color: var(--text); font-size: var(--fs); font-weight: 600; cursor: pointer; }
  .head > div { padding-bottom: 8px; }
  .sync, .ask { align-self: center; }
  .gone, .cards .empty { padding: 8px 14px; border-bottom: 1px solid var(--line); }
  .take { min-height: var(--row); padding: 0 10px; border: 1px solid var(--line); }
  footer button:disabled { opacity: 0.5; cursor: default; }
  .go, footer button.go { background: var(--accent); color: var(--on-accent); }
  footer button.danger { background: var(--danger); color: #fff; }
</style>
