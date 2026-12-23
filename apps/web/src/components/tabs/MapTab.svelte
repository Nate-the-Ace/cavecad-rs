<script lang="ts">
  // The Map panel's contextual tab (spec 2026-12-23-panel-tabs): what shows, clips, surface and the view. Passage,
  // 3D colour and Look are plain button groups (components/tabs/map-tab.ts).
  import { Box, Crosshair, LocateFixed, Lock, LockOpen, Square } from '@lucide/svelte';
  import PanelUndo from '../PanelUndo.svelte';
  import SnapButton from '../SnapButton.svelte';
  import { mapCommands } from '../../lib/map-commands';
  import { cave, option, setOption, setShowSections } from '../../lib/cave.svelte';
  import { panelCommands } from '../../lib/panel-commands.svelte';
  import { entrancePick, surface } from '../../lib/surface.svelte';
  import { CUBE_SIZES } from '../../lib/viewport/view-cube';

  let { part }: { part: 'edit' | 'tools' | 'show' | 'sketches' | 'clips' | 'surface' | 'view' } = $props();
  const tick = (id: string) => (e: Event) => setOption(id, (e.currentTarget as HTMLInputElement).checked);
  const locked = $derived(option('mapLock', false));
  // the Map backs this with its own state, so it follows the cube's projection switch too
  const projection = $derived(panelCommands('map').projection?.() ?? 'perspective');
</script>

{#if part === 'edit'}
  <!-- the Map's own history (Ctrl/Cmd+Z in the Map does the same) -->
  <div class="col"><div class="row undo"><PanelUndo scope="map" label="on the map" /></div></div>
{:else if part === 'tools'}
  <div class="col">
    <div class="row"><button class="btn" disabled={entrancePick.locating} title="Use this device's GPS as the cave's entrance (making station A1 in a new cave), download the ground there, and move the entrance to the lowest ground nearby" onclick={() => mapCommands.locate?.()}><LocateFixed size={14} /> {entrancePick.locating ? 'Locating…' : 'Locate entrance'}</button></div>
    <div class="row snap"><SnapButton toggleOnly /></div>
  </div>
{:else if part === 'show'}
  <div class="grid">
    <!-- the Map redraws on its own when cave.adjusted changes (Viewport3D's reread effect) -->
    <label class="row" title="Show the survey with loop errors spread out (least-squares adjusted) instead of as measured"><input type="checkbox" bind:checked={cave.adjusted} /> Adjusted</label>
    <label class="row"><input type="checkbox" checked={option('showWalls', true)} onchange={tick('showWalls')} /> Walls</label>
    <label class="row"><input type="checkbox" checked={option('showPassage', true)} onchange={tick('showPassage')} /> Passage</label>
    <label class="row" title="Draw a paler section through stations with no measurements"><input type="checkbox" checked={option('fillGaps', true)} onchange={tick('fillGaps')} /> Fill gaps</label>
    <label class="row" title="Show the plain tube between measured wall points instead of the smooth passage shaped by the drawn cross sections"><input type="checkbox" checked={option('measuredTube', false)} onchange={tick('measuredTube')} /> Measured tube</label>
    <label class="row" title="Wall guides from clips on the Map"><input type="checkbox" checked={option('wallsPlan', true)} onchange={tick('wallsPlan')} /> Wall guides</label>
  </div>
{:else if part === 'sketches'}
  <div class="grid">
    <label class="row" title="Show what is drawn on the Map (walls, rocks, symbols, notes). Always shown while you draw."><input type="checkbox" checked={cave.showSections.planSketches} onchange={(e) => setShowSections('planSketches', e.currentTarget.checked)} /> Plan sketches</label>
    <label class="row" title="Show the Profile's sketches standing up along their runs in a 3D view. Seen straight from above they are edge-on, so they fade out there."><input type="checkbox" checked={cave.showSections.profileSketches} onchange={(e) => setShowSections('profileSketches', e.currentTarget.checked)} /> Profile sketches (3D)</label>
    <label class="row" title="Show the cross sections drawn at stations, next to their stations (drag one to place it)"><input type="checkbox" checked={cave.showSections.map} onchange={(e) => setShowSections('map', e.currentTarget.checked)} /> Sections</label>
    <label class="row" title="Draw the aligned scanned pages under the Map (only here: the Profile and the Cross Section have their own Scans switch)"><input type="checkbox" checked={option('showScans', true)} onchange={tick('showScans')} /> Scans</label>
  </div>
{:else if part === 'clips'}
  <div class="grid">
    <label class="row" title="The depth points of station clips: in 3D, and as dots in the Profile and Cross Section (screen only). Clips placed by the compass alone are paler."><input type="checkbox" checked={option('showClipPoints', true)} onchange={tick('showClipPoints')} /> Clip depth points</label>
  </div>
{:else if part === 'surface'}
  <div class="grid">
    <label class="row" title="The aerial photo under the cave, at half strength"><input type="checkbox" checked={option('surfacePhoto', true)} onchange={tick('surfacePhoto')} /> Photo</label>
    <label class="row" title="Contour lines of the ground; the thicker ones are labelled with their height"><input type="checkbox" checked={option('surfaceContours', true)} onchange={tick('surfaceContours')} /> Contours</label>
    <label class="row" title="The ground as a see-through surface, best seen from the side"><input type="checkbox" checked={option('surfaceTerrain', false)} onchange={tick('surfaceTerrain')} /> Terrain</label>
    <button class="btn" class:on={entrancePick.on} disabled={!surface.tiff || surface.busy} title="Pick entrance on surface: drag a circle on the Map round the entrance (needs the ground elevation)" onclick={() => (entrancePick.on = !entrancePick.on)}><Crosshair size={14} /> Pick entrance</button>
  </div>
{:else}
  <div class="col">
    <div class="row">
      <button class="btn" class:on={locked} aria-pressed={locked} title="Lock the view so it cannot be turned by accident while you sketch" onclick={() => setOption('mapLock', !locked)}>{#if locked}<Lock size={14} />{:else}<LockOpen size={14} />{/if} Lock view</button>
      <button class="btn" title={projection === 'perspective' ? 'Switch to an orthographic view (no perspective)' : 'Switch to a perspective view'} onclick={() => panelCommands('map').setProjection?.(projection === 'perspective' ? 'orthographic' : 'perspective')}>{#if projection === 'perspective'}<Box size={14} /> Orthographic{:else}<Square size={14} /> Perspective{/if}</button>
    </div>
    <div class="row">
      <select aria-label="Cube size" title="The size of the view cube" value={String(option('cubeSize', 'medium'))} onchange={(e) => setOption('cubeSize', e.currentTarget.value)}>
        {#each [...CUBE_SIZES, { key: 'hidden', label: 'Hidden' }] as c (c.key)}<option value={c.key}>Cube: {c.label}</option>{/each}
      </select>
    </div>
  </div>
{/if}

<style>
  .col { display: flex; flex-direction: column; gap: 4px; justify-content: center; height: 100%; font-size: 12px; overflow: hidden; }
  .grid { display: grid; grid-template-rows: 22px 22px; grid-auto-flow: column; column-gap: 12px; row-gap: 4px; align-content: center; height: 100%; font-size: 12px; }
  .row { display: flex; align-items: center; gap: 6px; height: 22px; color: var(--text); white-space: nowrap; }
  label.row { gap: 4px; }
  select { flex: 1; min-width: 0; height: 22px; box-sizing: border-box; padding: 0 6px; background: var(--panel-2); color: var(--text); border: 1px solid var(--line); border-radius: var(--radius); font: inherit; }
  .btn { display: inline-flex; align-items: center; gap: 5px; height: 22px; padding: 0 8px; background: none; border: 1px solid var(--line); border-radius: var(--radius); color: var(--text); font: inherit; cursor: pointer; white-space: nowrap; }
  .btn:hover:not(:disabled) { background: var(--panel-2); }
  .btn.on { background: var(--accent-bg); }
  .btn:disabled { opacity: 0.4; cursor: default; }
  .undo :global(button) { height: 22px; }
  .snap :global(button) { height: 22px; font: inherit; }
</style>
