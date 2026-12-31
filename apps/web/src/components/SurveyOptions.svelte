<script lang="ts">
  // The Survey tab's shot settings, as a group in the ribbon: whether the surveyor or the instrument says what
  // a shot is (Leg or Splay, for an instrument that does not), whether a backsight follows each leg, and whether
  // a shot is written at once or waits for Accept. Fits the ribbon's fixed body height: a row for the segmented
  // choice and a row of checkboxes, like the options of a running command.
  import * as live from '../lib/survey.svelte';
  import { survey } from '../lib/survey.svelte';
</script>

<div class="opts">
  {#if !survey.groupsLegs}
    <div class="seg" role="group" aria-label="What the next shot is">
      <button class:sel={survey.state.mode === 'leg'} aria-pressed={survey.state.mode === 'leg'} onclick={() => live.setMode('leg')}>Leg</button>
      <button class:sel={survey.state.mode === 'splay'} aria-pressed={survey.state.mode === 'splay'} onclick={() => live.setMode('splay')}>Splay</button>
      <button class:sel={survey.state.mode === 'lrud'} aria-pressed={survey.state.mode === 'lrud'} onclick={() => live.setMode('lrud')} title="Each shot is a wall dimension of the station (aim left, right, up or down), not a splay">LRUD</button>
    </div>
  {/if}
  <div class="row">
    {#if survey.groupsLegs}
      <label class="chk" title="The next shots are wall dimensions of the station (aim left, right, up or down), not splays">
        <input type="checkbox" checked={survey.state.mode === 'lrud'} onchange={(e) => live.setMode(e.currentTarget.checked ? 'lrud' : 'auto')} />
        <span>LRUD</span>
      </label>
    {/if}
    <label class="chk" title="Take a backsight after each leg, from the new station looking back">
      <input type="checkbox" checked={survey.state.backsights} onchange={(e) => live.setBacksights(e.currentTarget.checked)} />
      <span>Backsights</span>
    </label>
    <label class="chk" title="Off: each shot waits for Accept in the Survey panel before it is written">
      <input type="checkbox" checked={survey.auto} onchange={(e) => live.setAuto(e.currentTarget.checked)} />
      <span>Write at once</span>
    </label>
  </div>
</div>

<style>
  .seg button, .chk { flex: 1 1 auto; }
</style>
