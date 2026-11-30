<script lang="ts">
  // A reaction popping up over someone's face for a few seconds (live presence, lib/presence.svelte.ts).
  let { emote }: { emote: string } = $props();
</script>

<span class="bubble" aria-live="polite">{emote}</span>

<style>
  .bubble { position: absolute; left: 50%; top: 62%; z-index: 70; transform: translateX(-50%); font-size: 20px; line-height: 1; padding: 3px 5px; border-radius: 12px; background: var(--panel); border: 1px solid var(--line); box-shadow: 0 4px 12px rgb(0 0 0 / 0.3); pointer-events: none; animation: pop 0.35s cubic-bezier(0.2, 1.6, 0.4, 1); }
  @keyframes pop { from { transform: translateX(-50%) scale(0.2); opacity: 0; } to { transform: translateX(-50%) scale(1); opacity: 1; } }
  @media (prefers-reduced-motion: reduce) { .bubble { animation: none; } }
</style>
