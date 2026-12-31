<script lang="ts">
  // A passing note beside the user icon (a room taken over, a cave that came over). Whether the open cave is in step
  // with the server is the ring round the user icon, and said in words in the user window.
  import { room } from '../lib/room.svelte';
</script>

{#if room.info}
  <span class="room-status" role="status">{room.info}</span>
{/if}

<style>
  .room-status { align-self: center; font-size: var(--small, 12px); color: var(--muted); padding: 0 8px; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; max-width: 320px; }
  .room-status:not(.quiet) { color: var(--text); }
</style>
