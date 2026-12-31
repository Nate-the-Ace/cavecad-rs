<script lang="ts">
  // The iPad's station name pad (spec 2026-12-31-ipad-app-scope-design): beside the page, away from the spot that was
  // tapped. Likely names first, then the letters this cave uses and the numbers; abc brings the system keyboard.
  import { Check, Delete, X } from '@lucide/svelte';
  import LetterKeys from './LetterKeys.svelte';
  import { padLetters } from '../lib/pad-letters.svelte';
  import type { Offer } from '../lib/place-words';

  let { text, guess, names, surveyed, right, bottom, ontext, ontake, onclose }: {
    text: string;
    /** The text is a guess: the first key starts a name of its own. */
    guess: boolean;
    names: Offer[];
    surveyed: string[];
    /** At the right of the page. */
    right: boolean;
    /** Pixels up from the bottom of the page. */
    bottom: number;
    ontext: (text: string) => void;
    ontake: (name: string) => void;
    onclose: () => void;
  } = $props();

  const keys = ['7', '8', '9', 'del', '4', '5', '6', 'abc', '1', '2', '3', '-', 'close', '0', '.', 'ok'];
  const letters = $derived(padLetters(surveyed));
  const says: Record<string, string> = { del: 'Delete', abc: 'Keyboard', close: 'Close', ok: 'Use this name' };
  let words = $state(false);
  /** Keys that act on the way down, so quick typing loses none. The rest wait for the lift: abc must, to bring the
   *  keyboard, and one that closes the pad would let the lift fall on the page. */
  const typed = (k: string) => k !== 'abc' && k !== 'ok' && k !== 'close';
  function press(k: string) {
    if (k === 'close') onclose();
    else if (k === 'ok') ontake(text);
    else if (k === 'abc') words = true;
    else if (k === 'del') ontext(guess ? '' : text.slice(0, -1));
    else ontext((guess ? '' : text) + k);
  }
  const ready = (i: HTMLInputElement) => {
    i.focus({ preventScroll: true });
    i.select();
  };
</script>

<div class="pad" class:right style:bottom="{bottom}px" role="group" aria-label="Station name">
  {#if words}
    <input class="words" use:ready value={text} oninput={(e) => ontext(e.currentTarget.value)} onkeydown={(e) => (e.stopPropagation(), e.key === 'Enter' && ontake(e.currentTarget.value))} onblur={() => (words = false)} aria-label="Station name" autocomplete="off" autocapitalize="characters" spellcheck="false" maxlength="60" />
  {/if}
  <div class="buf" class:guess role="status">{text}</div>
  {#each names.slice(0, 4) as n (n.name)}<button class="name" onclick={() => ontake(n.name)}>{n.name}{#if n.note}<small>{n.note}</small>{/if}</button>{/each}
  <div class="keys">
    <LetterKeys {letters} ontype={press} />
    {#each keys as k (k)}<button class:ok={k === 'ok'} disabled={k === 'ok' && !text.trim()} aria-label={says[k]} onpointerdown={() => typed(k) && press(k)} onclick={(e) => (!typed(k) || e.detail === 0) && press(k)}>{#if k === 'del'}<Delete size={24} />{:else if k === 'close'}<X size={24} />{:else if k === 'ok'}<Check size={26} />{:else}{k}{/if}</button>{/each}
  </div>
</div>

<style>
  /* clear of the keyboard, which covers the lower half of the screen */
  .words { position: fixed; z-index: 70; top: calc(env(safe-area-inset-top, 0px) + 52px); right: 0; width: 380px; height: 56px; box-sizing: border-box; padding: 0 12px; border: 2px solid var(--accent); border-radius: 0; outline: none; background: var(--field, var(--bg)); color: var(--text-strong, var(--text)); font: inherit; font-size: 24px; font-weight: 600; user-select: text; -webkit-user-select: text; }
  .pad { position: absolute; z-index: 3; left: 0; width: 272px; box-sizing: border-box; display: flex; flex-direction: column; background: var(--panel); border: 1px solid var(--line); box-shadow: 0 6px 20px #0005; user-select: none; -webkit-user-select: none; }
  .pad.right { left: auto; right: 0; }
  .buf { box-sizing: border-box; width: 100%; height: 48px; padding: 0 12px; display: flex; align-items: center; border: 0; border-radius: 0; outline: none; background: var(--field, var(--bg)); color: var(--text-strong, var(--text)); font: inherit; font-size: 24px; font-weight: 600; }
  .buf.guess { color: var(--muted); }
  button { padding: 0; border: 0; border-radius: 0; background: var(--panel); color: var(--text-strong, var(--text)); font: inherit; font-size: 23px; touch-action: manipulation; }
  button:active:not(:disabled) { background: var(--panel-2); }
  .name { display: flex; align-items: center; justify-content: space-between; height: 48px; padding: 0 12px; border-top: 1px solid var(--line); font-size: 21px; font-weight: 600; }
  small { font-size: 14px; font-weight: 400; color: var(--warn); }
  .keys { position: relative; display: grid; grid-template-columns: repeat(4, 1fr); gap: 1px; background: var(--line); border-top: 1px solid var(--line); }
  .keys > :global(.letter) { height: 56px; }
  .keys button { height: 56px; display: grid; place-items: center; }
  .keys button:disabled { color: var(--muted); }
  .keys .ok:not(:disabled) { background: var(--accent); color: var(--on-accent, #fff); }
</style>
