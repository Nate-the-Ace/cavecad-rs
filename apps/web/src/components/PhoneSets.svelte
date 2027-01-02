<script lang="ts">
  // The phone's settings, all of them, on one sheet (spec 2026-12-31-phone-simple-design).
  import { shade, up } from '../lib/motion';
  import UserMenu from './UserMenu.svelte';
  import { cave, option, setOption, setUnits } from '../lib/cave.svelte';
  import * as live from '../lib/survey.svelte';
  import { survey } from '../lib/survey.svelte';
  import { isLinked } from '../lib/phone-survey';
  import { account } from '../lib/account.svelte';

  let { onclose }: { onclose: () => void } = $props();
  const left = $derived(option('toolsLeft', false));
  const linked = $derived(isLinked(survey.status));
</script>

<button class="veil" transition:shade|global aria-label="Close" onclick={onclose}></button>
<div class="sheet" transition:up|global role="dialog" aria-modal="true" aria-label="Settings">
  <h2>Settings</h2>
  <div class="ln"><span>Units</span><div class="seg"><button class:on={cave.units !== 'imperial'} aria-pressed={cave.units !== 'imperial'} onclick={() => setUnits('metric')}>Metres</button><button class:on={cave.units === 'imperial'} aria-pressed={cave.units === 'imperial'} onclick={() => setUnits('imperial')}>Feet</button></div></div>
  <div class="ln"><span>Tools on the</span><div class="seg"><button class:on={left} aria-pressed={left} onclick={() => setOption('toolsLeft', true)}>Left</button><button class:on={!left} aria-pressed={!left} onclick={() => setOption('toolsLeft', false)}>Right</button></div></div>
  <div class="ln"><span>X1</span><div class="seg"><button onclick={() => (linked ? live.disconnect() : void live.connect('auto'))} disabled={survey.status === 'connecting'}>{linked ? 'Disconnect' : survey.status === 'connecting' ? 'Connecting' : 'Connect'}</button></div></div>
  <div class="ln"><span>Account</span><b>{account.member?.displayName ?? ''}</b><UserMenu /></div>
</div>

<style>
  button { font: inherit; color: var(--text); border-radius: 0; touch-action: manipulation; }
  .veil { position: fixed; inset: 0; z-index: 60; border: 0; background: rgba(0, 0, 0, 0.6); }
  .sheet { position: fixed; left: 0; right: 0; bottom: 0; z-index: 61; background: var(--panel); border-top: 2px solid var(--accent); padding-bottom: env(safe-area-inset-bottom); }
  h2 { margin: 0; padding: 14px 16px; font-size: 22px; }
  .ln { display: flex; align-items: center; gap: 12px; min-height: 60px; padding: 0 16px; border-top: 1px solid var(--line); font-size: 18px; }
  .ln > span { flex: 1; color: var(--muted); }
  .seg { display: flex; border: 1px solid var(--line); }
  .seg button { min-height: 44px; padding: 0 15px; border: 0; background: none; }
  .seg button + button { border-left: 1px solid var(--line); }
  .seg .on { background: var(--accent); color: var(--on-accent, #fff); font-weight: 600; }
</style>
