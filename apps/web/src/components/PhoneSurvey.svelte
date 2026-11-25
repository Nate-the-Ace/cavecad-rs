<script lang="ts">
  import SurveyPanel from '../panels/SurveyPanel.svelte';
  import PhoneSurveyBar from './PhoneSurveyBar.svelte';
</script>

<!-- The bar keeps its height; the panel takes the rest and scrolls inside itself, so its dock
     (Take shot, Undo last shot, Next station) stays at the foot of the screen. -->
<div class="phone-panel phone-survey">
  <div class="bar"><PhoneSurveyBar /></div>
  <div class="body"><SurveyPanel /></div>
</div>

<style>
  .phone-survey { display: flex; flex-direction: column; height: 100%; min-height: 0; overflow: hidden; }
  .bar { flex: none; }
  .body { flex: 1; min-height: 0; }
  .body :global(.panel) { height: 100%; }
</style>
