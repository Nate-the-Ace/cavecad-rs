<script lang="ts">
  // The phone (spec docs/superpowers/specs/2026-12-31-phone-simple-design.md): the Cave Shelf, one sheet to go in, and the
  // cave. Nothing else: lists, trip settings and drawing up are the iPad's and the computer's.
  import '../phone.css';
  import { tick, untrack } from 'svelte';
  import { Settings2 } from '@lucide/svelte';
  import CaveShelf from './CaveShelf.svelte';
  import NearbyTrips from './NearbyTrips.svelte';
  import PhoneCaveMode from './PhoneCaveMode.svelte';
  import PhoneGoIn from './PhoneGoIn.svelte';
  import PhoneSets from './PhoneSets.svelte';
  import QuickRef from './QuickRef.svelte';
  import VoiceNoteSheet from './VoiceNoteSheet.svelte';
  import { cave, clearPick } from '../lib/cave.svelte';
  import { fly, flying, frames, soon } from '../lib/flight';
  import { mapCommands } from '../lib/map-commands';
  import { survey } from '../lib/survey.svelte';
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
  // ---- into the cave and back out: the picture on the shelf grows into the drawing (lib/flight.ts) ----
  const inCave = $derived(caveMode.on && cave.hasCave);
  /** What is on the page: one screen, or both while one gives way to the other. */
  let stage = $state<'shelf' | 'in' | 'cave' | 'out'>(caveMode.on && cave.hasCave ? 'cave' : 'shelf');
  /** The cave's bars are out of sight. */
  let away = $state(false);
  let root: HTMLElement;
  const picture = () => root?.querySelector(`[data-cave="${CSS.escape(shelf.currentId ?? '')}"] .pkpic`);
  const summary = () => shelf.records.find((x) => x.id === shelf.currentId)?.summary ?? null;
  $effect(() => {
    const into = inCave;
    untrack(() => {
      if (into && stage === 'shelf') void enter();
      else if (!into && stage === 'cave') void leave();
    });
  });
  async function enter() {
    const from = picture()?.getBoundingClientRect();
    if (!from) return void (stage = 'cave'); // straight back into a trip: no shelf was seen
    await frames(2); // the sheet is on its way down before the Map is made
    away = true;
    stage = 'in';
    await flying(async () => {
      await tick();
      const plan = caveMode.view === 'plan';
      if (plan) await soon(() => mapCommands.where?.([0, 0, 0]));
      await frames(2);
      setTimeout(() => (away = false), 180);
      const room = root.querySelector('.flight-room')?.getBoundingClientRect();
      if (room) await fly(summary(), from, room, true, plan);
    });
    away = false;
    stage = inCave ? 'cave' : 'shelf';
    if (inCave && caveMode.view === 'plan') mapCommands.closeIn?.(survey.standing || survey.state.from);
  }
  async function leave() {
    const plan = caveMode.view === 'plan';
    stage = 'out';
    await tick();
    const to = await soon(picture, 20);
    const room = root.querySelector('.flight-room')?.getBoundingClientRect();
    to?.scrollIntoView({ block: 'nearest' });
    away = true;
    if (to && room) await flying(() => fly(summary(), to.getBoundingClientRect(), room, false, plan));
    away = false;
    clearPick(); // the next visit starts with nothing picked
    stage = inCave ? 'cave' : 'shelf';
  }
  /** A tap on the shelf opens a cave; the one already open does not open again, so it goes straight to the sheet. */
  function touched(e: MouseEvent) {
    const b = (e.target as Element).closest('.pkgo, .pkin, .pkfirst button');
    if (b) picked = true;
  }
</script>

<div class="phone shell-phone" bind:this={root}>
  {#if stage !== 'cave'}
    <div class="layer" inert={stage !== 'shelf'}>
    <header><h1>Caves</h1><button aria-label="Settings" onclick={() => (settings = true)}><Settings2 size={26} /></button></header>
    {#if peerAvailable() && !caveMode.ready}<NearbyTrips />{/if}
    <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
    <div class="shelf" onclickcapture={touched}><CaveShelf embedded onsignin={() => (settings = true)} onsame={() => openReady()} /></div>
    {#if caveMode.ready && cave.hasCave}<PhoneGoIn />{/if}
    {#if settings}<PhoneSets onclose={() => (settings = false)} />{/if}
    </div>
  {/if}
  {#if stage !== 'shelf'}<div class="layer" inert={stage === 'out'}><PhoneCaveMode {away} /></div>{/if}
  <!-- the sheet after a voice note -->
  {#if voice.sheet}
    <VoiceNoteSheet id={voice.sheet.id} scope={voice.sheet.scope} onrerecord={() => void rerecordSheet()} onclose={() => (voice.sheet = null)} />
  {/if}
  {#if quickRef.open}<QuickRef page={quickRef.page} list={quickRef.list} onclose={closeQuickRef} />{/if}
</div>

<style>
  .phone { --p-radius: 0px; --radius: 0px; --sq: 0px; --p-sq: 0px; position: relative; display: flex; flex-direction: column; flex: 1; width: 100%; min-width: 0; height: 100%; background: var(--panel); }
  .layer { position: absolute; inset: 0; display: flex; flex-direction: column; box-sizing: border-box; padding: 0 env(safe-area-inset-right) max(0px, calc(env(safe-area-inset-bottom) - 14px)) env(safe-area-inset-left); }
  header { flex: none; display: flex; align-items: center; height: calc(58px + var(--top-inset, env(safe-area-inset-top))); box-sizing: border-box; padding: var(--top-inset, env(safe-area-inset-top)) 0 0 16px; border-bottom: 1px solid var(--line); }
  h1 { flex: 1; margin: 0; font-size: 24px; }
  header button { width: 58px; height: 58px; padding: 0; border: 0; background: none; color: var(--text); display: grid; place-items: center; touch-action: manipulation; }
  .shelf { flex: 1; min-height: 0; display: flex; }
</style>
