<script lang="ts">
  // A reaction over someone's face (live presence, lib/presence.svelte.ts): a passing emoji pops up for a few seconds;
  // a raised hand pulses until it is lowered, and is a button when this person may lower it.
  let { emote, pulse = false, onlower, label = '' }: { emote: string; pulse?: boolean; onlower?: () => void; label?: string } = $props();
</script>

{#if onlower}
  <button class="bubble" class:pulse title={label} aria-label={label} onclick={(e) => (e.stopPropagation(), onlower())}>{emote}</button>
{:else}
  <span class="bubble" class:pulse aria-live="polite" title={label || undefined}>{emote}</span>
{/if}

<style>
  .bubble { position: absolute; left: 50%; top: 62%; z-index: 70; transform: translateX(-50%); font: inherit; font-size: 20px; line-height: 1; padding: 3px 5px; border-radius: var(--sq, 12px); background: var(--panel); border: 1px solid var(--line); box-shadow: 0 4px 12px rgb(0 0 0 / 0.3); pointer-events: none; animation: pop 0.35s cubic-bezier(0.2, 1.6, 0.4, 1); color: inherit; }
  button.bubble { pointer-events: auto; cursor: pointer; }
  @keyframes pop { from { transform: translateX(-50%) scale(0.2); opacity: 0; } to { transform: translateX(-50%) scale(1); opacity: 1; } }
  /* a raised hand asks for attention until it is lowered */
  .pulse { border-color: var(--accent); animation: pop 0.35s cubic-bezier(0.2, 1.6, 0.4, 1), beat 1.2s ease-in-out 0.35s infinite; }
  @keyframes beat { 0%, 100% { transform: translateX(-50%) scale(1); box-shadow: 0 0 0 0 color-mix(in srgb, var(--accent) 60%, transparent); } 50% { transform: translateX(-50%) scale(1.15); box-shadow: 0 0 0 6px transparent; } }
  @media (prefers-reduced-motion: reduce) { .bubble, .pulse { animation: none; } }
</style>
