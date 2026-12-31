<script lang="ts">
  // The instrument's Bluetooth link, a round button between Out of cave | In cave and the user icon (Nathan, 2026-12-31):
  // its colour and its icon say how the link is, a tap connects. The ribbon and the in-cave header both have it, so
  // nothing moves when the iPad goes into the cave.
  import { Bluetooth, BluetoothConnected, BluetoothOff, BluetoothSearching } from '@lucide/svelte';
  import * as live from '../lib/survey.svelte';
  import { survey } from '../lib/survey.svelte';
  import { isLinked, linkLabel } from '../lib/phone-survey';

  const status = $derived(survey.status);
  const words = $derived(isLinked(status) ? linkLabel(status, survey.device) : status === 'idle' ? 'Connect' : `${linkLabel(status, survey.device)}: connect`);
  const Icon = $derived(status === 'connected' ? BluetoothConnected : status === 'connecting' || status === 'lost' ? BluetoothSearching : status === 'unsupported' ? BluetoothOff : Bluetooth);
</script>

<button class="link {status}" title={words} aria-label={words} disabled={isLinked(status) && status !== 'lost'} onclick={() => live.connect('auto')}><span><Icon size={16} /></span></button>

<style>
  /* as big to a finger as the user icon beside it, and drawn as big */
  .link { --c: var(--panel-2); flex: none; width: 34px; height: 34px; padding: 0; display: grid; place-items: center; border: 0; border-radius: 50%; background: none; color: #fff; cursor: pointer; touch-action: manipulation; }
  span { width: 26px; height: 26px; box-sizing: border-box; display: grid; place-items: center; border-radius: 50%; background: var(--c); }
  .idle, .unsupported { color: var(--muted); }
  .idle span, .unsupported span { border: 1px solid var(--line); }
  .connected { --c: #30a46c; }
  .connecting { --c: var(--accent); }
  .lost { --c: var(--warn); color: var(--panel); }
  .error { --c: var(--danger); }
  .connecting span, .lost span { animation: pulse 1.2s ease-in-out infinite alternate; }
  @keyframes pulse { to { opacity: 0.45; } }
</style>
