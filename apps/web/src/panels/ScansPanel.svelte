<script lang="ts">
  // The Scans panel: the cave's scanned field-book pages and sketches, shown large with zoom and pan. Pages added
  // here (Add scans…, or dropped) are kept with the cave: uploaded for a cave on the CaveCAD server, so every device
  // and everyone the cave is shared with sees them (`cave-pages.svelte.ts`), else kept in this browser with the cave
  // and inside its file (`scans.svelte.ts`; nothing about the server shows then). A page's trips are worked out from the
  // stations its spots are matched to (`engine.scanPageTrips`, never stored); the Notebook and this panel share the
  // current trip, so turning to a trip brings up a page matched to it and picking a page of one trip turns the notebook
  // to it. A page's matches, outlines and looks are kept on one trip (`engine.scanHolder`): where, not which trips.
  import { ask } from '../lib/ask';
  import { onDestroy, untrack } from 'svelte';
  import { ChevronDown, ChevronRight, ImagePlus, Folder, FolderOpen, Check, Scissors, X } from '@lucide/svelte';
  import PanelUndo from '../components/PanelUndo.svelte';
  import ScanViewer from '../components/ScanViewer.svelte';
  import { cave, changed, clearPick, setPicks, type PickKind } from '../lib/cave.svelte';
  import { loadSubjects, writeById } from '../lib/property-defs';
  import { listClick, menuIds } from '../lib/pick-run';
  import { piecePath, scanRefId } from '../lib/scan-ref';
  import { engine, loadEngine, type ScanAlignment } from '../lib/engine';
  import { formatLength } from '../lib/units';
  import type { TripChoice } from '../lib/notebook';
  import { countDone, filesUnder, foldersOf, treeRows, withoutComplete, type TreeRow } from '../lib/scan-tree';
  import { addFiles, addScans, align, deletePages, dropItems, trimming, checkRemembered, have, isHidden, notUploaded, refreshCavePages, revealReal, realPlaces, realRoot, setRealRoot, scans, select, setFolders, toggleFolder } from '../lib/scans.svelte';
  import { onServer as caveOnServer, pages } from '../lib/cave-pages.svelte';
  import { room } from '../lib/room.svelte';
  import { MAX_PIECES, scansView, stopTrim } from '../lib/scans-view.svelte';
  import { isDesktop } from '../lib/desktop';
  import { isMobile } from '../lib/deliver-file';
  import { currentHome } from '../lib/cavefolder.svelte';
  import { cleanRoot, copyPathHint, fullPath, osOf, revealHint, revealLabel } from '../lib/scan-location';

  let ready = $state(false);
  let trips = $state<TripChoice[]>([]);
  /** Every page with matches and the trips it goes with (worked out from its matched stations). */
  let pageTrips = $state<{ path: string; trips: string[] }[]>([]);
  /** The trip the page on show keeps its matches, outlines and looks on (shared with the tab: `scansView.keep`). */
  const keep = $derived(scansView.keep);
  let filter = $state('');
  let over = $state(false);
  let al = $state<ScanAlignment | null>(null);
  /** Pages marked complete (whether the tree hides them is `scansView.hideDone`, set from the tab). */
  let done = $state<Set<string>>(new Set());
  /** Width of the tree, dragged by the person and remembered on this machine. */
  const WIDTH_KEY = 'cavecad.scans.treeWidth';
  let treeWidth = $state(
    (() => {
      try {
        const n = Number(localStorage.getItem(WIDTH_KEY));
        return Number.isFinite(n) && n >= 120 ? n : 220;
      } catch {
        return 220;
      }
    })(),
  );
  let body = $state<HTMLDivElement>();

  /** Sets the tree's width, kept between 120 px and most of the panel. */
  function setTreeWidth(w: number, save = true) {
    const max = Math.max(160, (body?.clientWidth ?? 600) - 160);
    treeWidth = Math.round(Math.min(Math.max(w, 120), max));
    if (!save) return;
    try {
      localStorage.setItem(WIDTH_KEY, String(treeWidth));
    } catch {
      /* not remembered */
    }
  }

  function dragTree(e: PointerEvent) {
    e.preventDefault();
    const handle = e.currentTarget as HTMLElement;
    handle.setPointerCapture(e.pointerId);
    const left = body!.getBoundingClientRect().left;
    const move = (m: PointerEvent) => setTreeWidth(m.clientX - left, false);
    const up = () => {
      handle.removeEventListener('pointermove', move);
      handle.removeEventListener('pointerup', up);
      setTreeWidth(treeWidth);
    };
    handle.addEventListener('pointermove', move);
    handle.addEventListener('pointerup', up);
  }

  function nudgeTree(e: KeyboardEvent) {
    if (e.key === 'ArrowLeft') setTreeWidth(treeWidth - 20);
    else if (e.key === 'ArrowRight') setTreeWidth(treeWidth + 20);
    else return;
    e.preventDefault();
  }
  const os = osOf(navigator.platform ?? '', navigator.userAgent ?? '');
  /** Revealing a page or folder: asking where the scans folder lives, and the path handed back. */
  let asking = $state<{ path: string } | null>(null);
  let rootText = $state('');
  let revealed = $state<{ full: string; copied: boolean } | null>(null);
  /** The right-click menu: what it is for and where it is. */
  let menu = $state<{ row: TreeRow | { kind: 'file'; path: string; name: string; depth: number; count: number; collapsed: boolean }; x: number; y: number } | null>(null);
  /** The Hidden list's right-click menu: the pages it brings back, what it is for, and where it is. */
  let hiddenMenu = $state<{ paths: string[]; all: boolean; x: number; y: number } | null>(null);
  let stations = $state<{ id: string; station: string }[]>([]);
  let chosen = $state('');
  let placed = $state<{ used: number; rms: number } | null>(null);
  /** How far the survey has bent under each of this trip's pages since it was matched (metres), by path. */
  let drifts = $state<Record<string, number>>({});
  /** Drift worth telling: about a foot. Less is the slack of a hand-drawn sketch. */
  const DRIFT_M = 0.3;
  const drifted = (path: string) => (drifts[path] ?? 0) >= DRIFT_M;
  let savedTrim = $state<[number, number][] | null>(null);
  /** Which sketch on the page is being trimmed and placed (1 = the first); a page can hold several (the tab's Sketch list). */
  const piece = $derived(scansView.piece);
  /** The page and sketch the matches and outline belong to. */
  const here = $derived(piecePath(scans.selected, piece));
  loadEngine().then(() => (ready = true));
  checkRemembered();

  $effect(() => {
    void cave.version;
    void cave.opened;
    void align.view; // what the panel shows is read again for the new view
    void scans.selected; // and for the page on show: its own matches, placement and outline
    void piece; // and the sketch on it
    void cave.trip;
    void ready;
    untrack(() => {
      if (!ready) return;
      trips = engine.notebookTrips();
      pageTrips = engine.scanPageTrips();
      const keep = (scansView.keep = scans.selected ? engine.scanHolder(scans.selected) : '');
      if (!trips.some((t) => t.id === cave.trip)) cave.trip = trips[0]?.id ?? '';
      done = new Set(engine.scanCompleted());
      stations = engine.scanViewStations(align.view, cave.adjusted).map((r) => ({ id: r.id, station: r.label }));
      al = scans.selected && keep ? engine.scanAlignment(keep, align.view, here) : null;
      const p = engine.scanPlacements(align.view, cave.adjusted).find((x) => x.trip === keep && x.path === scans.selected && (x.piece ?? 1) === piece);
      placed = p ? { used: p.used, rms: p.rms } : null;
      const trip = cave.trip;
      drifts = Object.fromEntries(
        pageTrips
          .filter((l) => l.trips.includes(trip))
          .map((l) => {
            const h = engine.scanHolder(l.path);
            return [l.path, (h && engine.scanAlignment(h, align.view, l.path)?.drift) || 0] as const;
          }),
      );
      savedTrim = scans.selected && keep ? engine.scanTrim(keep, align.view, here) : null;
      // The sketches this page already holds in this view (each with its own matches or outline).
      let most = 1;
      if (scans.selected && keep)
        for (let n = 2; n <= MAX_PIECES; n++) {
          const pp = piecePath(scans.selected, n);
          if (engine.scanAlignment(keep, align.view, pp) || engine.scanTrim(keep, align.view, pp)) most = n;
        }
      scansView.pieces = Math.max(most, piece);
      scansView.stations = engine.scanViewStations('map', cave.adjusted).map((r) => ({ id: r.id, station: r.label }));
    });
  });

  // Pages hidden in CaveCAD are left out everywhere here (`scans.shown`); the Hidden list at the bottom shows them again.
  const allRows = $derived(treeRows(scans.shown, new Set(scans.collapsed), filter));
  const rows = $derived(scansView.hideDone ? withoutComplete(allRows, done, scans.shown) : allRows);
  /** Where a Shift-click run of pages starts. */
  let pageAnchor = '';
  const pickedPages = $derived(new Set(cave.picks.filter((p) => p.kind === 'scanpage').map((p) => p.id)));
  /** A page clicked: shown, and picked (Shift: the run in the list's order; Ctrl/⌘: added or dropped) (spec decision 21).
   * A page in the Hidden list is only picked: `select` never shows a hidden page. */
  function pageClick(e: MouseEvent, path: string, order: string[]) {
    select(path);
    if (!order.includes(pageAnchor)) pageAnchor = path; // the run started in another list
    const toggle = e.metaKey || e.ctrlKey;
    const next = listClick(cave.picks, 'scanpage', order, pageAnchor, path, { shift: e.shiftKey, toggle });
    if (!e.shiftKey) pageAnchor = path;
    setPicks(next as { kind: PickKind; id: string }[]);
  }
  /** Writes through a scan page setting (one code path with the ribbon) and says what went wrong or what it did. */
  function through(r: { result: string; said: string }) {
    scans.message = r.result.startsWith('error') ? r.result.replace(/^error: /, '') : r.said;
    changed();
  }
  const fileOrder = $derived(rows.filter((r) => r.kind === 'file').map((r) => r.path));
  const totalDone = $derived(countDone(scans.shown, done));
  /** The pages that go with the current trip (matched to its stations). */
  const mine = $derived(pageTrips.filter((l) => l.trips.includes(cave.trip) && !isHidden(l.path)).map((l) => l.path));
  const tripsOf = (path: string) => pageTrips.find((l) => l.path === path)?.trips ?? [];
  // a page with matches but on no station a trip surveyed (spots matched only to places) is placed, just with no trip
  const hasMatches = (path: string) => pageTrips.some((l) => l.path === path);
  const tripOf = (id: string) => trips.find((t) => t.id === id);
  const tripName = (id: string) => tripOf(id)?.name || `Trip ${(tripOf(id)?.index ?? 0) + 1}`;
  /** A page is on show and there is a trip to keep its matches and outlines on. */
  const workable = $derived(scans.selected !== '' && keep !== '');

  // Turning to a trip brings up its first page, unless what is on show already goes with it.
  $effect(() => {
    const trip = cave.trip;
    untrack(() => {
      if (!trip || mine.includes(scans.selected)) return;
      const first = pageTrips.find((l) => l.trips.includes(trip) && have(l.path));
      if (first) select(first.path);
    });
  });

  // Picking a scan that belongs to exactly one trip turns the notebook to that trip.
  $effect(() => {
    const path = scans.selected;
    untrack(() => {
      const owners = path ? tripsOf(path) : [];
      if (owners.length === 1 && owners[0] !== cave.trip) cave.trip = owners[0];
    });
  });

  // Which drawing the scan is being placed in follows the run and station on show in the Profile and Cross Section.
  $effect(() => {
    const v = align.kind === 'profile' ? (cave.run ? `profile:${cave.run}` : 'map') : align.kind === 'section' ? (cave.station ? `section:${cave.station}` : 'map') : 'map';
    if (v !== align.view) {
      align.view = v;
    }
  });

  // A place clicked in the Profile or Cross Section completes a match.
  let handledPoint = align.point.seq;
  $effect(() => {
    const pt = align.point;
    if (pt.seq === handledPoint) return;
    handledPoint = pt.seq;
    untrack(() => match(`${pt.x}:${pt.y}`));
  });

  // A different scan: whatever was half done is dropped (the trip does not matter: a page's trips follow its matches).
  $effect(() => {
    void scans.selected;
    align.pending = null;
    trimming.draft = [];
  });

  // A different page, or another drawing: start at its first sketch.
  $effect(() => {
    void scans.selected;
    void align.view;
    scansView.piece = 1;
  });

  /** A spot on the scan was clicked: it waits for its station (click it on the Map, or choose it here). */
  function picked(px: number, py: number, dir?: 'left' | 'right' | 'up' | 'down') {
    if (trimming.on) {
      trimming.draft = [...trimming.draft, [px, py]];
      return;
    }
    if (wallScale && align.pending && dir) {
      setScaleFromWall(px, py, dir);
      return;
    }
    align.pending = { px, py };
    chosen = '';
    clearPick();
  }

  /** Cross Section only: the first spot is the station, the second a wall straight out from it, so the passage's measurement there sets the scale. */
  const wallScale = $derived(align.on && align.kind === 'section' && align.wall && !!cave.station);
  const walls = $derived(wallScale ? (void cave.version, engine.stationDetail(cave.station, cave.adjusted)?.walls ?? null) : null);
  const wallNotes = $derived(
    Object.fromEntries((['left', 'right', 'up', 'down'] as const).map((d) => [d, walls?.[d] != null ? `${d} · ${formatLength(walls[d] as number, cave.units, 2)}` : `${d} · not measured`])) as Partial<Record<'left' | 'right' | 'up' | 'down', string>>,
  );

  function setScaleFromWall(px: number, py: number, dir: 'left' | 'right' | 'up' | 'down') {
    const first = align.pending;
    const v = walls?.[dir];
    if (!first) return;
    if (v == null || !(v > 0)) {
      scans.message = `No ${dir} measurement at this station: enter it in the Notebook, or pick another wall.`;
      return;
    }
    // a new scale replaces the old matches
    const trip = engine.scanHolder(scans.selected, cave.station);
    for (let n = al?.anchors.length ?? 0; n > 0; n--) engine.scanRemoveAnchor(trip, align.view, here, 0);
    const there = dir === 'left' ? `${-v}:0` : dir === 'right' ? `${v}:0` : dir === 'up' ? `0:${v}` : `0:${-v}`;
    const a = engine.scanAddAnchor(trip, align.view, here, first.px, first.py, cave.station);
    const b = engine.scanAddAnchor(trip, align.view, here, px, py, there);
    scans.message = [a, b].find((r) => r.startsWith('error'))?.replace(/^error: /, '') ?? '';
    align.pending = null;
    changed();
  }

  /** Trims the scan to the outline traced (a dragged loop, or points closed with Enter). */
  function saveTrim(outline: [number, number][]) {
    const r = engine.scanSetTrim(keep, align.view, here, outline);
    scans.message = r.startsWith('error') ? 'That outline is too small or not a shape.' : '';
    trimming.draft = [];
    if (!r.startsWith('error')) trimming.on = false;
    changed();
  }

  const closeOutline = () => trimming.draft.length >= 3 && saveTrim(trimming.draft);
  const clearTrim = () => saveTrim([]);

  function match(station: string) {
    const p = align.pending;
    if (!p || !station || !scans.selected) return;
    // a page's first match goes on the trip that surveyed its station (afterwards: where its matches already are)
    const r = engine.scanAddAnchor(engine.scanHolder(scans.selected, station.includes(':') ? '' : station), align.view, here, p.px, p.py, station);
    scans.message = r.startsWith('error') ? r.replace(/^error: /, '') : '';
    align.pending = null;
    chosen = '';
    changed();
  }

  // The station clicked on the Map completes a match.
  $effect(() => {
    const pick = cave.pick;
    untrack(() => {
      if (align.on && align.pending && align.view === 'map' && pick.kind === 'station' && pick.id) match(pick.id);
    });
  });

  function unmatch(i: number) {
    engine.scanRemoveAnchor(keep, align.view, here, i);
    changed();
  }

  /** The Fit list in Align under map: the same Fit as the ribbon's, on this sketch's placement. */
  const setMode = (mode: 'rigid' | 'warp' | 'rubber') => through(writeById('scan.fit', loadSubjects({ scans: [scanRefId({ trip: keep, view: align.view, path: here })] }), mode));

  /** The pages a menu entry acts on: the page itself (all the picked pages in the list, when it is one of them), or everything inside a folder. */
  const targets = (r: TreeRow) => (r.kind === 'file' ? menuIds(cave.picks, 'scanpage', fileOrder, r.path) : filesUnder(scans.shown, r.path));
  /** The pages the open right-click menu acts on. */
  const menuPages = $derived(menu ? targets(menu.row as TreeRow) : []);
  const allDone = (r: TreeRow) => {
    const t = filesUnder(scans.shown, r.path);
    return t.length > 0 && countDone(t, done) === t.length;
  };

  function mark(r: TreeRow, complete: boolean) {
    through(writeById('scanpage.complete', loadSubjects({ scanPages: targets(r) }), complete));
    menu = null;
  }

  /** Folds or unfolds folders from the menu (`under` empty means the whole tree). */
  function fold(under: string, closed: boolean) {
    setFolders(foldersOf(scans.shown, under), closed);
    menu = null;
  }

  /** Hands back the real path of a page or folder (asking once where the folder lives), copied for pasting into Finder or Explorer. */
  async function reveal(path: string) {
    menu = null;
    if (isDesktop() && realPlaces(path).length) {
      // The desktop app knows the real folders (the cave's own, or the one the pages were added from): open the file manager there.
      void revealReal(path);
      return;
    }
    const root = realRoot(scans.folder);
    if (!root) {
      asking = { path };
      rootText = '';
      return;
    }
    const full = fullPath(root, path);
    let copied = false;
    try {
      await navigator.clipboard.writeText(full);
      copied = true;
    } catch {
      /* not allowed here: the path is shown to copy by hand */
    }
    revealed = { full, copied };
  }

  function saveRoot() {
    const root = cleanRoot(rootText);
    if (!root || !asking) {
      scans.message = 'That is not a full path (it should start with / or a drive letter).';
      return;
    }
    setRealRoot(scans.folder, root);
    const path = asking.path;
    asking = null;
    void reveal(path);
  }

  function openMenu(e: MouseEvent, r: TreeRow) {
    e.preventDefault();
    menu = { row: r, x: Math.min(e.clientX, window.innerWidth - 200), y: Math.min(e.clientY, window.innerHeight - 90) };
  }

  /** Moves a menu opened near the bottom of the window up, so its last entries can be reached. */
  function onScreen(el: HTMLElement) {
    const over = el.getBoundingClientRect().bottom - (window.innerHeight - 8);
    if (over > 0) el.style.top = `${Math.max(8, el.offsetTop - over)}px`;
  }

  const open = () => void addScans();

  // What the tab reads besides the store's own fields: the counts and whether the page on show drifted.
  $effect(() => {
    scansView.done = totalDone;
    scansView.localOnly = room.role === 'watcher' ? 0 : localOnly.length;
    scansView.drifted = workable && drifted(scans.selected);
  });
  onDestroy(() => {
    scansView.keep = '';
    scansView.drifted = false;
    scansView.hideDone = false;
    scansView.done = 0;
    scansView.localOnly = 0;
    scansView.piece = 1;
    scansView.pieces = 1;
    scansView.stations = [];
  });

  // The cave's pages on the server: read when a cave opens or its room comes up, and every half minute while the
  // panel is open, so pages added on another device or by someone the cave is shared with show up.
  $effect(() => {
    void cave.opened;
    void room.status;
    untrack(() => void refreshCavePages());
    const t = setInterval(() => void refreshCavePages(), 30_000);
    return () => clearInterval(t);
  });
  /** Pages shown here that the cave does not keep yet (read from a folder on this computer). */
  const localOnly = $derived.by(() => {
    void scans.paths.length;
    void scans.hidden.length;
    void pages.list;
    return notUploaded();
  });
  const onServer = (path: string) => pages.list.some((p) => p.path === path);

  /** Takes pages out of sight in CaveCAD (a page, the picked pages, or every page in a folder). Nothing is deleted: the Hidden list shows them again. */
  async function hideInCave(r: TreeRow) {
    menu = null;
    const paths = targets(r);
    if (!paths.length || !await ask(paths.length === 1 ? 'Hide this page in CaveCAD? The file itself is not deleted.' : `Hide ${r.kind === 'file' ? `the ${paths.length} picked pages` : `the ${paths.length} pages in this folder`} in CaveCAD? The files themselves are not deleted.`)) return;
    through(writeById('scanpage.hidden', loadSubjects({ scanPages: paths }), true));
  }

  /** Brings hidden pages back into sight (one edit, so one Undo). */
  function showAgain(paths: string[]) {
    hiddenMenu = null;
    if (paths.length) through(writeById('scanpage.hidden', loadSubjects({ scanPages: paths }), false));
  }

  /** Deletes pages for good, after saying where from (`which`: the words for them, such as "the 17 picked pages"). */
  async function deleteForGood(paths: string[], which: string) {
    menu = hiddenMenu = null;
    if (!paths.length) return;
    const one = paths.length === 1;
    const it = one ? 'it' : 'them';
    const placed = paths.filter(hasMatches).length;
    const home = currentHome();
    const say = [
      `Delete ${which}?`,
      caveOnServer() ? `This takes ${it} off the CaveCAD server for everyone the cave is shared with.` : `This takes ${it} out of the cave on this device.`,
      home && isDesktop() ? (isMobile() ? `${one ? 'Its file' : 'Their files'} in the cave’s scans folder ${one ? 'is' : 'are'} deleted too.` : `${one ? 'Its file' : 'Their files'} in the cave’s scans folder ${one ? 'goes' : 'go'} to the ${os === 'windows' ? 'Recycle Bin' : 'Trash'}.`) : home ? `${one ? 'Its file' : 'Their files'} in the cave’s scans folder ${one ? 'stays' : 'stay'}: delete ${it} there too, or ${one ? 'it comes' : 'they come'} back when the folder is read.` : '',
      !placed ? '' : one ? 'It is matched to stations and will stop showing in the views.' : `${placed} of these pages ${placed === 1 ? 'is' : 'are'} matched to stations and will stop showing in the views.`,
      'Undo does not bring a deleted page back.',
    ];
    const opened = cave.opened;
    if ((await ask(say.filter(Boolean).join('\n\n'))) && cave.opened === opened) void deletePages(paths);
  }
  const nameOf = (path: string) => `“${path.slice(path.lastIndexOf('/') + 1)}”`;

  /** Right-click in the Hidden list: on its heading (no `path`) every hidden page, on a row that page or all the picked ones. */
  function openHiddenMenu(e: MouseEvent, path?: string) {
    e.preventDefault();
    if (room.role === 'watcher') return;
    const paths = path === undefined ? [...scans.hidden] : menuIds(cave.picks, 'scanpage', scans.hidden, path);
    hiddenMenu = { paths, all: path === undefined, x: Math.min(e.clientX, window.innerWidth - 200), y: Math.min(e.clientY, window.innerHeight - 90) };
  }

  function drop(e: DragEvent) {
    e.preventDefault();
    over = false;
    const items = e.dataTransfer?.items;
    if (items?.length) void dropItems(items);
    else {
      const list = [...(e.dataTransfer?.files ?? [])];
      if (list.length) addFiles(list);
    }
  }

  /** Ends matching: a spot waiting for its station is dropped; the next time (or the Done button) the whole mode ends. */
  function endAlign() {
    align.pending = null;
    align.on = false;
  }

  // Escape ends matching from anywhere in the app (the stations are clicked in other panels).
  function escapeAlign(e: KeyboardEvent) {
    if (e.key !== 'Escape' || !align.on || cave.tool) return;
    const t = e.target as HTMLElement | null;
    if (t && (t.tagName === 'INPUT' || t.tagName === 'SELECT' || t.tagName === 'TEXTAREA')) return;
    if (align.pending) align.pending = null;
    else align.on = false;
  }

  function onKey(e: KeyboardEvent) {
    if (e.key === 'Escape' && (menu || hiddenMenu)) {
      menu = hiddenMenu = null;
      return;
    }
    const t = e.target as HTMLElement;
    if (t.tagName === 'INPUT' || t.tagName === 'SELECT') return;
    if (trimming.on) {
      if (e.key === 'Enter') return void closeOutline();
      if (e.key === 'Escape') return stopTrim();
      if (e.key === 'Backspace') {
        e.preventDefault();
        trimming.draft = trimming.draft.slice(0, -1);
        return;
      }
    }
    if ((e.metaKey || e.ctrlKey) && e.key.toLowerCase() === 'z') {
      e.preventDefault();
      if (e.shiftKey ? engine.redo('scans') : engine.undo('scans')) changed();
    }
  }
</script>

{#if menu}
  <!-- svelte-ignore a11y_no_static_element_interactions, a11y_click_events_have_key_events: the veil only closes the menu (Escape does too) -->
  <div class="veil" onclick={() => (menu = null)} oncontextmenu={(e) => { e.preventDefault(); menu = null; }}></div>
  <div class="menu" role="menu" use:onScreen style="left: {menu.x}px; top: {menu.y}px">
    <div class="what">{menu.row.kind === 'file' && menuPages.length > 1 ? `${menuPages.length} pages` : menu.row.name}</div>
    {#if menu.row.kind === 'folder'}
      <button role="menuitem" onclick={() => menu && mark(menu.row as TreeRow, true)}>Mark all complete</button>
      <button role="menuitem" onclick={() => menu && mark(menu.row as TreeRow, false)}>Mark all incomplete</button>
      {#if room.role !== 'watcher'}<button role="menuitem" title="Takes every page in this folder out of sight here. The files are not deleted, and the Hidden list shows them again." onclick={() => menu && hideInCave(menu.row as TreeRow)}>Hide all in CaveCAD…</button>{/if}
      <hr />
      {#if menu.row.collapsed}
        <button role="menuitem" onclick={() => menu && fold(menu.row.path, false)}>Expand (this folder and inside)</button>
        <button role="menuitem" onclick={() => { if (menu) setFolders([menu.row.path], false); menu = null; }}>Expand this folder only</button>
      {:else}
        <button role="menuitem" onclick={() => menu && fold(menu.row.path, true)}>Collapse (this folder and inside)</button>
        <button role="menuitem" onclick={() => menu && fold(menu.row.path, false)}>Expand everything inside</button>
      {/if}
    {:else if countDone(menuPages, done) === menuPages.length}
      <button role="menuitem" onclick={() => menu && mark(menu.row as TreeRow, false)}>{menuPages.length > 1 ? `Mark ${menuPages.length} pages incomplete` : 'Mark incomplete'}</button>
    {:else}
      <button role="menuitem" onclick={() => menu && mark(menu.row as TreeRow, true)}>{menuPages.length > 1 ? `Mark ${menuPages.length} pages complete` : 'Mark complete'}</button>
    {/if}
    {#if menu.row.kind === 'file' && room.role !== 'watcher'}
      <hr />
      <button role="menuitem" title={menuPages.length > 1 ? 'Takes the picked pages out of sight here. The files are not deleted, and the Hidden list shows them again.' : 'Takes the page out of sight here. The file itself is not deleted, and the Hidden list shows it again.'} onclick={() => menu && hideInCave(menu.row as TreeRow)}>{menuPages.length > 1 ? `Hide ${menuPages.length} pages in CaveCAD…` : 'Hide in CaveCAD…'}</button>
    {/if}
    {#if room.role !== 'watcher' && menuPages.length}
      <button role="menuitem" class="danger" onclick={() => menu && deleteForGood([...menuPages], menuPages.length === 1 ? nameOf(menuPages[0]) : menu.row.kind === 'file' ? `the ${menuPages.length} picked pages` : `the ${menuPages.length} pages in “${menu.row.name}”`)}>{menu.row.kind === 'folder' ? 'Delete all…' : menuPages.length > 1 ? `Delete ${menuPages.length} pages…` : 'Delete…'}</button>
    {/if}
    {#if (isDesktop() || !onServer(menu.row.path)) && !(menu.row.kind === 'file' && menuPages.length > 1)}
      <hr />
      <button role="menuitem" title="Shows the real location on your computer, not the copy this browser keeps" onclick={() => menu && reveal(menu.row.path)}>{revealLabel(os)}</button>
    {/if}
    <hr />
    <button role="menuitem" onclick={() => fold('', false)}>Expand all folders</button>
    <button role="menuitem" onclick={() => fold('', true)}>Collapse all folders</button>
  </div>
{/if}

{#if hiddenMenu}
  <!-- svelte-ignore a11y_no_static_element_interactions, a11y_click_events_have_key_events: the veil only closes the menu (Escape does too) -->
  <div class="veil" onclick={() => (hiddenMenu = null)} oncontextmenu={(e) => { e.preventDefault(); hiddenMenu = null; }}></div>
  <div class="menu" role="menu" use:onScreen style="left: {hiddenMenu.x}px; top: {hiddenMenu.y}px">
    <div class="what">{hiddenMenu.all ? `Hidden (${hiddenMenu.paths.length})` : hiddenMenu.paths.length === 1 ? hiddenMenu.paths[0].slice(hiddenMenu.paths[0].lastIndexOf('/') + 1) : `${hiddenMenu.paths.length} pages`}</div>
    <button role="menuitem" title="Shows {hiddenMenu.paths.length === 1 ? 'this page' : 'these pages'} in CaveCAD again (Undo takes it back)" onclick={() => hiddenMenu && showAgain(hiddenMenu.paths)}>{hiddenMenu.all ? 'Unhide all' : hiddenMenu.paths.length === 1 ? 'Unhide' : `Unhide ${hiddenMenu.paths.length} pages`}</button>
    <hr />
    <button role="menuitem" class="danger" onclick={() => hiddenMenu && deleteForGood(hiddenMenu.paths, hiddenMenu.paths.length === 1 ? nameOf(hiddenMenu.paths[0]) : `${hiddenMenu.all ? 'all ' : 'the '}${hiddenMenu.paths.length} ${hiddenMenu.all ? 'hidden' : 'picked'} pages`)}>{hiddenMenu.all ? 'Delete all…' : hiddenMenu.paths.length === 1 ? 'Delete…' : `Delete ${hiddenMenu.paths.length} pages…`}</button>
  </div>
{/if}

<svelte:window onkeydown={escapeAlign} />

<!-- svelte-ignore a11y_no_noninteractive_element_interactions: the panel takes dropped files and Ctrl/Cmd+Z for its own undo -->
<div class="panel" class:over role="region" aria-label="Scans" tabindex="-1" onkeydown={onKey} ondragover={(e) => { e.preventDefault(); over = true; }} ondragleave={() => (over = false)} ondrop={drop}>
  <div class="bar">
    <PanelUndo scope="scans" label="in the scans" />
    {#if scans.message}<span class="msg" role="status">{scans.message}<button class="dismiss" aria-label="Dismiss this message" title="Dismiss" onclick={() => (scans.message = '')}><X size={12} /></button></span>{/if}
  </div>

  {#if asking}
    <div class="alignbar" role="group" aria-label="Where the scans folder is">
      <span class="hint" title={copyPathHint(os)}>Full path of “{scans.folder}”</span>
      <input class="rootbox" title={copyPathHint(os)} bind:value={rootText} placeholder={os === 'windows' ? 'C:\\Users\\you\\Documents\\scans' : '/Users/you/Documents/scans'} aria-label="Full path of the scans folder" onkeydown={(e) => e.key === 'Enter' && saveRoot()} />
      <button onclick={saveRoot}>Save and {revealLabel(os).toLowerCase()}</button>
      <button onclick={() => (asking = null)}>Cancel</button>
    </div>
  {/if}
  {#if revealed}
    <div class="alignbar" role="status">
      <span class="hint"><b>{revealed.copied ? 'Copied the real location:' : 'Real location (copy it):'}</b> <code title={revealHint(os)}>{revealed.full}</code></span>
      <button onclick={() => { asking = { path: '' }; rootText = realRoot(scans.folder); revealed = null; }} title="The folder moved, or the path was wrong">Change folder location</button>
      <button onclick={() => (revealed = null)}>Dismiss</button>
    </div>
  {/if}
  {#if trimming.on && workable}
    <div class="alignbar" role="group" aria-label="Trim to an outline">
      <span class="hint" title="Drag a loop round the part to keep, or click its corners"><Scissors size={14} /> Outline</span>
      <button onclick={closeOutline} disabled={trimming.draft.length < 3} title="Close the outline and trim (Enter)">Close outline</button>
      <button onclick={() => (trimming.draft = trimming.draft.slice(0, -1))} disabled={!trimming.draft.length} title="Take back the last corner (Backspace)">Undo corner</button>
      <button onclick={stopTrim} title="Stop without changing anything (Esc)">Cancel</button>
    </div>
  {:else if savedTrim && workable}
    <div class="alignbar" role="status">
      <span class="hint">Trimmed to an outline.</span>
      <button onclick={clearTrim}>Use the whole scan</button>
    </div>
  {/if}
  {#if workable && drifted(scans.selected)}
    <div class="alignbar drift" role="alert">
      <span class="hint">The survey moved under this page (up to {formatLength(drifts[scans.selected], cave.units, 1)}) since it was matched.</span>
    </div>
  {/if}
  {#if align.on && workable}
    <div class="alignbar" role="group" aria-label="Align under the map">
      <span class="hint" title={wallScale ? "Click the station's spot on the scan, then the cave wall straight out from it" : 'Click a spot on the scan, then the same spot (or its station) in the view'}>
        {#if wallScale}
          {#if align.pending}2 · Wall straight out <button onclick={() => (align.pending = null)}>Cancel</button>
          {:else}1 · Station on the scan{/if}
        {:else if align.pending}
          2 · Same spot in the {align.kind === 'map' ? 'Map' : align.kind === 'profile' ? 'Profile' : 'Cross Section'}
          <select bind:value={chosen} aria-label="Station" onchange={() => match(chosen)}>
            <option value="">Station…</option>
            {#each stations as s}<option value={s.id}>{s.station}</option>{/each}
          </select>
          <button onclick={() => (align.pending = null)}>Cancel</button>
        {:else}
          1 · Spot on the scan
        {/if}
      </span>
      {#if align.kind === 'section'}
        <label title="Click the station on the scan, then the wall straight out from it: the measured left, right, up or down at the station sets the scale. Turn off to match any two places by hand."><input type="checkbox" bind:checked={align.wall} onchange={() => (align.pending = null)} /> Set scale from a wall</label>
      {/if}
      {#each al?.anchors ?? [] as a, i}
        <span class="match">{a.label || `${formatLength(a.x ?? 0, cave.units, 1)}, ${formatLength(a.y ?? 0, cave.units, 1)}`}<button class="x" aria-label="Remove this match" onclick={() => unmatch(i)}><X size={11} /></button></span>
      {/each}
      {#if al && al.anchors.length >= 3}
        <label title="Rigid keeps the scan's shape. Stretch also takes out a scanner's stretch and skew. Rubber sheet bends the scan so every match lands exactly on its station, and the places between follow smoothly.">Fit
          <select value={al.mode} aria-label="How the scan is fitted" onchange={(e) => setMode(e.currentTarget.value as 'rigid' | 'warp' | 'rubber')}>
            <option value="rigid">Rigid</option>
            <option value="warp">Stretch</option>
            <option value="rubber">Rubber sheet</option>
          </select>
        </label>
      {/if}
      <button class="done" onclick={endAlign} title="Stop matching and put the tool down (Esc)">Done</button>
      {#if placed && placed.rms >= 0.01}<span class="rms" title="How far, on average, the matched spots land from their stations">off by {formatLength(placed.rms, cave.units, 2)} on average</span>{/if}
    </div>
  {/if}
  <div class="body" bind:this={body}>
    <div class="side" style="width: {treeWidth}px">
      {#if mine.length}
        <div class="head">{tripName(cave.trip)}</div>
        {#each mine as p}
          <button class="file" class:sel={scans.selected === p} class:gone={!have(p)} class:drifted={drifted(p)} title={have(p) ? p : onServer(p) ? `${p}: fetching it from the cave…` : `${p} is not in this cave’s scans`} class:picked={pickedPages.has(p)} onclick={(e) => pageClick(e, p, mine)}>{p.slice(p.lastIndexOf('/') + 1)}{#if drifted(p)} <span class="chip warnchip" title="The survey changed under this page since it was matched: check its matches">changed</span>{/if}</button>
        {/each}
      {/if}
      {#if scans.loading}<div class="kept" role="status">{scans.loading}</div>{/if}
      {#if isDesktop() && scans.root && !scans.loading}<div class="kept" role="status" title={scans.root}><FolderOpen size={12} /> {scans.folder}</div>{/if}
      <div class="head">This cave’s scans {#if scans.shown.length}<span class="n">{scans.shown.length}</span>{/if}</div>
      {#if pages.total}<div class="kept" role="status">Uploading scans: {pages.sent} of {pages.total}</div>{/if}
      {#if pages.problem}<div class="kept err" role="alert"><span>{pages.problem}</span><button class="dismiss" aria-label="Dismiss this message" title="Dismiss" onclick={() => (pages.problem = '')}><X size={12} /></button></div>{/if}
      {#if localOnly.length && room.role !== 'watcher'}
        <div class="kept" title={caveOnServer() ? 'These pages were read from a folder on this computer and are not kept with the cave yet, so your other devices and people you share the cave with do not see them.' : 'These pages were read from a folder on this computer and are not kept with the cave yet. Keep them to have them in this browser with the cave and inside its file.'}>
          {localOnly.length} page{localOnly.length === 1 ? ' is' : 's are'} only on this computer.
        </div>
      {/if}
      {#if scans.shown.length}
        <input type="search" placeholder="Find a scan" bind:value={filter} aria-label="Find a scan" />
      {/if}
      <div class="tree" role="tree">
        {#each rows as r (r.path)}
          {#if r.kind === 'folder'}
            <button class="folder" class:complete={allDone(r)} style="padding-left: {6 + r.depth * 14}px" role="treeitem" aria-selected="false" aria-expanded={!r.collapsed} oncontextmenu={(e) => openMenu(e, r)} onclick={() => toggleFolder(r.path)}>
              {#if r.collapsed}<ChevronRight size={13} />{:else}<ChevronDown size={13} />{/if}<Folder size={13} /> {r.name}
              <span class="n" title="Pages marked complete / pages in this folder">{countDone(filesUnder(scans.shown, r.path), done)}/{r.count}</span>{#if allDone(r)}<Check size={12} class="ok" />{/if}
            </button>
          {:else}
            <button class="file" class:sel={scans.selected === r.path} class:complete={done.has(r.path)} style="padding-left: {20 + r.depth * 14}px" role="treeitem" aria-selected={scans.selected === r.path} title={r.path} oncontextmenu={(e) => openMenu(e, r)} class:picked={pickedPages.has(r.path)} onclick={(e) => pageClick(e, r.path, fileOrder)}>
              {#if done.has(r.path)}<Check size={12} class="ok" />{/if}<span class="fname">{r.name}</span>{#each tripsOf(r.path) as t}<span class="chip">{tripName(t)}</span>{:else}<span class="chip muted">{hasMatches(r.path) ? 'no trip' : 'not placed'}</span>{/each}
            </button>
          {/if}
        {:else}
          {#if !scans.shown.length && room.role !== 'watcher'}<button class="add" onclick={open}><ImagePlus size={14} /> Add scans</button>
          {:else}<p class="none">{scans.shown.length ? 'No scan matches' : 'No scans'}</p>{/if}
        {/each}
      </div>
      {#if scans.hidden.length}
        <details class="hiddenlist">
          <summary oncontextmenu={(e) => openHiddenMenu(e)}>Hidden ({scans.hidden.length})</summary>
          {#each scans.hidden as p (p)}
            <div class="hid">
              <button class="file" class:picked={pickedPages.has(p)} aria-pressed={pickedPages.has(p)} title={p} oncontextmenu={(e) => openHiddenMenu(e, p)} onclick={(e) => pageClick(e, p, scans.hidden)}><span class="fname">{p.slice(p.lastIndexOf('/') + 1)}</span></button>
              {#if room.role !== 'watcher'}<button class="show" onclick={() => showAgain([p])} title="Show this page in CaveCAD again">Show</button>{/if}
            </div>
          {/each}
        </details>
      {/if}
    </div>
    <!-- svelte-ignore a11y_no_noninteractive_tabindex: the divider is a keyboard-adjustable separator -->
    <div class="split" role="separator" aria-orientation="vertical" aria-label="Resize the scan tree" aria-valuenow={treeWidth} tabindex="0" title="Drag to resize the tree (double-click to reset)" onpointerdown={dragTree} onkeydown={nudgeTree} ondblclick={() => setTreeWidth(220)}></div>
    {#if scans.url}
      {#key scans.url}<ScanViewer url={scans.url} kind={scans.kind} name={scans.selected} marks={align.on && workable ? (al?.anchors ?? []).map((a) => ({ px: a.px, py: a.py, label: a.label || `${formatLength(a.x ?? 0, cave.units, 1)}, ${formatLength(a.y ?? 0, cave.units, 1)}` })) : []} pending={align.on ? align.pending : null} snapFrom={wallScale ? align.pending : null} snapNotes={wallNotes} picking={(align.on || trimming.on) && workable} onpick={picked} trim={workable ? savedTrim : null} draft={trimming.on ? trimming.draft : []} tracing={trimming.on && workable} onstroke={saveTrim} />{/key}
    {:else}
      <div class="empty"></div>
    {/if}
  </div>
</div>

<style>
  .file.picked { outline: 1px solid var(--accent); outline-offset: -1px; }
  .panel { display: flex; flex-direction: column; height: 100%; background: var(--panel); color: var(--text); font-size: 13px; outline: none; }
  .panel.over { box-shadow: inset 0 0 0 2px var(--accent); }
  .bar { display: flex; flex-wrap: wrap; align-items: center; gap: 8px; padding: 6px 10px; border-bottom: 1px solid var(--line); }
  button { display: inline-flex; align-items: center; gap: 4px; font: inherit; font-size: 12px; padding: 3px 8px; border: 1px solid var(--line); border-radius: var(--radius); background: var(--panel-2); color: var(--text); cursor: pointer; }
  button:disabled { opacity: 0.5; cursor: default; }
  .hint { color: var(--muted); font-size: 12px; }
  input, select { font: inherit; font-size: 12px; padding: 3px 6px; border: 1px solid var(--line); border-radius: var(--radius); background: var(--panel-2); color: var(--text); min-width: 0; }
  .msg { color: var(--muted); font-size: 12px; }
  .split { flex: none; width: 5px; cursor: col-resize; background: var(--line); touch-action: none; }
  .split:hover, .split:focus-visible { background: var(--accent); outline: none; }
  .alignbar { display: flex; flex-wrap: wrap; align-items: center; gap: 8px; padding: 5px 10px; border-bottom: 1px solid var(--line); background: var(--accent-bg); font-size: 12px; }
  .match { display: inline-flex; align-items: center; gap: 2px; padding: 0 3px 0 8px; border: 1px solid var(--line); border-radius: 999px; background: var(--panel); }
  .match .x { border: none; background: none; padding: 2px; }
  .rms { color: var(--muted); }
  .alignbar.drift { border-color: var(--warn); }
  .warnchip { color: var(--warn); border-color: var(--warn); }
  .done { margin-left: auto; background: var(--accent-bg); border: 1px solid var(--accent); color: var(--text); }
  .body { flex: 1; min-height: 0; display: flex; }
  .side { flex: none; display: flex; flex-direction: column; gap: 2px; padding: 6px; border-right: 1px solid var(--line); overflow: auto; }
  .side > * { flex: none; }
  .head { font-size: 11px; font-weight: 600; color: var(--muted); padding: 6px 4px 2px; }
  .n { color: var(--muted); font-weight: 400; margin-left: 4px; font-size: 11px; }
  .tree { display: flex; flex-direction: column; }
  .side button.folder, .side button.file { border: none; background: none; text-align: left; padding: 3px 6px; border-radius: 4px; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .side button.folder { font-weight: 600; }
  .side button:hover { background: var(--panel-2); }
  .side button.sel { background: var(--accent-bg); }
  .side button.gone { color: var(--muted); text-decoration: line-through; }
  .chip.muted { opacity: 0.7; font-style: italic; }
  .side button.file .fname { overflow: hidden; text-overflow: ellipsis; }
  .chip { margin-left: 6px; padding: 0 5px; border-radius: 999px; border: 1px solid var(--line); font-size: 10px; color: var(--muted); }
  .side button.complete { color: var(--muted); }
  .side :global(.ok) { color: #34c759; flex: none; margin-right: 3px; }
  .veil { position: fixed; inset: 0; z-index: 60; }
  .menu { position: fixed; z-index: 61; min-width: 170px; background: var(--panel); border: 1px solid var(--line); border-radius: 8px; padding: 4px; box-shadow: 0 6px 24px rgba(0, 0, 0, 0.35); display: flex; flex-direction: column; }
  .menu .what { font-size: 11px; color: var(--muted); padding: 4px 8px; max-width: 260px; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .menu hr { border: none; border-top: 1px solid var(--line); margin: 4px 2px; width: 100%; }
  .menu button { border: none; background: none; text-align: left; padding: 6px 8px; border-radius: 4px; }
  .menu button:hover { background: var(--accent-bg); }
  .menu button.danger { color: var(--danger); }
  .kept { font-size: 11px; color: var(--muted); padding: 0 4px 4px; }
  .kept.err { color: var(--danger); display: flex; align-items: flex-start; gap: 4px; }
  .kept.err span { flex: 1; min-width: 0; overflow-wrap: anywhere; }
  .dismiss { flex: none; border: none; background: none; color: inherit; padding: 2px; }
  .msg .dismiss { margin-left: 4px; vertical-align: middle; }
  .hiddenlist { margin-top: auto; padding: 6px 4px 2px; font-size: 11px; color: var(--muted); }
  .hiddenlist summary { cursor: pointer; }
  .hid { display: flex; align-items: center; gap: 6px; padding: 2px 0 2px 12px; }
  .side .hid button.file { flex: 1; min-width: 0; font-size: 11px; color: var(--muted); }
  .side .hid button.file.picked { background: var(--accent-bg); color: var(--text); }
  .hid button.show { flex: none; font-size: 11px; padding: 1px 6px; }
  .rootbox { flex: 1; min-width: 240px; font-family: var(--mono, monospace); }
  code { font-family: var(--mono, monospace); user-select: all; word-break: break-all; }
  .none { color: var(--muted); font-size: 12px; padding: 8px 4px; }
  .tree > .add { margin: 8px 4px; display: inline-flex; align-items: center; gap: 4px; }
  .empty { flex: 1; display: grid; place-items: center; color: var(--muted); }
</style>
