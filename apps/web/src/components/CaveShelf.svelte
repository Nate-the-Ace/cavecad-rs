<script lang="ts">
  // The Cave Shelf: the page CaveCAD opens on. Down the left are the caves this browser keeps, those on the CaveCAD server
  // it does not have yet (server-caves.svelte.ts) and a few samples, as tabs; the open tab runs into its page. All caves
  // shows them as pictures or a list, in the groups the person made (cave-groups.svelte.ts); a cave's own page shows how
  // big it is, its open ends and its trips. A click picks and a double click opens; the bar at the foot acts on what is
  // picked. Nothing here changes a cave except by opening it. The look is in shelf.css.
  // `embedded` (the phone's Caves tab, Get ready) draws a list of the caves inline instead, filling its parent: a tap opens
  // one, its three dots show its details, and Escape only cancels a removal.
  import { inHere, keeper } from '../lib/where';
  import { deliverFile } from '../lib/deliver-file';
  import { CAPTURE } from '../lib/capture-build'; // a test build's phone shelf offers the samples too
  import { Share, Trash2 } from '@lucide/svelte';
  import { ask } from '../lib/ask';
  import { phone } from '../lib/phone.svelte';
  import { room } from '../lib/room.svelte';
  import { untrack } from 'svelte';
  import { can } from '../lib/can.svelte';
  import { outsideCopyNeeded } from '../lib/storage-guard';
  import { Archive, BookOpen, ChevronDown, ChevronRight, Cloud, Download, Ellipsis, EllipsisVertical, Footprints, FolderPlus, Import, LayoutGrid, List, PenLine, Pencil, Plus, ScanLine, Search, SlidersHorizontal, Star, TriangleAlert, Users, X } from '@lucide/svelte';
  import { cave, setPicks, type PickKind } from '../lib/cave.svelte';
  import { listClick } from '../lib/pick-run';
  import { DAMAGED_SAMPLE, DEMOS } from '../lib/demos';
  import { engine, loadEngine, type CaveSummary } from '../lib/engine';
  import { openCave } from '../lib/files';
  import DamagePlan from './DamagePlan.svelte';
  import { openRepair } from '../lib/repair.svelte';
  import { openAtTrip, newTripOn, newTripOnSample, openKept, openSample, recoverKept, startTripAt } from '../lib/caves';
  import { deleteEverywhere, leaveShared, openServerCave, refreshServerCaves, serverCaves, type OtherCave } from '../lib/server-caves.svelte';
  import { account } from '../lib/account.svelte';
  import { backupAll, backupsOf, redrawSummaries, checkShelf, keptBytes, listed, noteCopiedOut, retryStorage, forgetCave, homeOf, loadShelf, readLastCave, setFavorite, setFavoriteRoom, setRecordHome, setStartup, shelf, setBringInUndo, summaryOf, trashed, untrashCave, type ShelfRecord } from '../lib/shelf.svelte';
  import { copyOfParts, openBringIn, undoBringIn } from '../lib/bring-in.svelte';
  import { shownName, undoesOf } from '../lib/bring-in';
  import { findFolder, reachable, revealHome } from '../lib/cavefolder.svelte';
  import { folderExistsNative, isDesktop } from '../lib/desktop';
  import { formatLength, formatVolume } from '../lib/units';
  import { voidState } from '../lib/void.svelte';
  import { contextMenu, openContextMenu, type MenuEntry } from '../lib/context-menu.svelte';
  import CaveHistory from './CaveHistory.svelte';
  import { tour } from '../lib/tour.svelte';
  import CaveLines from './CaveLines.svelte';
  import { onPad } from '../lib/on-pad';
  import { pagesLeft } from '../lib/pad-pages.svelte';
  import { pad, type PadJob } from '../lib/pad.svelte';
  import { switchCave } from '../lib/pad-cave.svelte';
  import { openReady } from '../lib/cave-mode.svelte';
  import { blank, fly, flying, frames, soon } from '../lib/flight';
  import { inApp, shade, up } from '../lib/motion';
  import { mapCommands } from '../lib/map-commands';
  import UserMenu from './UserMenu.svelte';
  import { addGroup, caveGroups, removeGroup, renameGroup, setGroup } from '../lib/cave-groups.svelte';
  import { groupOf, type CaveKeys } from '../lib/cave-groups';
  import { factsOf, ordered, columnsStyle, nextColumns, readShelfView, SORTS } from '../lib/shelf-view';

  /** `onsignin`, `onsame`: the phone's; the second when the cave picked is the open one already. */
  let { embedded = false, onsignin, onsame }: { embedded?: boolean; onsignin?: () => void; onsame?: () => void } = $props();
  /** Showing: open as the window, or drawn inline. */
  const active = $derived(embedded || shelf.open);
  // whenever the shelf is looked at, caves saved since their last file check are checked, so a damaged one is marked
  $effect(() => {
    if (active) void checkShelf();
  });

  let search = $state('');
  /** The cave picked on the left: a record id, `sample:<id>`, or ''. */
  let picked = $state('');
  /** The phone: the window with a cave's details (opened from the three dots beside its name). */
  let info = $state(false);
  /** A tap on a cave in the list: on the phone it opens the cave (its details are behind the three dots), in the window it picks it. */
  /** The person picked a cave themself: the shelf's own choice of where to start no longer moves it. */
  let chosen = false;
  /** The tutorial's pick-and-open steps allow only their sample cave: every other cave is greyed out until the step moves on. */
  const lockTo = $derived(tour.active ? tour.steps[tour.i]?.lockShelfTo : undefined);
  const locked = (id: string) => !!lockTo && lockTo !== id;

  function pick(id: string) {
    chosen = true;
    picked = id;
    if (onsame && id === shelf.currentId && cave.hasCave) return onsame();
    if (embedded) void open();
  }
  let summary = $state<CaveSummary | null>(null);
  /** The open end the next trip would start from. */
  let from = $state('');
  let message = $state('');
  /** The cave whose earlier versions are being picked from (its room), or null. */
  let history = $state<{ roomId: string; name: string } | null>(null);
  $effect(() => {
    if (active) {
      void loadEngine().then(() => loadShelf()).then(() => refreshServerCaves());
      message = '';
    }
  });

  // While open, the caves on the server are read again now and then: a key handed over by another device shows up,
  // and a cave someone asked to open opens by itself once its key is here (server-caves.svelte.ts).
  $effect(() => {
    if (!active) return;
    void account.phase; // signing in (or out) while the shelf is open reads the list again
    void account.member?.id;
    untrack(() => void loadEngine().then(() => refreshServerCaves()));
    // (a phone without signal does not ask: the list is read again when the Caves tab opens or signal comes back)
    const t = setInterval(() => !(phone.on && (navigator.onLine === false || room.status === 'offline')) && void refreshServerCaves(), 15_000);
    return () => clearInterval(t);
  });

  const shown = $derived(listed(shelf.records).filter((r) => shownName(r).toLowerCase().includes(search.trim().toLowerCase())));
  const record = $derived(shelf.records.find((r) => r.id === picked) ?? null);
  /** The cave on the right is the one open now: its trip rows pick the trip (desktop; the phone picks from Survey). */
  const openHere = $derived(!!record && record.id === shelf.currentId && cave.hasCave && !phone.on);
  const pickedTrips = $derived(new Set(cave.picks.filter((p) => p.kind === 'trip').map((p) => p.id)));
  let tripAnchor = '';
  /** The trip rows: live from the open cave (its edits since the last save show), else the kept summary. */
  const tripRows = $derived.by(() => {
    if (openHere) {
      void cave.version;
      try {
        const live = engine.shelfSummary()?.trips;
        if (live) return live;
      } catch {
        /* the kept summary below */
      }
    }
    return summary?.trips ?? [];
  });
  function shelfTripClick(e: MouseEvent, id: string, order: string[]) {
    if (!openHere) return;
    const toggle = e.metaKey || e.ctrlKey;
    const next = listClick(cave.picks, 'trip', order, tripAnchor || id, id, { shift: e.shiftKey, toggle });
    if (!e.shiftKey) tripAnchor = id;
    setPicks(next as { kind: PickKind; id: string }[]);
    // a plain click also turns the Notebook to that trip
    if (!e.shiftKey && !toggle) cave.trip = id;
  }
  /** The Samples group, folded once the shelf has a cave of its own (open while the tutorial points at one). */
  let samplesOpen = $state(false);
  const showSamples = $derived(samplesOpen || !shelf.records.length || !!tour.active);
  const sample = $derived(picked.startsWith('sample:') ? (DEMOS.find((d) => `sample:${d.id}` === picked) ?? null) : null);
  /** A cave on the server this browser does not keep yet. */
  const remote = $derived(can('server') && picked.startsWith('server:') ? (serverCaves.list.find((c) => `server:${c.id}` === picked) ?? null) : null);
  const remoteShown = $derived(serverCaves.list.filter((c) => (c.name ?? '').toLowerCase().includes(search.trim().toLowerCase()) || (!c.name && !search.trim())));
  /** A cave on the server starred on any device (the account's list). */
  const starred = (roomId: string) => shelf.favoriteRooms.includes(roomId);
  // favourites first here too, as in the list above
  const remoteMine = $derived(remoteShown.filter((c) => c.role === 'owner').sort((a, b) => Number(starred(b.id)) - Number(starred(a.id))));
  const remoteShared = $derived(remoteShown.filter((c) => c.role !== 'owner'));
  /** "Nathan's" (and "watching") for a cave shared with this member, or '' for their own. */
  /** Why a cave on the server cannot open here yet, in plain words: it is still on its way from a device that has it. */
  function comingOver(c: { id: string; role: string; ownerName: string }): string {
    const from = c.role === 'owner' ? 'your other device. Open CaveCAD there once' : `${c.ownerName || 'the person who shared it'}. It arrives the next time they have CaveCAD open`;
    return `Still coming over from ${from}${c.role === 'owner' ? ' and it arrives here' : ''}${serverCaves.waitingFor === c.id ? '; it opens by itself.' : '.'}`;
  }

  function whose(c: { role: string; ownerName: string }): string {
    if (c.role === 'owner') return '';
    return `${c.ownerName ? `${c.ownerName}'s` : 'shared with you'}${c.role === 'watcher' ? ' · watching' : ''}`;
  }
  const sharedOf = (shelfId: string) => serverCaves.all.find((c) => c.shelfId === shelfId && c.role !== 'owner');

  // Start on the cave in use, else the one this account opened last (on any device), else the first kept, else a sample.
  $effect(() => {
    if (!active) {
      chosen = false;
      page = 'all';
      return;
    }
    void shelf.records; // and again when the list changes (another person signed in or out): a cave no longer listed is not left picked
    void serverCaves.list.length; // and when the account's caves arrive from the server (the last one may be among them)
    untrack(() => {
      if (chosen && picked && (record || sample || remote)) return;
      const last = readLastCave();
      picked =
        shelf.records.find((r) => r.id === shelf.currentId)?.id ??
        (last ? (shelf.records.find((r) => r.roomId === last)?.id ?? (serverCaves.list.some((c) => c.id === last) ? `server:${last}` : undefined)) : undefined) ??
        // the iPad: a sample picked only because the kept caves were not read yet gives way to them
        (picked && (record || (sample && (chosen || !onPad())) || remote) ? picked : undefined) ??
        listed(shelf.records)[0]?.id ??
        `sample:${DEMOS[0].id}`;
    });
  });

  // What the cave on the right says about itself: kept with the record, read once if it has none (a
  // sample is read from its own file).
  $effect(() => {
    const rec = record;
    const smp = sample;
    const rem = remote;
    void loadEngine().then(() => {
      untrack(() => {
        summary = rec?.summary ?? (smp ? engine.shelfSummarizeDemo(smp.json) : (rem?.summary ?? null));
        from = '';
        if (rec && !rec.summary) void summaryOf(rec).then((s) => rec.id === picked && (summary = s));
      });
    });
  });

  // An open end to start from: the newest by default.
  $effect(() => {
    const s = summary;
    untrack(() => {
      if (s && !from) from = s.ends[0]?.station ?? '';
    });
  });

  const length = (m: number) => formatLength(m, cave.units, 0);
  const when = (ms: number) => new Date(ms).toLocaleString(undefined, { dateStyle: 'medium', timeStyle: 'short' });
  const health = (s: CaveSummary) => (s.empty ? 'nothing surveyed yet' : s.worst_percent === null ? 'no survey loops yet' : `worst loop ${s.worst_percent.toFixed(1)}% off`);
  /** What the loop number means, on hover. */
  const HEALTH_HINT = 'Where the survey comes back round to a station it already reached, the two ways never meet exactly. This is how far off the worst loop is, as a share of its length: under about 1% is good; much more usually means a misread or mistyped shot.';

  async function run(job: Promise<string | null>) {
    info = false;
    const problem = await job;
    message = problem ?? '';
  }

  /** Opens a recovered cave (if it is not the one on screen) and its Repair window. */
  async function repairIt(rec: ShelfRecord) {
    if (shelf.currentId !== rec.id) {
      const problem = await openKept(rec.id);
      if (problem !== null) {
        message = problem;
        return;
      }
    }
    shelf.open = false;
    openRepair();
  }

  // a cave just put on the shelf for the person to look at (the practice cave): pick it
  $effect(() => {
    if (shelf.select && shelf.records.some((r) => r.id === shelf.select)) {
      picked = page = shelf.select;
      shelf.select = '';
    }
  });

  /** The open ends as chips would take more than one row: they are offered as a dropdown instead. */
  let endsRow = $state<HTMLElement | null>(null);
  let endsWrap = $state(false);
  $effect(() => {
    const row = endsRow;
    void summary?.ends.length;
    if (!row) return;
    const measure = () => {
      const chips = row.querySelectorAll<HTMLElement>('.chip');
      endsWrap = chips.length > 1 && chips[chips.length - 1].offsetTop > chips[0].offsetTop;
    };
    measure();
    const watch = new ResizeObserver(measure);
    watch.observe(row);
    return () => watch.disconnect();
  });

  /** The damaged originals kept under the picked cave, and the one whose removal is being asked about. */
  const backups = $derived(record ? (void shelf.records, backupsOf(record.id)) : []);
  let removingBackup = $state('');
  async function removeBackup(id: string) {
    removingBackup = '';
    await forgetCave(id);
  }

  /** Recovering a damaged cave: which one is being worked on (its buttons wait), and how. */
  let recovering = $state('');
  async function recover(rec: ShelfRecord) {
    if (recovering) return;
    recovering = rec.id;
    try {
      await run(recoverKept(rec.id, 'readable'));
    } finally {
      recovering = '';
    }
  }


  /** The picked cave's folder is not where it was. A browser that has not been allowed to look yet is not asked here. */
  let lost = $state(false);
  $effect(() => {
    const rec = record;
    lost = false;
    if (!rec?.home) return;
    void (async () => {
      const home = await homeOf(rec);
      let gone = !home;
      if (home?.kind === 'path') gone = !isDesktop() || !(await folderExistsNative(home.path));
      else if (home && (await home.handle.queryPermission?.({ mode: 'readwrite' })) === 'granted') gone = !(await reachable(home, false));
      if (record?.id === rec.id) lost = gone;
    })();
  });

  async function find(rec: ShelfRecord) {
    const home = await findFolder(rec.home?.file ?? `${rec.name}.cavecad`).catch((e) => String(e));
    if (home === null) return;
    if (typeof home === 'string') return (message = home);
    await setRecordHome(rec.id, home);
    lost = false;
    message = '';
  }

  async function keepHere(rec: ShelfRecord) {
    if (!await ask(`Keep “${rec.name}” ${inHere()} only? Nothing more is written to ${rec.home?.label}; the folder itself is not touched.`)) return;
    await setRecordHome(rec.id, null);
    lost = false;
  }

  async function reveal(rec: ShelfRecord) {
    const home = await homeOf(rec);
    if (!home || !(await revealHome(home).catch(() => false))) message = `That cave's folder is ${rec.home?.label ?? 'not set'}.`;
  }

  /** Fetches a cave from the server; one with no key here yet waits, and opens by itself when the key arrives. */
  const openRemote = async (id: string) => ((info = false), (message = await openServerCave(id)));

  /** Opens the picked cave. On the iPad its picture on the shelf grows into the Map (lib/flight.ts). */
  async function open() {
    if (onPad() && !embedded) return goTo(bare ? 'scans' : 'draw');
    const flies = inApp() && !embedded && !!record;
    const from = flies ? [...document.querySelectorAll(`[data-picture="${CSS.escape(record!.id)}"]`)].map((n) => n.getBoundingClientRect()).sort((a, b) => b.width - a.width)[0] : undefined;
    const seen = record?.summary ?? null;
    if (!from) return openIt();
    const lift = blank();
    await flying(async () => {
      await openIt();
      if (shelf.open || message) return;
      await soon(() => mapCommands.where?.([0, 0, 0]));
      await frames(2);
      const room = mapCommands.room?.();
      const flight = room && fly(seen, from, room, true);
      lift();
      await flight;
    }).finally(lift);
  }
  /**
   * The iPad: opens the picked cave (at the picked trip) for a job, or for a trip. Draw grows the cave's picture into the
   * drawing. The cave open already is not opened again.
   */
  async function goTo(job: PadJob | 'trip', station = '') {
    if (pad.job || serverCaves.opening) return;
    const from = record && document.querySelector(`.leaf [data-picture="${CSS.escape(record.id)}"]`)?.getBoundingClientRect();
    const seen = record?.summary ?? null;
    if (job !== 'trip') pad.job = job; // first: with no job on screen the shelf comes back
    const lift = job === 'draw' && from ? blank() : () => {};
    const into = async () => {
      message = '';
      if (openHere) shelf.open = job === 'trip';
      else await (tripPicked && record ? atTrip(tripPicked.index) : openIt());
      if (message || !cave.hasCave || (shelf.open && job !== 'trip')) {
        pad.job = '';
        shelf.open = true;
        return;
      }
      if (job === 'trip') {
        shelf.open = true; // stays behind the trip's sheet, until the trip starts
        return openReady('trip', true, station);
      }
      if (job !== 'draw') return;
      await switchCave(true, { quick: true, draw: true });
      if (!from) return void mapCommands.fit?.();
      await soon(() => mapCommands.where?.([0, 0, 0]));
      await frames(2);
      const room = mapCommands.room?.();
      const flight = room && fly(seen, from, room, true);
      lift();
      await flight;
    };
    await (job === 'draw' && from ? flying(into) : into()).finally(lift);
  }
  // back on the iPad's shelf, or with a cave just started: the open cave is the one picked
  $effect(() => {
    if (onPad() && !embedded && shelf.open && shelf.currentId) untrack(() => (picked = shelf.currentId));
  });
  const openIt = () => (record ? run(openKept(record.id)) : sample ? run(openSample(sample.id)) : remote ? openRemote(remote.id) : undefined);
  const newTrip = () => (onPad() && !embedded ? goTo('trip', from) : record ? run(newTripOn(record.id, from)) : sample ? run(newTripOnSample(sample.id, from)) : remote ? newTripOnRemote(remote.id) : undefined);

  /** A cave on the server but not on this computer yet: fetch it, then start the trip on it. One whose key has not
   * reached this device yet cannot be opened, so it says so rather than starting a trip on the wrong cave. */
  async function newTripOnRemote(id: string) {
    message = await openServerCave(id);
    if (message) return;
    if (engine.roomId() !== id) {
      message = 'This cave is not on this computer yet: it opens by itself once its key arrives, then start the trip.';
      return;
    }
    message = startTripAt(from) ?? '';
  }
  const atTrip = (index: number) => record && run(openAtTrip(record.id, index));

  async function importFile() {
    const r = await openCave();
    if (r && r.ok) shelf.open = false;
    else if (r) message = r.message;
  }

  /** One zip of every kept cave, to keep somewhere else. */
  async function backup() {
    const { bytes, count } = await backupAll();
    if (!count) return;
    const url = URL.createObjectURL(new Blob([bytes as BlobPart], { type: 'application/zip' }));
    const a = document.createElement('a');
    a.href = url;
    a.download = `cavecad-backup-${new Date().toISOString().slice(0, 10)}.zip`;
    a.click();
    URL.revokeObjectURL(url);
    void noteCopiedOut(shelf.records.map((r) => r.id));
  }

  // ---- the phone's shelf (spec 2026-12-31-phone-simple-design; mockup docs/prototypes/phone-cave-shelf-mockup.html) ----
  const pocket = $derived(embedded && phone.on);
  /** The cave's newest save is nowhere but on this phone. A folder of its own is on the phone too, so it does not count. */
  const onlyPhone = (rec: ShelfRecord) => !(rec.roomId && can('server')) && !((rec.copiedOutAt ?? 0) >= rec.updated);
  const recent = $derived([...listed(shelf.records)].sort((a, b) => b.updated - a.updated));
  /** The phone asks before a cave goes, and says what goes with it. */
  let dropping = $state(false);
  async function drop(rec: ShelfRecord) {
    await forgetCave(rec.id);
    picked = '';
    info = dropping = false;
  }
  /** Hands a copy over by the share sheet; it counts as copied out only once it was handed over. */
  async function sendCopy(rec: ShelfRecord) {
    const bytes = await keptBytes(rec.id);
    if (!bytes) return void (message = 'This cave could not be read.');
    if (await deliverFile(`${rec.name}.cavecad`, bytes, 'application/octet-stream')) void noteCopiedOut([rec.id]);
  }

  async function download(id: string) {
    const bytes = await keptBytes(id);
    const rec = shelf.records.find((r) => r.id === id);
    if (!bytes || !rec) return;
    const url = URL.createObjectURL(new Blob([bytes as BlobPart], { type: 'application/octet-stream' }));
    const a = document.createElement('a');
    a.href = url;
    a.download = `${rec.name}.cavecad`;
    a.click();
    URL.revokeObjectURL(url);
    if (!rec.backupOf) void noteCopiedOut([id]);
  }

  /** The picked cave has no copy outside this browser, or only an old one (storage-guard.ts `outsideCopyNeeded`). */
  const exposed = $derived(record && !record.damage ? outsideCopyNeeded({ hasFolder: !!record.home, onServer: !!record.roomId && can('server'), copiedOutAt: record.copiedOutAt, updated: record.updated }, Date.now()) : null);

  /**
   * Removing a cave, one at a time and on purpose: a kept cave can come off this computer only; a cave of the member's
   * own on the server can be deleted everywhere (after typing its name); a cave shared with them can be left.
   */
  let removing = $state<{ rec: ShelfRecord | null; server: OtherCave | null; step: 'choose' | 'delete' } | null>(null);
  let typed = $state('');
  let removeBusy = $state(false);
  let removeProblem = $state('');
  /** The cave on the server for a kept record, when it has one. A free user's records keep their roomId after a sign-out, but server wording is for members only. */
  const onServer = (rec: ShelfRecord | null) => (can('server') && rec?.roomId ? (serverCaves.all.find((c) => c.id === rec.roomId) ?? null) : null);
  /** What the person types to delete: the cave's name, or DELETE when the server has no readable name. */
  const removingName = $derived(removing ? ((removing.rec ? shownName(removing.rec) : undefined) ?? removing.server?.name ?? '') : '');
  const typedOk = $derived(typed.trim().toLowerCase() === (removingName || 'delete').trim().toLowerCase());

  function remove(rec: ShelfRecord | null, server: OtherCave | null = onServer(rec)) {
    info = false;
    typed = '';
    removeProblem = '';
    removing = { rec, server, step: 'choose' };
  }
  async function removeHere() {
    const rec = removing?.rec;
    if (!rec) return;
    await forgetCave(rec.id);
    if (picked === rec.id) picked = '';
    removing = null;
  }
  async function deleteIt() {
    const c = removing?.server;
    if (!c || !typedOk) return;
    removeBusy = true;
    removeProblem = await deleteEverywhere(c.id);
    removeBusy = false;
    if (removeProblem) return;
    if (removing?.rec && picked === removing.rec.id) picked = '';
    if (picked === `server:${c.id}`) picked = '';
    removing = null;
  }
  async function leaveIt() {
    const c = removing?.server;
    if (!c) return;
    removeBusy = true;
    removeProblem = await leaveShared(c.id);
    removeBusy = false;
    if (removeProblem) return;
    if (picked === `server:${c.id}` || (removing?.rec && picked === removing.rec.id)) picked = '';
    removing = null;
  }

  /** What the shelf itself can do, wherever it is right-clicked: the buttons under the list and in the footer. */
  function shelfItems(): MenuEntry[] {
    return [
      { label: 'New cave…', run: () => newCave() },
      ...(!embedded ? [{ label: 'Import file…', run: () => void importFile() }] : []),
      ...(shelf.records.length ? [{ label: 'Back up all caves…', run: () => void backup() }] : []),
      ...(!embedded ? [{ label: 'Open this window at startup', checked: shelf.startup, run: () => setStartup(!shelf.startup) }] : []),
    ];
  }

  /**
   * The right-click menu on any cave in the list (kept here, on the server, or a sample): the same things as the
   * buttons beside it. The cave is picked first, so what the menu runs acts on it.
   */
  function rightClick(e: MouseEvent, id: string) {
    e.preventDefault();
    e.stopPropagation();
    const items = caveItems(id, picked === id);
    chosen = true;
    picked = id;
    openContextMenu(e.clientX, e.clientY, items);
  }
  function caveItems(id: string, was: boolean): MenuEntry[] {
    // the open end shown belongs to the cave picked before: name it only when it is this cave's
    const trip = { label: was && from ? `New trip from ${from}` : 'New trip', run: () => void newTrip() };
    const rec = shelf.records.find((r) => r.id === id);
    const srv = id.startsWith('server:') ? serverCaves.list.find((c) => `server:${c.id}` === id) : undefined;
    const smp = id.startsWith('sample:') ? DEMOS.find((d) => `sample:${d.id}` === id) : undefined;
    let items: MenuEntry[] = [];
    if (rec) {
      items = [
        { heading: shownName(rec) },
        { label: 'Open', run: () => void open() },
        trip,
        'separator',
        { label: rec.favorite ? 'Remove from favourites' : 'Add to favourites ', run: () => void setFavorite(id, !rec.favorite) },
        { label: 'Download a copy…', run: () => void download(id) },
        ...(rec.damage ? [{ label: 'Repair…', run: () => void recover(rec) }] : []),
        ...(rec.openRepairs ? [{ label: 'Repair…', run: () => void repairIt(rec) }] : []),
        ...(rec.home?.path && isDesktop() ? [{ label: 'Show its folder', run: () => void reveal(rec) }] : []),
        ...(rec.home ? [{ label: 'Find its folder…', run: () => void find(rec) }] : []),
        ...(can('server') && rec.roomId ? [{ label: 'An earlier version…', run: () => (history = { roomId: rec.roomId ?? '', name: rec.name }) }] : []),
        ...groupItems({ id: rec.id, room: rec.roomId }),
        ...bringInItems(rec),
        'separator',
        { label: 'Remove…', danger: true, run: () => remove(rec) },
      ];
    } else if (srv) {
      const busy = !!serverCaves.opening;
      items = [
        { heading: srv.name ?? (srv.role === 'owner' ? 'A cave from another device' : 'A shared cave') },
        { label: 'Open', disabled: busy, run: () => void open() },
        { ...trip, disabled: busy || !srv.hasKey },
        'separator',
        { label: starred(srv.id) ? 'Remove from favourites' : 'Add to favourites ', run: () => void setFavoriteRoom(srv.id, !starred(srv.id)) },
        ...groupItems({ room: srv.id }),
        'separator',
        { label: srv.role === 'owner' ? 'Delete…' : 'Leave…', danger: true, run: () => remove(null, srv) },
      ];
    } else if (smp) {
      items = [{ heading: smp.title.replace(/ \(.*\)$/, '') }, { label: 'Open', run: () => void open() }, trip];
    }
    return [...items, 'separator', ...shelfItems()];
  }

  /**
   * Bringing one cave into another (desktop and web only): "Bring into <name>…" on a "<name> (from <device>)" copy whose
   * cave is on the shelf, and "Undo bring-in of <their name>" on a cave while its bring-in can still be undone.
   */
  function bringInItems(rec: ShelfRecord): MenuEntry[] {
    if (embedded || phone.on) return [];
    const out: MenuEntry[] = [];
    const { base, from } = copyOfParts(rec);
    const into = from ? listed(shelf.records).find((r) => r.id !== rec.id && !r.copyOf && shownName(r).trim().toLowerCase() === base.trim().toLowerCase()) : undefined;
    if (into) out.push({ label: `Bring into ${shownName(into)}…`, run: () => void bringItIn(rec.id, into.id) });
    if (rec.bringInUndo) out.push({ label: `Undo bring-in of ${rec.bringInUndo.theirName}`, run: () => void undoIt(rec.id) });
    return out.length ? ['separator', ...out] : [];
  }
  async function bringItIn(copyId: string, into: string) {
    const why = await openBringIn(copyId, into);
    if (why) message = why;
    else shelf.open = false;
  }
  async function undoIt(id: string) {
    message = await undoBringIn(id);
  }

  /** The shelf's Trash (a copy brought into another cave goes there): put back, or deleted for good after a confirm. */
  const trash = $derived(trashed(shelf.records));
  async function deleteForever(rec: ShelfRecord) {
    if (!await ask(`Delete “${shownName(rec)}” forever? It is removed from this computer and cannot be undone. A file you saved is not touched.`)) return;
    await forgetCave(rec.id);
    // an Undo bring-in that would bring this copy back ends with it (the caves it went into keep their earlier copies)
    for (const id of undoesOf(shelf.records, rec.id)) await setBringInUndo(id, null);
    if (picked === rec.id) picked = '';
  }

  /** A right click anywhere else on the shelf: what the shelf as a whole can do. */
  function blankClick(e: MouseEvent) {
    if (removing) return e.preventDefault(); // a removal is being asked about: nothing else until it is answered
    if (e.defaultPrevented || (e.target as HTMLElement).closest('input, textarea, [contenteditable]')) return;
    e.preventDefault();
    openContextMenu(e.clientX, e.clientY, shelfItems());
  }

  /** A trip in the picked cave's table. */
  function tripClick(e: MouseEvent, index: number, name: string) {
    if (!record) return;
    e.preventDefault();
    e.stopPropagation();
    openContextMenu(e.clientX, e.clientY, [
      { heading: name || 'Untitled trip' },
      { label: 'Open the cave at this trip', run: () => void (onPad() && !embedded ? ((tripAt = tripRows[index]?.id ?? tripAt), goTo('notebook')) : atTrip(index)) },
      ...(!embedded && openHere && pickedTrips.size ? [{ label: 'Trip settings', run: close }] : []),
    ]);
  }

  /** An open end of the picked cave. */
  function endClick(e: MouseEvent, station: string) {
    e.preventDefault();
    e.stopPropagation();
    openContextMenu(e.clientX, e.clientY, [
      { heading: station },
      { label: `New trip from ${station}`, disabled: !!serverCaves.opening, run: () => ((from = station), void newTrip()) },
      { label: from === station ? 'Do not start here' : 'Start the next trip here', run: () => (from = from === station ? '' : station) },
    ]);
  }

  function key(e: KeyboardEvent) {
    const at = e.target as HTMLElement;
    if (!embedded && document.querySelector('.cshelf .user .win')) return; // the user window is up: its keys are its own
    if (e.key === 'Escape') removing ? (removing = null) : info ? (info = false) : embedded || onPad() ? undefined : (shelf.open = false);
    else if (e.key === 'Enter' && !at.closest('input, select, button:not(.tl), textarea')) {
      e.preventDefault(); // (a picture is a button: Enter opens what is picked rather than picking it again)
      void (embedded ? open() : openPicked());
    }
  }

  /** Keys pressed while nothing has the focus (just opened, or a menu just closed) are the window's too. */
  function loose(e: KeyboardEvent) {
    if (!embedded && shelf.open && e.target === document.body && !e.defaultPrevented && !contextMenu.open && !history && !tour.active) key(e);
  }

  const close = () => (shelf.open = false);
  /** The window's way out: back to the open cave, or on with no cave. */
  const closeLabel = $derived(cave.hasCave ? 'Close' : 'Start empty');

  // ---- the window ----

  /** The page showing: `all`, or a cave (then it is the picked one too). */
  let page = $state('all');
  function turn(id: string) {
    page = id;
    tripAt = '';
    if (id !== 'all') pick(id);
  }
  // the page of a cave no longer listed goes back to All caves; the tutorial's look at a cave turns to one
  $effect(() => {
    if (page !== 'all' && page !== picked) page = 'all';
    else if (!record && !sample && !remote && page !== 'all') page = 'all';
    if (active && !embedded && tour.active && tour.steps[tour.i]?.id === 'about' && page === 'all') page = untrack(() => (picked ||= `sample:${DEMOS[0].id}`));
  });

  /** Pictures or a list, and the order: this device's, last choice kept. */
  const VIEW_KEY = 'cavecad.shelf.view';
  const look = $state(readShelfView(localStorage.getItem(VIEW_KEY)));
  /** Pictures; pressed again, another number of them across. */
  function pictures(e: MouseEvent) {
    if (look.view !== 'pictures') return void (look.view = 'pictures');
    const grid = (e.currentTarget as HTMLElement).closest('.cshelf')?.querySelector<HTMLElement>('.leaf .tiles, .tiles');
    if (grid) look.columns = nextColumns(getComputedStyle(grid).gridTemplateColumns.split(' ').length, grid.clientWidth);
  }
  $effect(() => localStorage.setItem(VIEW_KEY, JSON.stringify(look)));

  /** One cave as the window lists it, wherever it is kept. */
  interface Card {
    id: string;
    name: string;
    summary: CaveSummary | null;
    when: number;
    /** Null where a star makes no sense (a sample). */
    star: boolean | null;
    keys: CaveKeys;
    sign: 'server' | 'shared' | '';
    /** What the sign says. */
    says: string;
    /** Whose it is, or why it is not here yet. */
    note: string;
    damage: string;
  }
  const live = $derived.by(() => {
    if (embedded || !active || !cave.hasCave || !shelf.currentId) return null;
    void cave.version;
    try {
      return engine.shelfSummary();
    } catch {
      return null;
    }
  });
  const cards = $derived<Card[]>([
    ...listed(shelf.records).map((r) => {
      const by = sharedOf(r.id);
      const served = can('server') && !!r.roomId;
      return {
        id: r.id, name: shownName(r), when: r.updated, star: r.favorite, damage: r.damage?.found ?? '',
        summary: (r.id === shelf.currentId && live) || r.summary, keys: { id: r.id, room: r.roomId },
        sign: by ? ('shared' as const) : served ? ('server' as const) : ('' as const),
        says: by ? `Shared with you by ${by.ownerName || 'its owner'}` : 'On the CaveCAD server and this computer',
        note: by ? whose(by) : '',
      };
    }),
    ...(can('server') ? serverCaves.list : []).map((c) => ({
      id: `server:${c.id}`, name: c.name ?? (c.role === 'owner' ? 'A cave from another device' : 'A shared cave'), when: c.createdAt, star: starred(c.id), damage: '',
      summary: c.summary ?? null, keys: { room: c.id }, sign: c.role === 'owner' ? ('server' as const) : ('shared' as const),
      says: c.role === 'owner' ? 'On the CaveCAD server, from another device. Opening it brings it here.' : `Shared with you by ${c.ownerName || 'its owner'}`,
      note: serverCaves.opening === c.id ? 'Fetching…' : !c.hasKey ? 'Still coming over' : whose(c) || 'On your other devices',
    })),
  ]);
  /** The samples, drawn from their own files the first time they are looked at. */
  let sampleCards = $state.raw<Card[]>([]);
  const hits = (name: string) => name.toLowerCase().includes(search.trim().toLowerCase());
  const mine = $derived(ordered(cards.filter((c) => hits(c.name)), look.sort));
  const samplesUp = $derived(samplesOpen || !cards.length || !!search.trim() || !!tour.active);
  const samples = $derived(samplesUp ? sampleCards.filter((c) => hits(c.name)) : []);
  $effect(() => {
    if (embedded || !active || !samplesUp || sampleCards.length) return;
    void loadEngine().then(() => {
      sampleCards = DEMOS.map((d) => ({
        id: `sample:${d.id}`, name: d.title.replace(/ \(.*\)$/, ''), summary: engine.shelfSummarizeDemo(d.json), when: 0, star: null, keys: {}, sign: '', says: '',
        note: d.id === DAMAGED_SAMPLE ? 'Damaged on purpose, to practise Repair' : '', damage: '',
      }));
    });
  });
  // caves kept before the shelf had pictures get theirs while it is open
  $effect(() => {
    if (embedded || !active) return;
    let up = true;
    void loadEngine().then(() => loadShelf()).then(() => redrawSummaries(() => up));
    return () => (up = false);
  });
  const cardOf = (id: string) => cards.find((c) => c.id === id) ?? sampleCards.find((c) => c.id === id) ?? null;
  const card = $derived(cardOf(picked));
  const star = (c: Card) => (c.id.startsWith('server:') ? setFavoriteRoom(c.keys.room!, !c.star) : void setFavorite(c.id, !c.star));
  const count = (n: number, what: string) => `${n} ${what}${n === 1 ? '' : 's'}`;
  const about = (c: Card) => (c.summary ? (c.summary.empty ? 'Nothing surveyed yet' : `${length(c.summary.length_m)}, ${count(c.summary.trips.length, 'trip')}`) : '');
  const facts = $derived(card?.summary ? factsOf(card.summary, length, openHere && voidState.whole?.finished ? formatVolume(voidState.whole.void_m3, cave.units) : '') : []);
  /** Where the picked cave is kept, in a few words. */
  const kept = $derived.by(() => {
    if (sample) return 'A sample cave: your first change makes your own copy';
    if (remote) return card?.says ?? '';
    if (!record) return '';
    const place = record.home ? `In its folder, ${record.home.label}` : card?.sign ? card.says : exposed ? (exposed === 'old' ? 'Downloaded copy is older' : `Only ${inHere()}`) : `Kept ${inHere()}`;
    return `${place}, last saved ${when(record.updated)}`;
  });

  /** Groups: the headings on All caves, the one being named, and the cave being dragged over them. */
  const sections = $derived.by(() => {
    const groups = caveGroups.now.groups;
    const all = groups.length ? [...groups, { id: '', name: 'No group' }] : [{ id: '', name: '' }];
    return all.map((g) => ({ ...g, caves: mine.filter((c) => groupOf(caveGroups.now, c.keys) === g.id) })).filter((g) => g.caves.length || !search.trim());
  });
  let naming = $state('');
  let held = $state('');
  let over = $state<string | null>(null);
  function named(to: string) {
    if (naming && to.trim()) renameGroup(naming, to);
    naming = '';
  }
  function nameKey(e: KeyboardEvent & { currentTarget: HTMLInputElement }) {
    e.stopPropagation();
    if (e.key === 'Enter') named(e.currentTarget.value);
    else if (e.key === 'Escape') naming = '';
  }
  const ready = (el: HTMLInputElement) => (el.focus(), el.select());
  function dropIn(e: DragEvent, group: string) {
    e.preventDefault();
    const c = cardOf(held);
    if (c) setGroup(c.keys, group);
    held = '';
    over = null;
  }
  function groupItems(keys: CaveKeys): MenuEntry[] {
    if (embedded || !caveGroups.now.groups.length) return [];
    const now = groupOf(caveGroups.now, keys);
    return [{ label: 'Group', items: [...caveGroups.now.groups, { id: '', name: 'No group' }].map((g) => ({ label: g.name, checked: g.id === now, run: () => setGroup(keys, g.id) })) }];
  }
  /** Starts a cave; one started in a group goes in it once it is on the shelf. */
  let before = '';
  function newCave(group = '') {
    before = shelf.currentId;
    caveGroups.startIn = group;
    shelf.open = false;
    cave.newDialog = true;
  }
  $effect(() => {
    const id = shelf.currentId;
    if (embedded || !caveGroups.startIn || cave.newDialog || !id || id === before) return;
    untrack(() => setGroup({ id }, caveGroups.startIn));
    caveGroups.startIn = '';
  });

  /** The trip picked on a cave's page that is not the open cave (the open one's picks are the app's own). */
  let tripAt = $state('');
  const tripPicked = $derived(page === 'all' ? null : (tripRows.find((t) => (openHere ? pickedTrips.has(t.id) : t.id === tripAt)) ?? null));
  function pickTrip(e: MouseEvent, id: string) {
    tripAt = id;
    shelfTripClick(e, id, tripRows.map((x) => x.id));
  }
  /** A cave with no survey yet: nothing to draw on or read. */
  const bare = $derived(!!record && !tripRows.length);
  const openPicked = () => (onPad() && !embedded ? open() : tripPicked && record ? atTrip(tripPicked.index) : open());
  const underButton = (e: MouseEvent, items: MenuEntry[]) => {
    const r = (e.currentTarget as HTMLElement).getBoundingClientRect();
    openContextMenu(r.right, r.bottom, items);
  };
  /** A click on nothing in particular lets go of what is picked. */
  function letGo(e: MouseEvent) {
    if ((e.target as HTMLElement).closest('button, input, select, tr, .trouble, .head, .facts, .ends')) return;
    chosen = true;
    if (page === 'all') picked = '';
    else tripAt = '';
  }

  /** The trips table's Decl and Team columns, only when some trip has one. */
  const hasDecl = $derived(tripRows.some((t) => t.declination !== null));
  const hasTeam = $derived(tripRows.some((t) => !!t.team));
</script>

<svelte:window onkeydown={loose} />

{#if embedded}
  <!-- svelte-ignore a11y_no_noninteractive_element_interactions: Escape cancels a removal and Enter opens, as in the window -->
  <div class="box embedded" role="region" aria-label="Caves" tabindex="-1" onkeydown={key} oncontextmenu={blankClick}>{#if pocket}{@render phoneList()}{:else}{@render body()}{/if}</div>
{:else if shelf.open}
  <div class="cshelf" data-tour="shelf" role="dialog" aria-modal="true" aria-label="Caves" tabindex="-1" onkeydown={key} oncontextmenu={blankClick}>
    {@render removal()}
    <div class="bar top">
      <label class="find"><Search size={16} /><input type="search" placeholder="Search caves" bind:value={search} aria-label="Search caves" disabled={!!lockTo} /></label>
      <select bind:value={look.sort} aria-label="Order" title="Order">{#each SORTS as [id, label]}<option value={id}>{label}</option>{/each}</select>
      <button class="sq" class:on={look.view === 'pictures'} aria-pressed={look.view === 'pictures'} aria-label="Pictures" title="Pictures" onclick={pictures}><LayoutGrid size={16} /></button>
      <button class="sq last" class:on={look.view === 'list'} aria-pressed={look.view === 'list'} aria-label="List" title="List" onclick={() => (look.view = 'list')}><List size={16} /></button>
      <span class="grow"></span>
      {#if page === 'all' && cards.length}<button onclick={() => (naming = addGroup())} disabled={!!lockTo}><FolderPlus size={16} />New group</button>{/if}
      <span class="pair" data-tour="shelf-new">
        <button onclick={() => newCave()} disabled={!!lockTo}><Plus size={16} />New cave</button>
        {#if !onPad()}<button onclick={importFile} disabled={!!lockTo} title="A cave saved as a DXF by CaveCAD, a survey from Compass, Walls, Survex, Therion or a CSV file, or a TopoDroid survey ZIP (shots and sketches)"><Import size={16} />Import file</button>{/if}
      </span>
      <span class="me"><UserMenu /></span>
      {#if !onPad()}<button class="sq" onclick={close} aria-label={closeLabel} title={cave.hasCave ? 'Back to the open cave' : 'Start with no cave open'}><X size={18} /></button>{/if}
    </div>
    <div class="mid">
      <div class="side" data-tour="shelf-rail">
        <div data-tour="shelf-list" role="tablist" aria-orientation="vertical" aria-label="Caves">
          <div class="cv" class:open={page === 'all'}>
            <button class="hit" role="tab" aria-selected={page === 'all'} disabled={!!lockTo} onclick={() => turn('all')}><span class="t"><LayoutGrid size={18} /></span><b>All caves</b></button>
            {#if cards.length}<small class="n">{cards.length}</small>{/if}
          </div>
          {#each mine as c (c.id)}{@render tab(c)}{/each}
          {#if cards.length && !tour.active}
            <button class="fold" aria-expanded={samplesUp} onclick={() => (samplesOpen = !samplesOpen)}>{#if samplesUp}<ChevronDown size={16} />{:else}<ChevronRight size={16} />{/if}Samples</button>
          {/if}
          {#each samples as c (c.id)}{@render tab(c)}{/each}
        </div>
      </div>
      <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions: a click beside the caves lets go of what is picked -->
      <div class="leaf" data-tour="shelf-detail" onclick={letGo}>
        {#if page === 'all' || !card}{@render notices()}{@render allCaves()}{:else}{@render cavePage(card)}{/if}
      </div>
    </div>
    <div class="bar foot" data-tour="shelf-foot">{@render foot()}</div>
  </div>
{/if}

{#snippet tab(c: Card)}
  <div class="cv" class:open={page === c.id}>
    <button class="hit" role="tab" aria-selected={page === c.id} data-tour={c.id.startsWith('sample:') ? `shelf-sample-${c.id.slice(7)}` : undefined} disabled={locked(c.id)} onclick={() => turn(c.id)} ondblclick={lockTo ? undefined : open} oncontextmenu={(e) => rightClick(e, c.id)}>
      <span class="t" data-picture={c.id}><CaveLines summary={c.summary} w={46} h={38} thick={0.7} /></span>
      <span class="w"><b title={c.name}>{c.name}</b><small title={c.note || undefined}>{[about(c), c.id === shelf.currentId ? 'open now' : '', c.note].filter(Boolean).join(', ')}</small></span>
    </button>
    {@render signs(c)}
    {#if c.star !== null}{@render favourite(c)}{/if}
  </div>
{/snippet}

{#snippet signs(c: Card)}
  {#if c.damage}<span class="sg bad" title={c.damage}><TriangleAlert size={16} /></span>{/if}
  {#if c.sign}<span class="sg" title={c.says}>{#if c.sign === 'shared'}<Users size={16} />{:else}<Cloud size={16} />{/if}</span>{/if}
{/snippet}

{#snippet favourite(c: Card)}
  <button class="star" class:lit={c.star} aria-pressed={!!c.star} aria-label="Favourite, {c.name}" title={c.star ? 'Favourite' : 'Add to favourites'} disabled={!!lockTo} onclick={() => star(c)}><Star size={16} fill={c.star ? 'currentColor' : 'none'} /></button>
{/snippet}

<!-- What the shelf has to say whichever page shows: a save that failed, a newer CaveCAD, a cave that would not open. -->
{#snippet notices()}
  {#if message}<div class="trouble" role="alert"><TriangleAlert size={16} /><span>{message}</span><button aria-label="Close" title="Close" onclick={() => (message = '')}><X size={16} /></button></div>{/if}
  {#if serverCaves.problem && remote}<div class="trouble" role="alert"><TriangleAlert size={16} /><span>{serverCaves.problem}</span></div>{/if}
  {#if shelf.problem}<div class="trouble" role="alert"><TriangleAlert size={16} /><span>{shelf.problem}</span>{#if shelf.full}<button onclick={() => void retryStorage()}>Try saving again</button>{/if}</div>{/if}
  {#if shelf.usedPrevious}<div class="trouble" role="status"><TriangleAlert size={16} /><span>{shelf.usedPrevious}</span></div>{/if}
  {#if shelf.stale}<div class="trouble calm" role="status"><span>A newer CaveCAD is available</span><button onclick={() => location.reload()}>Reload</button></div>{/if}
  {#if shelf.storage.persisted === false && shelf.records.length && !isDesktop()}
    <div class="trouble warn" role="status"><TriangleAlert size={16} /><span>This browser may clear saved caves</span><button onclick={() => void backup()}>Back up all caves</button></div>
  {/if}
{/snippet}

{#snippet allCaves()}
  {#each sections as g (g.id)}
    <!-- svelte-ignore a11y_no_static_element_interactions: a cave dragged here goes in the group (the Group list at the foot does the same) -->
    <section class:drop={held && over === g.id} ondragover={(e) => held && caveGroups.now.groups.length && (e.preventDefault(), (over = g.id))} ondrop={(e) => dropIn(e, g.id)}>
      {#if g.name}
        <h2 class="gn">
          {#if naming === g.id && g.id}<input value={g.name} maxlength="60" aria-label="Group name" use:ready onkeydown={nameKey} onblur={(e) => named(e.currentTarget.value)} />
          {:else}{g.name}{#if g.id}
            <button aria-label="Rename {g.name}" title="Rename" onclick={() => (naming = g.id)}><Pencil size={14} /></button>
            {#if !caveGroups.now.groups.length || !cards.some((c) => groupOf(caveGroups.now, c.keys) === g.id)}<button aria-label="Remove {g.name}" title="Remove this empty group" onclick={() => removeGroup(g.id)}><X size={14} /></button>{/if}
          {/if}{/if}
        </h2>
      {/if}
      {@render caves(g.caves, search.trim() ? null : g.id)}
    </section>
  {/each}
  {#if samples.length}<section><h2 class="gn">Samples</h2>{@render caves(samples, null)}</section>{/if}
  {#if trash.length}
    <section>
      <h2 class="gn" title="Caves brought into another cave go here. Put one back, or delete it for good.">Trash</h2>
      {#each trash as t (t.id)}
        <div class="gone"><span title={shownName(t)}>{shownName(t)}</span><button onclick={() => void untrashCave(t.id)}>Put back</button><button class="bad" onclick={() => void deleteForever(t)}>Delete forever…</button></div>
      {/each}
    </section>
  {/if}
{/snippet}

<!-- Caves as pictures or a list; `into`: the group a cave started here goes in, null for no New cave. -->
{#snippet caves(list: Card[], into: string | null)}
  {#if look.view === 'pictures'}
    <div class="tiles" class:set={look.columns > 0} style:grid-template-columns={columnsStyle(look.columns)}>
      {#each list as c (c.id)}
        <button class="tl" class:pick={picked === c.id} aria-pressed={picked === c.id} disabled={locked(c.id)} draggable={c.star !== null && caveGroups.now.groups.length > 0} ondragstart={(e) => ((held = c.id), e.dataTransfer?.setData('text/plain', c.name))} ondragend={() => ((held = ''), (over = null))}
          onclick={() => pick(c.id)} ondblclick={lockTo ? undefined : open} oncontextmenu={(e) => rightClick(e, c.id)}>
          <span class="p" data-picture={c.id}><CaveLines summary={c.summary} w={200} h={112} /></span>
          <b title={c.name}>{c.name}</b><span class="r">{c.summary && !c.summary.empty ? length(c.summary.length_m) : ''}</span>
          <small class="w">{[c.summary ? (c.summary.empty ? 'Nothing surveyed yet' : `${count(c.summary.trips.length, 'trip')}${c.summary.depth_m ? `, ${length(c.summary.depth_m)} deep` : ''}`) : '', c.note].filter(Boolean).join(', ')}</small>
          {#if c.damage || c.sign || c.star}<span class="mark">{@render signs(c)}{#if c.star}<span class="sg lit" title="Favourite"><Star size={16} fill="currentColor" /></span>{/if}</span>{/if}
        </button>
      {/each}
      {#if into !== null}<button class="tl add" disabled={!!lockTo} onclick={() => newCave(into)}><span><Plus size={22} />New cave</span></button>{/if}
      {#if into !== null && !cards.length && !onPad()}<button class="tl add" disabled={!!lockTo} onclick={importFile}><span><Import size={22} />Import file</span></button>{/if}
    </div>
  {:else}
    {#if list.length}
      <table class="even">
        <thead><tr><th class="lt"></th><th>Cave</th><th class="num">Length</th><th class="num">Depth</th><th class="num">Trips</th><th class="opt">Last saved</th></tr></thead>
        <tbody>
          {#each list as c (c.id)}
            <tr tabindex="0" class:pick={picked === c.id} aria-selected={picked === c.id} draggable={c.star !== null && caveGroups.now.groups.length > 0} ondragstart={(e) => ((held = c.id), e.dataTransfer?.setData('text/plain', c.name))} ondragend={() => ((held = ''), (over = null))}
              onclick={() => !locked(c.id) && pick(c.id)} onfocus={() => !locked(c.id) && pick(c.id)} ondblclick={lockTo ? undefined : open} oncontextmenu={(e) => rightClick(e, c.id)}>
              <td class="lt" data-picture={c.id}><CaveLines summary={c.summary} w={46} h={26} thick={0.7} /></td><td><b>{c.name}</b>{@render signs(c)}{#if c.star}<span class="sg lit" title="Favourite"><Star size={14} fill="currentColor" /></span>{/if}</td>
              <td class="num">{c.summary && !c.summary.empty ? length(c.summary.length_m) : ''}</td><td class="num">{c.summary?.depth_m ? length(c.summary.depth_m) : ''}</td><td class="num">{c.summary?.trips.length ?? ''}</td><td class="opt">{c.note || (c.when ? when(c.when) : '')}</td>
            </tr>
          {/each}
        </tbody>
      </table>
    {/if}
    {#if into !== null}<button class="line" disabled={!!lockTo} onclick={() => newCave(into)}><Plus size={16} />New cave</button>{/if}
  {/if}
{/snippet}

{#snippet cavePage(c: Card)}
  <div class="head">
    <h1 title={c.name}>{c.name}</h1>
    {#if c.star !== null}{@render favourite(c)}{/if}
    {@render signs(c)}
    <span class="grow"></span>
    {#if record}<button onclick={() => void download(record!.id)}><Download size={16} />Download a copy</button>{/if}
    <button class="sq" aria-label="More" title="More" aria-haspopup="menu" onclick={(e) => underButton(e, caveItems(c.id, true))}><Ellipsis size={18} /></button>
  </div>
  {@render notices()}
  {#if remote && !remote.hasKey}<div class="trouble calm" role="status"><span>{comingOver(remote)}</span></div>{/if}
  {#if record?.home && lost}
    <div class="trouble" role="alert"><TriangleAlert size={16} /><span>Folder not found: {record.home.label}</span><button onclick={() => find(record!)}>Find folder…</button><button onclick={() => keepHere(record!)}>Keep {inHere()}</button></div>
  {/if}
  {#if record?.damage}
    <div class="trouble" role="alert">
      <TriangleAlert size={16} /><span title={record.damage.found}>This cave is damaged</span>
      <button onclick={() => void recover(record!)} disabled={!!recovering} title="{record.damage.found} Repair reads everything that can still be read, puts back what it finds whole in the earlier copies kept of this cave, and tells you what it could not save. The repaired cave takes this one's place; the damaged file is kept under it as a backup.">{recovering === record.id ? 'Repairing…' : 'Repair'}</button>
    </div>
    <div class="plan"><DamagePlan id={record.id} updated={record.updated} /></div>
  {/if}
  {#if record?.openRepairs}
    <div class="trouble calm" role="status"><span>Repaired, except {count(record.openRepairs, 'change')}</span><button onclick={() => void repairIt(record!)} title="Open the list to type a value in again, or to add another copy of the cave to look in.">Show</button></div>
  {/if}
  {#each backups as b (b.id)}
    <div class="trouble quiet" title="The file as it was before Repair, damage and all, with the earlier copies kept of it. Repair looks in it for changes. Remove it when you are sure of the repaired cave.">
      <span>Damaged original kept as a backup, {when(b.updated)}</span>
      {#if removingBackup === b.id}<button class="bad" onclick={() => void removeBackup(b.id)}>Remove for good</button><button onclick={() => (removingBackup = '')}>Keep it</button>
      {:else}<button onclick={() => void download(b.id)} title="Save the damaged file, to keep or to send to CaveCAD">Download…</button><button onclick={() => (removingBackup = b.id)}>Remove…</button>{/if}
    </div>
  {/each}
  {#if c.summary}
    {#if facts.length}<dl class="facts">{#each facts as [k, v] (k)}<div title={k === 'Worst loop' ? HEALTH_HINT : k === 'Void' ? 'The cave void: the survey passage joined with what station clips measured' : undefined}><dt>{k}</dt><dd>{v}</dd></div>{/each}{#if openHere && voidState.building}<div><dt>Void</dt><dd>{Math.round(voidState.progress * 100)}%</dd></div>{/if}</dl>{/if}
    {#if c.summary.ends.length}
      <div class="ends" role="group" aria-label="Open ends"><span>Open ends</span>{#each c.summary.ends as e (e.station)}<button class:on={from === e.station} aria-pressed={from === e.station} title="Start the next trip here" onclick={() => (from = from === e.station ? '' : e.station)} oncontextmenu={(ev) => endClick(ev, e.station)}>{e.station}</button>{/each}</div>
    {/if}
    <h2 class="gn">Trips</h2>
    {#if look.view === 'pictures'}
      <div class="tiles" class:set={look.columns > 0} style:grid-template-columns={columnsStyle(look.columns)}>
        {#each tripRows as t (t.id)}
          <button class="tl" class:pick={openHere ? pickedTrips.has(t.id) : tripAt === t.id} onclick={(e) => pickTrip(e, t.id)} ondblclick={() => (onPad() && !embedded ? goTo('notebook') : record ? atTrip(t.index) : open())} oncontextmenu={(e) => tripClick(e, t.index, t.name)}>
            <span class="p"><CaveLines summary={{ ...c.summary, trips: tripRows }} trip={t.index} w={200} h={112} /></span>
            <b title={t.name}>{t.name || 'Untitled trip'}</b><span class="r">{length(t.length_m)}</span>
            <small class="w" title={t.team || undefined}>{[t.date, count(t.shots, 'shot'), t.start && t.end ? `${t.start} to ${t.end}` : ''].filter(Boolean).join(', ')}</small>
          </button>
        {/each}
        <button class="tl add" onclick={newTrip} disabled={!!serverCaves.opening || !!lockTo}><span><Plus size={22} />{from ? `New trip from ${from}` : 'New trip'}</span></button>
      </div>
    {:else}
      <div class="wide">
        <table>
          <thead><tr><th class="lt"></th><th>Trip</th><th>Date</th>{#if hasDecl}<th class="num">Decl.</th>{/if}{#if hasTeam}<th>Team</th>{/if}<th class="num">Shots</th><th class="num">Length</th><th>From</th><th>To</th><th>Ends at</th></tr></thead>
          <tbody>
            {#each tripRows as t (t.id)}
              <tr tabindex="0" class:pick={openHere ? pickedTrips.has(t.id) : tripAt === t.id} onclick={(e) => pickTrip(e, t.id)} onkeydown={(e) => e.key === ' ' && (e.preventDefault(), (tripAt = t.id))} ondblclick={() => (onPad() && !embedded ? goTo('notebook') : record ? atTrip(t.index) : open())} oncontextmenu={(e) => tripClick(e, t.index, t.name)}>
                <td class="lt"><CaveLines summary={{ ...c.summary, trips: tripRows }} trip={t.index} w={46} h={26} thick={0.7} /></td><td><b>{t.name || 'Untitled trip'}</b></td><td>{t.date}</td>{#if hasDecl}<td class="num">{t.declination === null ? '' : `${t.declination > 0 ? '+' : ''}${t.declination}°`}</td>{/if}{#if hasTeam}<td class="team" title={t.team}>{t.team}</td>{/if}<td class="num">{t.shots}</td><td class="num">{length(t.length_m)}</td><td>{t.start}</td><td>{t.end}</td><td>{t.ends.join(', ')}</td>
              </tr>
            {/each}
          </tbody>
        </table>
      </div>
      <button class="line" onclick={newTrip} disabled={!!serverCaves.opening || !!lockTo}><Plus size={16} />{from ? `New trip from ${from}` : 'New trip'}</button>
    {/if}
  {/if}
{/snippet}

<!-- The bar at the foot acts on what is picked: a trip, or a cave; with neither, on the shelf. -->
{#snippet foot()}
  {#if card}
    <span class="say">{#if tripPicked}<b>{openHere && pickedTrips.size > 1 ? `${pickedTrips.size} trips` : tripPicked.name || 'Untitled trip'}</b><small>{card.name}</small>{:else}{#if page === 'all'}<b>{card.name}</b>{/if}<small class:warn={!!exposed && !record?.home} title={exposed === 'never' ? `This cave is kept only ${inHere()}. If its data is cleared, the cave is gone.` : exposed === 'old' ? `Your downloaded copy is from ${when(record?.copiedOutAt ?? 0)}. The cave has changed since.` : kept}>{kept}</small>{/if}</span>
    <span class="grow"></span>
    {#if tripPicked && openHere && !onPad()}<button onclick={close}><SlidersHorizontal size={16} />Trip settings</button>
    {:else if !tripPicked && card.star !== null && caveGroups.now.groups.length}
      <select aria-label="Group" title="Group" value={groupOf(caveGroups.now, card.keys)} onchange={(e) => setGroup(card!.keys, e.currentTarget.value)}><option value="">No group</option>{#each caveGroups.now.groups as g (g.id)}<option value={g.id}>{g.name}</option>{/each}</select>
    {/if}
    {#if onPad()}
      {@const busy = !!serverCaves.opening || !!lockTo}
      <button class="job" disabled={busy || bare} onclick={() => goTo('draw')}><PenLine size={20} />Draw</button>
      <button class="job" disabled={busy} onclick={() => goTo('scans')}><ScanLine size={20} />Scans{#if record && pagesLeft[record.id]}<small>{pagesLeft[record.id]}</small>{/if}</button>
      <button class="job" disabled={busy || bare} onclick={() => goTo('notebook')}><BookOpen size={20} />Notebook{#if tripRows.length}<small>{tripRows.length}</small>{/if}</button>
      <button class="job go" disabled={busy} onclick={() => goTo('trip')}><Footprints size={20} />Start Trip</button>
    {:else}<button class="go" data-tour="shelf-open" onclick={openPicked} disabled={!!serverCaves.opening}>{remote && serverCaves.opening === remote.id ? 'Fetching…' : remote && serverCaves.waitingFor === remote.id ? 'Waiting…' : tripPicked && record ? 'Open at this trip' : 'Open'}</button>{/if}
  {:else}
    {#if !onPad()}<label class="say"><input type="checkbox" checked={shelf.startup} onchange={(e) => setStartup(e.currentTarget.checked)} />Open this window at startup</label>{/if}
    <span class="grow"></span>
    {#if shelf.records.length}<button onclick={() => void backup()} title="Download every cave kept {inHere()} as one file, to keep somewhere else"><Archive size={16} />Back up all caves</button>{/if}
  {/if}
{/snippet}

<!-- Removing a cave: asked in place, in the window and on the phone alike. -->
{#snippet removal()}
      {#if removing}
        {@const c = removing.server}
        {@const name = removingName || 'this cave'}
        <div class="remove-veil" role="presentation" onclick={() => (removing = null)}></div>
        <div class="remove" class:dwin={!embedded} role="alertdialog" aria-modal="true" aria-label="Remove {name}">
          {#if removing.step === 'choose'}
            <h3>Remove “{name}”</h3>
            {#if removing.rec}
              <div class="choice">
                <button onclick={() => void removeHere()}>Remove from this computer</button>
                <p>{c ? 'It stays on the CaveCAD server and your other devices, and shows here again under “On your other devices”.' : `The copy ${keeper()} keeps is deleted. A file you saved is not touched.`}</p>
              </div>
            {/if}
            {#if c?.role === 'owner'}
              <div class="choice">
                <button class="danger" onclick={() => ((removing!.step = 'delete'), (typed = ''))}>Delete everywhere…</button>
                <p>{c.id === engine.roomId() ? 'It is open now: it is closed first, then deleted for good from the server, all your devices and anyone you shared it with.' : 'Deletes it for good, from the server, all your devices and anyone you shared it with.'}</p>
              </div>
            {:else if c}
              <div class="choice">
                <button class="danger" onclick={() => void leaveIt()} disabled={removeBusy}>Leave this cave</button>
                <p>{c.ownerName || 'Its owner'} shared it with you. Leaving takes it off your devices; it carries on for them. They can share it with you again.</p>
              </div>
            {/if}
          {:else}
            <h3>Delete “{name}” everywhere?</h3>
            <p>This deletes the cave for good: from the CaveCAD server, from all your devices, and from everyone you shared it with. It cannot be undone. Files you saved or exported are not touched.</p>
            <label class="confirm">Type {removingName ? 'the cave’s name' : 'DELETE'} to confirm
              <!-- svelte-ignore a11y_autofocus: the one thing to do here is type -->
              <input bind:value={typed} placeholder={removingName || 'DELETE'} autofocus onkeydown={(e) => e.key === 'Enter' && typedOk && void deleteIt()} />
            </label>
          {/if}
          {#if removeProblem}<p class="err" role="alert">{removeProblem}</p>{/if}
          <div class="row">
            <button onclick={() => (removing = null)}>Cancel</button>
            {#if removing.step === 'delete'}<button class="danger solid" onclick={() => void deleteIt()} disabled={!typedOk || removeBusy}>{removeBusy ? 'Deleting…' : 'Delete for good'}</button>{/if}
          </div>
        </div>
      {/if}
{/snippet}

<!-- The phone: the caves, last used first, and one sheet with all else about a cave. -->
{#snippet phoneList()}
  <div class="pk" data-tour="shelf-list">
    {#if message && !info}<p class="say" role="alert">{message}</p>{/if}
    {#if shelf.problem}<p class="say" role="alert">{shelf.problem}{#if shelf.full}<button onclick={() => void retryStorage()}>Try again</button>{/if}</p>{/if}
    {#each recent as c (c.id)}
      <div class="pkrow" data-cave={c.id}>
        <button class="pkgo" onclick={() => pick(c.id)}>
          <span class="pkpic"><CaveLines summary={c.summary} w={62} h={62} thick={0.4} /></span>
          <span class="pktx"><b>{shownName(c)}</b><small>{c.summary && !c.summary.empty ? `${c.summary.trips.length} trip${c.summary.trips.length === 1 ? '' : 's'} · ${length(c.summary.length_m)}` : 'Nothing surveyed yet'}</small>
            {#if c.damage}<small class="bad">Damaged</small>{:else if onlyPhone(c)}<small class="amb">Only on this phone</small>{/if}</span>
        </button>
        <button class="pkmore" aria-label="About {shownName(c)}" onclick={() => ((message = ''), (dropping = false), (picked = c.id), (info = true))}><EllipsisVertical size={22} /></button>
      </div>
    {/each}
    {#if CAPTURE && recent.length}
      {#each DEMOS as d (d.id)}<div class="pkrow"><button class="pkgo" onclick={() => pick(`sample:${d.id}`)}><span class="pkpic"><CaveLines summary={null} w={62} h={62} /></span><span class="pktx"><b>{d.title.replace(/ \(.*\)$/, '')}</b><small>Test build only</small></span></button></div>{/each}
    {/if}
    {#if !recent.length}
      <div class="pkfirst">
        {#if !account.member}<button class="go" onclick={() => (cave.newDialog = false, onsignin?.())}>Sign in</button>{/if}
        <button onclick={() => pick('sample:pitfall')}>Practice cave</button>
      </div>
    {/if}
  </div>

  {#if info && record}
    <button class="pkveil" transition:shade aria-label="Close" onclick={() => (info = false)}></button>
    <div class="pksheet" transition:up role="dialog" aria-modal="true" aria-label="About {shownName(record)}">
      <h2>{shownName(record)}</h2>
      {#if dropping}
        <p class="pkask">{onlyPhone(record) ? `It is only on this phone${record.summary && !record.summary.empty ? `: ${record.summary.trips.length} trip${record.summary.trips.length === 1 ? '' : 's'}, ${length(record.summary.length_m)}` : ''}. Removing it loses it for good.` : 'It is kept elsewhere too. Only this phone\'s copy goes.'}</p>
        <div class="pkact"><button onclick={() => (dropping = false)}>Keep it</button><button class="bad" onclick={() => void drop(record!)}><Trash2 size={20} />Remove</button></div>
      {:else}
      <div class="pkbig"><CaveLines summary={record.summary} w={360} h={170} thick={0.6} /></div>
      {#if record.summary && !record.summary.empty}
        <div class="pknums"><span><small>Surveyed</small>{length(record.summary.length_m)}</span><span><small>Depth</small>{length(record.summary.depth_m ?? 0)}</span><span><small>Stations</small>{record.summary.stations}</span></div>
      {/if}
      <div class="pkln"><span>Last saved</span><b>{when(record.updated)}</b></div>
      {#if onlyPhone(record)}<div class="pkln"><span>Kept</span><b class="amb">Only on this phone</b></div>{/if}
      {#if record.damage}<div class="pkln"><b class="bad">Damaged</b><button onclick={() => void recover(record!)} disabled={!!recovering}>{recovering ? 'Repairing' : 'Repair'}</button></div>
      {:else if record.openRepairs}<div class="pkln"><span>Repaired, except {record.openRepairs}</span><button onclick={() => void repairIt(record!)}>Show</button></div>{/if}
      {#each backups as b (b.id)}<div class="pkln"><span>Damaged original</span><button onclick={() => void sendCopy(b)}>Send</button></div>{/each}
      {#if message}<p class="say" role="alert">{message}</p>{/if}
      <div class="pkact"><button onclick={() => void sendCopy(record!)}><Share size={20} />Send a copy</button><button class="bad" onclick={() => (dropping = true)}><Trash2 size={20} />Remove</button></div>
      <button class="pkin" onclick={() => ((info = false), pick(record!.id))}>Start</button>
      {/if}
    </div>
  {/if}
{/snippet}

<!-- The list in Get ready on the iPad. -->
{#snippet body()}
      {@render removal()}
      <div class="rail" data-tour="shelf-rail">
        <input type="search" placeholder="Search caves" bind:value={search} aria-label="Search caves" disabled={!!lockTo} />
        <div class="list" data-tour="shelf-list" role="listbox" aria-label="Caves">
          {#each shown as r (r.id)}
            <div class="caverow" role="none">
              <button class="cave" class:sel={picked === r.id} role="option" aria-selected={picked === r.id} onclick={() => pick(r.id)} ondblclick={lockTo ? undefined : open} disabled={locked(r.id)} oncontextmenu={(e) => rightClick(e, r.id)}>
              <span class="name">{#if r.favorite}<Star size={12} fill="currentColor" />{/if} {shownName(r)}{#if r.damage}<span class="damaged" title={r.damage.found}>Damaged</span>{/if}</span>
              <span class="sub">{r.summary ? (r.summary.empty ? 'nothing surveyed yet' : `${r.summary.trips.length} trip${r.summary.trips.length === 1 ? '' : 's'} · ${length(r.summary.length_m)}`) : '…'}{r.id === shelf.currentId ? ' · open now' : ''}{sharedOf(r.id) ? ` · ${whose(sharedOf(r.id)!)}` : ''}</span>
              </button>
              {@render more(r.id, shownName(r))}
            </div>
          {:else}
            <p class="none">{shelf.records.length ? 'No cave matches.' : 'No caves yet. Start one, or bring one in from a file.'}</p>
          {/each}
          {#if can('server') && remoteShared.length}
            <div class="group" title="Caves of other members that you are a guest of">Shared with you</div>
            {#each remoteShared as c (c.id)}
              <div class="caverow" role="none">
                <button class="cave" class:sel={picked === `server:${c.id}`} role="option" aria-selected={picked === `server:${c.id}`} onclick={() => pick(`server:${c.id}`)} ondblclick={lockTo ? undefined : open} disabled={locked(`server:${c.id}`)} oncontextmenu={(e) => rightClick(e, `server:${c.id}`)}>
                <span class="name">{c.name ?? 'A shared cave'}</span>
                <span class="sub">{serverCaves.opening === c.id ? 'fetching…' : whose(c)}</span>
                </button>
                {@render more(`server:${c.id}`, c.name ?? 'A shared cave')}
              </div>
            {/each}
          {/if}
          {#if can('server') && remoteMine.length}
            <div class="group" title="Caves you keep on the CaveCAD server that this computer does not have yet">On your other devices</div>
            {#each remoteMine as c (c.id)}
              <div class="caverow" role="none">
                <button class="cave" class:sel={picked === `server:${c.id}`} role="option" aria-selected={picked === `server:${c.id}`} onclick={() => pick(`server:${c.id}`)} ondblclick={lockTo ? undefined : open} disabled={locked(`server:${c.id}`)} oncontextmenu={(e) => rightClick(e, `server:${c.id}`)}>
                <span class="name">{#if starred(c.id)}<Star size={12} fill="currentColor" />{/if} {c.name ?? 'A cave from another device'}</span>
                <span class="sub">{serverCaves.opening === c.id ? 'fetching…' : !c.hasKey ? 'still coming over' : c.summary && !c.summary.empty ? `${c.summary.trips.length} trip${c.summary.trips.length === 1 ? '' : 's'} · ${length(c.summary.length_m)}` : 'on the server'}</span>
                </button>
                {@render more(`server:${c.id}`, c.name ?? 'A cave from another device')}
              </div>
            {/each}
          {/if}
          <!-- folded to one row once the shelf has a cave of its own; open while it has none (and while the tutorial points at one) -->
          {#if shelf.records.length && !tour.active}
            <button class="group fold" aria-expanded={samplesOpen} onclick={() => (samplesOpen = !samplesOpen)}>{#if samplesOpen}<ChevronDown size={14} />{:else}<ChevronRight size={14} />{/if}Samples ({DEMOS.length})</button>
          {:else}<div class="group">Samples</div>{/if}
          {#each showSamples ? DEMOS : [] as d}
            <div class="caverow" role="none">
              <button class="cave" data-tour={`shelf-sample-${d.id}`} class:sel={picked === `sample:${d.id}`} onclick={() => pick(`sample:${d.id}`)} ondblclick={lockTo ? undefined : open} disabled={locked(`sample:${d.id}`)} oncontextmenu={(e) => rightClick(e, `sample:${d.id}`)}>
              <span class="name">{d.title.replace(/ \(.*\)$/, '')}</span>
              <span class="sub" title={d.id === DAMAGED_SAMPLE ? 'A practice cave for Repair. Opening it puts a cave on your shelf whose file is damaged the way a failing disk or a crash would damage it: at random, in the part written last, differently every time. Select it there and press Repair. See the Handbook: Repairing a damaged cave.' : undefined}>{d.id === DAMAGED_SAMPLE ? 'damaged on purpose · practise Repair' : 'sample cave'}</span>
              </button>
              {@render more(`sample:${d.id}`, d.title.replace(/ \(.*\)$/, ''))}
            </div>
          {/each}
        </div>
        <div class="row" data-tour="shelf-new">
          <button onclick={() => { shelf.open = false; cave.newDialog = true; }}><Plus size={14} />New cave…</button>
        </div>
      </div>

      {#if info}
        <div class="info-veil" role="presentation" onclick={() => (info = false)}></div>
        <div class="info" role="dialog" aria-modal="true" aria-label="About this cave">
          <button class="info-close" aria-label="Close" title="Close" onclick={() => (info = false)}><X size={18} /></button>
          {@render detail()}
        </div>
      {/if}
{/snippet}

{#snippet more(id: string, label: string)}
    <button class="more" aria-label="About {label}" title="About this cave" onclick={() => ((picked = id), (info = true))}><EllipsisVertical size={18} /></button>
{/snippet}

{#if history}<CaveHistory roomId={history.roomId} name={history.name} onclose={() => (history = null)} />{/if}

{#snippet detail()}
      <div class="detail" data-tour="shelf-detail">
        {#if remote && !summary}
          <h2>{remote.name ?? 'A cave from another device'}</h2>
          <p class="stats">Kept on the CaveCAD server by one of your other devices · made {when(remote.createdAt)}</p>
          <p><button onclick={() => setFavoriteRoom(remote!.id, !starred(remote!.id))} title="Favourites stay at the top of the list, on every device"><Star size={13} fill={starred(remote.id) ? 'currentColor' : 'none'} /> {starred(remote.id) ? 'Favourite' : 'Add to favourites'}</button></p>
          {#if !remote.hasKey}
            <p class="wait">{comingOver(remote)}</p>
          {:else}
            <p class="stored">Open it to bring it here.</p>
          {/if}
        {:else if (record || sample || remote) && summary}
          {@const title = sample ? sample.title.replace(/ \(.*\)$/, '') : record ? shownName(record) : summary.name}
          <h2>{title}</h2>
          <p class="stats">
            {#if summary.empty}Nothing surveyed yet.{:else}{length(summary.length_m)} surveyed · {summary.stations} stations · {summary.trips.length} trip{summary.trips.length === 1 ? '' : 's'}{#if summary.depth_m !== null && summary.depth_m > 0}{' · '}{length(summary.depth_m)} deep{/if}{#if record && record.id === shelf.currentId}{#if voidState.building}{' · '}void {Math.round(voidState.progress * 100)}%{:else if voidState.whole?.finished}{' · '}<span title={voidState.whole.cut_back_m3 > 0.05 ? `Station clips cut back ${formatVolume(voidState.whole.cut_back_m3, cave.units)} of the survey passage` : 'The cave void: the survey passage joined with what station clips measured'}>void {formatVolume(voidState.whole.void_m3, cave.units)}</span>{/if}{/if} · <span class="health" title={HEALTH_HINT}>{health(summary)}</span>{/if}
          </p>
          {#if remote}
            <p class="stored">On the CaveCAD server, from one of your other devices · made {when(remote.createdAt)}</p>
            {#if !remote.hasKey}<p class="wait">{comingOver(remote)}</p>{/if}
          {:else if record?.home && lost}
            <div class="lost" role="alert">
              <span>Folder not found: {record.home.label}</span>
              <button onclick={() => find(record!)}>Find folder…</button>
              <button onclick={() => keepHere(record!)}>Keep {inHere()}</button>
            </div>
          {:else if record?.home}<p class="stored" title={record.home.label}>In its folder, {record.home.label} · last saved {when(record.updated)}</p>
          {:else if record && exposed}
            <p class="onlyhere" title={exposed === 'never' ? `This cave is kept only ${inHere()}. If its data is cleared, the cave is gone.` : `Your downloaded copy is from ${when(record.copiedOutAt ?? 0)}. The cave has changed since.`}>
              <TriangleAlert size={14} /><span>{exposed === 'old' ? 'Downloaded copy is older' : `Only ${inHere()}`} · last saved {when(record.updated)}</span>
            </p>
          {:else if record}<p class="stored">Kept {inHere()} · last saved {when(record.updated)}</p>
          {:else}<p class="stored">A sample cave: your first change makes your own copy.</p>{/if}
          {#if record?.damage}
            <div class="damagebox" role="alert">
              <div class="words">
                <p title={record.damage.found}><strong>This cave is damaged.</strong></p>
                <button class="repair" onclick={() => void recover(record!)} disabled={!!recovering} title="{record.damage.found} Repair reads everything that can still be read, puts back what it finds whole in the earlier copies kept of this cave, and tells you what it could not save. The repaired cave takes this one's place; the damaged file is kept under it as a backup.">{recovering === record.id ? 'Repairing…' : 'Repair'}</button>
              </div>
              <DamagePlan id={record.id} updated={record.updated} />
            </div>
          {/if}
          {#if record?.openRepairs}
            <div class="damagebox mend" role="status">
              <div class="words">
                <p><strong>Repaired, except {record.openRepairs} change{record.openRepairs === 1 ? '' : 's'}.</strong></p>
                <button class="repair" onclick={() => void repairIt(record!)} title="Repair could not save {record.openRepairs === 1 ? 'this change' : 'these changes'}. The cave works without {record.openRepairs === 1 ? 'it' : 'them'}. Open the list to type a value in again, or to add another copy of the cave to look in.">Show</button>
              </div>
            </div>
          {/if}
          {#each backups as b (b.id)}
            <p class="backup" title="The file as it was before Repair, damage and all, with the earlier copies kept of it. Repair looks in it for changes. Remove it when you are sure of the repaired cave.">
              <span>Damaged original kept as a backup · {when(b.updated)}</span>
              {#if removingBackup === b.id}
                <button class="danger" onclick={() => void removeBackup(b.id)}>Remove for good</button>
                <button onclick={() => (removingBackup = '')}>Keep it</button>
              {:else}
                <button onclick={() => void download(b.id)} title="Save the damaged file, to keep or to send to CaveCAD">Download…</button>
                <button onclick={() => (removingBackup = b.id)}>Remove…</button>
              {/if}
            </p>
          {/each}
          {#if record}
            <div class="actions">
              <button onclick={() => void setFavorite(record!.id, !record!.favorite)} title="Favourites stay at the top of the list"><Star size={13} fill={record.favorite ? 'currentColor' : 'none'} /> {record.favorite ? 'Favourite' : 'Add to favourites'}</button>
              <button onclick={() => void download(record!.id)} title="Save a copy of this cave as a file, to keep or to send to someone">Download a copy…</button>
              {#if record.home?.path && isDesktop()}<button onclick={() => void reveal(record!)}>Show its folder</button>{/if}
              {#if record.home && !lost}<button onclick={() => void find(record!)} title="Point CaveCAD at this cave's folder if you moved it">Find its folder…</button>{/if}
              {#if can('server') && record.roomId}<button onclick={() => (history = { roomId: record!.roomId ?? '', name: record!.name })} title="The server keeps every edit: open the cave as it was some edits ago, as a separate copy (the cave itself is not changed)">An earlier version…</button>{/if}
            </div>
          {/if}
          {#if summary.ends.length}
            <!-- the chips as they would lie, never seen: it tells whether they fit on one row (a big cave has dozens) -->
            <div class="endsbox">
            <div class="ends measure" bind:this={endsRow} aria-hidden="true">
              <span class="lead">Open ends</span>
              {#each summary.ends as e}<span class="chip">{e.station}</span>{/each}
            </div>
            <div class="ends">
              <span class="lead">Open ends</span>
              {#if endsWrap}
                <select class="endpick" bind:value={from} title="Start the next trip here" aria-label="Open end to start the next trip from">
                  <option value="">{summary.ends.length} open ends: pick one…</option>
                  {#each summary.ends as e}<option value={e.station}>{e.station}</option>{/each}
                </select>
              {:else}
                {#each summary.ends as e}
                  <button class="chip" class:on={from === e.station} title="Start the next trip here" onclick={() => (from = from === e.station ? '' : e.station)} oncontextmenu={(ev) => endClick(ev, e.station)}>{e.station}</button>
                {/each}
              {/if}
            </div>
            </div>
          {/if}
          <div class="table">
            <table>
              <thead><tr><th>Trip</th><th>Date</th>{#if hasDecl}<th>Decl</th>{/if}{#if hasTeam}<th>Team</th>{/if}<th>Shots</th><th>From</th><th>To</th><th>Ends at</th></tr></thead>
              <tbody>
                {#each tripRows as t}
                  <tr class:picked={openHere && pickedTrips.has(t.id)} onclick={(e) => shelfTripClick(e, t.id, tripRows.map((x) => x.id))} ondblclick={() => atTrip(t.index)} oncontextmenu={(e) => tripClick(e, t.index, t.name)} title={openHere ? 'Click picks the trip (Shift / Ctrl for several); double-click opens the cave at it' : 'Double-click to open the cave at this trip'}>
                    <td>{t.name || 'Untitled trip'}</td><td>{t.date}</td>{#if hasDecl}<td class:grey={t.declination === null}>{t.declination === null ? '—' : `${t.declination > 0 ? '+' : ''}${t.declination}°`}</td>{/if}{#if hasTeam}<td>{t.team}</td>{/if}<td class="num">{t.shots}</td><td>{t.start || '—'}</td><td>{t.end || '—'}</td><td>{t.ends.join(', ') || '—'}</td>
                  </tr>
                {/each}
              </tbody>
            </table>
          </div>
        {:else}
          <p class="none big">Pick a cave on the left, or start a new one.</p>
        {/if}
        {#if shelf.problem}<p class="err" role="alert">{shelf.problem}</p>{/if}
        {#if shelf.full}<p><button onclick={() => void retryStorage()}>Try saving again</button></p>{/if}
        {#if shelf.usedPrevious}<p class="err" role="status">{shelf.usedPrevious}</p>{/if}
        {#if shelf.stale}<p class="err" role="status">A newer CaveCAD is available. Reload to use it. <button onclick={() => location.reload()}>Reload</button></p>{/if}
        {#if shelf.storage.persisted === false && shelf.records.length && !isDesktop()}
          <p class="onlyhere" role="status"><TriangleAlert size={14} /><span>This browser may clear saved caves</span><button class="linkish" onclick={() => void backup()}>Back up all caves…</button></p>
        {/if}
        {#if remote && serverCaves.problem}<p class="err" role="alert">{serverCaves.problem}</p>{/if}
        {#if message}<p class="err" role="alert">{message}</p>{/if}
        <div class="spacer"></div>
        <div class="foot" data-tour="shelf-foot">
          {#if record}<button onclick={() => remove(record)} title="Take this cave off this computer, or delete it everywhere">Remove…</button>
          {:else if remote}<button onclick={() => remove(null, remote)} title={remote.role === 'owner' ? 'Delete this cave everywhere' : 'Leave this shared cave'}>{remote.role === 'owner' ? 'Delete…' : 'Leave…'}</button>{/if}
          {#if shelf.records.length}<button onclick={() => void backup()} title="Download every cave kept {inHere()} as one file, to keep somewhere else">Back up all caves…</button>{/if}
          <span class="grow"></span>
          <button onclick={newTrip} disabled={(!record && !sample && !remote) || !summary || !!serverCaves.opening} title="Open the cave and start a new trip on it">{from ? `New trip from ${from}` : 'New trip'}</button>
          <button class="go" data-tour="shelf-open" onclick={open} disabled={(!record && !sample && !remote) || !!serverCaves.opening}>{remote && serverCaves.opening === remote.id ? 'Fetching…' : remote && serverCaves.waitingFor === remote.id ? 'Waiting…' : 'Open'}</button>
        </div>
      </div>
{/snippet}

<style>
  .box { width: min(980px, 96vw); height: min(600px, 92vh); background: var(--panel); color: var(--text); border: 1px solid var(--line); border-radius: var(--p-sq, 10px); display: flex; outline: none; overflow: hidden; }
  .rail { width: 290px; flex: none; border-right: 1px solid var(--line); display: flex; flex-direction: column; gap: 8px; padding: 12px; }
  .list { flex: 1; overflow: auto; display: flex; flex-direction: column; gap: 2px; }
  .group { font-size: 11px; font-weight: 600; color: var(--muted); padding: 10px 6px 2px; }
  .group.fold { display: flex; align-items: center; gap: 4px; width: 100%; min-height: 32px; border: 0; background: none; font-family: inherit; text-align: left; cursor: pointer; }
  .embedded .group.fold { min-height: 44px; }
  .cave { text-align: left; display: flex; flex-direction: column; gap: 1px; padding: 6px 8px; border: none; background: none; border-radius: var(--p-sq, 6px); color: var(--text); cursor: pointer; font: inherit; }
  .cave:hover:not(:disabled) { background: var(--panel-2); }
  .cave:disabled { opacity: 0.35; cursor: not-allowed; }
  .cave.sel { background: var(--accent-bg); }
  .cave .name { font-weight: 600; font-size: 13px; display: flex; align-items: center; gap: 4px; }
  .cave .sub { font-size: 11px; color: var(--muted); }
  .row { display: flex; gap: 6px; }
  .row button { flex: 1; }
  .detail { flex: 1; min-width: 0; padding: 16px 20px; display: flex; flex-direction: column; gap: 8px; }
  /* a phone: the shelf is the whole screen, the list above the chosen cave */
  @media (max-width: 600px), (max-height: 500px) {
    .box { width: 100vw; height: 100dvh; border-radius: 0; border: 0; flex-direction: column; padding-top: env(safe-area-inset-top); padding-bottom: env(safe-area-inset-bottom); box-sizing: border-box; }
    .rail { width: auto; max-height: 42%; border-right: 0; border-bottom: 1px solid var(--line); }
    .detail { overflow: auto; padding: 12px; }
  }
  /* the phone's Caves tab: inline, filling the tab, tight (phone.css tokens); only the lists scroll */
  .box.embedded { width: 100%; height: 100%; border: 0; border-radius: 0; padding: 0; flex-direction: column; }
  .embedded .rail { width: auto; flex: 1 1 auto; max-height: none; min-height: 0; gap: var(--p-gap); padding: var(--p-pad); border-right: 0; border-bottom: 0; }
  .embedded .cave { min-height: var(--p-hit); justify-content: center; padding: 2px var(--p-pad); flex: 1; min-width: 0; }
  /* each cave in the list: its name, and on the phone the three dots that open its details */
  .caverow { display: contents; }
  .embedded .caverow { display: flex; align-items: center; gap: 2px; }
  .more { flex: none; width: var(--p-hit, 44px); min-height: var(--p-hit, 44px); padding: 0; display: inline-flex; align-items: center; justify-content: center; border: none; background: none; color: var(--muted); border-radius: var(--p-sq, 6px); }
  .more:hover { background: var(--panel-2); color: var(--text); }
  .embedded .group { padding: var(--p-pad) var(--p-pad) 0; }
  .embedded .detail { flex: 1; min-height: 0; overflow: auto; padding: var(--p-pad); gap: var(--p-gap); }
  .embedded h2 { font-size: 17px; }
  .embedded .rail .none { display: none; }
  .embedded .table { min-height: 0; }
  .embedded .foot { flex-wrap: wrap; gap: var(--p-gap); padding-top: 0; }
  .embedded .row button, .embedded .foot button { min-height: var(--p-row); padding: 0 10px; }
  .embedded .actions button { min-height: 36px; }
  .row button { display: inline-flex; align-items: center; justify-content: center; gap: 6px; }
  .embedded input[type='search'] { font-size: 16px; min-height: 36px; padding: 4px 8px; }
  h2 { margin: 0; font-size: 22px; }
  .stats { margin: 0; color: var(--text); font-size: 13px; }
  .health { text-decoration: underline dotted; cursor: help; }
  .lost { display: flex; align-items: center; gap: 8px; flex-wrap: wrap; font-size: 12px; color: var(--danger); }
  .lost span { flex: 1; min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .stored { margin: 0; color: var(--muted); font-size: 11px; }
  .onlyhere { flex: none; margin: 0; display: flex; gap: 6px; align-items: center; font-size: 12px; color: var(--warn); }
  .onlyhere span { flex: 1; min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .onlyhere :global(svg) { flex: none; }
  .onlyhere .linkish { flex: none; padding: 0; background: none; border: 0; color: var(--accent); font: inherit; text-decoration: underline; cursor: pointer; }
  .actions { display: flex; flex-wrap: wrap; gap: 6px; }
  .actions button { display: inline-flex; align-items: center; gap: 4px; font-size: 12px; padding: 3px 8px; }
  .ends { display: flex; flex-wrap: wrap; align-items: center; gap: 6px; }
  .lead { font-size: 12px; color: var(--muted); }
  .chip { padding: 2px 9px; border-radius: var(--p-sq, 999px); border: 1px solid var(--line); background: none; color: var(--text); font: inherit; font-size: 12px; cursor: pointer; }
  .chip.on { background: var(--accent-bg); border-color: var(--accent); }
  /* laid out as the chips would be, taking no room and never shown */
  .endsbox { position: relative; flex: none; }
  .ends.measure { position: absolute; left: 0; right: 0; top: 0; height: 0; overflow: hidden; visibility: hidden; pointer-events: none; }
  .endpick { font: inherit; font-size: 12px; padding: 3px 8px; border: 1px solid var(--line); border-radius: var(--p-sq, 6px); background: var(--panel-2); color: var(--text); max-width: 100%; }
  .table { flex: 1; min-height: 80px; overflow: auto; border: 1px solid var(--line); border-radius: var(--p-sq, 8px); }
  table { border-collapse: collapse; width: 100%; font-size: 12px; }
  th { position: sticky; top: 0; background: var(--panel); text-align: left; padding: 5px 8px; color: var(--muted); font-weight: 600; border-bottom: 1px solid var(--line); }
  td { padding: 4px 8px; border-bottom: 1px solid var(--line); }
  tbody tr:hover { background: var(--panel-2); cursor: default; }
  .num { text-align: right; }
  .grey { color: var(--muted); }
  .spacer { flex: none; }
  .foot { display: flex; align-items: center; gap: 8px; padding-top: 4px; }
  .grow { flex: 1; }
  .none { color: var(--muted); font-size: 12px; padding: 8px 6px; }
  .none.big { font-size: 14px; padding: 40px 0; text-align: center; }
  .wait { margin: 0; font-size: 12px; color: var(--text); background: var(--accent-bg); border: 1px solid var(--accent); border-radius: var(--p-sq, 6px); padding: 6px 10px; }
  .err { margin: 0; color: var(--danger); font-size: 12px; }
  /* the words and choices on the left, the plan of where the damage is on the right (under them when there is no room) */
  .damagebox { flex: none; padding: 8px 10px; border: 1px solid var(--danger); border-radius: var(--p-sq, 6px); display: flex; flex-wrap: wrap; gap: 12px; align-items: flex-start; }
  .damagebox .words { flex: 1 1 160px; min-width: 0; display: flex; flex-direction: column; gap: 8px; align-items: flex-start; }
  .damagebox p { margin: 0; font-size: 12px; color: var(--danger); white-space: normal; overflow: visible; }
  .damagebox .repair { flex: none; padding: 6px 18px; font-weight: 700; letter-spacing: 0.04em; text-transform: uppercase; background: var(--accent); border-color: var(--accent); color: var(--on-accent, #fff); }
  .damagebox.mend { border-color: var(--accent); }
  .backup { flex: none; margin: 0; display: flex; flex-wrap: wrap; gap: 6px; align-items: center; font-size: 12px; color: var(--muted); }
  .backup span { flex: 1 1 160px; }
  .backup .danger { border-color: var(--danger); color: var(--danger); }
  .damagebox.mend p { color: var(--text); }
  .damaged { margin-left: 6px; padding: 0 5px; border: 1px solid var(--danger); border-radius: var(--p-sq, 3px); color: var(--danger); font-size: 10px; font-weight: 600; text-transform: uppercase; letter-spacing: 0.03em; }
  input[type='search'] { font: inherit; font-size: 13px; padding: 6px 8px; border: 1px solid var(--line); border-radius: var(--p-sq, 6px); background: var(--panel-2); color: var(--text); }
  button { font: inherit; font-size: 13px; padding: 6px 12px; border: 1px solid var(--line); border-radius: var(--p-sq, 6px); background: var(--panel-2); color: var(--text); cursor: pointer; }
  button:disabled { opacity: 0.5; cursor: default; }
  button.go { background: var(--accent); border-color: var(--accent); color: #fff; }
  .box { position: relative; }
  .remove-veil { position: absolute; inset: 0; background: rgba(0, 0, 0, 0.45); z-index: 4; }
  /* the phone's window of a cave's details */
  .info-veil { position: absolute; inset: 0; background: rgba(0, 0, 0, 0.5); z-index: 2; }
  .info { position: absolute; z-index: 3; inset: 8px; display: flex; flex-direction: column; background: var(--panel); border: 1px solid var(--line); border-radius: var(--p-sq, 10px); box-shadow: 0 10px 30px rgba(0, 0, 0, 0.4); overflow: hidden; }
  .info-close { position: absolute; top: 4px; right: 4px; z-index: 1; width: 40px; min-height: 40px; padding: 0; display: inline-flex; align-items: center; justify-content: center; border: none; background: none; color: var(--muted); }
  .info :global(h2) { padding-right: 36px; }
  .remove { position: absolute; z-index: 5; left: 50%; top: 50%; transform: translate(-50%, -50%); width: min(440px, 90%); background: var(--panel); border: 1px solid var(--line); border-radius: var(--sq, 10px); padding: 16px; display: flex; flex-direction: column; gap: 10px; box-shadow: 0 10px 30px rgba(0, 0, 0, 0.4); }
  .remove h3 { margin: 0; font-size: 15px; }
  .remove p { margin: 0; font-size: 12px; color: var(--muted); }
  .choice { display: flex; flex-direction: column; gap: 4px; align-items: flex-start; }
  .confirm { display: flex; flex-direction: column; gap: 4px; font-size: 12px; }
  .confirm input { font: inherit; padding: 6px 8px; border: 1px solid var(--line); border-radius: var(--p-sq, 6px); background: var(--panel-2); color: var(--text); }
  .remove .row { display: flex; justify-content: flex-end; gap: 8px; }
  button.danger { color: var(--danger); border-color: var(--danger); }
  button.danger.solid { background: var(--danger); color: #fff; }
  /* the phone's shelf */
  .pk { flex: 1; min-height: 0; overflow-y: auto; }
  .embedded :is(.pk, .pksheet) button, .pkveil { font: inherit; color: var(--text); border: 0; border-radius: 0; background: none; touch-action: manipulation; }
  .pkrow { display: flex; align-items: stretch; width: 100%; min-height: 78px; padding: 0; border-bottom: 1px solid var(--line) !important; }
  .pkgo { flex: 1; min-width: 0; display: flex; padding: 0; text-align: left; }
  .pkpic { flex: none; width: 78px; display: grid; place-items: center; background: var(--panel-2); border-right: 1px solid var(--line); }
  .pktx { flex: 1; min-width: 0; padding: 10px 14px; display: flex; flex-direction: column; justify-content: center; }
  .pktx b { font-size: 20px; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .pktx small { font-size: 16px; color: var(--muted); }
  .embedded .pk .pkmore { flex: none; width: 56px; padding: 0; display: grid; place-items: center; align-self: stretch; }
  .amb, .pktx .amb { color: var(--warn); }
  .bad, .pktx .bad, .embedded .pksheet button.bad { color: var(--danger); }
  .say { margin: 0; padding: 12px 16px; background: var(--panel-2); border-bottom: 1px solid var(--line); color: var(--warn); }
  .pkfirst { min-height: 100%; box-sizing: border-box; padding: 0 16px; display: flex; flex-direction: column; justify-content: center; gap: 12px; }
  .embedded .pk .pkfirst button { min-height: 62px; border: 1px solid var(--line); font-size: 20px; font-weight: 700; }
  .embedded .pk .pkfirst .go { border: 0; background: var(--accent); color: var(--on-accent, #fff); }
  .pkveil { position: fixed; inset: 0; z-index: 60; background: rgba(0, 0, 0, 0.6) !important; }
  .pksheet { position: fixed; left: 0; right: 0; bottom: 0; z-index: 61; max-height: 88%; overflow-y: auto; background: var(--panel); border-top: 2px solid var(--accent); padding-bottom: env(safe-area-inset-bottom); }
  .pksheet h2 { margin: 0; padding: 14px 16px; font-size: 22px; }
  .pkbig { display: grid; place-items: center; background: var(--panel-2); border-top: 1px solid var(--line); overflow: hidden; }
  .pknums { display: flex; border-top: 1px solid var(--line); }
  .pknums span { flex: 1; padding: 8px 14px; font-size: 20px; font-weight: 700; }
  .pknums span + span { border-left: 1px solid var(--line); }
  .pknums small { display: block; font-size: 15px; font-weight: 400; color: var(--muted); }
  .pkln { display: flex; align-items: center; justify-content: space-between; min-height: 54px; padding: 0 16px; border-top: 1px solid var(--line); font-size: 18px; }
  .pkln span { color: var(--muted); }
  .embedded .pksheet .pkln button { min-height: 44px; padding: 0 14px; border: 1px solid var(--line); font-weight: 600; }
  .pkact { display: flex; border-top: 1px solid var(--line); }
  .embedded .pksheet .pkact button { flex: 1; height: 60px; display: flex; align-items: center; justify-content: center; gap: 8px; font-size: 18px; font-weight: 600; }
  .pkact button + button { border-left: 1px solid var(--line) !important; }
  .pkask { margin: 0; padding: 4px 16px 18px; font-size: 18px; line-height: 1.4; }
  .embedded .pksheet .pkin { width: 100%; height: 64px; background: var(--accent); color: var(--on-accent, #fff); font-size: 21px; font-weight: 700; }
</style>
