<script lang="ts">
  // The phone's Settings tab: a switcher row (Connection, Survey, Display, About, and whatever other modules
  // register in lib/settings-sections) over ONE section that fills the screen. No scrolling for controls: a
  // section may scroll only a data list (the instrument log) inside its own box.
  import { settingsSections } from '../lib/settings-sections';
  import '../lib/settings-default';

  const sections = settingsSections();
  let current = $state(sections[0]?.id ?? '');
  const Section = $derived(sections.find((s) => s.id === current)?.component);
</script>

<div class="settings">
  <div class="switch" role="tablist" aria-label="Settings sections">
    {#each sections as s (s.id)}
      <button type="button" role="tab" class:active={s.id === current} aria-selected={s.id === current} onclick={() => (current = s.id)}>{s.label}</button>
    {/each}
  </div>
  <div class="body">{#if Section}<Section />{/if}</div>
</div>

<style>
  .settings { height: 100%; min-height: 0; display: flex; flex-direction: column; background: var(--panel); }
  .switch { display: flex; flex: none; height: 44px; margin: 8px 12px 0; box-sizing: content-box; overflow-x: auto; overflow-y: hidden; scrollbar-width: none; touch-action: pan-x; }
  .switch::-webkit-scrollbar { display: none; }
  .switch button { flex: 1 0 auto; min-height: 44px; padding: 0 16px; font: inherit; font-size: 15px; white-space: nowrap; border: 1px solid var(--line); background: var(--panel-2); color: var(--text); cursor: pointer; border-radius: 0; touch-action: manipulation; }
  .switch button + button { border-left: none; }
  .switch button:first-child { border-radius: var(--radius) 0 0 var(--radius); }
  .switch button:last-child { border-radius: 0 var(--radius) var(--radius) 0; }
  .switch button.active { background: var(--accent); border-color: var(--accent); color: var(--on-accent, #fff); }
  .body { flex: 1; min-height: 0; overflow: hidden; }
</style>
