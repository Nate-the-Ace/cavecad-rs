<script lang="ts">
  // One of several words, in the room the widest of them takes in bold, so a button whose word or weight changes never
  // moves its neighbours.
  let { words, show = words[0] }: { words: readonly string[]; show?: string } = $props();
</script>

<span class="steady">{#each words as w (w)}<span class="room" aria-hidden="true">{w}</span>{/each}<span>{show}</span></span>

<style>
  .steady { display: inline-grid; justify-items: center; }
  .steady > span { grid-area: 1 / 1; white-space: nowrap; }
  .room { visibility: hidden; font-weight: 600; }
</style>
