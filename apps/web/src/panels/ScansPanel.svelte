<script lang="ts">
  // The Scans panel: the cave's scanned field-book pages, and everything done with them (Nathan, 2026-12-31). The list
  // (components/ScanList) beside the page itself (components/PlacePage), where a sketch is looped, said what it is, and
  // clicked onto its stations; where it lands shows in whatever Map, Profile or Cross Section is open. Pages added here
  // (Add scans…, or dropped) are kept with the cave: on the server for a server cave, else in this browser and inside
  // its file. Its settings are in its ribbon tab (tabs/ScansTab).
  import { ImagePlus, ScanLine } from '@lucide/svelte';
  import { onDestroy, tick, untrack } from 'svelte';
  import PlacePage from '../components/PlacePage.svelte';
  import ScanList from '../components/ScanList.svelte';
  import { cave, changed } from '../lib/cave.svelte';
  import { engine, loadEngine } from '../lib/engine';
  import { letGo, picked, place, refreshPlace, turnTo, watching } from '../lib/place.svelte';
  import { room } from '../lib/room.svelte';
  import { addFiles, addScans, checkRemembered, dropItems, keepScanned, refreshCavePages, scanner, scanPaper, scans } from '../lib/scans.svelte';
  import { panelState } from '../lib/workspace.svelte';
  import { onPad } from '../lib/on-pad';

  let ready = $state(false);
  void loadEngine().then(() => (ready = true));
  void checkRemembered();
  $effect(() => {
    void cave.version;
    void cave.adjusted;
    if (ready) untrack(refreshPlace);
  });
  // the cave's pages: read when a cave opens or its room comes up, and every half minute while the panel is open, so
  // pages added on another device or by someone the cave is shared with show up
  $effect(() => {
    void cave.opened;
    void room.status;
    void scanner.here;
    const read = () => void refreshCavePages().then(keepScanned);
    untrack(read);
    const t = setInterval(read, 30_000);
    return () => clearInterval(t);
  });
  onDestroy(() => {
    letGo();
    place.several = false;
  });

  let page = $state<ReturnType<typeof PlacePage>>();
  let root = $state<HTMLDivElement>();
  let width = $state(900);
  /** No room for the list beside the page: it opens over it, from the page's name. */
  const slim = $derived(width < 620);
  let open = $state(false);
  let over = $state(false);

  // ---- the page on show, and the Notebook's trip ----
  const homes = () => new Map(engine.scanPageTrips().map((p) => [p.path, p.home ?? '']));
  // a page is always on show when there is one: the trip's first that is not complete, else the first that is not
  $effect(() => {
    const order = place.order;
    if (!ready || scans.selected || !order.length) return;
    untrack(() => {
      const home = homes();
      const left = order.filter((p) => !place.done.includes(p));
      turnTo(left.find((p) => home.get(p) === cave.trip) ?? left[0] ?? order[0]);
    });
  });
  // turning to a trip shows its first page, unless what is on show is already the trip's
  let trip = '';
  $effect(() => {
    const now = cave.trip;
    if (!ready) return;
    untrack(() => {
      const first = !trip;
      trip = now;
      if (!now || (first && scans.selected)) return;
      const home = homes();
      if (home.get(scans.selected) === now) return;
      const next = scans.shown.find((p) => home.get(p) === now);
      if (next) turnTo(next);
    });
  });
  // turning to a page turns the Notebook to the trip it is under
  $effect(() => {
    const on = scans.selected;
    if (!ready || !on) return;
    untrack(() => {
      const home = homes().get(on);
      if (home && home !== cave.trip) cave.trip = home;
    });
  });

  const surveyed = $derived.by(() => (void cave.version, ready ? engine.sketchView('map', cave.adjusted).stations.map((s) => s.label) : []));
  const walls = $derived.by(() => {
    void cave.version;
    const k = picked();
    return ready && k?.kind === 'section' && k.view ? engine.sketchView(k.view, cave.adjusted).walls : null;
  });

  // ---- the list's width ----
  const WIDTH_KEY = 'cavecad.scans.treeWidth';
  const START = 256;
  let side = $state(
    (() => {
      try {
        return Number(localStorage.getItem(WIDTH_KEY)) || START;
      } catch {
        return START;
      }
    })(),
  );
  const shownSide = $derived(Math.round(Math.min(Math.max(side, 160), Math.max(160, width - 320))));
  function keepSide() {
    try {
      localStorage.setItem(WIDTH_KEY, String(side));
    } catch {
      /* not remembered */
    }
  }
  function dragSide(e: PointerEvent) {
    e.preventDefault();
    const bar = e.currentTarget as HTMLElement;
    bar.setPointerCapture(e.pointerId);
    const left = root!.getBoundingClientRect().left;
    const move = (m: PointerEvent) => (side = Math.min(Math.max(m.clientX - left, 160), Math.max(160, width - 320)));
    bar.addEventListener('pointermove', move);
    bar.addEventListener('lostpointercapture', () => (bar.removeEventListener('pointermove', move), keepSide()), { once: true });
  }
  function nudgeSide(e: KeyboardEvent) {
    if (e.key !== 'ArrowLeft' && e.key !== 'ArrowRight') return;
    e.preventDefault();
    side = shownSide + (e.key === 'ArrowLeft' ? -20 : 20);
    keepSide();
  }

  // what had the keyboard may be gone after a change (the name box, a chip's button): the panel takes it back, so Undo
  // and Escape are heard
  $effect(() => {
    void place.ask;
    void place.sel;
    void place.list;
    void tick().then(() => {
      if (panelState.active === 'scans' && document.activeElement === document.body) root?.focus({ preventScroll: true });
    });
  });
  function key(e: KeyboardEvent) {
    if ((e.target as HTMLElement).closest('input, select')) return;
    if ((e.metaKey || e.ctrlKey) && e.key.toLowerCase() === 'z') {
      e.preventDefault();
      e.stopPropagation();
      if (e.shiftKey ? engine.redo('scans') : engine.undo('scans')) changed();
    } else if (e.key === 'Escape') {
      e.stopPropagation();
      if (slim && open) open = false;
      else if (place.several) place.several = false;
      else page?.escape();
    }
  }

  const files = (e: DragEvent) => !watching() && !!e.dataTransfer?.types.includes('Files');
  function drop(e: DragEvent) {
    over = false;
    if (!files(e)) return;
    e.preventDefault();
    if (e.dataTransfer!.items.length) void dropItems(e.dataTransfer!.items);
    else addFiles([...e.dataTransfer!.files]);
  }
</script>

<!-- svelte-ignore a11y_no_noninteractive_tabindex, a11y_no_noninteractive_element_interactions: the panel hears its own undo and takes dropped files -->
<div class="panel" class:slim bind:this={root} data-panel="scans" role="region" aria-label="Scans" tabindex="0" onkeydown={key} bind:clientWidth={width} ondragover={(e) => files(e) && (e.preventDefault(), (over = true))} ondragleave={(e) => !root?.contains(e.relatedTarget as Node | null) && (over = false)} ondrop={drop}>
  {#if ready}
    {#if scans.shown.length || scans.hidden.length}
      <div class="side" class:shut={slim && !open} style:width={slim ? undefined : `${shownSide}px`}><ScanList onpick={() => (open = false)} /></div>
      {#if !slim}
        <!-- svelte-ignore a11y_no_noninteractive_tabindex: the divider is a keyboard-adjustable separator -->
        <div class="split" role="separator" aria-orientation="vertical" aria-label="Width of the list" aria-valuenow={shownSide} tabindex="0" onpointerdown={dragSide} onkeydown={nudgeSide} ondblclick={() => ((side = START), keepSide())}></div>
      {/if}
      <PlacePage bind:this={page} {surveyed} {walls} {slim} bind:open />
    {:else}
      <div class="empty">
        {#if scanner.here}<button disabled={watching()} onclick={() => void scanPaper()}><ScanLine size={18} /> Scan pages</button>{/if}
        <button disabled={watching()} onclick={() => void addScans()}><ImagePlus size={18} /> {onPad() ? 'Photos' : 'Add scans…'}</button>
        {#if scans.message || scans.loading}<div role="status">{scans.loading || scans.message}</div>{/if}
      </div>
    {/if}
  {/if}
  {#if over}<div class="drop">Add to this cave</div>{/if}
</div>

<style>
  .panel { position: relative; display: flex; height: 100%; background: var(--panel); color: var(--text); outline: none; }
  .side { display: flex; flex: none; min-width: 0; min-height: 0; }
  .slim .side { position: absolute; z-index: 4; left: 0; top: calc(var(--row) + 5px); bottom: 0; width: min(320px, 100%); border-right: 1px solid var(--line); box-shadow: 8px 0 26px #0005; }
  .slim .side.shut { display: none; }
  .split { flex: none; width: 5px; background: var(--line); cursor: col-resize; touch-action: none; }
  .split:hover, .split:focus-visible { background: var(--accent); outline: none; }
  .empty { flex: 1; display: grid; place-content: center; justify-items: center; gap: 12px; padding: 16px; color: var(--muted); text-align: center; }
  .empty button { display: inline-flex; align-items: center; gap: 8px; height: 46px; padding: 0 22px; font: inherit; font-size: 16px; font-weight: 600; color: var(--on-accent, #fff); background: var(--accent); border: 0; border-radius: var(--sq, 6px); cursor: pointer; }
  .empty button:disabled { opacity: 0.4; cursor: default; }
  .drop { position: absolute; inset: 0; z-index: 8; display: grid; place-items: center; font-size: 20px; font-weight: 600; color: var(--text-strong); background: color-mix(in srgb, var(--accent-bg) 80%, transparent); box-shadow: inset 0 0 0 3px var(--accent); pointer-events: none; }
</style>
