<script lang="ts">
  // A person's face: their picture when they chose one, else their initials on their colour. `ring` draws a coloured
  // ring round it (the user icon uses it to show how the open cave is syncing).
  import { initials } from '../lib/avatar';

  let { name, color, avatar = null, size = 26, ring = '', pulse = false }: { name: string; color: string; avatar?: string | null; size?: number; ring?: string; pulse?: boolean } = $props();
</script>

<span class="face" class:ringed={!!ring} class:pulse style="--c:{color}; --s:{size}px; --ring:{ring || 'transparent'}">
  {#if avatar}<img src={avatar} alt="" draggable="false" />{:else}{initials(name)}{/if}
</span>

<style>
  .face { width: var(--s); height: var(--s); box-sizing: border-box; display: grid; place-items: center; border-radius: 50%; background: var(--c); color: #fff; font-size: calc(var(--s) * 0.4); font-weight: 600; user-select: none; flex: none; overflow: hidden; }
  .face img { width: 100%; height: 100%; object-fit: cover; display: block; }
  .ringed { box-shadow: 0 0 0 2px var(--panel), 0 0 0 4px var(--ring); }
  .pulse { animation: pulse 1.2s ease-in-out infinite; }
  @keyframes pulse { 50% { box-shadow: 0 0 0 2px var(--panel), 0 0 0 4px transparent; } }
  @media (prefers-reduced-motion: reduce) { .pulse { animation: none; } }
</style>
