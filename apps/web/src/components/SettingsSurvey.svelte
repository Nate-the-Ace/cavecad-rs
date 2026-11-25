<script lang="ts">
  // Settings > Survey: how shots are written (backsights, at once or on Accept, what a shot is for an
  // instrument that does not say), the simulator's random passage, and the display units.
  import * as live from '../lib/survey.svelte';
  import { survey } from '../lib/survey.svelte';
  import { cave, setUnits } from '../lib/cave.svelte';
  import './settings.css';
</script>

<div class="set">
  <h3>Shots</h3>
  <label class="chk"><input type="checkbox" checked={survey.state.backsights} onchange={(e) => live.setBacksights(e.currentTarget.checked)} /> <span>Backsights<small>Take one after each leg, looking back</small></span></label>
  <label class="chk"><input type="checkbox" bind:checked={survey.auto} /> <span>Write at once<small>Off: each shot waits for Accept</small></span></label>
  {#if survey.groupsLegs}
    <label class="chk"><input type="checkbox" checked={survey.state.mode === 'lrud'} onchange={(e) => live.setMode(e.currentTarget.checked ? 'lrud' : 'auto')} /> <span>LRUD shots<small>Shots are wall dimensions, not splays</small></span></label>
    <p class="note">This instrument marks legs and splays itself: three close shots are a leg, one is a splay.</p>
  {:else}
    <div class="seg" role="group" aria-label="What the next shot is">
      <button class:on={survey.state.mode === 'leg'} aria-pressed={survey.state.mode === 'leg'} onclick={() => live.setMode('leg')}>Leg</button>
      <button class:on={survey.state.mode === 'splay'} aria-pressed={survey.state.mode === 'splay'} onclick={() => live.setMode('splay')}>Splay</button>
      <button class:on={survey.state.mode === 'lrud'} aria-pressed={survey.state.mode === 'lrud'} onclick={() => live.setMode('lrud')}>LRUD</button>
    </div>
  {/if}
  <h3>Simulator</h3>
  <label class="chk"><input type="checkbox" bind:checked={survey.randomPassage} /> <span>Random passage<small>Give each new station random L R U D</small></span></label>
  <h3>Units</h3>
  <div class="seg" role="group" aria-label="Display units">
    <button class:on={cave.units === 'metric'} aria-pressed={cave.units === 'metric'} onclick={() => setUnits('metric')}>Metric (m)</button>
    <button class:on={cave.units === 'imperial'} aria-pressed={cave.units === 'imperial'} onclick={() => setUnits('imperial')}>Imperial (ft)</button>
  </div>
</div>
