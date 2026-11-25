<script lang="ts">
  import NotebookPanel from '../panels/NotebookPanel.svelte';
</script>
<!-- One screen: NotebookPanel in its compact layout owns the only scroller (the shot list) -->
<div class="phone-panel phone-notebook"><NotebookPanel compact /></div>

<style>
  .phone-notebook { overflow: hidden; }
</style>
