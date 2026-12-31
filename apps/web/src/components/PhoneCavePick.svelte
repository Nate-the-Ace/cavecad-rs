<script lang="ts">
  // What cave mode shows for a pick (spec decisions 22 and 23, "Roles underground"), over the bottom of the map:
  // - a Danger picked by a tap: its hazard, note and Delete; tapping them edits. Anything else picked is PadProps' card.
  // - a Danger just placed: what it is (Loose rock, Unstable floor, Bad air, Drop, Flooding, Other) and a note.
  // - Dangers that came from other phones: a red alert each, until dismissed.
  import { untrack } from 'svelte';
  import { TriangleAlert, Trash2, X } from '@lucide/svelte';
  import { cave } from '../lib/cave.svelte';
  import { engine } from '../lib/engine';
  import { deleteSelection } from '../lib/view-clip.svelte';
  import { DANGER } from '../lib/cave-mode';
  import { danger, HAZARDS, placedHere, saveDanger, checkDangers, dismissAlert } from '../lib/danger.svelte';

  /** A picked thing's settings are PadProps' (the card); this keeps the Danger sheet, its edit row and the alerts. */
  let { drawing }: { drawing: boolean } = $props();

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

{#if picked && picked.kind === DANGER && drawing && !sheetId}
  <div class="pick danger">
      <button class="name" onclick={() => (editing = picked.id)}><TriangleAlert size={16} /> {picked.text || 'Danger'}{picked.note ? ` · ${picked.note}` : ''}</button>
    <button class="del" onclick={deleteSelection}><Trash2 size={16} /> Delete</button>
    <button class="x" aria-label="Let go" onclick={() => (cave.selected = '')}><X size={16} /></button>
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
  .pick { position: absolute; left: var(--p-gap); right: var(--p-gap); bottom: var(--p-gap); z-index: 32; display: flex; align-items: center; gap: var(--p-gap); padding: 4px; border: 1px solid var(--accent); border-radius: var(--p-radius); background: var(--panel); }
  .pick.danger { border-color: var(--danger, #e5484d); }
  .name { flex: 1; min-width: 0; padding: 0 6px; font-weight: 600; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; display: inline-flex; align-items: center; gap: 4px; }
  button { font: inherit; touch-action: manipulation; }
  button.name { border: 0; background: none; color: var(--danger, #e5484d); text-align: left; min-height: var(--p-row); cursor: pointer; }
  .del { min-height: var(--p-row); padding: 0 10px; border: 1px solid var(--danger, #e5484d); border-radius: var(--p-radius); background: var(--panel-2); color: var(--danger, #e5484d); display: inline-flex; align-items: center; gap: 4px; cursor: pointer; }
  .x { min-width: 36px; min-height: var(--p-row); border: 0; background: none; color: var(--muted); display: inline-flex; align-items: center; justify-content: center; cursor: pointer; }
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
