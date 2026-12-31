<script lang="ts">
  // The Layers panel (spec 2026-12-23-layers-design, mockup docs/prototypes/layer-manager-mockup.html section 1): a filter
  // box and the layer table. Groups roll up on / off / mixed, Ungrouped comes last, then the automatic Trips section, each
  // trip opening to the layers it has things on. With a viewframe active in the Sheet panel the table shows its VP
  // columns, overridden cells tinted. Click picks a row (Ctrl/Cmd adds); a switch or a look in a picked row changes every
  // picked row, a mixed set decided once (any on: all off). Right-click for the rest; double-click a layer with objects
  // picked moves them onto it. Its settings are in its tab (components/tabs/layers-tab.ts); every edit made here undoes in
  // `layers`, viewframe overrides included (moving things undoes in the panel they were picked in).
  import { untrack } from 'svelte';
  import { ChevronDown, ChevronRight, Eye, EyeOff, Folder, Layers as LayerIcon, Calendar, Lock, LockOpen, Printer, X } from '@lucide/svelte';
  import LayerPickers, { type PickerAt, type PickerKind } from '../components/LayerPickers.svelte';
  import { cave, changed } from '../lib/cave.svelte';
  import { engine, loadEngine, type LayerRow } from '../lib/engine';
  import { openContextMenu, type MenuEntry } from '../lib/context-menu.svelte';
  import { decideOnce, framePlane, toggleTargets, tree, vpApplies, type DisplayRow, type Tri } from '../lib/layers-view';
  import {
    activeFrame, edit, frameState, hideExceptCurrent, isolate, layersData, layersUi, listFiltered, movePickedTo, objectsToMove, pickedLayerIds, heldObjects,
    pickLayers, removeOverrides, selectOnLayers, setLayers, switchLayers, switchTripLayers, switchTrips, unisolate, viewRows, vpSet, vpTrips,
  } from '../lib/layers.svelte';

  let ready = $state(false);
  loadEngine().then(() => (ready = true));

  const data = $derived.by(() => {
    void ready;
    return layersData();
  });
  const frameInfo = $derived(ready ? activeFrame() : null);
  const frame = $derived(frameState(frameInfo?.def));
  /** The view the active viewframe shows: a layer of another view never shows there, so its VP cells are dimmed. */
  const frameView = $derived(frameInfo ? framePlane(frameInfo.def.shows) : null);
  /** False for a row whose layer is of another view than the active viewframe's (a trip's layer row by its layer). */
  const vpLive = (r: DisplayRow): boolean => {
    if (r.type !== 'layer' && r.type !== 'triplayer') return true;
    const id = r.type === 'triplayer' ? r.id.slice(r.id.indexOf('|') + 1) : r.id;
    return vpApplies(byId.get(id)?.plane, frameView);
  };
  const byId = $derived(new Map(data.rows.map((r) => [r.id, r])));
  const shownRows = $derived(listFiltered(data.rows, layersUi.list, frame));
  const display = $derived(tree(viewRows(shownRows), data.groups, layersUi.list === 'all' ? data.trips : [], layersUi.text, frame, new Set(layersUi.collapsed)));
  const anyIsolated = $derived(data.rows.some((r) => r.isolated));
  const groupIds = $derived(new Set(data.groups.map((g) => g.id)));

  // the picked rows are the app's pick (kind `layer`), so the ribbon's pick tab shows their settings
  const pickedRows = $derived(pickedLayerIds());
  /** The drawn things held for a move while rows are picked (a double-click or Move picked objects here moves them;
   *  Escape or Done lets go of them with the pick). */
  const toMove = $derived.by(() => {
    void cave.version;
    void ready;
    return pickedRows.length ? heldObjects().length : 0;
  });
  // rows that went (deleted, undone) are no longer picked
  $effect(() => {
    const live = new Set(data.rows.map((r) => r.id));
    untrack(() => {
      if (pickedRows.some((id) => !live.has(id))) pickLayers(pickedRows.filter((id) => live.has(id)));
    });
  });

  type Part = 'show' | 'lock' | 'plot' | 'vpshow';
  type Col = Part | 'color' | 'linetype' | 'weight' | 'opacity' | 'vpcolor' | 'vpweight' | 'vpopacity';
  const COLS: Record<Col, string> = { show: 'Show', vpshow: 'VP Show', lock: 'Lock', plot: 'Plot', color: 'Colour', linetype: 'Linetype', weight: 'Weight', opacity: 'Transparency', vpcolor: 'VP Colour', vpweight: 'VP Weight', vpopacity: 'VP Transparency' };
  const cols = $derived<Col[]>(frame ? ['show', 'vpshow', 'lock', 'plot', 'vpcolor', 'vpweight', 'vpopacity'] : ['show', 'lock', 'plot', 'color', 'linetype', 'weight', 'opacity']);

  /** The layers under a group row (its own and its child groups'), among the listed rows. */
  function members(r: DisplayRow): string[] {
    if (r.type === 'ungrouped') return shownRows.filter((l) => !l.groups.some((g) => groupIds.has(g))).map((l) => l.id);
    const kids = new Set([r.id, ...data.groups.filter((g) => g.parent === r.id).map((g) => g.id)]);
    return shownRows.filter((l) => l.groups.some((g) => kids.has(g))).map((l) => l.id);
  }
  /** The group each layer row sits under in the table (for Remove from group). */
  const parentOf = $derived.by(() => {
    const out = new Map<number, string>();
    const stack: string[] = [];
    display.forEach((r, i) => {
      if (r.type === 'group') stack[r.depth] = r.id;
      if (r.type === 'layer' && r.depth > 0) out.set(i, stack[r.depth - 1] ?? '');
    });
    return out;
  });

  const vpTripShown = (key: string): boolean => frameInfo?.def.trips?.[key] !== false;

  /** The layers a click on layer row `id` acts on: the whole pick when the row is in it. */
  const targetsOf = (id: string): string[] => toggleTargets(new Set(pickedRows), id).filter((t) => byId.has(t));

  function layerSwitch(ids: string[], part: Part) {
    if (!ids.length) return;
    if (part === 'vpshow') {
      const to = decideOnce(ids.map((t) => !frame?.vpHidden.has(t)));
      vpSet(ids, { show: to ? null : false });
      return;
    }
    const to = decideOnce(ids.map((t) => !!byId.get(t)?.[part]));
    switchLayers(ids, part, to);
  }

  function flip(r: DisplayRow, part: Part, e: MouseEvent) {
    e.stopPropagation();
    if (r.type === 'layer') return layerSwitch(targetsOf(r.id), part);
    if (r.type === 'group' || r.type === 'ungrouped') return layerSwitch(members(r), part);
    if (r.type === 'trips') {
      if (part === 'vpshow') return;
      const to = decideOnce(data.trips.map((t) => t[part]));
      return switchTrips(data.trips.map((t) => t.id), part, to);
    }
    if (part === 'vpshow') return vpTrips([r.id], vpTripShown(r.id));
    const on = r[part] !== true;
    if (r.type === 'trip') switchTrips([r.id], part, on);
    else switchTripLayers([r.id], part, on);
  }

  function rowClick(r: DisplayRow, e: MouseEvent | KeyboardEvent) {
    if (r.type !== 'layer') {
      const key = r.id;
      layersUi.collapsed = layersUi.collapsed.includes(key) ? layersUi.collapsed.filter((k) => k !== key) : [...layersUi.collapsed, key];
      return;
    }
    if (e.metaKey || e.ctrlKey) pickLayers(pickedRows.includes(r.id) ? pickedRows.filter((p) => p !== r.id) : [...pickedRows, r.id]);
    else pickLayers([r.id]);
  }

  function rowDouble(r: DisplayRow) {
    if (r.type !== 'layer') return;
    if (objectsToMove().ids.length) movePickedTo(r.id);
    else layersUi.rename = r.id;
  }

  // ---- the look cells and their pickers ----
  let picker = $state<(PickerAt & { ids: string[]; vp: boolean }) | null>(null);
  // an edit anywhere (an undo, another device) may change what the picker was opened on: it closes
  $effect(() => {
    void cave.version;
    untrack(() => (picker = null));
  });
  const PART: Record<string, PickerKind> = { color: 'color', linetype: 'linetype', weight: 'weight', opacity: 'opacity', vpcolor: 'color', vpweight: 'weight', vpopacity: 'opacity' };

  /** A look part of a layer as the engine writes it, and as the table shows it (the frame's override first in a VP column). */
  function lookValue(l: LayerRow, c: Col): { value: string; text: string; over: boolean } {
    const look = l.look;
    if (!look) return { value: '', text: '—', over: false };
    const o = frame?.vpOverrides[l.id];
    switch (c) {
      case 'color':
        return { value: look.color, text: look.color, over: false };
      case 'vpcolor':
        return { value: o?.color ?? look.color, text: o?.color ?? look.color, over: o?.color !== undefined };
      case 'linetype':
        return { value: look.linetype, text: look.linetype, over: false };
      case 'weight':
      case 'vpweight': {
        const w = c === 'vpweight' && o?.weight !== undefined ? o.weight : look.mm;
        return { value: String(w), text: w.toFixed(2), over: c === 'vpweight' && o?.weight !== undefined };
      }
      default: {
        const op = c === 'vpopacity' && o?.opacity !== undefined ? o.opacity : look.opacity;
        return { value: String(op), text: `${Math.round((1 - op) * 100)}%`, over: c === 'vpopacity' && o?.opacity !== undefined };
      }
    }
  }

  function openPicker(l: LayerRow, c: Col, e: MouseEvent) {
    e.stopPropagation();
    if (!l.look) return;
    const ids = targetsOf(l.id).filter((t) => byId.get(t)?.look);
    const r = (e.currentTarget as HTMLElement).getBoundingClientRect();
    const vp = c.startsWith('vp');
    const what = ids.length > 1 ? `${ids.length} layers` : l.name;
    picker = { kind: PART[c], x: r.left, y: r.bottom + 4, title: `${COLS[c]}: ${what}`, value: lookValue(l, c).value, byLayer: vp, ids, vp };
  }

  function picked(v: string | null) {
    const p = picker;
    picker = null;
    if (!p) return;
    if (p.vp) {
      const key = p.kind === 'color' ? 'color' : p.kind === 'weight' ? 'weight' : 'opacity';
      vpSet(p.ids, { [key]: v === null ? null : key === 'color' ? v : Number(v) });
    } else if (v !== null) setLayers(p.ids, p.kind, v);
  }

  // ---- renaming in place ----
  let renameText = $state('');
  $effect(() => {
    const id = layersUi.rename;
    untrack(() => {
      if (!id) return;
      renameText = byId.get(id)?.name ?? data.groups.find((g) => g.id === id)?.name ?? '';
    });
  });
  function focusSelect(el: HTMLInputElement) {
    el.focus();
    el.select();
  }
  function finishRename(keep: boolean) {
    const id = layersUi.rename;
    layersUi.rename = '';
    const name = renameText.trim();
    if (!keep || !id || !name) return;
    if (byId.has(id)) {
      if (name !== byId.get(id)?.name) setLayers([id], 'name', name);
    } else if (groupIds.has(id)) edit(() => engine.layerGroupRename(id, name));
  }

  // ---- the right-click menu ----
  function menu(r: DisplayRow, i: number, x: number, y: number) {
    if (r.type === 'group') {
      const g = data.groups.find((x) => x.id === r.id);
      openContextMenu(x, y, [
        { heading: r.name },
        { label: 'Isolate group', run: () => isolate(members(r)) },
        { label: 'Unisolate', run: unisolate, disabled: !anyIsolated },
        'separator',
        { label: 'Rename group…', run: () => (layersUi.rename = r.id), disabled: !g },
        { label: 'Delete group', run: () => edit(() => engine.layerGroupDelete(r.id)), danger: true, disabled: !g },
      ]);
      return;
    }
    if (r.type !== 'layer') return;
    if (!pickedRows.includes(r.id)) pickLayers([r.id]);
    const ids = pickedLayerIds().filter((t) => byId.has(t));
    const one = ids.length === 1 ? byId.get(ids[0]) : undefined;
    const what = one ? one.name : `${ids.length} layers`;
    const parent = parentOf.get(i) ?? '';
    const parentName = data.groups.find((g) => g.id === parent)?.name ?? '';
    const objects = objectsToMove().ids.length;
    const items: MenuEntry[] = [
      { heading: what },
      { label: `Isolate ${what}`, run: () => isolate(ids) },
      { label: 'Unisolate', run: unisolate, disabled: !anyIsolated },
      'separator',
      {
        label: 'Add to group',
        items: [
          ...data.groups.map((g): MenuEntry => {
            const parentG = g.parent ? data.groups.find((x) => x.id === g.parent)?.name : '';
            const inIt = ids.every((t) => byId.get(t)?.groups.includes(g.id));
            return { label: parentG ? `${parentG} › ${g.name}` : g.name, checked: inIt, run: () => edit(() => ids.map((t) => engine.layerFile(t, g.id, !inIt))) };
          }),
          'separator',
          { label: 'New group…', run: () => newGroupWith(ids) },
        ],
      },
      { label: parentName ? `Remove from ${parentName}` : 'Remove from group', run: () => edit(() => ids.map((t) => engine.layerFile(t, parent, false))), disabled: !parent },
      'separator',
      { label: `Move picked objects to ${what}`, run: () => movePickedTo(ids[0]), disabled: ids.length !== 1 || objects === 0 },
      { label: `Select objects on ${what}`, run: () => selectOnLayers(ids) },
    ];
    if (frameInfo) {
      items.push(
        'separator',
        { label: 'Hide in all viewframes except current', run: () => hideExceptCurrent(ids) },
        {
          label: 'Remove viewport overrides',
          items: [
            { label: 'In this viewframe', run: () => removeOverrides(ids, false) },
            { label: 'In all viewframes', run: () => removeOverrides(ids, true) },
          ],
        },
      );
    }
    items.push(
      'separator',
      { label: 'Rename…', run: () => (layersUi.rename = ids[0]), disabled: !one },
      { label: 'Delete', run: () => edit(() => ids.map((t) => engine.layerDelete(t))), danger: true, disabled: !ids.every((t) => byId.get(t)?.own) },
    );
    openContextMenu(x, y, items);
  }

  function newGroupWith(ids: string[]) {
    const taken = new Set(data.groups.map((g) => g.name.toLowerCase()));
    let name = 'New group';
    for (let n = 2; taken.has(name.toLowerCase()); n++) name = `New group ${n}`;
    let made = '';
    edit(() => {
      made = engine.layerGroupNew(name);
      return made.startsWith('error') ? made : ids.map((t) => engine.layerFile(t, made, true));
    });
    if (made && !made.startsWith('error')) layersUi.rename = made;
  }

  // ---- the keyboard: one row takes Tab (roving), arrows move, Space / Enter pick, Left / Right fold ----
  let focusAt = $state(0);
  let tbody = $state<HTMLElement>();
  function focusRow(n: number) {
    if (!display.length) return;
    focusAt = Math.max(0, Math.min(display.length - 1, n));
    tbody?.querySelector<HTMLElement>(`tr[data-i="${focusAt}"]`)?.focus();
  }
  const folds = (r: DisplayRow) => r.type !== 'layer' && r.type !== 'triplayer';
  function setFold(r: DisplayRow, open: boolean) {
    const shut = layersUi.collapsed.includes(r.id);
    if (open === !shut) return;
    layersUi.collapsed = open ? layersUi.collapsed.filter((k) => k !== r.id) : [...layersUi.collapsed, r.id];
  }
  function rowKey(r: DisplayRow, i: number, e: KeyboardEvent) {
    if ((e.target as HTMLElement).closest('input, button')) return;
    focusAt = i;
    const handled = () => (e.preventDefault(), e.stopPropagation());
    if (e.key === 'ArrowDown') return handled(), focusRow(i + 1);
    if (e.key === 'ArrowUp') return handled(), focusRow(i - 1);
    if (e.key === 'Home') return handled(), focusRow(0);
    if (e.key === 'End') return handled(), focusRow(display.length - 1);
    if (e.key === ' ' || e.key === 'Enter') return handled(), rowClick(r, e);
    if (e.key === 'ArrowRight' && folds(r)) return handled(), setFold(r, true);
    if (e.key === 'ArrowLeft') {
      handled();
      if (folds(r) && !layersUi.collapsed.includes(r.id)) return setFold(r, false);
      // a row inside a group: to the group's row
      for (let n = i - 1; n >= 0; n--) if (display[n].depth < r.depth) return focusRow(n);
      return;
    }
    if (e.key === 'ContextMenu' || (e.key === 'F10' && e.shiftKey)) {
      handled();
      const b = (e.currentTarget as HTMLElement).getBoundingClientRect();
      return menu(r, i, b.left + 24, b.bottom);
    }
    if ((e.key === 'Delete' || e.key === 'Backspace') && r.type === 'layer') {
      handled();
      if (!pickedRows.includes(r.id)) pickLayers([r.id]);
      const ids = pickedLayerIds().filter((t) => byId.get(t)?.own);
      if (ids.length) edit(() => ids.map((t) => engine.layerDelete(t)));
    }
  }

  function keydown(e: KeyboardEvent) {
    if ((e.target as HTMLElement).closest('input')) return;
    const mod = e.metaKey || e.ctrlKey;
    if (mod && e.key.toLowerCase() === 'z') {
      e.preventDefault();
      if (e.shiftKey ? engine.redo('layers') : engine.undo('layers')) changed();
    } else if (e.key === 'F2' && pickedRows.length === 1) layersUi.rename = pickedRows[0];
  }

  const hiddenCount = $derived(data.rows.filter((r) => !r.show).length);
  const tri = (v: Tri | undefined): 'on' | 'off' | 'mixed' => (v === 'mixed' ? 'mixed' : v ? 'on' : 'off');
  const hasSwitch = (r: DisplayRow, c: Col): boolean => (c === 'vpshow' ? r.type !== 'trips' : c === 'show' || c === 'lock' || c === 'plot');
  const vpOf = (r: DisplayRow): Tri | undefined => (r.type === 'trip' || r.type === 'triplayer' ? vpTripShown(r.id) : r.vpShow);
</script>

<!-- svelte-ignore a11y_no_noninteractive_tabindex, a11y_no_noninteractive_element_interactions -->
<div class="panel" tabindex="0" role="region" aria-label="Layers" onkeydown={keydown}>
  <div class="top strip">
    <input class="filter" type="search" placeholder="Filter layers" aria-label="Filter layers" bind:value={layersUi.text} />
    {#if layersUi.text}<button class="ib" title="Clear the filter" aria-label="Clear the filter" onclick={() => (layersUi.text = '')}><X size={14} /></button>{/if}
  </div>
  {#if frameInfo}<div class="ctx">Viewframe <b>{frameInfo.name}</b></div>{/if}
  <div class="tbl">
    <!-- svelte-ignore a11y_no_noninteractive_element_to_interactive_role (a tree of rows: arrows, Space / Enter, Left / Right) -->
    <table role="treegrid" aria-label="Layers" aria-multiselectable="true">
      <thead>
        <tr>
          <th class="n">Layer</th>
          {#each cols as c (c)}<th class:vp={c.startsWith('vp')}>{COLS[c]}</th>{/each}
        </tr>
      </thead>
      <tbody bind:this={tbody}>
        {#each display as r, i (r.key)}
          {@const l = r.type === 'layer' ? byId.get(r.id) : undefined}
          <tr
            data-i={i}
            tabindex={i === Math.min(focusAt, display.length - 1) ? 0 : -1}
            aria-selected={r.type === 'layer' ? pickedRows.includes(r.id) : undefined}
            aria-level={r.depth + 1}
            aria-expanded={folds(r) ? !layersUi.collapsed.includes(r.id) : undefined}
            onkeydown={(e) => rowKey(r, i, e)}
            onfocus={() => (focusAt = i)}
            class={r.type}
            class:sel={r.type === 'layer' && pickedRows.includes(r.id)}
            class:ovr={r.type === 'layer' && r.overridden}
            class:dim={r.type === 'layer' && anyIsolated && !l?.isolated}
            onclick={(e) => rowClick(r, e)}
            ondblclick={() => rowDouble(r)}
            oncontextmenu={(e) => (e.preventDefault(), menu(r, i, e.clientX, e.clientY))}
          >
            <td class="n">
              <span class="tw" style:padding-left="{r.depth * 14}px">
                {#if r.type === 'layer' || r.type === 'triplayer'}
                  <LayerIcon size={13} />
                {:else}
                  {#if layersUi.collapsed.includes(r.id)}<ChevronRight size={12} />{:else}<ChevronDown size={12} />{/if}
                  {#if r.type === 'trips' || r.type === 'trip'}<Calendar size={13} />{:else}<Folder size={13} />{/if}
                {/if}
                {#if layersUi.rename === r.id}
                  <input class="rename" use:focusSelect bind:value={renameText} onclick={(e) => e.stopPropagation()} ondblclick={(e) => e.stopPropagation()} onkeydown={(e) => { e.stopPropagation(); if (e.key === 'Enter') finishRename(true); else if (e.key === 'Escape') finishRename(false); }} onblur={() => finishRename(true)} aria-label="Name" />
                {:else}
                  <span class="name" class:muted={r.type === 'triplayer'} title={l?.note || r.name}>{r.name}</span>
                  {#if r.type === 'trip'}<span class="date">{data.trips.find((t) => t.id === r.id)?.date ?? ''}</span>{/if}
                {/if}
              </span>
            </td>
            {#each cols as c (c)}
              {#if hasSwitch(r, c)}
                {@const v = c === 'vpshow' ? vpOf(r) : r[c as 'show' | 'lock' | 'plot']}
                {@const s = tri(v)}
                {@const dead = c === 'vpshow' && !vpLive(r)}
                <td class:vpc={c === 'vpshow'} class:dead>
                  <button class="tg {s}" title={dead ? `${COLS[c]}: this layer is another view's, never shown in this viewframe` : COLS[c]} aria-label={`${COLS[c]}: ${r.name}`} aria-pressed={s === 'mixed' ? 'mixed' : s === 'on'} disabled={dead} onclick={(e) => flip(r, c as Part, e)}>
                    {#if c === 'show' || c === 'vpshow'}
                      {#if s === 'off'}<EyeOff size={14} />{:else}<Eye size={14} />{/if}
                    {:else if c === 'lock'}
                      {#if s === 'off'}<LockOpen size={14} />{:else}<Lock size={14} />{/if}
                    {:else}
                      <Printer size={14} />
                    {/if}
                  </button>
                </td>
              {:else if l && c !== 'show' && c !== 'lock' && c !== 'plot' && c !== 'vpshow'}
                {@const lv = lookValue(l, c)}
                {@const dead = c.startsWith('vp') && !vpLive(r)}
                <td class:vpc={c.startsWith('vp')} class:over={lv.over} class:dead>
                  {#if !l.look || dead}
                    <span class="lt">—</span>
                  {:else if c === 'color' || c === 'vpcolor'}
                    <button class="sw" style:background={lv.value} title={lv.text} aria-label={`${COLS[c]}: ${l.name}`} onclick={(e) => openPicker(l, c, e)}></button>
                  {:else}
                    <button class="lt" aria-label={`${COLS[c]}: ${l.name}`} onclick={(e) => openPicker(l, c, e)}>{lv.text}</button>
                  {/if}
                </td>
              {:else}
                <td></td>
              {/if}
            {/each}
          </tr>
        {/each}
      </tbody>
    </table>
  </div>
  <div class="foot">
    <span>{data.rows.length} layers · {hiddenCount} hidden{anyIsolated ? ' · isolated' : ''}</span>
    <span>{[pickedRows.length > 1 ? `${pickedRows.length} picked` : '', toMove ? `${toMove} to move` : ''].filter(Boolean).join(' · ')}</span>
  </div>
</div>

{#if picker}<LayerPickers at={picker} onpick={picked} onclose={() => (picker = null)} />{/if}

<style>
  .panel { display: flex; flex-direction: column; height: 100%; min-height: 0; outline: none; background: var(--panel); font-size: var(--small, 12px); }
  .top { display: flex; gap: 4px; align-items: center; padding: 5px 6px; border-bottom: 1px solid var(--line); flex: none; }
  .filter { flex: 1; min-width: 80px; height: 24px; box-sizing: border-box; padding: 0 6px; background: var(--field); color: var(--text); border: 1px solid var(--line); border-radius: var(--radius); font: inherit; }
  .ib { width: 24px; height: 24px; display: inline-flex; align-items: center; justify-content: center; border: 0; border-radius: var(--radius); background: none; color: var(--muted); cursor: pointer; }
  .ib:hover { background: var(--panel-2); }
  .ctx { padding: 3px 8px; font-size: var(--small, 11px); color: var(--muted); border-bottom: 1px solid var(--line); background: var(--panel-2); flex: none; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .ctx b { color: var(--text); font-weight: 600; }
  .tbl { flex: 1; min-height: 0; overflow: auto; }
  table { border-collapse: collapse; width: 100%; }
  thead th { position: sticky; top: 0; z-index: 1; background: var(--panel); color: var(--muted); font-weight: 500; font-size: var(--small, 10.5px); text-align: center; padding: 4px 3px; border-bottom: 1px solid var(--line); white-space: nowrap; }
  thead th.n { text-align: left; padding-left: 8px; }
  thead th.vp { color: var(--accent); }
  td { padding: 0 3px; height: 24px; text-align: center; border-bottom: 1px solid color-mix(in srgb, var(--line) 60%, transparent); white-space: nowrap; }
  td.n { text-align: left; padding-left: 6px; max-width: 220px; overflow: hidden; text-overflow: ellipsis; }
  tr { cursor: default; }
  tr:focus-visible { outline: 2px solid var(--accent); outline-offset: -2px; }
  tr:hover td { background: var(--panel-2); }
  tr.sel td { background: var(--accent-bg); }
  tr.ovr td.vpc, td.over { background: color-mix(in srgb, var(--accent) 16%, transparent); }
  tr.dim td { opacity: 0.45; }
  tr.group td.n, tr.ungrouped td.n, tr.trips td.n, tr.trip td.n { color: var(--muted); font-weight: 600; }
  .tw { display: inline-flex; align-items: center; gap: 4px; max-width: 100%; }
  td.dead { opacity: 0.35; }
  .name { overflow: hidden; text-overflow: ellipsis; }
  .name.muted { color: var(--muted); }
  .date { color: var(--dim); font-weight: 400; margin-left: 4px; }
  .rename { height: 20px; width: 150px; box-sizing: border-box; padding: 0 4px; background: var(--field); color: var(--text); border: 1px solid var(--accent); border-radius: var(--sq, 4px); font: inherit; }
  .tg { width: 22px; height: 20px; display: inline-flex; align-items: center; justify-content: center; padding: 0; border: 0; border-radius: var(--sq, 4px); background: none; color: var(--text); cursor: pointer; }
  .tg:hover { background: var(--hover); }
  .tg.off { color: var(--dim); }
  .tg.mixed { color: var(--warn); }
  .sw { width: 14px; height: 14px; padding: 0; border-radius: var(--sq, 3px); border: 1px solid rgba(0, 0, 0, 0.4); vertical-align: middle; cursor: pointer; }
  .lt { padding: 0 2px; border: 0; background: none; font: inherit; font-size: var(--small, 11px); color: var(--muted); cursor: pointer; }
  td.over .lt { color: var(--accent); font-weight: 600; }
  .foot { display: flex; justify-content: space-between; padding: 3px 8px; font-size: var(--small, 11px); color: var(--muted); border-top: 1px solid var(--line); flex: none; }
</style>
