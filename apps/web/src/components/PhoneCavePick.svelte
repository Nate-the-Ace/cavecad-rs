<script lang="ts">
  // What cave mode shows for a pick (spec decisions 22 and 23, "Roles underground"), over the bottom of the map:
  // - a drawn line, symbol or text picked by a tap (no tool armed): its name and Delete (deleteSelection, one undo step
  //   in that view; the drawing bar's Undo brings it back). A Danger shows its hazard and note; tapping them edits.
  // - a station picked by a tap: Photo / Clip / Note for that station (the one way to add media in cave mode).
  // - a Danger just placed: what it is (Loose rock, Unstable floor, Bad air, Drop, Flooding, Other) and a note.
  // - Dangers that came from other phones: a red alert each, until dismissed.
  import { untrack } from 'svelte';
  import { TriangleAlert, Trash2, X } from '@lucide/svelte';
  import CameraButton from './CameraButton.svelte';
  import NoteButton from './NoteButton.svelte';
  import { cave, setPick } from '../lib/cave.svelte';
  import { engine } from '../lib/engine';
  import { deleteSelection } from '../lib/view-clip.svelte';
  import { DANGER } from '../lib/cave-mode';
  import { danger, HAZARDS, placedHere, saveDanger, checkDangers, dismissAlert } from '../lib/danger.svelte';

  let { drawing }: { drawing: boolean } = $props();

  const names = new Map<string, string>();
  try {
    for (const g of engine.drawToolGroups()) for (const t of g.tools) names.set(t.key, t.label);
    for (const s of engine.symbols()) names.set(s.key, s.name);
  } catch {
    /* names fall back to the kind */
  }

  // a Danger placed here asks what it is; Dangers from other phones raise alerts
  let lastAdded = '';
  $effect(() => {
    void cave.version;
    untrack(() => {
      if (cave.tool === DANGER) {
        const id = engine.lastAddedId();
        if (id && id !== lastAdded && engine.lineInfo(id)?.kind === DANGER) {
          lastAdded = id;
          placedHere(id);
        }
      }
      checkDangers();
    });
  });

  const picked = $derived.by(() => {
    void cave.version;
    if (cave.tool || !cave.selected) return null;
    const info = engine.lineInfo(cave.selected);
    return info ? { id: cave.selected, kind: info.kind, text: info.text, note: info.note } : null;
  });
  const station = $derived.by(() => {
    void cave.version;
    const p = cave.picks[0];
    if (cave.tool || !p || p.kind !== 'station') return null;
    const d = engine.stationDetail(p.id, cave.adjusted);
    return d ? { id: p.id, label: d.label } : null;
  });

  // the Danger sheet: for one just placed, or a picked one being edited
  let editing = $state('');
  const sheetId = $derived(danger.asking || editing);
  let hazard = $state('');
  let note = $state('');
  $effect(() => {
    const id = sheetId;
    untrack(() => {
      const i = id ? engine.lineInfo(id) : null;
      hazard = i?.text ?? '';
      note = i?.note ?? '';
    });
  });
  function save() {
    if (sheetId) saveDanger(sheetId, hazard, note.trim());
    danger.asking = '';
    editing = '';
  }
  function removeDanger() {
    const id = sheetId;
    danger.asking = '';
    editing = '';
    cave.selected = id;
    deleteSelection();
  }
</script>

{#if danger.alerts.length}
  <div class="alerts" role="alert">
    {#each danger.alerts as a (a.id)}
      <div class="alert"><TriangleAlert size={18} /><span><b>Danger{a.near ? ` near ${a.near}` : ''}{a.hazard ? `: ${a.hazard}` : ''}</b>{a.note ? ` · ${a.note}` : ''}</span><button aria-label="Dismiss" onclick={() => dismissAlert(a.id)}><X size={18} /></button></div>
    {/each}
  </div>
{/if}

{#if picked && drawing && !sheetId}
  <div class="pick" class:danger={picked.kind === DANGER}>
    {#if picked.kind === DANGER}
      <button class="name" onclick={() => (editing = picked.id)}><TriangleAlert size={16} /> {picked.text || 'Danger'}{picked.note ? ` · ${picked.note}` : ''}</button>
    {:else}
      <span class="name">{names.get(picked.kind) ?? picked.kind}</span>
    {/if}
    <button class="del" onclick={deleteSelection}><Trash2 size={16} /> Delete</button>
    <button class="x" aria-label="Let go" onclick={() => (cave.selected = '')}><X size={16} /></button>
  </div>
{:else if station && !sheetId}
  <div class="pick">
    <span class="name">{station.label}</span>
    <span class="mb"><CameraButton scope="notebook" mode="photo" {station} /></span>
    <span class="mb"><CameraButton scope="notebook" mode="clip" {station} /></span>
    <span class="mb"><NoteButton scope="notebook" {station} /></span>
    <button class="x" aria-label="Let go" onclick={() => setPick('', '')}><X size={16} /></button>
  </div>
{/if}

{#if sheetId}
  <div class="veil" role="presentation" onclick={save}></div>
  <div class="sheet" role="dialog" aria-label="Danger">
    <b class="title"><TriangleAlert size={18} /> Danger</b>
    <div class="chips" role="radiogroup" aria-label="What it is">
      {#each HAZARDS as h (h)}
        <button role="radio" aria-checked={hazard === h} class:on={hazard === h} onclick={() => (hazard = h)}>{h}</button>
      {/each}
    </div>
    <input bind:value={note} placeholder="Note" aria-label="Note" maxlength="200" />
    <div class="row">
      {#if editing}<button class="del" onclick={removeDanger}><Trash2 size={16} /> Delete</button>{/if}
      <button class="go" onclick={save}>Done</button>
    </div>
  </div>
{/if}

<style>
  .alerts { position: absolute; left: var(--p-gap); right: var(--p-gap); top: calc(var(--p-row) + 2 * var(--p-gap)); z-index: 34; display: flex; flex-direction: column; gap: 4px; }
  .alert { display: flex; align-items: center; gap: 8px; padding: 8px 6px 8px 10px; border-radius: var(--p-radius); background: var(--danger, #e5484d); color: #fff; font-size: 14px; }
  .alert span { flex: 1; min-width: 0; }
  .alert button { min-width: 36px; min-height: 36px; border: 0; background: none; color: inherit; display: inline-flex; align-items: center; justify-content: center; }
  .pick { position: absolute; left: var(--p-gap); right: var(--p-gap); bottom: calc(var(--p-row) + 3 * var(--p-gap)); z-index: 32; display: flex; align-items: center; gap: var(--p-gap); padding: 4px; border: 1px solid var(--accent); border-radius: var(--p-radius); background: var(--panel); }
  .pick.danger { border-color: var(--danger, #e5484d); }
  .name { flex: 1; min-width: 0; padding: 0 6px; font-weight: 600; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; display: inline-flex; align-items: center; gap: 4px; }
  button { font: inherit; touch-action: manipulation; }
  button.name { border: 0; background: none; color: var(--danger, #e5484d); text-align: left; min-height: var(--p-row); cursor: pointer; }
  .del { min-height: var(--p-row); padding: 0 10px; border: 1px solid var(--danger, #e5484d); border-radius: var(--p-radius); background: var(--panel-2); color: var(--danger, #e5484d); display: inline-flex; align-items: center; gap: 4px; cursor: pointer; }
  .x { min-width: 36px; min-height: var(--p-row); border: 0; background: none; color: var(--muted); display: inline-flex; align-items: center; justify-content: center; cursor: pointer; }
  .mb { display: flex; }
  .mb :global(button) { min-width: var(--p-hit); min-height: var(--p-row); }
  .veil { position: fixed; inset: 0; z-index: 50; background: rgba(0, 0, 0, 0.4); }
  .sheet { position: fixed; left: 0; right: 0; bottom: 0; z-index: 51; display: flex; flex-direction: column; gap: 8px; padding: var(--p-pad) var(--p-pad) calc(var(--p-pad) + env(safe-area-inset-bottom)); background: var(--panel); border-top: 2px solid var(--danger, #e5484d); border-radius: 12px 12px 0 0; }
  .title { display: inline-flex; align-items: center; gap: 6px; color: var(--danger, #e5484d); padding: 4px; }
  .chips { display: flex; flex-wrap: wrap; gap: 6px; }
  .chips button { min-height: 38px; padding: 0 12px; border: 1px solid var(--line); border-radius: 999px; background: var(--panel-2); color: var(--text); cursor: pointer; }
  .chips button.on { border-color: var(--danger, #e5484d); color: var(--danger, #e5484d); font-weight: 600; }
  input { font: inherit; font-size: 16px; min-height: var(--p-row); padding: 0 8px; border: 1px solid var(--line); border-radius: var(--p-radius); background: var(--panel-2); color: var(--text); }
  .row { display: flex; gap: var(--p-gap); }
  .row > button { flex: 1; min-height: var(--p-hit); }
  .go { border: 1px solid var(--accent); border-radius: var(--p-radius); background: var(--accent); color: var(--on-accent, #fff); font-weight: 600; cursor: pointer; }
</style>
