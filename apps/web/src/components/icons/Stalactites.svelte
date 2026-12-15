<script lang="ts">
  // A cave passage in lucide's line style (lucide has no cave): ceiling and floor with stalactites and stalagmites.
  // Takes the same size / strokeWidth / class props as a lucide icon, so it sits beside them unchanged.
  let { size = 24, strokeWidth = 2, class: cls = '' }: { size?: number | string; strokeWidth?: number | string; class?: string } = $props();
</script>

<svg class={cls} width={size} height={size} viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width={strokeWidth} stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
  <path d="M3 5h18" />
  <path d="M5 5l1.5 5L8 5" />
  <path d="M11 5l1 3 1-3" />
  <path d="M16 5l1.5 6L19 5" />
  <path d="M3 20h18" />
  <path d="M8 20l1-3 1 3" />
  <path d="M15 20l1.5-4 1.5 4" />
</svg>
