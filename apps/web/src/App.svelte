<script lang="ts">
  import { inHere } from './lib/where';
  import { selectAllInLastView } from './lib/select-all';
  import SnapMenu from './components/SnapMenu.svelte';
  import { copyEvent, deleteSelection, pasteEvent } from './lib/view-clip.svelte';
  import ContextMenu from './components/ContextMenu.svelte';
  import SelectionCycle from './components/SelectionCycle.svelte';
  import TextEditor from './components/TextEditor.svelte';
  import { checkShareLink, library, refreshLibrary } from './lib/pattern-library.svelte';
  import { syncLayouts } from './lib/layouts.svelte';
  import { startAccountSync, syncAccountSettings } from './lib/account-sync.svelte';
  import { onMount, untrack } from 'svelte';
  import Ribbon from './components/Ribbon.svelte';
  import PadJob from './components/PadJob.svelte';
  import { onPad } from './lib/on-pad';
  import { followPages } from './lib/pad-pages.svelte';
  import { watchPencil } from './lib/pencil';
  import { pad } from './lib/pad.svelte';
  import PadCave from './components/PadCave.svelte';
  import PhoneGetReady from './components/PhoneGetReady.svelte';
  import { caveMode } from './lib/cave-mode.svelte';
  import { padCave } from './lib/pad-cave.svelte';
  import NewCave from './components/NewCave.svelte';
  import SurfaceData from './components/SurfaceData.svelte';
  import AliasEditor from './components/AliasEditor.svelte';
  import ScanFolders from './components/ScanFolders.svelte';
  import BringInWindow from './components/BringInWindow.svelte';
  import DynamicInput from './components/DynamicInput.svelte';
  import GripMenu from './components/GripMenu.svelte';
  import { recomputeLayers, resetEntrancePick, surface, surfaceKey, syncSurface } from './lib/surface.svelte';
  import { initWorkspace, showPanel } from './lib/workspace.svelte';
  import { catalog } from './handbook/bundle';
  import { openHandbook } from './lib/handbook-open';
  import { engine, loadEngine, loadBuildInfo, type BuildInfo } from './lib/engine';
  import { FAULT_WHY, onEngineFault } from './lib/readonly';
  import RepairBench from './components/RepairBench.svelte';
  import { openRepair, repair } from './lib/repair.svelte';
  import { folder } from './lib/cavefolder.svelte';
  import { retryStorage } from './lib/shelf.svelte';
  import { can } from './lib/can.svelte';
  import { copyNudgeDue, outsideCopyNeeded } from './lib/storage-guard';
  import { cave, option, setUnits, unsaved } from './lib/cave.svelte';
  import { guardUnload, saveCave } from './lib/files';
  import { appLabel, appVersion, saveBeforeClose, isDesktop } from './lib/desktop';
  import { installDiagnostics } from './lib/diagnostics';
  import { listenForHardwareKeys } from './lib/hardware-keys.svelte';
  import CaveShelf from './components/CaveShelf.svelte';
  import TripSheet from './components/TripSheet.svelte';
  import PhoneShell from './components/PhoneShell.svelte';
  import { phone } from './lib/phone.svelte';
  import UpdateBar from './components/UpdateBar.svelte';
  import WhatsNew from './components/WhatsNew.svelte';
  import { unseenChanges, type Change } from './lib/changelog';
  import { checkForUpdate, startUpdateChecks } from './lib/desktop-update.svelte';
  import MovedPage from './components/MovedPage.svelte';
  import { isOldJoinUrl, isOldLiveLink } from './lib/moved-link';
  import { listenForLinks } from './lib/desktop';
  import { showInstruments } from './lib/features';
  import ClipSyncSelfTest from './components/ClipSyncSelfTest.svelte';
  import { syncDrawing } from './lib/drawing';
  import { autosaveSoon, flush, loadShelf, setShelfViewer, shelf } from './lib/shelf.svelte';
  import { checkRemembered, startLocalScans } from './lib/scans.svelte';
  import { startPhotos } from './lib/photos.svelte';
  import { startVoice } from './lib/voice.svelte';
  import { sendWaiting, startUploads } from './lib/keep-file.svelte';
  import { closeOpenCave } from './lib/caves';
  import { listenForDroppedSyncFiles } from './lib/handoff-flow'; // also plugs sync into Open
  import SyncDetails from './components/SyncDetails.svelte';
  import AccountGate from './components/account/AccountGate.svelte';
  import RequestInvite from './components/account/RequestInvite.svelte';
  import PolicyGate from './components/PolicyGate.svelte';
  import Landing from './components/Landing.svelte';
  import Tour from './components/Tour.svelte';
  import { consent } from './lib/consent.svelte';
  import { landing } from './lib/landing.svelte';
  import { startTour, tour } from './lib/tour.svelte';
  import { requestInviteUi } from './lib/request-invite.svelte';
  import { account, handleAuthLink, startAccount } from './lib/account.svelte';
  import { startRooms } from './lib/room.svelte';
  import { signedInPhase } from './lib/gates';
  import { runShot, shotPanel } from './lib/handbook-shot';
  import { clipMode, runClip } from './lib/handbook-clip';

  let version = $state(''); // the engine's; '' until it has loaded
  let release = $state<string | null>(null); // the desktop app's own version
  let info = $state<BuildInfo | null>(null);
  let failed = $state<string | null>(null);
  // The engine stopped (a panic in the Rust code): the cave on screen can no longer be changed or saved, and the person
  // must know at once, whatever window is open (lib/readonly.ts).
  let stopped = $state('');
  // Whatever keeps the cave from being saved, and what its file's check found, is said here: over the workspace, on the
  // phone too, whether or not the Cave Shelf is open. A message the person has acknowledged stays away until it changes.
  let acknowledged = $state('');

  // A cave with no copy outside this browser: said once in a while, over the workspace, with the one thing to do.
  const NUDGE_KEY = 'cavecad.copyNudge';
  const readPutOff = (): Record<string, number> => {
    try {
      const v = JSON.parse(localStorage.getItem(NUDGE_KEY) ?? '{}') as unknown;
      return v && typeof v === 'object' ? (v as Record<string, number>) : {};
    } catch {
      return {};
    }
  };
  let putOff = $state<Record<string, number>>(readPutOff());
  let nudgeNow = $state(Date.now());
  $effect(() => {
    const t = setInterval(() => (nudgeNow = Date.now()), 60_000);
    return () => clearInterval(t);
  });
  const openRecord = $derived(cave.hasCave ? shelf.records.find((r) => r.id === shelf.currentId) : undefined);
  const copyNudge = $derived.by(() => {
    const r = openRecord;
    if (!r || r.damage || r.openRepairs || phone.on || tour.active || repair.open) return null;
    const why = outsideCopyNeeded({ hasFolder: !!r.home, onServer: !!r.roomId && can('server'), copiedOutAt: r.copiedOutAt, updated: r.updated }, nudgeNow);
    return why && copyNudgeDue(r.keptSince, putOff[r.id], nudgeNow) ? why : null;
  });
  function notNow() {
    if (!openRecord) return;
    // (the clock the reminder reads moves with it: a put-off time ahead of that clock would count as a clock set back)
    nudgeNow = Date.now();
    putOff = { ...putOff, [openRecord.id]: nudgeNow };
    try {
      localStorage.setItem(NUDGE_KEY, JSON.stringify(putOff));
    } catch {
      /* asked again next time */
    }
  }
  let copyProblem = $state('');
  async function saveCopyNow() {
    copyProblem = '';
    try {
      const said = await saveCave(true);
      if (said && !/^(Saved|Downloaded)/.test(said)) copyProblem = said;
    } catch (e) {
      copyProblem = `The copy could not be saved (${e instanceof Error ? e.message : String(e)}).`;
    }
  }
  const saveTrouble = $derived([shelf.problem, folder.problem].filter(Boolean).join(' '));
  const fileTrouble = $derived(shelf.notice || shelf.usedPrevious);
  const trouble = $derived(`${saveTrouble}\n${fileTrouble}`);

  onEngineFault((said) => (stopped = said));
  let host = $state<HTMLDivElement | null>(null);
  /** Opened from an old live, class or join link: say where those went (MovedPage.svelte). */
  let moved = $state(isOldLiveLink(location.search));
  /** The clip playback self-test, started by the link cavecad://selftest/clip-sync (lib/selftest-clip.ts). */
  let selfTest = $state(false);

  // The drawing's scale (and who changed it) is read again whenever the cave changes or another opens.
  let engineReady = $state(false);
  $effect(() => {
    void cave.version;
    void cave.opened;
    if (engineReady) untrack(syncDrawing);
  });

  // The surface files follow the cave's surface record: a cave opened or switched, or an undo/redo that
  // changes the record, loads them again (and downloads any this device does not have).
  let lastSurface = '';
  let lastPickCave = cave.opened;
  $effect(() => {
    void cave.version;
    void cave.opened;
    if (!engineReady) return;
    untrack(() => {
      const key = `${cave.opened}|${surfaceKey()}`;
      if (key === lastSurface) return;
      lastSurface = key;
      // Recording the key here is safe even while a download runs: syncSurface then waits and runs
      // again when that download ends (its pending flag), so this cave's files are still fetched.
      void syncSurface();
    });
  });

  // A cave opened is shown in the unit its notes are written in, so numbers read as they were written
  // (a cave surveyed in feet shows feet). View → Units still changes it for this visit.
  let lastUnitsCave = -1;
  $effect(() => {
    void cave.opened;
    if (!engineReady || !cave.hasCave) return;
    untrack(() => {
      if (lastUnitsCave === cave.opened) return;
      lastUnitsCave = cave.opened;
      const unit = engine.shelfSummary()?.unit;
      if (unit) setUnits(unit === 'ft' ? 'imperial' : 'metric');
    });
  });

  // Pick mode belongs to one cave's ground: another cave opened, or the elevation gone, ends it.
  $effect(() => {
    void cave.opened;
    void surface.tiff;
    untrack(() => {
      if (!surface.tiff || lastPickCave !== cave.opened) resetEntrancePick();
      lastPickCave = cave.opened;
    });
  });

  // What the views draw of the surface (photo place, contours, terrain) is rebuilt from the kept files when
  // they change, the cave changes, or the unit or Adjusted setting does: never a download. Edits that come
  // in a burst are rebuilt once, on the next frame.
  let layersFrame = 0;
  $effect(() => {
    void surface.version;
    void cave.version;
    void cave.opened;
    void cave.units;
    void cave.adjusted;
    if (!engineReady) return;
    untrack(() => {
      if (layersFrame) return;
      layersFrame = requestAnimationFrame(() => {
        layersFrame = 0;
        recomputeLayers();
      });
    });
  });

  // Select All outside a text field must not select the page's own buttons and labels.
  function noPageSelectAll(e: KeyboardEvent) {
    if (!(e.metaKey || e.ctrlKey) || e.altKey || e.key.toLowerCase() !== 'a') return;
    const t = e.target as HTMLElement | null;
    if (t && (t.isContentEditable || /^(input|textarea|select)$/i.test(t.tagName))) return;
    e.preventDefault();
    if (!cave.tool) selectAllInLastView();
  }

  /** True when the keyboard is in a text field, where copy and paste are about text. */
  const inField = (e: Event) => {
    const t = e.target as HTMLElement | null;
    return !!t && (t.isContentEditable || /^(input|textarea|select)$/i.test(t.tagName));
  };
  const onCopy = (e: ClipboardEvent) => {
    if (!inField(e)) copyEvent(e);
  };
  const onCut = (e: ClipboardEvent) => {
    if (!inField(e) && copyEvent(e)) deleteSelection();
  };
  const onPaste = (e: ClipboardEvent) => {
    if (!inField(e)) pasteEvent(e);
  };

  onMount(() => {
    void startAccount();
    const onSignedOut = () => void closeOpenCave(); // an explicit sign-out in the desktop app: the member's cave is put away
    window.addEventListener('cavecad:signed-out', onSignedOut);
    startUpdateChecks(); // the desktop app: a newer version, offered by the bar once it is downloaded
    const stopRooms = startRooms(); // the open cave kept in step through its Private room
    window.addEventListener('keydown', noPageSelectAll);
    window.addEventListener('copy', onCopy);
    window.addEventListener('cut', onCut);
    window.addEventListener('paste', onPaste);
    installDiagnostics();
    const stopHwKeys = listenForHardwareKeys(); // the phone's action keys (PTT, SOS, Yellow, Camera, Focus) run the survey
    listenForLinks((url) => {
      if (url.startsWith('cavecad://selftest/clip-sync')) {
        selfTest = true;
        return;
      }
      if (showInstruments && url.startsWith('cavecad://selftest/in-cave')) {
        void import('./lib/selftest-cave').then((m) => m.runInCave(new URL(url).searchParams));
        return;
      }
      void handleAuthLink(url).then((signIn) => { if (!signIn && isOldJoinUrl(url)) moved = true; });
    }); // in the desktop app, a link that opened it
    void checkRemembered(); // the folder of scans read last time is offered again
    const stopLocalScans = startLocalScans(); // a local cave's pages kept in this browser come back with it
    const stopDrops = listenForDroppedSyncFiles((r) => engine.log(r.ok ? 'info' : 'error', 'file', r.message)); // a sync file dropped on the window is synced in
    const stopPhotos = startPhotos(); // the open cave's photos and their pictures
    const stopVoice = startVoice(); // the open cave's voice notes, their recordings and the on-device transcript
    const stopUploads = startUploads(); // photos and notes kept here for a server cave go up when the network is there
    const unguard = guardUnload();
    void appVersion().then((v) => (release = v));
    saveBeforeClose(flush); // the desktop app: closing the window or quitting saves the last edit first
    document.addEventListener('visibilitychange', keepNow);
    window.addEventListener('pagehide', keepNow);
    (async () => {
      try {
        await loadEngine();
        version = engine.version();
        engineReady = true;
        syncDrawing();
        await loadShelf();
        void sendWaiting(); // the shelf names each waiting upload's cave on the server
        // A clean slate: the shelf opens first (an old live link opens it from the moved page instead). The phone
        // layout does not ask: its Caves tab is the only thing it offers until a cave is open (lib/gates.ts).
        if (!phone.on && !cave.hasCave && shelf.startup && !moved) shelf.open = true;
        const shot = shotPanel(); // Handbook screenshot capture (development builds only)
        if (shot) await runShot(shot);
        else if (clipMode()) await runClip(); // Handbook clip capture (development builds only)
      } catch (e) {
        failed = String(e);
      }
      info = await loadBuildInfo();
    })();
    return () => {
      stopRooms();
      stopLocalScans();
      stopDrops();
      stopPhotos();
      stopVoice();
      stopUploads();
      stopHwKeys();
      unguard();
      document.removeEventListener('visibilitychange', keepNow);
      window.removeEventListener('pagehide', keepNow);
      window.removeEventListener('cavecad:signed-out', onSignedOut);
      window.removeEventListener('keydown', noPageSelectAll);
      window.removeEventListener('copy', onCopy);
      window.removeEventListener('cut', onCut);
      window.removeEventListener('paste', onPaste);
    };
  });

  // The dock of panels, on anything bigger than a phone (a phone shows one panel at a time: PhoneShell). Turning a
  // phone or resizing a window across the line swaps one for the other.
  $effect(() => {
    if (!host || phone.on) return;
    const el = host;
    return untrack(() => initWorkspace(el, { pageFor: (id) => { const p = catalog.forPanel(id); return p?.text ? p.id : null; }, open: openHandbook }));
  });

  // Preferences and the panel arrangement follow the account: watched only while a member is signed in (or working
  // offline on their pass), never while the app is still asking who this is or for a free user.
  const memberPhase = $derived(signedInPhase(account.phase));
  $effect(() => {
    if (!memberPhase) return;
    return untrack(startAccountSync);
  });
  // The Cave Shelf shows the caves of the member signed in now, and the free ones (lib/shelf-owner.ts).
  $effect(() => {
    const who = memberPhase ? (account.member?.id ?? '') : '';
    untrack(() => void setShelfViewer(who));
  });

  // Edits are kept on the shelf a moment after they are made.
  $effect(() => {
    void cave.version;
    autosaveSoon();
  });
  // A multiple selection belongs to the line that was picked first: picking another line on its own drops the rest.
  $effect(() => {
    if (cave.alsoOf !== cave.selected && (cave.also.length || cave.alsoOf)) {
      cave.also = [];
      cave.alsoOf = '';
    }
  });

  const keepNow = () => void flush();

  const dirty = $derived(unsaved());
  $effect(() => {
    document.title = `${dirty ? '• ' : ''}CaveCAD`; // a dot in the tab says there is something unsaved
  });

  // While the sign-in gate covers the page, the app behind it is inert, and the keyboard shortcuts and
  // clipboard handlers listening on the window don't hear keys meant for (or outside) the gate.
  const open = $derived(account.phase === 'anonymous' || account.phase === 'ready' || account.phase === 'offline' || account.phase === 'offline-expired');
  $effect(() => {
    if (open) return;
    const TYPES = ['keydown', 'keyup', 'keypress', 'copy', 'cut', 'paste'];
    const stop = (e: Event) => {
      if ((e.target as Element | null)?.closest?.('[data-account-gate]')) return;
      e.stopImmediatePropagation();
    };
    for (const t of TYPES) window.addEventListener(t, stop, { capture: true });
    return () => {
      for (const t of TYPES) window.removeEventListener(t, stop, { capture: true });
    };
  });

  // signing in (or the sign-in coming back from storage) is when the first update check can be asked
  $effect(() => {
    if (account.phase === 'ready') untrack(() => void checkForUpdate());
  });

  // and when the pattern library is read, and a pattern share link in the address is opened
  let libraryReadFor = '';
  $effect(() => {
    const who = account.phase === 'ready' ? (account.member?.id ?? '') : '';
    if (!who || who === libraryReadFor) return;
    libraryReadFor = who;
    untrack(() => {
      void syncLayouts(); // saved panel layouts follow the account too
      void syncAccountSettings(); // and the preferences and the panel arrangement on screen
      void refreshLibrary();
      void checkShareLink().then(() => {
        if (library.incoming) showPanel('patterns');
      });
    });
  });

  const built = $derived(info?.builtAt ? new Date(info.builtAt).toLocaleTimeString() : '');
  // What's new: once after an update (what this device has not seen), and on asking from the build label
  let whatsNew = $state<Change[] | null>(null);
  $effect(() => {
    if (account.phase === 'ready' && !shotPanel() && !clipMode()) untrack(() => {
      const fresh = unseenChanges();
      if (fresh.length > 0) whatsNew = fresh;
    });
  });

  // The tutorial starts by itself, once, for anyone who has not seen this version of it: a free visitor once the landing is
  // done, or a signed-in member (members never see the landing). Everyone who used CaveCAD before this release is in that
  // group on their first load after the update. Skipping or finishing it stores TOUR_VERSION (lib/tour.svelte.ts).
  $effect(() => {
    const clear = !onPad() && !consent.needed && !tour.active && !tour.seen && !phone.on && engineReady && !requestInviteUi.open && !moved && !whatsNew;
    const past = account.phase === 'ready' || (account.phase === 'anonymous' && !landing.show);
    if (clear && past)
      untrack(() => {
        shelf.open = true; // the tutorial begins at the cave shelf
        startTour();
      });
  });

  $effect(() => {
    if (!onPad()) return;
    const stops = [watchPencil(window), untrack(followPages)];
    return () => stops.forEach((s) => s());
  });
  // The iPad app: with no job and no trip on screen, the shelf is.
  $effect(() => {
    if (onPad() && engineReady && !pad.job && !padCave.on && !cave.newDialog && !repair.open) shelf.open = true;
  });

  // The desktop's look and its two settings (Settings > Display): classes the sizes in app.css hang on.
  $effect.pre(() => {
    const on = document.documentElement.classList;
    on.toggle('desk', !phone.on);
    on.toggle('roomy', !phone.on && option('roomy', false));
    on.toggle('nowords', !phone.on && !option('buttonWords', true));
  });
</script>

<div class="shell" class:docked={!phone.on} class:phone={phone.on} inert={!open}>
  <UpdateBar />
  {#if !phone.on && !onPad()}<Ribbon />{/if}
  <div class="notdesk">
    {#if padCave.on && !phone.on}<PadCave />{/if}
    {#if onPad() && (pad.job === 'scans' || pad.job === 'notebook')}<PadJob />{/if}
    {#if caveMode.ready && !phone.on}<div class="padready"><div><PhoneGetReady /></div></div>{/if}
  </div>
  <SnapMenu />
  <NewCave />
  <SurfaceData />
  {#if !phone.on}<AliasEditor /><ScanFolders /><DynamicInput /><GripMenu />{/if}<!-- a keyboard's window and typed aliases: the phone layout has neither -->
  {#if !phone.on}<CaveShelf />{/if}<!-- the phone shows it as its Caves tab -->
  {#if !phone.on}<BringInWindow />{/if}<!-- bringing one cave into another: desktop and web only -->
  <TripSheet /><!-- one trip sheet for the phone and the desktop -->
  <MovedPage bind:open={moved} />
  <ContextMenu />
  {#if !phone.on}<SelectionCycle />{/if}<!-- a finger picks the nearest thing: no list of what else is there -->
  <TextEditor />
  <SyncDetails />
  {#if info?.error}
    <div class="banner">Rust build failed. The page is showing the last good build.<pre>{info.error}</pre></div>
  {/if}
  {#if failed}<p class="err">Engine failed to load: {failed}</p>{/if}
  {#if !stopped && repair.pending && !repair.open}
    <div class="banner trouble mend" role="status">
      <p>{#if repair.section?.staged}{repair.section.staged} repair{repair.section.staged === 1 ? ' is' : 's are'} waiting to be put back into this cave.{:else}Repair could not save {repair.pending} change{repair.pending === 1 ? '' : 's'} of this cave. It works without {repair.pending === 1 ? 'it' : 'them'}.{/if} <button onclick={() => openRepair()}>Show</button></p>
    </div>
  {/if}
  {#if !stopped && copyNudge}
    <div class="banner trouble mend" role="status">
      <!-- (the desktop app is not a browser: it says "this computer" and "the app's data") -->
      <p title={isDesktop() ? "Everything CaveCAD keeps of this cave is in the app's own storage " + inHere() + ". A copy saved as a file is what brings the cave back if that storage is cleared or the device is lost." : "Everything CaveCAD keeps of this cave is in this browser's storage. A copy saved as a file is what brings the cave back if that storage is cleared or this computer is lost."}>
        {#if isDesktop()}
          {copyNudge === 'never' ? `This cave is kept only ${inHere()}. If the app’s data is cleared or the device is lost, the cave is gone.` : 'This cave has changed since you last saved a copy outside the app.'}
        {:else}
          {copyNudge === 'never' ? 'This cave is kept only in this browser. If the browser’s data is cleared, the cave is gone.' : 'This cave has changed since you last saved a copy outside this browser.'}
        {/if}
        <button onclick={() => void saveCopyNow()}>Save a copy…</button>
        <button onclick={notNow}>Not now</button>
        {#if copyProblem}<span class="err">{copyProblem}</span>{/if}
      </p>
    </div>
  {/if}
  {#if !stopped && (saveTrouble || fileTrouble) && acknowledged !== trouble}
    <div class="banner trouble" role="alert">
      {#if saveTrouble}<p>{saveTrouble} {#if shelf.problem}<button onclick={() => void retryStorage()}>Try saving again</button>{/if}</p>{/if}
      {#if fileTrouble}<p>{fileTrouble} {#if shelf.notice.includes('Cave Shelf')}<button onclick={() => (shelf.open = true)}>Open the Cave Shelf</button>{/if}</p>{/if}
      <button class="ok" onclick={() => (acknowledged = trouble)}>OK</button>
    </div>
  {/if}
  {#if phone.on}
    <div class="body phone"><PhoneShell /></div>
  {:else}
    <div class="body">
      <div class="workspace" class:incave={padCave.on} class:settled={padCave.on && !padCave.moving} bind:this={host}></div>
    </div>
  {/if}
  <footer class:gone={phone.on || onPad()}>
    <span title={version || undefined}>{version ? appLabel(release) : 'loading engine…'}</span>
    {#if dirty}<span class="unsaved" title="Changes since the cave was opened or last saved. Save with Ctrl/Cmd+S.">Unsaved changes</span>{/if}
    {#if info}<span>build {info.git}{info.dirty ? '+' : ''} · {built}</span>{/if}
    <button class="news" onclick={() => (whatsNew = [])} title="What changed in CaveCAD">What's new</button>
  </footer>
</div>
{#if stopped}
  <div class="banner stopped" role="alert">
    <strong>{FAULT_WHY}</strong>
    <button onclick={() => location.reload()}>Reload</button>
    <pre>{stopped}</pre>
  </div>
{/if}
<RepairBench />
{#if whatsNew}<WhatsNew changes={whatsNew} onclose={() => (whatsNew = null)} />{/if}
{#if selfTest}<ClipSyncSelfTest onclose={() => (selfTest = false)} />{/if}
<AccountGate />
<RequestInvite />
<Landing />
<PolicyGate />
<Tour />

<style>
  /* Get ready on an iPad: the phone's own sheet in a box over the dock or the in-cave screen */
  .padready { position: fixed; inset: 0; z-index: 50; display: grid; place-items: center; padding: env(safe-area-inset-top) 0 env(safe-area-inset-bottom); background: rgba(0, 0, 0, 0.4); --p-pad: 8px; --p-gap: 6px; --p-row: 44px; --p-hit: 44px; --p-radius: 0px; --p-font: 17px; --p-font-small: 16px; font-size: 18px; }
  .padready > div { position: relative; width: min(560px, 96vw); height: min(720px, 94%); overflow: hidden; border: 1px solid var(--line); }
  .padready :global(.ready) { padding: 0; }
  .shell { display: flex; flex-direction: column; height: 100%; }
  /* an iPad (the page reaches under the status bar and home bar): keep the dock clear of them; the phone layout pads itself */
  .shell.docked { padding: env(safe-area-inset-top) env(safe-area-inset-right) env(safe-area-inset-bottom) env(safe-area-inset-left); box-sizing: border-box; }
  .body { flex: 1; min-height: 0; display: flex; border-top: 1px solid var(--line); }
  /* a notice across the top: its words, then what can be done about it as cells the height of the strip */
  .shell.docked > .banner { padding: 0 0 0 12px; border-bottom: 1px solid var(--line); font-size: var(--fs); }
  .shell.docked > .banner:not(.trouble) { padding: 6px 12px; }
  .shell.docked > .banner.trouble { align-items: stretch; gap: 0; }
  .shell.docked > .banner p { display: flex; flex-wrap: wrap; align-items: center; min-height: calc(var(--row) + 6px); }
  .shell.docked > .banner button { align-self: stretch; min-height: calc(var(--row) + 6px); margin: 0 0 0 12px; padding: 0 14px; border: 0; border-left: 1px solid var(--line); background: none; color: var(--text); font-weight: 600; cursor: pointer; }
  .shell.docked > .banner button + button { margin-left: 0; }
  .shell.docked > .banner button:hover { background: var(--panel-2); }
  .workspace { flex: 1; min-width: 0; min-height: 0; }
  /* in the cave only the Map shows: the dock's dividers lie over everything and would catch taps meant for the tools */
  .workspace.incave :global(.dv-sash) { display: none; }
  .workspace.settled { visibility: hidden; }
  .workspace.settled :global(.mapdock.lifted) { visibility: visible; }
  .err, .banner { color: var(--danger); margin: 0; }
  .banner { background: var(--accent-bg); padding: 8px 12px; flex: none; }
  /* the phone's shell has no padding of its own: a banner on top starts below the clock, and the bar under it no longer has to */
  .shell.phone > .banner { padding-top: calc(8px + env(safe-area-inset-top)); }
  .shell.phone > .banner ~ .banner { padding-top: 8px; }
  .shell.phone > .banner ~ .body { --top-inset: 0px; }
  .banner p { overflow-wrap: anywhere; }
  /* over everything, and outside the shell so it works while a dialog has the rest inert */
  .banner.stopped { position: fixed; inset: 0 0 auto 0; z-index: 10000; border-bottom: 1px solid var(--danger); background: var(--panel); }
  .banner.stopped button { margin-left: 12px; }
  .banner.trouble { display: flex; gap: 12px; align-items: flex-start; }
  .banner.trouble p { margin: 0; flex: 1; }
  .banner.mend { color: var(--text); }
  .banner pre { margin: 4px 0 0; font-family: var(--mono); font-size: var(--small, 12px); white-space: pre-wrap; }
  .unsaved { color: var(--warn); font-weight: 600; }
  .body.phone { border-top: 0; }
  footer.gone { display: none; }
  footer { display: flex; align-items: stretch; flex: none; height: var(--foot); font-size: var(--fs, 13px); color: var(--muted); border-top: 1px solid var(--line); background: var(--panel); }
  footer > * { display: flex; align-items: center; padding: 0 10px; border-right: 1px solid var(--line); white-space: nowrap; }
  footer .news { margin-left: auto; font: inherit; color: var(--muted); background: none; border: 0; border-left: 1px solid var(--line); cursor: pointer; }
  footer .news:hover { background: var(--panel-2); color: var(--text); }
</style>
