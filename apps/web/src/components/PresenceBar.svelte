<script lang="ts">
  // Who else has the open cave open right now (live presence), as a row of faces beside the user icon. A reaction
  // someone sends from the Chat panel pops up over their face for a few seconds; a raised hand pulses until they
  // lower it, or a cave owner does by clicking it.
  import Avatar from './Avatar.svelte';
  import EmoteBubble from './EmoteBubble.svelte';
  import { emoteUp, lowerHandOf, presence, type Person } from '../lib/presence.svelte';
  import { room } from '../lib/room.svelte';

  const MAX = 5;
  // one face per person, however many copies they have open; their newest reaction wins
  const faces = $derived.by(() => {
    const by = new Map<string, Person>();
    for (const p of presence.people) {
      const had = by.get(p.memberId);
      if (!had || p.hand > had.hand || (!had.hand && p.emoteAt > had.emoteAt)) by.set(p.memberId, p);
    }
    return [...by.values()];
  });
  const shown = $derived(faces.slice(0, MAX));
  const more = $derived(faces.length - shown.length);
  const on = $derived(presence.live && room.status === 'synced');
</script>

{#if on && faces.length}
  <div class="bar" aria-label="Who else is here">
    {#each shown as p (p.memberId)}
      <span class="who" title={p.name}>
        <Avatar name={p.name} color={p.color} avatar={p.avatar} size={24} ring={p.color} />
        {#if p.hand}
          <EmoteBubble emote="✋" pulse label={presence.canLower ? `${p.name} has a hand up: click to lower it` : `${p.name} has a hand up`} onlower={presence.canLower ? () => lowerHandOf(p.id) : undefined} />
        {:else if p.emote && emoteUp(p.emoteAt)}{#key p.emoteAt}<EmoteBubble emote={p.emote} />{/key}{/if}
      </span>
    {/each}
    {#if more > 0}<span class="more" title={faces.slice(MAX).map((p) => p.name).join(', ')}>+{more}</span>{/if}
  </div>
{/if}

<style>
  .bar { position: relative; display: flex; align-items: center; gap: 4px; align-self: center; padding: 0 6px; }
  .who { position: relative; display: grid; place-items: center; }
  .more { font-size: var(--small, 11px); color: var(--muted); padding: 0 2px; }
</style>
