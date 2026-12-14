<script lang="ts">
  // The Cavers panel: everyone who has been on a trip in this cave, with how many trips, their roles and the first and
  // last trip dates, plus everyone who edited the cave (the file's people) marked "edited" (every editor, a guest still
  // called "Laptop" too). Derived from the cave each time (crates/cave-team `contributors`); nothing extra is stored.
  // Pick a caver (Shift or Ctrl/Cmd for several; on the phone each tap adds) to change the Name and Note, straight from
  // the property registry (lib/property-defs.ts). Merge folds a misspelt caver into the right one, every trip moving:
  // "like Ana Ruiz? · Merge" beside a look-alike name does it in one tap, and with two cavers picked "Merge 2 cavers"
  // keeps the one with more trips. The panel keeps its own Undo and Redo (scope `cavers`). On the phone it is a view of
  // the Notebook tab (components/PhoneNotebook.svelte).
  import { untrack, type Snippet } from 'svelte';
  import { Merge } from '@lucide/svelte';
  import PanelUndo from '../components/PanelUndo.svelte';
  import CommonProps from '../components/CommonProps.svelte';
  import { cave, changed } from '../lib/cave.svelte';
  import { engine, loadEngine, type CaverRow } from '../lib/engine';
  import { phone } from '../lib/phone.svelte';
  import { loadSubjects } from '../lib/property-defs';
  import { caverFocus } from '../lib/caver-focus.svelte';

  let { compact = false, lead }: { compact?: boolean; lead?: Snippet } = $props();

  let ready = $state(false);
  loadEngine().then(() => (ready = true));
  const rows = $derived.by<CaverRow[]>(() => {
    void cave.version;
    if (!ready) return [];
    try {
      return engine.caverList();
    } catch {
      return [];
    }
  });
  let picked = $state<string[]>([]);
  // a caver merged away or undone out of existence is no longer picked
  $effect(() => {
    const live = new Set(rows.map((r) => r.id).filter((id): id is string => !!id));
    untrack(() => {
      if (picked.some((id) => !live.has(id))) picked = picked.filter((id) => live.has(id));
    });
  });
  // a member's Cavers action: pick that caver here and bring their row into view
  $effect(() => {
    const id = caverFocus.id;
    if (!id || !rows.some((r) => r.id === id)) return;
    untrack(() => {
      picked = [id];
      caverFocus.id = '';
      queueMicrotask(() => document.querySelector(`[data-caver="${CSS.escape(id)}"]`)?.scrollIntoView({ block: 'nearest' }));
    });
  });
  const subjects = $derived.by(() => {
    void cave.version;
    return ready && picked.length ? loadSubjects({ stations: [], shots: [], drawn: [], cavers: picked }) : [];
  });
  /** Two cavers picked: the one with more trips is kept (as many: the first picked). */
  const pair = $derived.by(() => {
    if (picked.length !== 2) return null;
    const both = picked.map((id) => rows.find((r) => r.id === id)).filter((r): r is CaverRow => !!r);
    if (both.length !== 2) return null;
    const [a, b] = both;
    return b.trips > a.trips ? { keep: b, fold: a } : { keep: a, fold: b };
  });
  let message = $state('');
  const count = $derived(rows.filter((r) => r.id).length);

  function pick(r: CaverRow, e: MouseEvent) {
    if (!r.id) return;
    const id = r.id;
    const many = phone.on || e.shiftKey || e.metaKey || e.ctrlKey;
    picked = many ? (picked.includes(id) ? picked.filter((x) => x !== id) : [...picked, id]) : [id];
  }
  /** Folds `from` into `into`: every trip of `from` moves (crates/cave-team `merge`); one Undo step here. */
  function merge(from: string, into: string) {
    const r = engine.caverMerge(from, into);
    message = r === 'ok' ? '' : r.replace(/^error: /, '');
    if (r !== 'ok') return;
    picked = [into];
    changed();
  }
  function onKey(e: KeyboardEvent) {
    if (!(e.ctrlKey || e.metaKey) || e.key.toLowerCase() !== 'z') return;
    e.preventDefault();
    if (e.shiftKey ? engine.redo('cavers') : engine.undo('cavers')) changed();
  }
  const day = (d: string): string => d || '—';
  const plural = (n: number, one: string, many: string) => `${n} ${n === 1 ? one : many}`;
</script>

<!-- svelte-ignore a11y_no_noninteractive_element_interactions: the panel takes Ctrl/Cmd+Z for its own history -->
<div class="panel" class:compact role="region" aria-label="Cavers" tabindex="-1" onkeydown={onKey}>
  <div class="bar">
    {#if lead}{@render lead()}{/if}
    <PanelUndo scope="cavers" label="in Cavers" />
    <span class="where">{plural(count, 'caver', 'cavers')}</span>
    <span class="grow"></span>
    {#if pair}<button onclick={() => merge(pair.fold.id!, pair.keep.id!)} title="Keeps {pair.keep.name}; every trip of {pair.fold.name} moves to them (Undo brings it back)"><Merge size={14} /> Merge 2 cavers</button>{/if}
  </div>
  <div class="body">
    {#if !rows.length}
      <p class="empty">No cavers yet. Add people to a trip's Team (the Notebook, or the trip sheet: on the phone Survey &gt; More &gt; Edit trip) and they are listed here.</p>
    {:else}
      <table>
        <thead><tr><th>Caver</th><th class="num">Trips</th>{#if !compact}<th>Roles</th><th>First trip</th>{/if}<th>Last trip</th></tr></thead>
        <tbody>
          {#each rows as r (r.id ?? `edited:${r.name}`)}
            <tr class:on={!!r.id && picked.includes(r.id)} data-caver={r.id ?? ''}>
              <td>
                {#if r.id}<button class="name" onclick={(e) => pick(r, e)}>{r.name}</button>{:else}<span class="name only">{r.name}</span>{/if}
                {#if r.edited}<span class="tag" title="Edited this cave in CaveCAD">edited</span>{/if}
                {#if r.like && r.id}<button class="like" onclick={() => merge(r.id!, r.like!)} title="Merge {r.name} into {r.like_name}: every trip moves (Undo brings it back)">like {r.like_name}? · Merge</button>{/if}
                {#if r.note}<span class="note">{r.note}</span>{/if}
              </td>
              <td class="num">{r.trips || ''}</td>
              {#if !compact}<td class="roles">{r.roles.join(', ') || '—'}</td><td class="when">{day(r.first)}</td>{/if}
              <td class="when">{day(r.last)}</td>
            </tr>
          {/each}
        </tbody>
      </table>
    {/if}
  </div>
  {#if pair}<p class="msg">Merge keeps “{pair.keep.name}” and moves {pair.fold.name}'s {plural(pair.fold.trips, 'trip', 'trips')} to them.</p>{/if}
  {#if subjects.length}
    <div class="props"><CommonProps {subjects} undo={false} /></div>
  {/if}
  {#if message}<p class="msg" role="alert">{message}</p>{/if}
</div>

<style>
  .panel { display: flex; flex-direction: column; height: 100%; min-height: 0; outline: none; }
  .bar { display: flex; align-items: center; gap: 6px; padding: 4px 6px; border-bottom: 1px solid var(--line); flex: none; }
  .bar button { display: inline-flex; align-items: center; gap: 4px; }
  .where { font-size: 12px; color: var(--muted); }
  .grow { flex: 1; }
  .body { flex: 1; min-height: 0; overflow: auto; padding: 4px 6px; }
  table { width: 100%; border-collapse: collapse; font-size: 12px; }
  th { text-align: left; font-weight: 600; color: var(--muted); padding: 2px 4px; border-bottom: 1px solid var(--line); }
  td { padding: 3px 4px; border-bottom: 1px solid var(--line); vertical-align: top; }
  tr.on td { background: color-mix(in srgb, var(--accent) 18%, transparent); }
  .num { text-align: right; font-variant-numeric: tabular-nums; }
  .when { white-space: nowrap; color: var(--muted); }
  .roles { color: var(--muted); }
  .name { padding: 0; border: 0; background: none; color: var(--text); font: inherit; font-weight: 600; cursor: pointer; text-align: left; }
  .name.only { font-weight: 400; }
  .note { display: block; color: var(--muted); font-size: 11px; }
  .tag { margin-left: 4px; padding: 0 4px; border-radius: 3px; font-size: 10px; background: var(--panel-2); border: 1px solid var(--line); }
  .like { margin-left: 6px; padding: 0 6px; border: 1px solid var(--warn); border-radius: 10px; background: none; color: var(--warn); font: inherit; font-size: 11px; cursor: pointer; }
  .props { flex: none; border-top: 1px solid var(--line); padding: 6px; max-height: 45%; overflow: auto; }
  .empty, .msg { font-size: 12px; color: var(--muted); margin: 6px; }
  .compact .bar { min-height: var(--p-hit, 40px); }
</style>
