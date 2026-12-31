<script lang="ts">
  // Settings > Sketch (phone): first the tick boxes people change most, two to a row (the live shot strip, the wall
  // guides from the standing station's clips, and the drawing preferences' own switches from lib/commands.ts, so ids
  // and defaults stay in step); then which symbol standard the picker shows; then two folds: Grid and snap, and Drawing
  // feel (the preference sliders and the wall guides' cut height and slice, the options the desktop's Walls from clips
  // tab sets); clearing the favorite symbols last (a second tap confirms).
  import { ChevronRight } from '@lucide/svelte';
  import { cave, option, setOption } from '../lib/cave.svelte';
  import { drawingDefaults } from '../lib/commands';
  import { clearFavorites, symbolFavorites } from '../lib/symbol-favorites.svelte';
  import { phonePrefs, setLiveStrip, setSymbolStandard } from '../lib/phone-prefs.svelte';
  import GridSettings from './GridSettings.svelte';
  import SnapSettings from './SnapSettings.svelte';
  import LengthField from './LengthField.svelte';
  import { WALL_DEFAULTS } from '../lib/clip-walls';
  import { PHONE_GUIDES } from '../lib/phone-guides';
  import './settings.css';

  const defs = drawingDefaults();
  const toggles = defs.filter((d) => d.kind === 'toggle');
  let confirming = $state(false);
  let confirmTimer: ReturnType<typeof setTimeout> | undefined;
  function clear() {
    clearTimeout(confirmTimer);
    if (!confirming) {
      confirming = true;
      confirmTimer = setTimeout(() => (confirming = false), 4000);
      return;
    }
    confirming = false;
    clearFavorites();
  }
  $effect(() => () => clearTimeout(confirmTimer));
</script>

<div class="set">
  <div class="ticks">
    <label class="chk"><input type="checkbox" checked={phonePrefs.liveStrip} onchange={(e) => setLiveStrip(e.currentTarget.checked)} /> Live shot strip</label>
    <label class="chk"><input type="checkbox" checked={option('inCaveWalls', false)} onchange={(e) => setOption('inCaveWalls', e.currentTarget.checked)} /> L R U D in the cave</label>
    <label class="chk"><input type="checkbox" checked={option(PHONE_GUIDES, true)} onchange={(e) => setOption(PHONE_GUIDES, e.currentTarget.checked)} /> Wall guides from clips</label>
    {#each toggles as d (d.id)}
      <label class="chk"><input type="checkbox" checked={option(d.id, d.default)} onchange={(e) => setOption(d.id, e.currentTarget.checked)} /> {d.label}</label>
    {/each}
  </div>
  <div class="row">
    <span class="lab">Symbols</span>
    <div class="seg" role="group" aria-label="Symbol standard">
      <button class:on={phonePrefs.standard === 'nss'} aria-pressed={phonePrefs.standard === 'nss'} onclick={() => setSymbolStandard('nss')}>NSS</button>
      <button class:on={phonePrefs.standard === 'uis'} aria-pressed={phonePrefs.standard === 'uis'} onclick={() => setSymbolStandard('uis')}>UIS</button>
    </div>
  </div>
  <details>
    <summary>Grid and snap <ChevronRight size={18} class="chev" /></summary>
    <div class="fold">
      <GridSettings />
      <h4 class="sub">Snap</h4>
      <SnapSettings />
    </div>
  </details>
  <details>
    <summary>Drawing feel <ChevronRight size={18} class="chev" /></summary>
    <div class="fold">
      {#each defs as d (d.id)}
        {#if d.kind === 'range'}
          {@const v = option(d.id, d.default)}
          <label class="row range">
            <span class="lab">{d.label}</span>
            <input type="range" min={d.min} max={d.max} step={d.step} value={v} oninput={(e) => setOption(d.id, Number(e.currentTarget.value))} aria-label={d.label} aria-valuetext={d.show(v, cave.units)} />
            <span class="val">{d.show(v, cave.units)}</span>
          </label>
        {/if}
      {/each}
      {#if option(PHONE_GUIDES, true)}
        <div class="row">
          <label class="lab" for="phone-walls-height">Wall guide height</label>
          <LengthField id="phone-walls-height" bind:value={() => option('wallsHeight', WALL_DEFAULTS.height), (v) => v !== null && setOption('wallsHeight', v)} />
        </div>
        <div class="row">
          <label class="lab" for="phone-walls-slice">Slice</label>
          <LengthField id="phone-walls-slice" min={0.01} bind:value={() => option('wallsSlice', WALL_DEFAULTS.thickness), (v) => v !== null && setOption('wallsSlice', v)} />
        </div>
      {/if}
    </div>
  </details>
  <button class="clear" class:warn={confirming} onclick={clear} disabled={!confirming && symbolFavorites.keys.length === 0}>
    {confirming ? 'Tap again to clear' : `Clear favorites (${symbolFavorites.keys.length})`}
  </button>
</div>

<style>
  .set summary { justify-content: space-between; min-height: var(--p-hit); }
  details[open] > summary :global(.chev) { transform: rotate(90deg); }
  .ticks { display: grid; grid-template-columns: 1fr 1fr; gap: 0 var(--p-gap); flex: none; }
  .ticks .chk { min-height: var(--p-hit, 44px); min-width: 0; line-height: 1.2; }
  .fold { display: flex; flex-direction: column; gap: var(--p-gap); padding: 0 8px 8px; }
  .sub { margin: 8px 0 0; font-size: var(--p-font-small); text-transform: uppercase; letter-spacing: 0.06em; color: var(--muted); }
  .range input[type='range'] { flex: 1 1 auto; min-height: var(--p-row); margin: 0; accent-color: var(--accent); }
  .range .val { flex: 0 0 76px; text-align: right; font-size: var(--p-font-small); color: var(--muted); }
  .set .clear { flex: none; min-height: var(--p-hit); }
  .set .clear.warn { background: #e5484d; border-color: #e5484d; color: #fff; font-weight: 600; }
</style>
