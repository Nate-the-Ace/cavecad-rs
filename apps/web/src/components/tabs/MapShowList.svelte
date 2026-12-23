<script lang="ts">
  // The Map tab's Show list (desktop): one button that opens the lists of what the cave has (Survey, with the photo and
  // note marks; drawn Types; Symbols; Trips) with a tick box each and Show everything. The same switches as the phone's
  // Map menu (components/Viewport3D.svelte). To be replaced by the layer manager.
  import { ListChecks } from '@lucide/svelte';
  import { cave, filter, option, setOption, setShown, wireFilter } from '../../lib/cave.svelte';
  import { engine, type Scene, type TypeStyle } from '../../lib/engine';
  import { looks } from '../../lib/ink';
  import { mapCommands } from '../../lib/map-commands';
  import { isSymbolKind, symbolDef } from '../../lib/symbols';

  let { measure = false }: { measure?: boolean } = $props();

  /** The survey's own marks, listed apart from drawings (the survey block of the type palette, crates/cave-style). */
  const SURVEY_KEYS = new Set(['centerline', 'centerline-behind', 'splay', 'sweep', 'splay-feature', 'splay-ridge', 'splay-generic', 'passage-wall', 'lrud', 'station', 'label', 'closure', 'tie', 'closure-note']);

  let at = $state<{ x: number; y: number; h: number } | null>(null);
  // read when the list opens, so what was just drawn is listed
  let scene = $state.raw<Scene | null>(null);
  let palette = $state.raw<TypeStyle[]>([]);
  let swatch = $state.raw<ReturnType<typeof looks> | null>(null);

  const listed = $derived(palette.filter((p) => scene?.types.includes(p.key) && !isSymbolKind(p.key)));
  const survey = $derived(listed.filter((p) => SURVEY_KEYS.has(p.key)));
  const drawn = $derived(listed.filter((p) => !SURVEY_KEYS.has(p.key)));
  const symbols = $derived((scene?.types ?? []).filter(isSymbolKind).map((key) => ({ key, label: symbolDef(key)?.name ?? key })).sort((a, b) => a.label.localeCompare(b.label)));
  const anyHidden = $derived(filter.hiddenTypes.length + filter.hiddenTrips.length > 0);

  function toggle(e: MouseEvent) {
    if (at) {
      at = null;
      return;
    }
    scene = engine.scene(cave.adjusted, wireFilter());
    palette = engine.palette();
    swatch = looks();
    const r = (e.currentTarget as HTMLElement).getBoundingClientRect();
    at = { x: Math.max(4, Math.min(r.left, window.innerWidth - 244)), y: r.bottom + 2, h: Math.max(160, window.innerHeight - r.bottom - 16) };
  }
  function outside(e: PointerEvent) {
    if (at && !(e.target as Element).closest('.showpop, .showbtn')) at = null;
  }
  const refresh = () => mapCommands.refresh?.();
  const type = (key: string) => (e: Event) => (setShown('types', key, (e.currentTarget as HTMLInputElement).checked), refresh());
</script>

<svelte:window onpointerdown={outside} onresize={() => (at = null)} onkeydown={(e) => e.key === 'Escape' && at && (at = null)} />

<div class="tools" role="group" aria-label="Show list">
  <button class="tool showbtn" class:pressed={!!at || anyHidden} aria-haspopup="true" aria-expanded={!!at} tabindex={measure ? -1 : 0} title="What the Map shows, type by type and trip by trip" onclick={toggle}>
    <ListChecks size={22} strokeWidth={1.6} />
    <span>Show list</span>
  </button>
  {#if at && !measure}
    <div class="showpop" role="group" aria-label="Show or hide" style:left="{at.x}px" style:top="{at.y}px" style:max-height="{at.h}px">
      {#if survey.length > 0}
        <h4>Survey</h4>
        {#each survey as t (t.key)}
          <label><input type="checkbox" checked={!filter.hiddenTypes.includes(t.key)} onchange={type(t.key)} /> <span class="sw" style:background={swatch?.(t.key).color}></span>{t.label}</label>
          {#if t.key === 'station'}
            <label title="The camera marks beside stations that have photos (the photos stay; only the marks hide)"><input type="checkbox" checked={option('showPhotos', true)} onchange={(e) => setOption('showPhotos', e.currentTarget.checked)} /> Photos</label>
            <label title="The microphone marks beside stations that have voice notes (the notes stay; only the marks hide)"><input type="checkbox" checked={option('showNotes', true)} onchange={(e) => setOption('showNotes', e.currentTarget.checked)} /> Notes</label>
          {/if}
        {/each}
      {/if}
      {#if drawn.length > 0}
        <h4>Types</h4>
        {#each drawn as t (t.key)}
          <label><input type="checkbox" checked={!filter.hiddenTypes.includes(t.key)} onchange={type(t.key)} /> <span class="sw" style:background={swatch?.(t.key).color}></span>{t.label}</label>
        {/each}
      {/if}
      {#if symbols.length > 0}
        <h4>Symbols</h4>
        {#each symbols as t (t.key)}
          <label><input type="checkbox" checked={!filter.hiddenTypes.includes(t.key)} onchange={type(t.key)} /> <span class="sw" style:background={swatch?.(t.key).color}></span>{t.label}</label>
        {/each}
      {/if}
      {#if scene && scene.trips.length > 0}
        <h4>Trips</h4>
        {#each scene.trips as trip (trip.id)}
          <label><input type="checkbox" checked={!filter.hiddenTrips.includes(trip.id)} onchange={(e) => (setShown('trips', trip.id, e.currentTarget.checked), refresh())} /> {trip.name || 'Unnamed trip'}</label>
        {/each}
      {/if}
      {#if anyHidden}
        <button class="all" onclick={() => ((filter.hiddenTypes = []), (filter.hiddenTrips = []), refresh())}>Show everything</button>
      {/if}
    </div>
  {/if}
</div>

<style>
  .tools { display: flex; align-items: center; gap: 4px; height: 100%; }
  .tool { display: flex; flex-direction: column; align-items: center; gap: 4px; min-width: 58px; box-sizing: border-box; height: calc(var(--ribbon-body) - 1px); justify-content: center; overflow: hidden; padding: 4px 8px; background: none; border: 0; border-radius: var(--radius); cursor: pointer; font-size: 12px; color: var(--text); }
  .tool:hover { background: var(--panel-2); }
  .tool.pressed { background: var(--accent-bg); }
  .showpop { position: fixed; z-index: 101; width: 240px; box-sizing: border-box; display: flex; flex-direction: column; gap: 4px; padding: 6px 8px; background: var(--panel); border: 1px solid var(--line); border-radius: var(--radius); box-shadow: 0 6px 20px rgb(0 0 0 / 0.3); overflow-y: auto; overscroll-behavior: contain; font-size: 12px; color: var(--text); }
  .showpop > :global(*) { flex-shrink: 0; }
  h4 { margin: 6px 0 0; font-size: 11px; font-weight: 600; color: var(--muted); text-transform: uppercase; letter-spacing: 0.04em; }
  h4:first-child { margin-top: 0; }
  label { display: flex; align-items: center; gap: 4px; white-space: nowrap; }
  .sw { display: inline-block; width: 14px; height: 4px; border-radius: 2px; margin: 0 2px; flex-shrink: 0; }
  .all { align-self: flex-start; margin-top: 4px; }
</style>
