<script lang="ts">
  // The phone's Sketch tab: the app's own Map, Profile and Cross Section panels (the ones the desktop dock mounts),
  // behind the screen menu's Sketch rows, under ONE bar: [undo redo] (Photo, Clip and Note are in a picked station's slide-up) (Surface Data is in Settings > Cave).
  // The undo pair is the active view's own scope; the panels' own pairs are hidden (.canvas rule below) so the phone
  // shows just one. Each view is made the first time it is picked and then kept (hidden), so the 3D Map keeps its camera.
  // Under the bar: one 41px row with the drawing-type dropdown and Symbols button (PhoneToolStrip). Over the canvas:
  // favorite chips down the left edge (PhoneChips), the symbol picker as a bottom sheet, and the armed tool's options
  // as a slim strip over the canvas bottom, lifted above the live shot strip (LiveStrip: tape/compass/clino, dot, Take
  // shot; 6px + 40px at the very bottom, an overlay; Settings > Sketch can turn it off, and the options strip drops to the bottom). `.tools` (bar) and `.overlay` stay free for later.
  // The Map shows the standing station's wall guides from its clips (Settings > Sketch: "Wall guides from clips").
  import type { Component } from 'svelte';
  import PhoneToolStrip from './PhoneToolStrip.svelte';
  import PhoneDrawBar from './PhoneDrawBar.svelte';
  import PhoneCavePick from './PhoneCavePick.svelte';
  import PhoneSectionAt from './PhoneSectionAt.svelte';
  import PhoneChips from './PhoneChips.svelte';
  import PhoneSymbols from './PhoneSymbols.svelte';
  import PhoneOptions from './PhoneOptions.svelte';
  import PhoneObjectSettings from './PhoneObjectSettings.svelte';
  import LiveStrip from './LiveStrip.svelte';
  import PanelUndo from './PanelUndo.svelte';
  import MapPanel from '../panels/MapPanel.svelte';
  import ProfilePanel from '../panels/ProfilePanel.svelte';
  import SectionPanel from '../panels/SectionPanel.svelte';
  import { phonePrefs } from '../lib/phone-prefs.svelte';
  import type { Scope } from '../lib/engine';
  import { phone, showSettings, type SketchView } from '../lib/phone.svelte';
  import { untrack } from 'svelte';
  import { armTool, cave, option } from '../lib/cave.svelte';
  import { survey } from '../lib/survey.svelte';
  import { clipsAt, followPhone } from '../lib/clip-walls.svelte';
  import { PHONE_GUIDES, phoneGuideStation } from '../lib/phone-guides';

  // Cave mode (lib/cave-mode.svelte.ts) mounts the same sketch: `drawing` off on a view this phone does not draw (no
  // tools, no picking settings), `live` off hides the live strip (its Take shot is laser control, hidden in cave mode).
  // `caveBar`: cave mode's own drawing bar along the bottom (PhoneDrawBar: undo, Lines, Symbols, Eraser) and Done at the
  // top right, in place of the bar, the type strip, the chips, the options strip and the settings strip.
  let { drawing = true, live = true, caveBar = false }: { drawing?: boolean; live?: boolean; caveBar?: boolean } = $props();

  const VIEWS: { id: SketchView & Scope; title: string; label: string; panel: Component }[] = [
    { id: 'map', title: 'Map', label: 'on the map', panel: MapPanel },
    { id: 'profile', title: 'Profile', label: 'in the profile', panel: ProfilePanel },
    { id: 'section', title: 'Section', label: 'in this cross section', panel: SectionPanel },
  ];
  const current = $derived(VIEWS.find((v) => v.id === phone.sketch) ?? VIEWS[0]);

  let picker = $state(false);
  let made = $state<Record<string, boolean>>({});
  $effect(() => {
    if (!made[current.id]) made = { ...made, [current.id]: true };
  });

  // Wall guides from clips (spec 2026-12-12-clip-lidar, Decision 7): the standing station's (else the picked one's) plan
  // guides on the Map, snapped to, while Settings > Sketch has the switch on; they follow the survey as it moves on.
  const guideStation = $derived(phoneGuideStation(option(PHONE_GUIDES, true), survey.standingStation, cave.station, (s) => clipsAt(s).length > 0));
  $effect(() => {
    const st = guideStation;
    untrack(() => followPhone(st));
  });
  $effect(() => () => followPhone(''));
</script>

<div class="sketch">
  {#if !caveBar}
  <div class="bar">
    <!-- Photo, Clip and Note are in a picked station's slide-up (Nathan, 14 Dec: not twice); the Survey screen has its own -->
    <div class="tools"></div>
    {#key current.id}<div class="undo"><PanelUndo scope={current.id} label={current.label} /></div>{/key}
  </div>
  {#if drawing}<PhoneToolStrip onSymbols={() => (picker = true)} />{/if}
  {/if}
  <div class="canvas" style:--p-live-inset={caveBar && drawing ? '52px' : live && phonePrefs.liveStrip ? null : '0px'}>
    {#each VIEWS as v (v.id)}
      {#if made[v.id]}
        {@const P = v.panel}
        <div class="view" hidden={current.id !== v.id}><P /></div>
      {/if}
    {/each}
    <div class="overlay"></div>
    {#if drawing && !caveBar}
      <PhoneChips />
      <PhoneOptions />
      <PhoneObjectSettings />
    {/if}
    {#if caveBar}
      {#if drawing}<PhoneDrawBar scope={current.id} label={current.label} />{/if}
      <PhoneCavePick {drawing} />
      {#if current.id === 'section'}<PhoneSectionAt />{/if}
      {#if cave.tool}<button class="donebtn" onclick={() => armTool('')}>Done</button>{/if}
    {/if}
    {#if live && phonePrefs.liveStrip}<LiveStrip onDetail={() => showSettings('connection')} />{/if}
    {#if picker}<PhoneSymbols onClose={() => (picker = false)} />{/if}
  </div>
</div>

<style>
  .sketch { display: flex; flex-direction: column; height: 100%; }
  .bar { display: flex; align-items: center; gap: var(--p-gap); padding: 0 var(--p-gap); min-height: var(--p-hit); flex: none; background: var(--panel); border-bottom: 1px solid var(--line); }
  .tools { flex: 1; min-width: 0; display: flex; align-items: center; gap: var(--p-gap); }
  .undo :global(button) {
    min-width: var(--p-hit); min-height: var(--p-hit); padding: 0; border: 0; border-radius: var(--p-radius); background: none; color: var(--text);
    display: inline-flex; align-items: center; justify-content: center; cursor: pointer; touch-action: manipulation;
  }
  .undo { display: flex; flex: none; margin-left: auto; }
  .undo :global(svg) { width: 20px; height: 20px; }
  .undo :global(button:disabled) { opacity: 0.35; }
  .canvas { flex: 1; min-height: 0; position: relative; --p-live-inset: 52px; }
  .view { position: absolute; inset: 0; display: flex; flex-direction: column; overflow: hidden; }
  .view[hidden] { display: none; }
  .donebtn { position: absolute; top: var(--p-gap); right: var(--p-gap); z-index: 33; min-height: var(--p-row); min-width: 72px; padding: 0 14px; border: 1px solid var(--accent); border-radius: var(--p-radius); background: var(--accent); color: var(--on-accent, #fff); font: inherit; font-weight: 600; cursor: pointer; touch-action: manipulation; }
  .view > :global(*) { flex: 1; min-height: 0; }
  /* kept free for a thin live-shot strip later; takes no touches until it has something in it */
  .overlay { position: absolute; left: 0; right: 0; top: 0; pointer-events: none; }
  /* the panels' own undo/redo duplicate the pair in the bar */
  .view :global(button[aria-label^='Undo']), .view :global(button[aria-label^='Redo']) { display: none; }
</style>
