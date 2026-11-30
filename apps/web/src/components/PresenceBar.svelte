<script lang="ts">
  // Who else has the open cave open right now (live presence), as a row of faces beside the user icon, and a button
  // to send them a reaction. A reaction someone sends pops up over their face (and their pointer) for a few seconds.
  import { Smile } from '@lucide/svelte';
  import Avatar from './Avatar.svelte';
  import EmoteBubble from './EmoteBubble.svelte';
  import { EMOTES, emoteUp, presence, sendEmote, type Person } from '../lib/presence.svelte';
  import { room } from '../lib/room.svelte';

  const MAX = 5;
  // one face per person, however many copies they have open; their newest reaction wins
  const faces = $derived.by(() => {
    const by = new Map<string, Person>();
    for (const p of presence.people) {
      const had = by.get(p.memberId);
      if (!had || p.emoteAt > had.emoteAt) by.set(p.memberId, p);
    }
    return [...by.values()];
  });
  const shown = $derived(faces.slice(0, MAX));
  const more = $derived(faces.length - shown.length);
  const on = $derived(presence.live && room.status === 'synced');
  let picking = $state(false);
  let root = $state<HTMLDivElement>();
  const outside = (e: PointerEvent) => picking && root && !root.contains(e.target as Node) && (picking = false);
  function react(e: string) {
    sendEmote(e);
    picking = false;
  }
</script>

<svelte:window onpointerdown={outside} onkeydown={(e) => e.key === 'Escape' && picking && (picking = false)} />

{#if on}
  <div class="bar" bind:this={root} aria-label="Who else is here">
    {#each shown as p (p.memberId)}
      <span class="who" title={p.name}>
        <Avatar name={p.name} color={p.color} avatar={p.avatar} size={24} ring={p.color} />
        {#if p.emote && emoteUp(p.emoteAt)}{#key p.emoteAt}<EmoteBubble emote={p.emote} />{/key}{/if}
      </span>
    {/each}
    {#if more > 0}<span class="more" title={faces.slice(MAX).map((p) => p.name).join(', ')}>+{more}</span>{/if}
    <button class="react" aria-haspopup="menu" aria-expanded={picking} title="Send a reaction to everyone in this cave" onclick={() => (picking = !picking)}><Smile size={16} /></button>
    {#if picking}
      <div class="pick" role="menu" aria-label="Reactions">
        {#each EMOTES as e (e)}<button role="menuitem" onclick={() => react(e)}>{e}</button>{/each}
      </div>
    {/if}
  </div>
{/if}

<style>
  .bar { position: relative; display: flex; align-items: center; gap: 4px; align-self: center; padding: 0 6px; }
  .who { position: relative; display: grid; place-items: center; }
  .more { font-size: 11px; color: var(--muted); padding: 0 2px; }
  .react { display: grid; place-items: center; width: 26px; height: 26px; padding: 0; border-radius: 50%; border: 1px solid var(--line); background: var(--panel-2); color: var(--muted); cursor: pointer; }
  .react:hover, .react[aria-expanded='true'] { color: var(--text); background: var(--accent-bg); }
  .pick { position: absolute; top: calc(100% + 8px); right: 0; z-index: 70; display: grid; grid-template-columns: repeat(5, 32px); gap: 2px; padding: 6px; background: var(--panel); border: 1px solid var(--line); border-radius: var(--radius); box-shadow: 0 8px 24px rgb(0 0 0 / 0.35); }
  .pick button { width: 32px; height: 32px; font-size: 18px; border: 0; border-radius: 6px; background: none; cursor: pointer; }
  .pick button:hover { background: var(--accent-bg); }
</style>
