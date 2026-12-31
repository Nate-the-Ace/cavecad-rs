<script lang="ts">
  // The phone (spec docs/superpowers/specs/2026-12-31-phone-simple-design.md): the Cave Shelf, one sheet to go in, and the
  // cave. Nothing else: lists, trip settings and drawing up are the iPad's and the computer's.
  import '../phone.css';
  import { untrack } from 'svelte';
  import { Settings2 } from '@lucide/svelte';
  import CaveShelf from './CaveShelf.svelte';
  import NearbyTrips from './NearbyTrips.svelte';
  import PhoneCaveMode from './PhoneCaveMode.svelte';
  import PhoneGoIn from './PhoneGoIn.svelte';
  import PhoneSets from './PhoneSets.svelte';
  import QuickRef from './QuickRef.svelte';
  import VoiceNoteSheet from './VoiceNoteSheet.svelte';
  import { cave } from '../lib/cave.svelte';
  import { openKept } from '../lib/caves';
  import { engine } from '../lib/engine';
  import { caveMode, endCaveMode, openReady } from '../lib/cave-mode.svelte';
  import { available as peerAvailable, peer, stopPeer } from '../lib/peer-link.svelte';
  import { quickRef, closeQuickRef } from '../lib/quick-ref.svelte';
  import { rerecordSheet } from '../lib/recorder.svelte';
  import { shelf, shelfCaveWithId } from '../lib/shelf.svelte';
  import { voice } from '../lib/voice.svelte';

  let settings = $state(false);
  // a cave picked or joined: on to the going-in sheet (the one open when the app starts waits to be picked)
  let picked = false;
  let lastOpened = cave.opened;
  $effect(() => {
    const o = cave.opened;
    untrack(() => {
      if (o === lastOpened) return;
      lastOpened = o;
      if (caveMode.on && cave.hasCave && caveMode.room !== engine.caveId()) endCaveMode(); // that trip was in another cave
      if (picked && cave.hasCave && !caveMode.on) openReady();
      picked = false;
    });
  });
  // the app was closed or stopped in the middle of a trip: straight back into its cave
  let back = caveMode.on && !cave.hasCave;
  $effect(() => {
    if (!back || !shelf.records.length) return;
    back = false;
    untrack(() => void resume());
  });
  async function resume() {
    const rec = cave.hasCave ? null : await shelfCaveWithId(caveMode.room);
    if (cave.hasCave) return;
    if (!rec || (await openKept(rec.id)) !== null) endCaveMode();
  }
  // out of the cave with nobody linked: the link closes, and the shelf listens for a trip to join again
  $effect(() => {
    if (!caveMode.on && !caveMode.ready && (peer.mode === 'hub' || peer.mode === 'client') && !peer.links.length) untrack(() => void stopPeer());
  });
  // the shelf is this screen, not a window
  $effect(() => {
    if (shelf.open) untrack(() => (shelf.open = false));
  });
  /** A tap on the shelf opens a cave; the one already open does not open again, so it goes straight to the sheet. */
  function touched(e: MouseEvent) {
    const b = (e.target as Element).closest('.pkgo, .pkin, .pkfirst button');
    if (b) picked = true;
  }
</script>

<div class="phone shell-phone">
  {#if caveMode.on && cave.hasCave}
    <PhoneCaveMode />
  {:else}
    <header><h1>Caves</h1><button aria-label="Settings" onclick={() => (settings = true)}><Settings2 size={26} /></button></header>
    {#if peerAvailable() && !caveMode.ready}<NearbyTrips />{/if}
    <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
    <div class="shelf" onclickcapture={touched}><CaveShelf embedded onsignin={() => (settings = true)} onsame={() => openReady()} /></div>
    {#if caveMode.ready && cave.hasCave}<PhoneGoIn />{/if}
    {#if settings}<PhoneSets onclose={() => (settings = false)} />{/if}
  {/if}
  <!-- the sheet after a voice note -->
  {#if voice.sheet}
    <VoiceNoteSheet id={voice.sheet.id} scope={voice.sheet.scope} onrerecord={() => void rerecordSheet()} onclose={() => (voice.sheet = null)} />
  {/if}
  {#if quickRef.open}<QuickRef page={quickRef.page} list={quickRef.list} onclose={closeQuickRef} />{/if}
</div>

<style>
  .phone { --p-radius: 0px; --radius: 0px; --sq: 0px; --p-sq: 0px; position: relative; display: flex; flex-direction: column; flex: 1; width: 100%; min-width: 0; height: 100%; box-sizing: border-box; padding: 0 env(safe-area-inset-right) max(0px, calc(env(safe-area-inset-bottom) - 14px)) env(safe-area-inset-left); background: var(--panel); }
  header { flex: none; display: flex; align-items: center; height: calc(58px + var(--top-inset, env(safe-area-inset-top))); box-sizing: border-box; padding: var(--top-inset, env(safe-area-inset-top)) 0 0 16px; border-bottom: 1px solid var(--line); }
  h1 { flex: 1; margin: 0; font-size: 24px; }
  header button { width: 58px; height: 58px; padding: 0; border: 0; background: none; color: var(--text); display: grid; place-items: center; touch-action: manipulation; }
  .shelf { flex: 1; min-height: 0; display: flex; }
</style>
