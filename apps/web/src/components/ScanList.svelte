<script lang="ts">
  // The Scans panel's list (Nathan, 2026-12-31): a page is under the one trip it goes with or, with no trip yet, in its
  // folder; the page on show has its sketches under it. A page's jobs (complete, hide, reveal, delete) are in its
  // right-click menu, held for on a touch screen, and act on every picked page. Rows come from lib/scan-list.ts.
  import { Activity, AlertTriangle, Check, ChevronDown, ChevronRight, CircleDashed, Clock, CloudUpload, EyeOff, Folder, Map as MapIcon, Move, NotebookText, RectangleVertical, Scissors, Search, X } from '@lucide/svelte';
  import { tick } from 'svelte';
  import ScanReveal from './ScanReveal.svelte';
  import { onServer as caveOnServer, pages } from '../lib/cave-pages.svelte';
  import { cave, changed, setPicks, type PickKind } from '../lib/cave.svelte';
  import { openContextMenu, type MenuEntry } from '../lib/context-menu.svelte';
  import { isDesktop } from '../lib/desktop';
  import { engine, type ScanSketch, type SketchKind } from '../lib/engine';
  import { listClick, menuIds } from '../lib/pick-run';
  import { inOrder, sketchTitle, stateWords } from '../lib/place-words';
  import { MOVED_M, pickSketch, place, turnTo, watching } from '../lib/place.svelte';
  import { loadSubjects, writeById } from '../lib/property-defs';
  import { deleteAsked, takeOut } from '../lib/scan-folders.svelte';
  import { fileOrder, listRows, type ListRow } from '../lib/scan-list';
  import { osOf, revealLabel } from '../lib/scan-location';
  import { filesUnder, foldersOf } from '../lib/scan-tree';
  import { notUploaded, scans, setFolders, toggleFolder, uploadLocal } from '../lib/scans.svelte';

  let { onpick }: { /** A page or sketch was chosen to look at. */ onpick?: () => void } = $props();
  let where = $state<ReturnType<typeof ScanReveal>>();
  let list = $state<HTMLDivElement>();
  let hiddenOpen = $state(false);

  const of = $derived.by(() => (void cave.version, engine.scanPageTrips()));
  const trips = $derived.by(() => (void cave.version, engine.notebookTrips().map((t) => ({ id: t.id, name: `${t.index + 1}. ${t.name || 'Untitled trip'}` }))));
  const done = $derived(new Set(place.done));
  const rows = $derived(listRows({ pages: scans.shown, trips, of, done, shut: new Set(scans.collapsed), find: place.find, hideDone: place.hideDone, on: scans.selected }));
  const order = $derived(fileOrder(rows));
  $effect(() => {
    place.order = order;
  });
  const homes = $derived(new Map(of.filter((p) => p.home && trips.some((t) => t.id === p.home)).map((p) => [p.path, p.home!])));
  const pickedPages = $derived(new Set(cave.picks.filter((p) => p.kind === 'scanpage').map((p) => p.id)));
  /** What a page's row says about its sketches. */
  const marks = $derived.by(() => {
    const out = new Map<string, { moved: boolean; waiting: boolean }>();
    for (const k of place.list) {
      const m = out.get(k.page) ?? { moved: false, waiting: false };
      out.set(k.page, { moved: m.moved || (k.moved ?? 0) >= MOVED_M, waiting: m.waiting || k.state.state === 'waiting' });
    }
    return out;
  });
  /** Pages shown here that the cave does not keep yet (read from a folder on this computer). */
  const local = $derived.by(() => {
    void scans.paths.length;
    void scans.hidden.length;
    void pages.list;
    return new Set(watching() ? [] : notUploaded());
  });

  // the page on show stays in sight as it changes, or moves in the list (its first station puts it under a trip)
  const at = $derived(rows.findIndex((r) => r.path === scans.selected));
  $effect(() => {
    void at;
    void scans.selected;
    void tick().then(() => list?.querySelector('.on')?.scrollIntoView({ block: 'nearest' }));
  });

  // ---- picking ----
  let anchor = '';
  function click(e: MouseEvent, path: string, from: string[]) {
    const hidden = from === scans.hidden;
    if (!from.includes(anchor)) anchor = path; // the run started in another list
    const toggle = e.metaKey || e.ctrlKey || place.several;
    const next = listClick(cave.picks, 'scanpage', from, anchor, path, { shift: e.shiftKey, toggle });
    if (!e.shiftKey) anchor = path;
    if (!hidden && !place.several) turnTo(path);
    setPicks(next as { kind: PickKind; id: string }[]);
    if (!hidden && !e.shiftKey && !toggle) onpick?.();
  }

  // ---- what the menus do ----
  function write(prop: string, paths: string[], value: boolean) {
    const r = writeById(prop, loadSubjects({ scanPages: paths }), value);
    scans.message = r.result.startsWith('error') ? r.result.replace(/^error: /, '') : r.said;
    changed();
  }
  const os = osOf(navigator.platform ?? '', navigator.userAgent ?? '');
  const many = (n: number) => `${n} pages`;
  const base = (p: string) => p.slice(p.lastIndexOf('/') + 1);
  const targets = (r: ListRow): string[] =>
    r.kind === 'file' ? menuIds(cave.picks, 'scanpage', order, r.path) : r.kind === 'trip' ? scans.shown.filter((p) => `trip:${homes.get(p)}` === r.path) : filesUnder(scans.shown.filter((p) => !homes.has(p)), r.path);
  const foldAll = (shut: boolean) => setFolders([...trips.map((t) => `trip:${t.id}`), ...foldersOf(scans.shown)], shut);

  function menu(x: number, y: number, r: ListRow, touch = false) {
    const [paths, page] = [targets(r), r.kind === 'file'];
    const [n, all] = [paths.length, paths.every((p) => done.has(p))];
    const items: MenuEntry[] = [{ heading: page && n > 1 ? many(n) : r.name }];
    if (!watching()) {
      items.push({ label: `Mark ${page ? (n > 1 ? `${many(n)} ` : '') : 'all '}${all ? 'incomplete' : 'complete'}`, run: () => write('scanpage.complete', paths, !all) });
      items.push({ label: page ? (n > 1 ? `Hide ${many(n)}` : 'Hide') : 'Hide all', run: () => write('scanpage.hidden', paths, true) });
      if (r.kind === 'folder') items.push({ label: 'Remove folder from list', run: () => takeOut([r.path], true) });
      if (page && touch && !place.several) items.push({ label: 'Pick several', run: () => ((place.several = true), setPicks([{ kind: 'scanpage', id: r.path }])) });
    }
    if (r.kind !== 'trip' && !(page && n > 1) && (isDesktop() || !pages.list.some((p) => p.path === r.path))) items.push('separator', { label: revealLabel(os), run: () => void where?.reveal(r.path) });
    if (!page) items.push('separator', { label: 'Expand all', run: () => foldAll(false) }, { label: 'Collapse all', run: () => foldAll(true) });
    if (!watching() && n)
      items.push('separator', {
        label: page ? (n > 1 ? `Delete ${many(n)}…` : 'Delete…') : 'Delete all…',
        danger: true,
        run: () => void deleteAsked(paths, n === 1 ? `“${base(paths[0])}”` : page ? `the ${n} picked pages` : `the ${n} pages in “${r.name}”`),
      });
    openContextMenu(x, y, items);
  }

  /** The Hidden list's menu: on its heading every hidden page, on a row that page or all the picked ones. */
  function hiddenMenu(x: number, y: number, path = '') {
    if (watching()) return;
    const paths = path ? menuIds(cave.picks, 'scanpage', scans.hidden, path) : [...scans.hidden];
    const n = paths.length;
    openContextMenu(x, y, [
      { heading: !path ? 'Hidden' : n > 1 ? many(n) : base(path) },
      { label: !path ? 'Unhide all' : n > 1 ? `Unhide ${many(n)}` : 'Unhide', run: () => write('scanpage.hidden', paths, false) },
      'separator',
      { label: !path ? 'Delete all…' : n > 1 ? `Delete ${many(n)}…` : 'Delete…', danger: true, run: () => void deleteAsked(paths, n === 1 ? `“${base(paths[0])}”` : `${path ? 'the' : 'all'} ${n} ${path ? 'picked' : 'hidden'} pages`) },
    ]);
  }

  // ---- a row's menu: a right-click, or a finger held on it ----
  function openOn(el: Element | null, x: number, y: number, touch: boolean) {
    const id = el?.closest<HTMLElement>('[data-row]')?.dataset.row;
    if (id === undefined) return;
    if (id === 'hidden') return hiddenMenu(x, y);
    if (id.startsWith('h:')) return hiddenMenu(x, y, id.slice(2));
    const r = rows.find((q) => q.path === id);
    if (r) menu(x, y, r, touch);
  }
  let hold: { x: number; y: number; timer: ReturnType<typeof setTimeout> } | null = null;
  /** The menu opened under the finger: lifting it is not a click on the row. */
  let held = false;
  const drop = () => {
    clearTimeout(hold?.timer);
    hold = null;
  };
  $effect(() => drop);
  function press(e: PointerEvent) {
    held = false;
    drop();
    if (e.pointerType !== 'touch' || !e.isPrimary) return;
    const el = e.target as Element;
    hold = { x: e.clientX, y: e.clientY, timer: setTimeout(() => ((held = true), (hold = null), openOn(el, e.clientX, e.clientY, true)), 450) };
  }
  const slide = (e: PointerEvent) => hold && Math.hypot(e.clientX - hold.x, e.clientY - hold.y) > 8 && drop();
  function context(e: MouseEvent) {
    if (!(e.target as Element).closest('[data-row]')) return;
    e.preventDefault();
    if (!held && !hold) openOn(e.target as Element, e.clientX, e.clientY, false);
  }
  const lifted = (e: MouseEvent) => {
    if (!held) return;
    held = false;
    e.preventDefault();
    e.stopPropagation();
  };

  const ICON: Record<SketchKind, typeof MapIcon> = { plan: MapIcon, profile: Activity, section: Scissors };
  const twinOf = (k: ScanSketch) => (k.twin ? place.list.find((q) => q.id === k.twin) : undefined);
  const by = (name: string, before: string) => (name ? `${before}${name}` : '');
</script>

<div class="list-box">
  <label class="find">
    <Search size={15} />
    <input type="search" placeholder="Find a page" aria-label="Find a page" bind:value={place.find} onkeydown={(e) => e.key === 'Escape' && place.find && (e.stopPropagation(), (place.find = ''))} />
  </label>
  {#if scans.message}<div class="say" role="status"><span>{scans.message}</span><button aria-label="Dismiss" title="Dismiss" onclick={() => (scans.message = '')}><X size={14} /></button></div>{/if}
  <ScanReveal bind:this={where} />
  <!-- svelte-ignore a11y_no_static_element_interactions, a11y_click_events_have_key_events: only a finger's hold is heard here; every row is a button -->
  <div class="list" role="tree" tabindex="-1" aria-label="Pages" bind:this={list} onpointerdown={press} onpointermove={slide} onpointerup={drop} onpointercancel={drop} onscroll={drop} oncontextmenu={context} onclickcapture={lifted}>
    {#each rows as r (r.path)}
      {#if r.kind !== 'file'}
        <button class="fd" data-row={r.path} role="treeitem" aria-selected="false" aria-expanded={!r.collapsed} style:padding-left="{10 + r.depth * 14}px" onclick={() => toggleFolder(r.path)}>
          {#if r.collapsed}<ChevronRight size={14} />{:else}<ChevronDown size={14} />{/if}{#if r.kind === 'trip'}<NotebookText size={14} />{:else}<Folder size={14} />{/if}
          <span class="nm">{r.name}</span>
          <span class="end" title="Complete / pages">{#if r.done === r.count}<span class="ok"><Check size={14} /></span>{/if}{r.done}/{r.count}</span>
        </button>
      {:else}
        {@const m = marks.get(r.path)}
        {@const on = r.path === scans.selected}
        <button class="pg" class:on={on && !place.several} class:sel={pickedPages.has(r.path)} data-row={r.path} role="treeitem" aria-selected={place.several ? pickedPages.has(r.path) : on} aria-current={on ? 'page' : undefined} title={r.path} style:padding-left="{10 + r.depth * 14}px" onclick={(e) => click(e, r.path, order)}>
          {#if place.several ? pickedPages.has(r.path) : done.has(r.path)}<span class="ok"><Check size={14} /></span>{:else}<RectangleVertical size={14} />{/if}
          <span class="nm">{r.name}</span>
          <span class="end">
            {#if m?.moved}<span class="warn" title="The survey moved under this page"><Move size={14} /></span>{/if}
            {#if m?.waiting}<span class="warn" title="Waiting for the survey"><Clock size={14} /></span>{/if}
            {#if local.has(r.path)}<span title="Not kept with the cave yet"><CloudUpload size={14} /></span>{/if}
            {#if r.folder}<span class="dir">{base(r.folder)}</span>{/if}
          </span>
        </button>
        {#if on && !place.several}
          {#each inOrder(place.list.filter((k) => k.page === r.path)) as k (k.id)}
            {@const s = stateWords(k.state, k)}
            {@const twin = twinOf(k)}
            {@const moved = (k.moved ?? 0) >= MOVED_M}
            {@const Icon = k.kind ? ICON[k.kind] : RectangleVertical}
            {@const say = twin ? `Same drawing as ${sketchTitle(twin)}${by(twin.by_name, ', by ')}` : moved ? 'Survey moved' : s.text}
            <button class="sk" class:on={k.id === place.sel} role="treeitem" aria-selected={k.id === place.sel} aria-label="{sketchTitle(k)}. {say}" style:padding-left="{30 + r.depth * 14}px" title="{say}{by(k.by_name, '. Placed by ')}" onclick={() => (pickSketch(k.id), onpick?.())}>
              <Icon size={14} /><span class="nm">{sketchTitle(k)}</span>
              <span class="end {twin || moved ? 'warn' : s.tone}">{#if twin}<AlertTriangle size={14} />{:else if moved}<Move size={14} />{:else if s.tone === 'warn'}<AlertTriangle size={14} />{:else if s.tone === 'wait'}<Clock size={14} />{:else if s.tone === 'est'}<CircleDashed size={14} />{:else}<Check size={14} />{/if}</span>
            </button>
          {/each}
        {/if}
      {/if}
    {:else}
      {#if scans.shown.length}<div class="none">No page matches</div>{/if}
    {/each}
    {#if scans.hidden.length}
      <button class="fd" data-row="hidden" role="treeitem" aria-selected="false" aria-expanded={hiddenOpen} onclick={() => (hiddenOpen = !hiddenOpen)}>
        {#if hiddenOpen}<ChevronDown size={14} />{:else}<ChevronRight size={14} />{/if}<EyeOff size={14} /><span class="nm">Hidden</span><span class="end">{scans.hidden.length}</span>
      </button>
      {#if hiddenOpen}
        {#each scans.hidden as p (p)}
          <button class="pg hid" class:sel={pickedPages.has(p)} data-row="h:{p}" role="treeitem" aria-selected={pickedPages.has(p)} title={p} style:padding-left="24px" onclick={(e) => click(e, p, scans.hidden)}><RectangleVertical size={14} /><span class="nm">{base(p)}</span></button>
        {/each}
      {/if}
    {/if}
  </div>
  {#if place.several}
    <div class="foot"><b>{pickedPages.size} picked</b>
      <button class="first" disabled={!pickedPages.size} onclick={(e) => { const r = rows.find((q) => q.kind === 'file' && pickedPages.has(q.path)); if (r) menu(e.clientX, e.clientY, r); }}>Actions</button>
      <button onclick={() => (place.several = false)}>Done</button>
    </div>
  {:else if scans.loading || pages.total}
    <div class="foot" role="status"><CloudUpload size={15} /><span class="nm">{scans.loading || `Uploading ${pages.sent} of ${pages.total}`}</span></div>
  {:else if pages.problem}
    <div class="foot err" role="alert" title={pages.problem}><AlertTriangle size={15} /><span class="nm">{pages.problem}</span><button class="first" aria-label="Dismiss" title="Dismiss" onclick={() => (pages.problem = '')}><X size={14} /></button></div>
  {:else if local.size}
    <div class="foot" title={caveOnServer() ? 'Your other devices, and people you share the cave with, do not see these pages yet' : 'These pages are not inside the cave’s file yet'}><CloudUpload size={15} /><span class="nm">{local.size} not kept yet</span><button class="first" onclick={() => void uploadLocal()}>Keep with cave</button></div>
  {/if}
</div>

<style>
  .list-box { display: flex; flex-direction: column; flex: 1; min-width: 0; min-height: 0; background: var(--panel); font-size: var(--fs); }
  button { display: flex; align-items: center; gap: 7px; box-sizing: border-box; margin: 0; font: inherit; color: var(--text); background: none; border: 0; border-radius: 0; cursor: pointer; }
  button:disabled { opacity: 0.4; cursor: default; }
  button :global(svg), .find :global(svg), .foot :global(svg) { flex: none; }
  .find { display: flex; align-items: center; flex: none; padding-left: 10px; color: var(--muted); background: var(--field); border-bottom: 1px solid var(--line); }
  .find:focus-within { box-shadow: inset 0 0 0 2px var(--accent); }
  .find input { flex: 1; min-width: 0; height: calc(var(--row) + 4px); padding: 0 8px; font: inherit; color: var(--text); background: none; border: 0; outline: none; }
  .list { flex: 1; min-height: 0; overflow: auto; outline: none; -webkit-touch-callout: none; user-select: none; -webkit-user-select: none; }
  .list button { width: 100%; min-height: calc(var(--row) + 1px); padding: 2px 10px; text-align: left; border-bottom: 1px solid var(--line); }
  .list button:hover { background: var(--hover); }
  .list .fd { font-weight: 600; background: var(--bg); }
  .list .sel, .list .sk.on { background: var(--accent-bg); }
  .list .pg.on { font-weight: 600; color: var(--text-strong); background: var(--accent-bg); box-shadow: var(--lit); }
  .hid .nm { opacity: 0.7; }
  .nm { min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .end { display: inline-flex; align-items: center; gap: 7px; flex: none; max-width: 50%; margin-left: auto; font-weight: 400; color: var(--muted); font-variant-numeric: tabular-nums; }
  .end span { display: inline-flex; }
  .end .dir { display: block; min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .ok, .end .ok, .end.ok { color: var(--ok, #2f9a5f); }
  .pg > .ok { display: inline-flex; }
  .end.est { color: var(--accent); }
  .end .warn, .end.warn, .end.wait { color: var(--warn); }
  .none { padding: 12px; text-align: center; color: var(--muted); }
  .say, .foot { display: flex; align-items: center; gap: 7px; flex: none; padding-left: 10px; border-bottom: 1px solid var(--line); }
  .say span { flex: 1; min-width: 0; padding: 5px 0; overflow-wrap: anywhere; }
  .say button { align-self: stretch; padding: 0 9px; }
  .foot { height: calc(var(--row) + 5px); border-width: 1px 0 0; }
  .foot.err { color: var(--danger); }
  .foot button { height: 100%; padding: 0 11px; font-weight: 600; white-space: nowrap; border-left: 1px solid var(--line); }
  .foot .first { margin-left: auto; }
  .foot button:hover:not(:disabled) { background: var(--hover); }
</style>
