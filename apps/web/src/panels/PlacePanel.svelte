<script lang="ts">
  // Trim & Place: loop each sketch on a scanned page, say what it is, and click its stations (spec
  // 2026-12-31-trim-and-place-design). Left, the pages with the sketches on the one on show; the page itself
  // (PlacePage); and where it all lands on the survey (PlaceResult). Its settings are in its ribbon tab (tabs/PlaceTab).
  import { Activity, AlertTriangle, Check, Clock, ImagePlus, Map as MapIcon, RectangleVertical, Scissors } from '@lucide/svelte';
  import { tick, untrack } from 'svelte';
  import PlacePage from '../components/PlacePage.svelte';
  import PlaceResult from '../components/PlaceResult.svelte';
  import { cave, changed } from '../lib/cave.svelte';
  import { engine, loadEngine, type SketchKind, type SketchTry } from '../lib/engine';
  import { inOrder, sketchTitle, stateWords } from '../lib/place-words';
  import { pageOn, picked, pickSketch, place, placePages, refreshPlace, turnTo, watching } from '../lib/place.svelte';
  import { panelState } from '../lib/workspace.svelte';
  import { addScans, checkRemembered, refreshCavePages } from '../lib/scans.svelte';

  let ready = $state(false);
  void loadEngine().then(async () => {
    ready = true;
    await checkRemembered();
    await refreshCavePages();
  });
  $effect(() => {
    void cave.version;
    void cave.adjusted;
    if (ready) untrack(refreshPlace);
  });

  let trial = $state<SketchTry | null>(null);
  let turning = $state(false);
  let moving = $state(false);
  let page = $state<ReturnType<typeof PlacePage>>();
  let result = $state<ReturnType<typeof PlaceResult>>();
  let width = $state(900);

  const pages = $derived(placePages());
  // a page is always on show when there is one: the first that is not complete
  $effect(() => {
    if (!pageOn() && pages.length) untrack(() => turnTo(pages.find((p) => !place.done.includes(p)) ?? pages[0]));
  });
  const surveyed = $derived.by(() => {
    void cave.version;
    return ready ? engine.sketchView('map', cave.adjusted).stations.map((s) => s.label) : [];
  });
  const walls = $derived.by(() => {
    void cave.version;
    const k = picked();
    return ready && k?.kind === 'section' && k.view ? engine.sketchView(k.view, cave.adjusted).walls : null;
  });
  const onPage = $derived(
    Object.fromEntries(
      pages.map((p) => {
        const l = place.list.filter((k) => k.page === p);
        return [p, { all: l.length, placed: l.filter((k) => k.spot).length, waiting: l.filter((k) => k.state.state === 'waiting').length }];
      }),
    ),
  );
  // what had the keyboard may be gone after a change (the name box, a chip's button): the panel takes it back, so Undo
  // and Escape are heard
  let root = $state<HTMLDivElement>();
  $effect(() => {
    void place.ask;
    void place.sel;
    void place.list;
    void tick().then(() => {
      if (panelState.active === 'place' && document.activeElement === document.body) root?.focus({ preventScroll: true });
    });
  });
  const ICON: Record<SketchKind, typeof MapIcon> = { plan: MapIcon, profile: Activity, section: Scissors };

  function key(e: KeyboardEvent) {
    if ((e.target as HTMLElement).closest('input, select')) return;
    if ((e.metaKey || e.ctrlKey) && e.key.toLowerCase() === 'z') {
      e.preventDefault();
      e.stopPropagation();
      if (e.shiftKey ? engine.redo('place') : engine.undo('place')) changed();
    } else if (e.key === 'Escape') {
      e.stopPropagation();
      if (!result?.escape()) page?.escape();
    }
  }
</script>

<!-- svelte-ignore a11y_no_noninteractive_tabindex, a11y_no_noninteractive_element_interactions -->
<div class="panel" class:narrow={width < 1000} bind:this={root} data-panel="place" role="region" aria-label="Trim & Place" tabindex="0" onkeydown={key} bind:clientWidth={width}>
  {#if !pages.length && !pageOn()}
    <div class="none"><button class="add" disabled={watching()} onclick={() => void addScans()}><ImagePlus size={16} /> Add scans…</button></div>
  {:else}
    <div class="side">
      <div class="head"><span>Pages</span><span>{place.done.length} complete</span></div>
      {#each pages as p (p)}
        {@const n = onPage[p]}
        <button class="pg" class:on={p === pageOn()} aria-current={p === pageOn() ? 'page' : undefined} onclick={() => turnTo(p)} title={p}>
          {#if place.done.includes(p)}<span class="ok"><Check size={14} /></span>{:else}<RectangleVertical size={14} />{/if}
          <span class="name">{p.split('/').pop()}</span>
          {#if n.all}<span class="n">{n.placed}/{n.all}</span>{/if}
          {#if n.waiting}<span class="warn" title="{n.waiting} waiting for the survey"><Clock size={13} /></span>{/if}
        </button>
        {#if p === pageOn()}
          {#each inOrder(place.list.filter((k) => k.page === p)) as k (k.id)}
            {@const s = stateWords(k.state, k)}
            {@const twin = k.twin ? place.list.find((q) => q.id === k.twin) : null}
            {@const Icon = k.kind ? ICON[k.kind] : null}
            <button class="sk" class:on={k.id === place.sel} onclick={() => pickSketch(k.id)} title="{twin ? `Same drawing as ${sketchTitle(twin)}${twin.by_name ? `, by ${twin.by_name}` : ''}` : s.text}{k.by_name ? `. Placed by ${k.by_name}` : ''}">
              {#if Icon}<Icon size={13} />{/if}
              <span class="name">{sketchTitle(k)}</span>
              <span class="n {twin ? 'warn' : s.tone}">
                {#if twin || s.tone === 'warn'}<AlertTriangle size={13} />{:else if s.tone === 'wait'}<Clock size={13} />{:else}<Check size={13} />{/if}
              </span>
            </button>
          {/each}
        {/if}
      {/each}
    </div>
    {#if ready}
      <PlacePage bind:this={page} bind:trial bind:moving {surveyed} {walls} />
      <div class="right"><PlaceResult bind:this={result} bind:trial bind:dragging={turning} coarse={moving} /></div>
    {/if}
  {/if}
</div>

<style>
  .panel { display: grid; grid-template-columns: 200px minmax(0, 1fr) minmax(240px, 34%); height: 100%; background: var(--panel); color: var(--text); font-size: 13px; outline: none; }
  .panel.narrow { grid-template-columns: 180px minmax(0, 1fr); grid-template-rows: minmax(0, 3fr) minmax(0, 2fr); }
  .narrow .right { grid-column: 1 / 3; border-left: 0; border-top: 1px solid var(--line); }
  .side { overflow: auto; padding: 6px; border-right: 1px solid var(--line); }
  .right { min-width: 0; min-height: 0; border-left: 1px solid var(--line); }
  .head { display: flex; justify-content: space-between; margin: 2px 4px 6px; font-size: 11.5px; color: var(--muted); }
  .side button { display: flex; align-items: center; gap: 5px; width: 100%; min-height: 26px; padding: 2px 6px; font: inherit; font-size: 12px; text-align: left; color: var(--text); background: none; border: 1px solid transparent; border-radius: 4px; cursor: pointer; }
  .side button:hover { background: var(--hover); }
  .side .pg.on { background: var(--accent-bg); color: var(--text-strong); }
  .side .sk { padding-left: 22px; }
  .side .sk.on { border-color: var(--accent); }
  .side :global(svg) { flex: none; }
  .name { min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .n { display: inline-flex; margin-left: auto; font-size: 11px; color: var(--muted); }
  .ok { display: inline-flex; color: var(--ok, #2f9a5f); }
  .est { color: var(--accent); }
  .warn, .wait { display: inline-flex; color: var(--warn); }
  .none { grid-column: 1 / -1; display: grid; place-items: center; }
  .add { display: inline-flex; align-items: center; gap: 6px; padding: 8px 14px; font: inherit; color: var(--text); background: var(--panel-2); border: 1px solid var(--line); border-radius: var(--radius); cursor: pointer; }
</style>
