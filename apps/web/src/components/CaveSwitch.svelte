<script lang="ts">
  // Out of cave | In cave, at the top right of both screens (spec 2026-12-31-ipad-cave-switch-design). Going in is Get
  // ready, at its last step once this iPad was set up for a trip of this cave.
  import { Flashlight, Mountain } from '@lucide/svelte';
  import { onPad } from '../lib/on-pad';
  import { toShelf } from '../lib/pad.svelte';
  import { padCave, switchCave } from '../lib/pad-cave.svelte';
  import { openReady, wasReady } from '../lib/cave-mode.svelte';
  import { SWITCH_HOLD_MS } from '../lib/cave-mode';

  /** The side being held (the fill runs over it), or ''. A tap switches nothing: a brush of the hand never does. */
  let holding = $state<'' | 'out' | 'in'>('');
  let held = $state(0);
  let frame = 0;
  $effect(() => () => cancelAnimationFrame(frame));

  function go(side: 'out' | 'in') {
    if (side === 'out') onPad() ? toShelf() : void switchCave(false);
    else if (!padCave.on) openReady(wasReady() ? 'check' : 'cave');
  }
  function down(e: PointerEvent, side: 'out' | 'in') {
    if (e.button !== 0 || !e.isPrimary || (side === 'in') === padCave.open) return;
    up();
    holding = side;
    let last = performance.now();
    // Counted frame by frame, a frame never for more than 50 ms: when the page stalls, the finger's lift waits in the queue
    // behind it, and a tap must not have become a hold by then.
    const step = (now: number) => {
      held += Math.min(50, Math.max(0, now - last));
      last = now;
      if (held < SWITCH_HOLD_MS) return void (frame = requestAnimationFrame(step));
      up();
      go(side);
    };
    frame = requestAnimationFrame(step);
  }
  function up() {
    cancelAnimationFrame(frame);
    holding = '';
    held = 0;
  }
  /** A press with no finger or mouse (a keyboard, VoiceOver) cannot be a brush of the hand, so it needs no hold. */
  const pressed = (e: MouseEvent, side: 'out' | 'in') => e.detail === 0 && go(side);
</script>

{#snippet side(id: 'out' | 'in', label: string, on: boolean, Icon: typeof Mountain)}
  <button role="radio" aria-label={label} aria-checked={on} title={on ? undefined : `Hold: ${label}`} class:on class:holding={holding === id} style="--held: {holding === id ? held / SWITCH_HOLD_MS : 0}"
    onpointerdown={(e) => down(e, id)} onpointerup={up} onpointerleave={up} onpointercancel={up} oncontextmenu={(e) => e.preventDefault()} onclick={(e) => pressed(e, id)}><Icon size={16} /><span>{label}</span></button>
{/snippet}
<div class="switch" role="radiogroup" aria-label="Where you are">
  {@render side('out', 'Out of cave', !padCave.open, Mountain)}
  {#if !onPad()}{@render side('in', 'In cave', padCave.open, Flashlight)}{/if}
</div>

<style>
  .switch { flex: none; display: flex; border: 1px solid var(--line); background: var(--panel-2); overflow: hidden; }
  button { min-height: 34px; padding: 0 12px; border: 0; border-radius: 0; background: none; color: var(--muted); font: inherit; font-size: 15px; display: inline-flex; align-items: center; gap: 6px; white-space: nowrap; cursor: pointer; touch-action: none; user-select: none; -webkit-user-select: none; -webkit-touch-callout: none; position: relative; }
  button::before { content: ''; position: absolute; inset: 0; background: var(--accent); opacity: 0.6; transform: scaleX(var(--held)); transform-origin: left; }
  .holding { color: var(--text); }
  button > :global(*) { position: relative; }
  .on { background: var(--accent); color: var(--on-accent, #fff); font-weight: 600; }
  /* held upright the header needs the room: words on the side you are on only, on a mini on neither */
  @media (max-width: 1000px) { button:not(.on) span { display: none; } }
  @media (max-width: 800px) { span { display: none; } }
</style>
