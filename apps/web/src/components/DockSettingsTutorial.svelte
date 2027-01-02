<script lang="ts">
  // User window > Options > Tutorial (the dock layout): replay the guided tour from step 1. It closes the user window
  // (UserMenu listens for cavecad:close-user), shows the cave shelf the tour starts on, then starts the tour.
  import { shelf } from '../lib/shelf.svelte';
  import { startTour } from '../lib/tour.svelte';

  function replay() {
    dispatchEvent(new Event('cavecad:close-user'));
    shelf.open = true;
    startTour();
  }
</script>

<div class="dset">
  <div class="row"><button class="btn" onclick={replay}>Replay tutorial</button></div>
</div>

<style>
  .dset { display: flex; flex-direction: column; gap: 4px; font-size: var(--fs, 13px); }
  .row { display: flex; align-items: center; gap: 8px; min-height: 30px; }
  .btn { display: inline-flex; align-items: center; gap: 6px; padding: 5px 10px; background: var(--panel-2); color: var(--text); border: 1px solid var(--line); border-radius: var(--radius); cursor: pointer; font: inherit; font-size: var(--small, 12px); }
  .btn:hover { background: var(--accent-bg); }
</style>
