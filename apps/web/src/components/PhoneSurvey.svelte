<script lang="ts">
  import SurveyPanel from '../panels/SurveyPanel.svelte';
</script>

<!-- One screen, no scrolling for controls: the compact panel carries its own top row (connect, More sheet), the
     middle (instruction, stations, reading, L R U D) and the dock fixed at the foot. Only the sheet's lists scroll. -->
<div class="phone-panel phone-survey"><SurveyPanel compact /></div>

<style>
  .phone-survey { position: relative; height: 100%; min-height: 0; overflow: hidden; display: flex; flex-direction: column; }
  .phone-survey :global(.panel) { flex: 1; min-height: 0; height: auto; }
</style>
