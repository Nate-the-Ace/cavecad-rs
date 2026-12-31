<script lang="ts">
  // The iPad's in-cave screen (lib/pad-cave.svelte.ts): a thin header, the tools, one survey strip, and the live Map in
  // the room they leave. Left-handed: the tools stand on the right. One view at a time: the Plan is
  // the live Map; the Profile and the Section are laid over it. Test build: A / B changes how the Map
  // is drawn while it slides.
  import { down, shade, stepNames } from '../lib/motion';
  import { followSurvey } from '../lib/survey-motion.svelte';
  import { onDestroy, untrack } from 'svelte';
  import { Check, ChevronLeft, ChevronRight, CornerDownLeft, Eraser, Footprints, Maximize, Minus, Redo2, Route, Shapes, Spline, TriangleAlert, Undo2, Pentagon, X } from '@lucide/svelte';
  import { toShelf } from '../lib/pad.svelte';
  import CaveSwitch from './CaveSwitch.svelte';
  import LinkButton from './LinkButton.svelte';
  import UserMenu from './UserMenu.svelte';
  import PhonePeerSync from './PhonePeerSync.svelte';
  import PhoneTripStatus from './PhoneTripStatus.svelte';
  import { available as peerAvailable } from '../lib/peer-link.svelte';
  import PadProps from './PadProps.svelte';
  import PadShelf from './PadShelf.svelte';
  import ProfilePanel from '../panels/ProfilePanel.svelte';
  import SectionPanel from '../panels/SectionPanel.svelte';
  import PhotosPanel from '../panels/PhotosPanel.svelte';
  import VideosPanel from '../panels/VideosPanel.svelte';
  import NotesPanel from '../panels/NotesPanel.svelte';
  import PhoneSectionAt from './PhoneSectionAt.svelte';
  import PhoneSurveyCard from './PhoneSurveyCard.svelte';
  import { SLIDE_MS, offerSlot, padCave, type PadView } from '../lib/pad-cave.svelte';
  import { armTool, cave, changed, option } from '../lib/cave.svelte';
  import { engine, loadEngine } from '../lib/engine';
  import type { SymbolDef } from '../lib/symbols';
  import { thumb, visibleSymbols } from '../lib/symbol-palette';
  import { phonePrefs } from '../lib/phone-prefs.svelte';
  import { DANGER } from '../lib/cave-mode';
  import { notePick, openReady } from '../lib/cave-mode.svelte';
  import { latest, review, revise, shotAt, tripShots } from '../lib/shot-review.svelte';
  import { reviewBanner } from '../lib/shot-review';
  import { panelCommands } from '../lib/panel-commands.svelte';
  import { mapCommands } from '../lib/map-commands';
  import * as live from '../lib/survey.svelte';
  import { showWalls, survey } from '../lib/survey.svelte';

  followSurvey(() => padCave.view === 'map' && !padCave.draw);
  // once in, the Map closes in on the station stood at
  let near = false;
  $effect(() => {
    if (near || padCave.draw || !padCave.open || padCave.moving) return;
    near = true;
    untrack(() => mapCommands.closeIn?.(survey.standing || survey.state.from));
  });

  let ready = $state(false);
  let symbols = $state<SymbolDef[]>([]);
  let groups = $state<{ name: string; tools: { key: string; label: string }[] }[]>([]);
  loadEngine().then(() => {
    symbols = engine.symbols();
    groups = engine.drawToolGroups();
    ready = true;
  });

  // the survey follows the open trip, as the Survey panel and the live strip do
  const setup = $derived.by(() => {
    void cave.version;
    return ready ? live.tripSetupKey() : '';
  });
  $effect(() => {
    void cave.trip;
    void cave.opened;
    void setup;
    // once the engine is ready too: `setup` stays '' while no trip is chosen, so on its own it would never run again
    if (ready && !padCave.draw) untrack(() => live.syncToTrip());
  });

  const history = $derived.by(() => {
    void cave.version;
    return ready ? engine.editState(padCave.view) : { undo: false, redo: false };
  });
  const undo = () => engine.undo(padCave.view) && changed();
  const redo = () => engine.redo(padCave.view) && changed();

  /** Settings > Display > Button text in the cave: off, every bar closes up around icons of the same size. */
  const icons = $derived(!option('inCaveText', true));

  const walls = $derived(showWalls());

  let menu = $state<'' | 'lines' | 'symbols'>('');
  const FIXED = ['wall', 'ledge', 'stone', 'eraser', DANGER];
  const symbol = $derived(cave.tool.startsWith('sym-') && cave.tool !== DANGER ? symbols.find((s) => s.key === cave.tool) : undefined);
  const shelf = $derived(visibleSymbols(symbols, '', phonePrefs.standard).filter((s) => s.category !== 'Sheet')); // no sheets underground
  const lines = $derived(groups.flatMap((g) => g.tools));
  const line = $derived(FIXED.includes(cave.tool) ? undefined : lines.find((t) => t.key === cave.tool));
  function arm(key: string) {
    armTool(key);
    if (key && key !== 'eraser') notePick(key);
    menu = '';
  }

  // looking back: the names are the old shot's (a To makes it a leg, none a splay), and Shot 3 of 9 goes back to live
  const past = $derived.by(() => {
    void cave.version;
    return ready ? shotAt(review.shot) : null;
  });
  const banner = $derived(past ? reviewBanner(tripShots(), review.shot, review.had) : null);
  const pastTo = $derived(past && !past.splay ? past.to : '');
  function rename(e: Event, end: 'from' | 'to') {
    if (!past) return;
    const el = e.currentTarget as HTMLInputElement;
    const name = el.value.trim() === '-' ? '' : el.value.trim();
    const was = end === 'from' ? past.from : pastTo;
    if (name !== was && !revise(end === 'from' ? name : past.from, end === 'from' ? pastTo : name)) el.value = was;
  }

  const VIEWS: [PadView, string][] = [['map', 'Plan'], ['profile', 'Profile'], ['section', 'Section']];
  let made = $state({ profile: false, section: false }); // a view once opened keeps its place
  $effect(() => {
    const v = padCave.view;
    if (v !== 'map') made[v] = true;
  });
  function show(v: PadView) {
    padCave.view = v;
    menu = '';
  }
  const fit = () => (padCave.view === 'map' ? mapCommands.fit?.() : panelCommands(padCave.view).fit?.());
  const runs = $derived.by(() => {
    void cave.version;
    return ready && padCave.view === 'profile' ? engine.profileRuns(cave.adjusted) : [];
  });
  // a station's photos, videos and notes, over the drawing (a tap on its mark; showInCave in lib/pad-cave.svelte.ts)
  const MEDIA = { photos: { name: 'Photos', panel: PhotosPanel }, videos: { name: 'Videos', panel: VideosPanel }, notes: { name: 'Notes', panel: NotesPanel } };
  const at = $derived((void cave.version, cave.station ? (engine.stationDetail(cave.station, cave.adjusted)?.label ?? '') : ''));

  // a section drawn ahead of the survey is this screen's only: the dock's panel goes back to a station it has
  onDestroy(() => cave.station.startsWith('ahead:') && (cave.station = ''));

  let slot: HTMLDivElement;
  $effect(() => offerSlot(slot));
  $effect(() => () => untrack(() => armTool('')));
  const enter = (e: KeyboardEvent) => e.key === 'Enter' && (e.currentTarget as HTMLInputElement).blur();
</script>

<div class="back" class:open={padCave.open} style="--slide: {padCave.quick ? 0 : SLIDE_MS}ms"></div>
<div class="pad" class:open={padCave.open} class:icons class:one={!walls} class:draw={padCave.draw} style="--slide: {padCave.quick ? 0 : SLIDE_MS}ms">
  <header>
    {#if padCave.draw}
    <button class="home" onclick={toShelf}><ChevronLeft size={22} />Caves</button>
    <b class="cave">{cave.name}</b>
    <div class="views" role="tablist" aria-label="View">
      {#each VIEWS as [v, name] (v)}<button role="tab" aria-selected={padCave.view === v} class:on={padCave.view === v} onclick={() => show(v)}>{name}</button>{/each}
    </div>
    {:else if past}
    <span class="names past">
      <input class="at" value={past.from} onchange={(e) => rename(e, 'from')} onkeydown={enter} maxlength="40" autocapitalize="characters" autocomplete="off" spellcheck="false" aria-label="From" />
      <ChevronRight size={18} />
      <input value={pastTo} placeholder="splay" onchange={(e) => rename(e, 'to')} onkeydown={enter} maxlength="40" autocapitalize="characters" autocomplete="off" spellcheck="false" aria-label="To" />
    </span>
    <button class="back-to" onclick={latest} title="Back to the latest shot" aria-label="{banner?.text}, back to the latest shot"><CornerDownLeft size={18} />{banner?.text}{banner?.fresh ? ` · ${banner.fresh} new` : ''}</button>
    {:else}
    <span class="names" use:stepNames={{ from: survey.state.from, to: survey.state.to }}>
      <input class="at" value={survey.state.from} oninput={(e) => live.setNames(e.currentTarget.value, survey.state.to)} onkeydown={enter} disabled={survey.state.awaiting !== null} maxlength="40" autocapitalize="characters" autocomplete="off" spellcheck="false" aria-label="At station" />
      <ChevronRight size={18} />
      <input value={survey.state.to} placeholder="splay" oninput={(e) => live.setNames(survey.state.from, e.currentTarget.value)} onkeydown={enter} disabled={survey.state.awaiting !== null} maxlength="40" autocapitalize="characters" autocomplete="off" spellcheck="false" aria-label="Next station" />
    </span>
    <div class="views" role="tablist" aria-label="View">
      {#each VIEWS as [v, name] (v)}<button role="tab" aria-selected={padCave.view === v} class:on={padCave.view === v} onclick={() => show(v)}>{name}</button>{/each}
    </div>
    <button class="test" onclick={() => (padCave.way = padCave.way === 'once' ? 'each' : 'once')} title={padCave.measured} aria-label="Test {padCave.way === 'once' ? 'A' : 'B'}">{padCave.way === 'once' ? 'A' : 'B'}</button>
    {/if}
    <div class="steps">
      <button disabled={!history.undo} onclick={undo} aria-label="Undo" title="Undo"><Undo2 size={24} /></button>
      <button disabled={!history.redo} onclick={redo} aria-label="Redo" title="Redo"><Redo2 size={24} /></button>
    </div>
    {#if !padCave.draw}
    {#if peerAvailable()}<PhonePeerSync />{/if}
    <button class="trip" onclick={() => openReady('trip')} aria-label="Trip and team" title="Trip and team"><Footprints size={20} /></button>
    <CaveSwitch />
    <LinkButton />
    <UserMenu />
    {/if}
  </header>

  <div class="slot" bind:this={slot}>
    {#if made.profile}<div class="pane" class:on={padCave.view === 'profile'}><ProfilePanel /></div>{/if}
    {#if made.section}<div class="pane" class:on={padCave.view === 'section'}><SectionPanel /></div>{/if}
  </div>

  <div class="over">
    <button onclick={fit} aria-label="Fit to cave" title="Fit to cave"><Maximize size={20} /></button>
    {#if padCave.view === 'profile'}
    <select bind:value={cave.run} aria-label="Run">
      {#each runs as r (r.key)}<option value={r.key}>{r.key}{r.tie ? ` from ${r.tie}` : ''}</option>{/each}
    </select>
    {:else if padCave.view === 'section'}
    <PhoneSectionAt />
    {:else}
    <button class="compass" onclick={() => mapCommands.faceNorth?.()} aria-label="Compass" title="North up, then a quarter turn a tap">
      <svg viewBox="0 0 32 32" width="32" height="32" aria-hidden="true" style="transform: rotate({padCave.north}rad)">
        <text x="16" y="9">N</text>
        <path class="n" d="M16 11 L20.5 21 L16 19 Z M16 11 L11.5 21 L16 19 Z" /><path class="s" d="M16 21.5 V30" />
      </svg>
    </button>
    {/if}
  </div>

  {#if menu}<button class="scrim" aria-label="Close" onclick={() => (menu = '')}></button>{/if}
  <div class="tools" role="toolbar" aria-label="Drawing">
    <!-- always there, so no tool moves when one is picked up -->
    <button class="go" disabled={!cave.tool} onclick={() => arm('')}><Check size={24} /><span>Done</span></button>
    <button class:on={cave.tool === 'wall'} aria-pressed={cave.tool === 'wall'} onclick={() => arm('wall')}><Spline size={24} /><span>Wall</span></button>
    <button class:on={cave.tool === 'ledge'} aria-pressed={cave.tool === 'ledge'} onclick={() => arm('ledge')}><Minus size={24} /><span>Ledge</span></button>
    <button class:on={!!line || menu === 'lines'} aria-expanded={menu === 'lines'} onclick={() => (menu = menu === 'lines' ? '' : 'lines')}><Route size={24} /><span>{line?.label ?? 'Lines'}</span></button>
    <button class:on={cave.tool === 'stone'} aria-pressed={cave.tool === 'stone'} onclick={() => arm('stone')}><Pentagon size={24} /><span>Breakdown</span></button>
    <button class="danger" class:on={cave.tool === DANGER} aria-pressed={cave.tool === DANGER} onclick={() => arm(DANGER)}><TriangleAlert size={24} /><span>Danger</span></button>
    <button class:on={!!symbol || menu === 'symbols'} aria-expanded={menu === 'symbols'} onclick={() => (menu = menu === 'symbols' ? '' : 'symbols')}>
      {#if symbol}{#key symbol.key}<canvas use:thumb={symbol} aria-hidden="true"></canvas>{/key}<span>{symbol.name}</span>{:else}<Shapes size={24} /><span>Symbols</span>{/if}
    </button>
    <button class:on={cave.tool === 'eraser'} aria-pressed={cave.tool === 'eraser'} onclick={() => arm('eraser')}><Eraser size={24} /><span>Eraser</span></button>
  </div>
  {#if menu === 'symbols'}
    <div class="menu shelf" transition:down><PadShelf symbols={shelf} onpick={arm} /></div>
  {:else if menu === 'lines'}
    <div class="menu lines" transition:down role="menu" aria-label="Lines">
      {#each lines.filter((t) => !FIXED.includes(t.key)) as t (t.key)}
        <button role="menuitemradio" aria-checked={cave.tool === t.key} class:on={cave.tool === t.key} onclick={() => arm(t.key)}>{t.label}</button>
      {/each}
    </div>
  {/if}

  <div class="props"><PadProps /></div>

  {#if padCave.media}
    {@const Media = MEDIA[padCave.media].panel}
    <button class="scrim dim" transition:shade aria-label="Close" onclick={() => (padCave.media = '')}></button>
    <section class="media" transition:shade aria-label={MEDIA[padCave.media].name}>
      <div class="bar"><b>{MEDIA[padCave.media].name}{at ? ` at ${at}` : ''}</b><button onclick={() => (padCave.media = '')} aria-label="Close {MEDIA[padCave.media].name}"><X size={24} /></button></div>
      <div class="body"><Media /></div>
    </section>
  {/if}

  {#if !padCave.draw}
  <div class="status"><PhoneTripStatus /></div>
  <div class="strip"><PhoneSurveyCard strip {icons} {walls} /></div>
  {/if}
</div>

<style>
  .back { position: fixed; inset: 0; z-index: 35; background: var(--panel-2); opacity: 0; transition: opacity var(--slide); }
  .back.open { opacity: 1; }
  /* over the lifted Map (40), under every sheet and window (60 and up) */
  .pad { --tool: 52px; --rail: 68px; --bar: 48px; --strip: calc(var(--bar) + 2px); position: fixed; inset: 0; z-index: 45; display: flex; flex-direction: column; pointer-events: none; color: var(--text); overflow: hidden; user-select: none; -webkit-user-select: none; }
  .pad > :not(.slot) { pointer-events: auto; }
  button { font: inherit; color: inherit; touch-action: manipulation; cursor: pointer; }
  header { flex: none; order: 0; box-sizing: border-box; height: calc(45px + env(safe-area-inset-top)); padding-top: env(safe-area-inset-top); display: flex; align-items: center; gap: 8px; padding-left: 6px; padding-right: 10px; background: var(--panel); border-bottom: 1px solid var(--line); transform: translateY(-100%); transition: transform var(--slide) cubic-bezier(0.65, 0, 0.35, 1); }
  .open header, .open .strip { transform: none; }
  .pad.draw { --strip: 0px; }
  .draw .slot { margin-bottom: 0; }
  .home { align-self: stretch; margin-left: -6px; padding: 0 12px; display: inline-flex; align-items: center; gap: 6px; border: 0; border-right: 1px solid var(--line); border-radius: 0; background: none; font-size: 17px; }
  .cave { min-width: 0; padding: 0 6px; font-size: 17px; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .names { display: flex; align-items: center; color: var(--muted); }
  .names input { width: 3.4em; height: 40px; padding: 0 2px; border: 0; background: none; font: inherit; font-size: 24px; text-align: center; color: var(--muted); }
  /* boxed, so they read as what they are: names to type */
  .names input { box-sizing: border-box; height: 36px; border: 1px solid var(--line); border-radius: 0; background: var(--panel-2); }
  .names .at { font-weight: 700; color: var(--text); }
  .names.past input { color: var(--warn); }
  .back-to { min-width: 0; overflow: hidden; height: 36px; padding: 0 10px; display: inline-flex; align-items: center; gap: 6px; border: 1px solid var(--warn); border-radius: 0; background: none; color: var(--warn); font-size: 18px; font-weight: 600; white-space: nowrap; }
  /* tabs of the canvas, not buttons: as tall as the header, the open one in the canvas's own colour with no line below it */
  .views { align-self: stretch; display: flex; margin-bottom: -1px; border-left: 1px solid var(--line); }
  .views button { padding: 0 9px; border: 0; border-right: 1px solid var(--line); border-bottom: 1px solid var(--line); border-radius: 0; background: none; font-size: 17px; font-weight: 600; color: var(--muted); }
  .views .on { color: var(--text); background: var(--panel-2); border-bottom-color: var(--panel-2); box-shadow: inset 0 3px 0 var(--accent); }
  .steps { flex: none; display: flex; margin-left: auto; }
  .steps button { width: 44px; height: 44px; padding: 0; border: 0; background: none; display: grid; place-items: center; }
  .steps button:disabled { opacity: 0.35; }
  header { --p-row: 40px; --p-gap: 6px; --p-pad: 8px; --p-radius: 0px; --p-font-small: 16px; }
  .trip { flex: none; width: 40px; height: 40px; padding: 0; display: grid; place-items: center; border: 1px solid var(--line); border-radius: 0; background: none; }
  .media { position: absolute; left: 50%; top: 50%; transform: translate(-50%, -50%); z-index: 2; width: min(560px, calc(100% - 24px)); height: min(720px, 80%); display: flex; flex-direction: column; background: var(--panel); border: 1px solid var(--line); box-sizing: border-box; user-select: text; -webkit-user-select: text; }
  .scrim.dim { z-index: 2; background: rgba(0, 0, 0, 0.35); }
  .media .bar { flex: none; display: flex; align-items: center; border-bottom: 1px solid var(--line); font-size: 18px; }
  .media .bar b { flex: 1; min-width: 0; padding: 0 8px; }
  .media .bar button { width: 48px; height: 44px; padding: 0; border: 0; border-left: 1px solid var(--line); border-radius: 0; background: none; color: var(--text); display: grid; place-items: center; }
  .media .body { flex: 1; min-height: 0; overflow: auto; }
  .status { --p-font-small: 16px; position: absolute; left: 0; right: 0; bottom: calc(var(--strip) + env(safe-area-inset-bottom)); z-index: 1; background: var(--panel); }
  .test { height: 34px; padding: 0 8px; border: 1px dashed var(--line); border-radius: 0; background: none; color: var(--muted); font-size: 13px; font-variant-numeric: tabular-nums; }
  header > :global(.link), header > :global(.user) { flex: none; margin-left: -8px; } /* where the ribbon has them, so they stand still in the slide */
  header :global(.user .win) { top: calc(env(safe-area-inset-top) + 45px); max-height: calc(100vh - env(safe-area-inset-top) - 57px); }
  .slot { flex: 1; min-height: 0; order: 1; position: relative; z-index: 0; }
  header { position: relative; z-index: 3; }
  .over, .tools, .menu, .scrim { z-index: 1; } /* over a laid-on view: `order` would put the slot on top */
  /* the properties window's room: clear of the header, the view's buttons, the tools and the strip */
  .pad > .props { position: absolute; left: 6px; right: calc(var(--rail) + 6px); top: calc(env(safe-area-inset-top) + 51px); bottom: calc(var(--strip) + env(safe-area-inset-bottom) + 6px); z-index: 1; pointer-events: none; opacity: 0; transition: opacity calc(var(--slide) / 2); }
  .open > .props { opacity: 1; }
  .pane { position: absolute; inset: 0; visibility: hidden; opacity: 0; transition: opacity 0.18s, visibility 0s 0.18s; }
  .pane.on { visibility: visible; opacity: 1; pointer-events: auto; transition: opacity 0.18s; }
  .strip { flex: none; order: 3; background: var(--panel); border-top: 1px solid var(--line); padding-bottom: env(safe-area-inset-bottom); transform: translateY(100%); transition: transform var(--slide) cubic-bezier(0.65, 0, 0.35, 1); }

  .over, .tools, .menu { opacity: 0; transition: opacity calc(var(--slide) / 2); }
  .open .over, .open .tools, .open .menu { opacity: 1; }
  .over { position: absolute; left: 6px; top: calc(env(safe-area-inset-top) + 50px); display: flex; gap: 6px; }
  .over button { height: 44px; min-width: 44px; padding: 0 12px; display: inline-flex; align-items: center; justify-content: center; gap: 6px; border: 1px solid var(--line); border-radius: 0; background: var(--panel); font-size: 18px; font-weight: 600; }
  .over { --p-row: 44px; --p-gap: 0px; --p-radius: 0px; font-size: 18px; }
  .over select { height: 44px; max-width: 220px; padding: 0 10px; border: 1px solid var(--line); border-radius: 0; background: var(--panel); color: var(--text); font: inherit; font-weight: 600; }
  .over :global(.at) { position: relative; }
  .over :global(.at .chip) { border-radius: 0; }
  .over :global(.scrim) { position: fixed; }
  .over .compass { padding: 0; }
  .compass text { font-size: 10.5px; font-weight: 700; text-anchor: middle; fill: currentColor; }
  .compass .n { fill: var(--danger); }
  .compass .s { stroke: var(--muted); stroke-width: 2; stroke-linecap: round; }
  .scrim { position: absolute; inset: 0; border: 0; background: none; }

  .tools { position: absolute; right: 0; top: calc(env(safe-area-inset-top) + 45px); width: var(--rail); display: flex; flex-direction: column; background: var(--panel); border-left: 1px solid var(--line); border-bottom: 1px solid var(--line); }
  .tools button { height: var(--tool); min-width: 0; padding: 0; border: 0; background: none; display: flex; flex-direction: column; align-items: center; justify-content: center; gap: 1px; font-size: 13px; line-height: 15px; overflow: hidden; }
  .tools button + button { border-top: 1px solid var(--line); }
  .tools span { max-width: 100%; font-size: 12.5px; letter-spacing: -0.02em; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .tools canvas { width: 28px; height: 28px; }
  .tools button:disabled { opacity: 0.35; }
  .danger { color: var(--danger); }
  .tools .go:enabled { background: var(--accent); color: var(--on-accent, #fff); }
  .tools .on, .menu .on { color: var(--accent); background: var(--accent-bg); box-shadow: inset 0 0 0 2px var(--accent); }
  .menu { position: absolute; right: var(--rail); top: calc(env(safe-area-inset-top) + 45px); display: flex; flex-direction: column; }
  .shelf { width: 340px; max-height: calc(100% - env(safe-area-inset-top) - env(safe-area-inset-bottom) - 45px - var(--strip)); }
  .shelf > :global(.shelf) { min-height: 0; }
  .lines { background: var(--panel); border: 1px solid var(--line); }
  .lines button { height: 46px; padding: 0 16px; border: 0; background: none; text-align: left; font-size: 18px; }
  .lines button + button { border-top: 1px solid var(--line); }

  /* no button text: the icons keep their size and the bars close up around them (44px, a finger) */
  .icons { --tool: 44px; --rail: 44px; --bar: 44px; }
  .icons .tools button { position: relative; }
  .icons .tools span { position: absolute; width: 1px; height: 1px; overflow: hidden; clip-path: inset(50%); }

  /* held upright the tools stay in the same dock (Nathan, 2026-12-31); only the strip takes a second row */
  @media (orientation: portrait) {
    .pad:not(.one) { --strip: calc(2 * var(--bar) + 3px); }
  }
  @media (max-width: 900px) { .test { display: none; } }
  @media (orientation: portrait) and (min-width: 800px) {
    .pad.icons { --strip: calc(var(--bar) + 2px); }
  }
</style>
