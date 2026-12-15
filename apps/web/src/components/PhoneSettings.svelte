<script lang="ts">
  // The phone's Settings tab: the sections come from the registry (lib/settings-sections.ts). The screen menu lists every
  // section; this shows the one picked. Each section fits one screen; only a data list (the instrument log) scrolls, inside its own box.
  import { registerDefaultSettings } from '../lib/settings-default';
  import { settingsSectionsFor } from '../lib/settings-sections';
  import { phone } from '../lib/phone.svelte';

  registerDefaultSettings();
  const sections = settingsSectionsFor('phone');
  // which one shows is kept in `phone.settings`, so other screens can open a section (the Survey pill opens Connection)
  const current = $derived(sections.some((s) => s.id === phone.settings) ? phone.settings : (sections[0]?.id ?? ''));
  const shown = $derived(sections.find((s) => s.id === current));
</script>

<div class="settings">
  <div class="body">
    {#if shown}{@const C = shown.component}<C />{/if}
  </div>
</div>

<style>
  .settings { display: flex; flex-direction: column; height: 100%; }
  .body { flex: 1; min-height: 0; overflow: hidden; }
</style>
