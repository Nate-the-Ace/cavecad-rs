<script lang="ts">
  // The phone's Notebook tab: the Notebook and the Stations table, each on one screen (its panel's `compact` layout:
  // a two-row header, one bounded list). The menu at the top picks which one shows (phone.notebook).
  // Each is made the first time it is picked and then kept.
  import type { Component } from 'svelte';
  import NotebookPanel from '../panels/NotebookPanel.svelte';
  import StationsPanel from '../panels/StationsPanel.svelte';
  import PhotosPanel from '../panels/PhotosPanel.svelte';
  import NotesPanel from '../panels/NotesPanel.svelte';
  import CaversPanel from '../panels/CaversPanel.svelte';
  import { phone, type NotebookView } from '../lib/phone.svelte';

  const VIEWS: { id: NotebookView; title: string; panel: Component<any> }[] = [
    { id: 'notebook', title: 'Notebook', panel: NotebookPanel },
    { id: 'stations', title: 'Stations', panel: StationsPanel },
    { id: 'photos', title: 'Photos', panel: PhotosPanel },
    { id: 'notes', title: 'Notes', panel: NotesPanel },
    { id: 'cavers', title: 'Cavers', panel: CaversPanel },
  ];
  let made = $state<Record<string, boolean>>({});
  $effect(() => {
    if (!made[phone.notebook]) made = { ...made, [phone.notebook]: true };
  });
</script>

<div class="nb">
  {#each VIEWS as v (v.id)}
    {#if made[v.id]}
      {@const P = v.panel}
      <div class="view" hidden={phone.notebook !== v.id}><P compact /></div>
    {/if}
  {/each}
</div>

<style>
  .nb { position: relative; height: 100%; }
  .view { position: absolute; inset: 0; display: flex; flex-direction: column; overflow: hidden; }
  .view[hidden] { display: none; }
  .view > :global(*) { flex: 1; min-height: 0; }
  :global(.seg) { flex: none; display: flex; border: 1px solid var(--line); border-radius: var(--p-radius); overflow: hidden; }
  :global(.seg) button { width: 40px; height: 40px; padding: 0; display: inline-grid; place-items: center; border: 0; background: var(--panel-2); color: var(--text); cursor: pointer; touch-action: manipulation; }
  :global(.seg) button + button { border-left: 1px solid var(--line); }
  :global(.seg) button.on { background: var(--accent); color: #fff; }
</style>
