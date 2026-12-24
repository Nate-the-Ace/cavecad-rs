<script lang="ts">
  // The Layers panel's contextual tab (spec 2026-12-23-layers-design, "Web"; mockup section 1d): Edit (Undo, Redo),
  // New, States, Isolate, Show, Viewframe (only with a viewframe active) and Filter; and the Home tab's Layers group
  // (`part` home: Layers, Layer of picked, Isolate, Unisolate, Hide). Every edit is one step in `layers`.
  import { Bookmark, BookmarkPlus, Download, Eye, EyeOff, Focus, FolderPlus, Layers, LockOpen, Pencil, Plus, RefreshCw, ScanEye, Trash2, Upload } from '@lucide/svelte';
  import PanelUndo from '../PanelUndo.svelte';
  import { cave, selectedIds } from '../../lib/cave.svelte';
  import { engine } from '../../lib/engine';
  import { showPanel } from '../../lib/workspace.svelte';
  import {
    activeFrame, edit, exportState, freeName, hideExceptCurrent, importState, isolate, layersData, layersUi, movePickedTo, newFromPicked, pickedLayers,
    removeOverrides, saveState, showAll, switchLayers, unisolate, unlockAll, vpSet, type ListFilter,
  } from '../../lib/layers.svelte';
  import { vf } from '../../lib/viewframe.svelte';

  let { part }: { part: 'edit' | 'new' | 'states' | 'isolate' | 'show' | 'viewframe' | 'filter' | 'home' } = $props();

  const data = $derived(layersData());
  const frameInfo = $derived.by(() => {
    void cave.version;
    void vf.sheet;
    void vf.frame;
    return activeFrame();
  });
  const anyIsolated = $derived(data.rows.some((r) => r.isolated));
  const lines = $derived.by(() => {
    void cave.version;
    void cave.selected;
    void cave.also;
    return selectedIds();
  });
  /** The layers the picked things are on (the Home group's Layer of picked shows the one they share). */
  const onLayers = $derived.by(() => {
    void cave.version;
    void cave.selected;
    void cave.also;
    void cave.picks;
    return pickedLayers();
  });
  /** Layers a drawn thing may move to: your own and those of drawn kinds (not Control, not Scans & media). */
  const movable = $derived.by(() => {
    const fixed = new Set(data.groups.filter((g) => g.default && (g.name === 'Control' || g.name === 'Scans & media')).map((g) => g.id));
    return data.rows.filter((r) => r.own || !r.groups.some((g) => fixed.has(g)));
  });
  /** The rows picked in the panel, or else the layers of the picked things: what Isolate and the Viewframe group act on. */
  const actOn = $derived(layersUi.picked.length ? layersUi.picked : onLayers);

  // ---- states ----
  let typing = $state<'' | 'save' | 'rename'>('');
  let typed = $state('');
  const chosen = $derived(data.states.find((s) => s.id === layersUi.state));
  function startTyping(what: 'save' | 'rename') {
    typing = what;
    typed = what === 'rename' ? (chosen?.name ?? '') : freeName('State', data.states.map((s) => s.name));
  }
  function finishTyping(keep: boolean) {
    const what = typing;
    typing = '';
    const name = typed.trim();
    if (!keep || !name) return;
    if (what === 'save') saveState(name);
    else if (chosen) edit(() => engine.layerStateRename(chosen.id, name));
  }
  function apply(id: string) {
    layersUi.state = id;
    if (id) edit(() => engine.layerStateApply(id));
  }
  function focusSelect(el: HTMLInputElement) {
    el.focus();
    el.select();
  }

  function newLayer() {
    const id = newFromPicked(freeName('Layer', data.rows.map((r) => r.name)));
    if (!id) return;
    showPanel('layers');
    layersUi.rename = id;
  }
  function newGroup() {
    const taken = data.groups.map((g) => g.name);
    let made = '';
    edit(() => (made = engine.layerGroupNew(freeName('New group', taken))));
    if (made && !made.startsWith('error')) {
      showPanel('layers');
      layersUi.rename = made;
    }
  }

  /** Home > Hide: the picked things' layers hidden (in an active viewframe, there only). */
  function hidePicked() {
    const ids = onLayers;
    if (!ids.length) return;
    if (frameInfo) vpSet(ids, { show: false });
    else switchLayers(ids, 'show', false);
  }

  const FILTERS: [ListFilter, string][][] = [
    [['all', 'All'], ['overrides', 'Overrides'], ['hidden', 'Hidden']],
    [['locked', 'Locked'], ['noplot', 'Not plotted']],
  ];
  const frameHasOverrides = $derived(!!frameInfo && Object.keys(frameInfo.def.layers ?? {}).length > 0);
</script>

{#if part === 'edit'}
  <div class="col"><div class="row undo"><PanelUndo scope="layers" label="in Layers" /></div></div>
{:else if part === 'new'}
  <div class="col">
    <div class="row"><button class="btn" disabled={!lines.length} onclick={newLayer} title="A layer of your own holding the picked drawn things"><Plus size={14} /> New layer from picked</button></div>
    <div class="row"><button class="btn" onclick={newGroup}><FolderPlus size={14} /> New group</button></div>
  </div>
{:else if part === 'states'}
  <div class="col">
    <div class="row">
      {#if typing}
        <input class="name" use:focusSelect bind:value={typed} aria-label="State name" onkeydown={(e) => { e.stopPropagation(); if (e.key === 'Enter') finishTyping(true); else if (e.key === 'Escape') finishTyping(false); }} onblur={() => finishTyping(true)} />
      {:else}
        <select value={layersUi.state} aria-label="Layer state" disabled={!data.states.length} onchange={(e) => apply(e.currentTarget.value)}>
          <option value="">{data.states.length ? 'Apply a state…' : 'No states'}</option>
          {#each data.states as s (s.id)}<option value={s.id}>{s.name}</option>{/each}
        </select>
      {/if}
    </div>
    <div class="row">
      <button class="ib" title="Save the layers as a new state" aria-label="Save as a new state" onclick={() => startTyping('save')}><BookmarkPlus size={14} /></button>
      <button class="ib" title="Update the chosen state to the layers now" aria-label="Update the chosen state" disabled={!chosen} onclick={() => chosen && saveState(chosen.name, chosen.id)}><RefreshCw size={14} /></button>
      <button class="ib" title="Rename the chosen state" aria-label="Rename the chosen state" disabled={!chosen} onclick={() => startTyping('rename')}><Pencil size={14} /></button>
      <button class="ib" title="Apply the chosen state again" aria-label="Apply the chosen state" disabled={!chosen} onclick={() => chosen && apply(chosen.id)}><Bookmark size={14} /></button>
      <button class="ib" title="Delete the chosen state" aria-label="Delete the chosen state" disabled={!chosen} onclick={() => chosen && edit(() => engine.layerStateDelete(chosen.id)) && (layersUi.state = '')}><Trash2 size={14} /></button>
      <button class="ib" title="Export the chosen state as a file" aria-label="Export the chosen state" disabled={!chosen} onclick={() => chosen && void exportState(chosen.id, chosen.name)}><Download size={14} /></button>
      <button class="ib" title="Import a state from a file" aria-label="Import a state" onclick={importState}><Upload size={14} /></button>
    </div>
  </div>
{:else if part === 'isolate'}
  <div class="col">
    <div class="row"><button class="btn" disabled={!actOn.length} onclick={() => isolate(actOn)} title="Show only the picked layers (or the layers of the picked objects)"><Focus size={14} /> Isolate</button></div>
    <div class="row"><button class="btn" disabled={!anyIsolated} onclick={unisolate} title="Every layer back as it was before Isolate"><ScanEye size={14} /> Unisolate</button></div>
  </div>
{:else if part === 'show'}
  <div class="col">
    <div class="row">
      <button class="btn" disabled={!data.rows.some((r) => !r.show)} onclick={() => showAll(true, data)}><Eye size={14} /> Show all</button>
      <button class="btn" disabled={!data.rows.some((r) => r.show)} onclick={() => showAll(false, data)}><EyeOff size={14} /> Hide all</button>
    </div>
    <div class="row"><button class="btn" disabled={!data.rows.some((r) => r.lock) && !data.trips.some((t) => t.lock)} onclick={() => unlockAll(data)}><LockOpen size={14} /> Unlock all</button></div>
  </div>
{:else if part === 'viewframe'}
  <div class="col">
    <div class="row"><button class="btn" disabled={!actOn.length} onclick={() => hideExceptCurrent(actOn)} title="VP Show off for the picked layers in every other viewframe of this sheet"><EyeOff size={14} /> Hide in all except current</button></div>
    <div class="row">
      <span class="lbl">Remove overrides</span>
      <button class="btn" disabled={!frameHasOverrides} onclick={() => removeOverrides(layersUi.picked, false)} title="Of the picked layers (none picked: every layer) in this viewframe">Here</button>
      <button class="btn" onclick={() => removeOverrides(layersUi.picked, true)} title="Of the picked layers (none picked: every layer) in every viewframe of this sheet">Everywhere</button>
    </div>
  </div>
{:else if part === 'filter'}
  <div class="col">
    {#each FILTERS as line, n (n)}
      <div class="row">
        {#each line as [id, label] (id)}
          <button class="btn" class:on={layersUi.list === id} aria-pressed={layersUi.list === id} disabled={id === 'overrides' && !frameInfo} onclick={() => (layersUi.list = id)}>{label}</button>
        {/each}
      </div>
    {/each}
  </div>
{:else}
  <div class="home">
    <button class="tool" title="The Layers panel: show, lock, plot and the look of every layer" onclick={() => showPanel('layers')}><Layers size={22} strokeWidth={1.6} /><span>Layers</span></button>
    <div class="col">
      <div class="row">
        <select aria-label="Layer of picked" title="Layer of the picked objects: choose another to move them onto it" disabled={!lines.length} value={onLayers.length === 1 ? onLayers[0] : ''} onchange={(e) => e.currentTarget.value && movePickedTo(e.currentTarget.value)}>
          <option value="">{!lines.length ? 'Layer of picked' : onLayers.length > 1 ? 'Various layers' : 'Layer…'}</option>
          {#each movable as r (r.id)}<option value={r.id}>{r.name}</option>{/each}
        </select>
      </div>
      <div class="row">
        <button class="btn" disabled={!onLayers.length} onclick={() => isolate(onLayers)} title="Show only the picked objects' layers"><Focus size={14} /> Isolate</button>
        <button class="btn" disabled={!anyIsolated} onclick={unisolate} title="Every layer back as it was before Isolate"><ScanEye size={14} /> Unisolate</button>
        <button class="btn" disabled={!onLayers.length} onclick={hidePicked} title={frameInfo ? 'Hide the picked objects’ layers in the active viewframe' : 'Hide the picked objects’ layers'}><EyeOff size={14} /> Hide</button>
      </div>
    </div>
  </div>
{/if}

<style>
  .col { display: flex; flex-direction: column; gap: 4px; justify-content: center; height: 100%; font-size: 12px; overflow: hidden; }
  .row { display: flex; align-items: center; gap: 4px; height: 22px; color: var(--text); white-space: nowrap; }
  .home { display: flex; align-items: center; gap: 6px; height: 100%; }
  .lbl { color: var(--muted); font-size: 11px; }
  select, .name { height: 22px; width: 170px; box-sizing: border-box; padding: 0 6px; background: var(--panel-2); color: var(--text); border: 1px solid var(--line); border-radius: var(--radius); font: inherit; }
  .name { background: var(--field); border-color: var(--accent); }
  select:disabled { opacity: 0.4; }
  .btn { display: inline-flex; align-items: center; gap: 5px; height: 22px; padding: 0 8px; background: none; border: 1px solid var(--line); border-radius: var(--radius); color: var(--text); font: inherit; cursor: pointer; }
  .btn:hover:not(:disabled), .ib:hover:not(:disabled) { background: var(--panel-2); }
  .btn:disabled, .ib:disabled { opacity: 0.4; cursor: default; }
  .btn.on { background: var(--accent-bg); border-color: var(--accent); }
  .ib { width: 26px; height: 22px; display: inline-flex; align-items: center; justify-content: center; padding: 0; background: none; border: 1px solid var(--line); border-radius: var(--radius); color: var(--text); cursor: pointer; }
  .tool { display: flex; flex-direction: column; align-items: center; justify-content: center; gap: 4px; min-width: 58px; height: calc(var(--ribbon-body) - 1px); box-sizing: border-box; padding: 4px 8px; background: none; border: 0; border-radius: var(--radius); color: var(--text); font: inherit; font-size: 12px; cursor: pointer; }
  .tool:hover { background: var(--panel-2); }
</style>
