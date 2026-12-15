<script lang="ts">
  // The Videos panel and the phone's Notebook › Videos (spec 2026-12-14-notebook-videos): the Photos panel listing
  // station clips only. A picked station's clips show large with the player; nothing picked, every clip as a row.
  import type { Snippet } from 'svelte';
  import PhotosPanel from './PhotosPanel.svelte';
  let { compact = false, lead }: { compact?: boolean; lead?: Snippet } = $props();
</script>

<PhotosPanel kind="clips" {compact} {lead} />
