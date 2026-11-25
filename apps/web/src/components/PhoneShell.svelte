<script lang="ts">
  // The phone app's page: ONE registered screen, full-bleed, inside the safe area. The host app's tab bar picks
  // which (`app.showScreen`); the web tells the host which tabs exist (`screens.list`). No ribbon, no dockview.
  import { onMount } from 'svelte';
  import { capability, isNative } from '../lib/native';
  import { screenList } from '../lib/screens';
  import { loadEngine } from '../lib/engine';
  import PhoneTabs from './PhoneTabs.svelte';

  const screens = screenList();
  let current = $state(screens[0]?.id ?? '');
  const Screen = $derived(screens.find((s) => s.id === current)?.component);
  let failed = $state('');

  onMount(() => {
    const app = capability('app');
    const off = app.on((type, data) => {
      if (type === 'showScreen') current = (data as { id: string }).id;
    });
    capability('screens').send('list', screens.map((s) => ({ id: s.id, title: s.title, icon: s.icon })));
    if (!('structuredClone' in globalThis) || typeof WebAssembly !== 'object') {
      failed = "This device's browser engine is too old for CaveCAD. Update the system web view (Android System WebView, or iOS) and try again.";
      return off;
    }
    loadEngine().catch((e) => (failed = `Engine failed to load: ${String(e)}`));
    return off;
  });
</script>

<div class="phone">
  {#if !isNative()}<PhoneTabs {screens} {current} onPick={(id) => (current = id)} />{/if}
  <div class="screen">
    {#if failed}<p class="err">{failed}</p>
    {:else if Screen}<Screen />{/if}
  </div>
</div>

<style>
  .phone { position: fixed; inset: 0; padding: env(safe-area-inset-top) env(safe-area-inset-right) 0 env(safe-area-inset-left); background: var(--bg); overflow: hidden; display: flex; flex-direction: column; touch-action: none; -webkit-user-select: none; user-select: none; -webkit-touch-callout: none; }
  .screen { flex: 1; min-height: 0; position: relative; }
  .err { color: var(--danger); margin: 16px; }
</style>
