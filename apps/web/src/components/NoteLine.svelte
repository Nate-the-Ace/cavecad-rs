<script lang="ts">
  // A note on the phone (Nathan, 2026-12-31): one line on the card; a tap opens a text box at the top, clear of the
  // keyboard. The words are kept when the box closes, however it closes.
  import { outOf, shade } from '../lib/motion';
  let { label, value, various, onwrite }: { label: string; value: string; various: boolean; onwrite: (text: string) => void } = $props();
  let open = $state(false);
  let words = $state('');
  let line = $state<HTMLElement>();
  let box = $state<HTMLTextAreaElement>();
  function edit() {
    words = value;
    open = true;
    // at once, inside the tap: an iPhone brings the keyboard up only then
    queueMicrotask(() => box?.focus());
  }
  function done() {
    if (!open) return;
    open = false;
    if (words !== value) onwrite(words);
  }
</script>

<button type="button" class="line" bind:this={line} onclick={edit} aria-label="{label}{value ? `: ${value}` : ''}"><span>{label}</span><b>{various ? 'VARIOUS' : value.replace(/\s+/g, ' ')}</b></button>
{#if open}
  <button type="button" class="veil" transition:shade aria-label="Close" onclick={done}></button>
  <div class="box" in:outOf={() => line} out:outOf={() => line} role="dialog" aria-modal="true" aria-label={label}>
    <div class="head"><b>{label}</b><button type="button" onclick={done}>Done</button></div>
    <textarea bind:this={box} bind:value={words} rows="5" placeholder={various ? 'VARIOUS' : ''} aria-label={label}></textarea>
  </div>
{/if}

<style>
  button { font: inherit; color: var(--text); border: 0; border-radius: 0; background: none; touch-action: manipulation; }
  .line { display: flex; align-items: center; width: 100%; height: 44px; padding: 0; border-bottom: 1px solid var(--line); text-align: left; }
  .line span { flex: none; width: 104px; box-sizing: border-box; padding-left: 8px; color: var(--muted); }
  .line b { flex: 1; min-width: 0; height: 100%; line-height: 44px; padding: 0 8px; border-left: 1px solid var(--line); background: var(--panel-2); font-weight: 400; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .veil { position: fixed; inset: 0; z-index: 80; background: rgba(0, 0, 0, 0.6); }
  .box { position: fixed; left: 0; right: 0; top: 0; z-index: 81; padding-top: env(safe-area-inset-top); background: var(--panel); border-bottom: 2px solid var(--accent); }
  .head { display: flex; align-items: center; height: 46px; padding-left: 12px; border-bottom: 1px solid var(--line); font-size: 18px; }
  .head b { flex: 1; }
  .head button { height: 100%; padding: 0 18px; background: var(--accent); color: var(--on-accent, #fff); font-weight: 700; }
  .box textarea { display: block; width: 100%; box-sizing: border-box; min-height: 150px; padding: 12px; border: 0; border-radius: 0; background: var(--panel-2); color: var(--text); font: inherit; font-size: 18px; line-height: 1.4; resize: none; outline: none; }
</style>
