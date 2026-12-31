<script lang="ts">
  // The phone layout (an iPhone, either way up): one top bar (the screen menu, the open cave's name, you) and one
  // screen below it. There is no other header: the cave name carries the unsaved dot and opens Caves, and Surface
  // Data sits in the Sketch bar.
  // Gates come first (lib/gates.ts): until a cave is open only the Caves tab works; opening one shows Survey.
  // Each screen is made the first time it is opened and then kept (hidden, not destroyed), so switching back finds it
  // as it was, the Map's 3D view included. The ribbon is not shown: what the survey needs from it is in the Survey tab.
  import PhonePeerSync from './PhonePeerSync.svelte';
  import PhoneCaveMode from './PhoneCaveMode.svelte';
  import PhoneGetReady from './PhoneGetReady.svelte';
  import { Footprints } from '@lucide/svelte';
  import { caveMode, openReady } from '../lib/cave-mode.svelte';
  import { available as peerAvailable } from '../lib/peer-link.svelte';
  import QuickRef from './QuickRef.svelte';
  import { quickRef, closeQuickRef } from '../lib/quick-ref.svelte';
  import { untrack } from 'svelte';
  import '../phone.css';
  import CaveShelf from './CaveShelf.svelte';
  import PhoneSketch from './PhoneSketch.svelte';
  import PhoneNotebook from './PhoneNotebook.svelte';
  import PhoneSettings from './PhoneSettings.svelte';
  import SurveyPanel from '../panels/SurveyPanel.svelte';
  import NearbyTrips from './NearbyTrips.svelte';
  import ScreenMenu from './ScreenMenu.svelte';
  import UserMenu from './UserMenu.svelte';
  import RecordingBar from './RecordingBar.svelte';
  import VoiceNoteSheet from './VoiceNoteSheet.svelte';
  import { recorder, rerecordSheet } from '../lib/recorder.svelte';
  import { voice } from '../lib/voice.svelte';
  import { cave, unsaved } from '../lib/cave.svelte';
  import { shelf } from '../lib/shelf.svelte';
  import { currentGate } from '../lib/gates';
  import { phone, showPhoneTab, type PhoneTab } from '../lib/phone.svelte';

  // The open cave, as the gate sees it. Removing the open cave from the shelf ("forgetting" it) counts as none open,
  // until another cave is opened.
  let forgotten = $state(false);
  let lastId = shelf.currentId;
  $effect(() => {
    const id = shelf.currentId;
    const records = shelf.records;
    untrack(() => {
      if (lastId && !id && !records.some((r) => r.id === lastId)) forgotten = true;
      lastId = id;
    });
  });
  let lastOpened = cave.opened;
  $effect(() => {
    const o = cave.opened;
    untrack(() => {
      if (o === lastOpened) return;
      lastOpened = o;
      forgotten = false;
      if (cave.hasCave && phone.tab === 'caves') showPhoneTab('survey'); // another cave picked on the Caves tab: on to the survey
    });
  });

  const gate = $derived(currentGate({ caveOpen: cave.hasCave && !forgotten }));
  /** The tab on screen: Caves while a gate is up, whatever was chosen before. */
  const tab = $derived<PhoneTab>(gate ? 'caves' : phone.tab);

  // The gates lifting (a cave picked, or signed in again with one open) shows the Survey tab.
  let wasGated = false;
  $effect(() => {
    const up = !!gate;
    untrack(() => {
      if (wasGated && !up) showPhoneTab('survey');
      wasGated = up;
    });
  });

  // Anything that asks for the Cave Shelf window (the Map's Caves button, an old link) gets the Caves tab instead.
  $effect(() => {
    if (!shelf.open) return;
    untrack(() => {
      shelf.open = false;
      showPhoneTab('caves');
    });
  });

  // made once opened, then kept (Caves is drawn only while showing: it reads the server's list while it is up)
  let made = $state<Record<string, boolean>>({});
  $effect(() => {
    if (!made[tab]) made = { ...made, [tab]: true };
  });

  const dirty = $derived(unsaved());
  const caveLabel = $derived(cave.hasCave && !forgotten ? cave.name || 'Untitled cave' : 'No cave open'); // beside the menu button, which reads Caves then

</script>

<div class="phone shell-phone">
  {#if caveMode.on && !gate}
  <!-- cave mode (lib/cave-mode.svelte.ts): the only screen while a trip is on; End trip comes back here -->
  <PhoneCaveMode />
  {:else}
  <!-- one top bar: the menu of screens and views, the open cave (tap for Caves), you -->
  <div class="top">
    <ScreenMenu gated={!!gate} caveName={cave.hasCave && !forgotten ? caveLabel : ''} {dirty} />
    <button class="cave" aria-label="Caves: {caveLabel}{dirty ? ', unsaved changes' : ''}" onclick={() => showPhoneTab('caves')}>
      <span class="cname">{caveLabel}</span>{#if dirty && cave.hasCave}<span class="unsaved" title="Unsaved changes"></span>{/if}
    </button>
    <!-- Start survey: Get ready, then cave mode -->
    {#if cave.hasCave && !gate}<button class="startsv" aria-label="Start survey" title="Start survey" onclick={() => openReady()}><Footprints size={18} /></button>{/if}
    {#if peerAvailable()}<PhonePeerSync />{/if}
    <!-- you: the same avatar and sync ring as the desktop's top-right icon, opening your account and feedback. Never
         locked by a gate, so a new user can always sign in to reach their caves on the server. -->
    <div class="me"><UserMenu /></div>
  </div>

  <!-- a voice note being recorded: shown on every screen, so surveying and sketching carry on (Note button) -->
  {#if recorder.on}<RecordingBar />{/if}

  <main class="panes">
    {#if tab === 'caves'}
      <section class="pane caves" aria-label="Caves">
        {#if gate?.reason === 'cave'}
          <div class="gate" role="status">
            <span>{gate.message}</span>
          </div>
        {/if}
        {#if peerAvailable() && gate?.reason === 'cave'}<NearbyTrips />{/if}
        <div class="shelf"><CaveShelf embedded /></div>
      </section>
    {/if}
    {#if made.survey}<section class="pane" aria-label="Survey" hidden={tab !== 'survey'}><SurveyPanel /></section>{/if}
    {#if made.sketch}<section class="pane" aria-label="Sketch" hidden={tab !== 'sketch'}><PhoneSketch /></section>{/if}
    {#if made.notebook}<section class="pane" aria-label="Notebook" hidden={tab !== 'notebook'}><PhoneNotebook /></section>{/if}
    {#if made.settings}<section class="pane" aria-label="Settings" hidden={tab !== 'settings'}><PhoneSettings /></section>{/if}
  </main>
  {/if}
  {#if caveMode.ready && !caveMode.on}<PhoneGetReady />{/if}
  <!-- the sheet after a voice note: on every screen, since the note may have been started on another -->
  {#if voice.sheet}
    <VoiceNoteSheet id={voice.sheet.id} scope={voice.sheet.scope} onrerecord={() => void rerecordSheet()} onclose={() => (voice.sheet = null)} />
  {/if}
  <!-- the Handbook, full screen (the user popup's Handbook button) -->
  {#if quickRef.open}<QuickRef page={quickRef.page} list={quickRef.list} onclose={closeQuickRef} />{/if}
</div>

<style>
  .phone {
    position: relative;
    display: flex; flex-direction: column; flex: 1; width: 100%; min-width: 0; height: 100%; background: var(--bg, var(--panel));
    padding: 0 env(safe-area-inset-right) env(safe-area-inset-bottom) env(safe-area-inset-left); box-sizing: border-box;
  }
  /* one top bar: 44px hit areas; the menu button keeps its whole text and the cave name is what shortens */
  .top { display: flex; align-items: center; gap: 8px; flex: none; height: calc(46px + var(--top-inset, env(safe-area-inset-top))); box-sizing: border-box; padding: var(--top-inset, env(safe-area-inset-top)) 6px 0; background: var(--panel); border-bottom: 1px solid var(--line); }
  .cave { flex: 1; min-width: 0; display: flex; align-items: center; gap: 5px; min-height: var(--p-hit); padding: 0 4px; border: 0; background: none; color: var(--muted); font: inherit; font-weight: 500; cursor: pointer; touch-action: manipulation; }
  .cname { min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .unsaved { width: 7px; height: 7px; border-radius: 50%; background: var(--warn); flex: none; }
  .startsv { flex: none; display: inline-flex; align-items: center; justify-content: center; width: var(--p-row); min-height: var(--p-row); padding: 0; border: 1px solid var(--accent); border-radius: var(--p-radius); background: var(--panel-2); color: var(--accent); cursor: pointer; touch-action: manipulation; }
  .me { flex: none; display: flex; align-items: center; padding: 0 2px 0 0; }
  .panes { flex: 1; min-height: 0; position: relative; }
  .pane { position: absolute; inset: 0; overflow: hidden; }
  .pane[hidden] { display: none; }
  .pane.caves { display: flex; flex-direction: column; }
  .gate { display: flex; align-items: center; gap: var(--p-gap); padding: var(--p-gap) var(--p-pad); background: var(--accent-bg); border-bottom: 1px solid var(--accent); font-weight: 600; font-size: var(--p-font-small); }
  .gate span { flex: 1; min-width: 0; }
  .shelf { flex: 1; min-height: 0; display: flex; }
</style>
