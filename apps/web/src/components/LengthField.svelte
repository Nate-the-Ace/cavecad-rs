<script lang="ts">
  import { numpad } from '../lib/numpad';
  // A length entry field. Every tool uses this for anything a person types as a distance, so the
  // View tab's unit setting decides what the numbers mean. The value it holds is always metres.
  import { cave } from '../lib/cave.svelte';
  import { lengthText, parseLength, unitName } from '../lib/units';

  /** `prefix`: a short label drawn inside the box at the left (`L`, `Tape`), in place of a label beside it; `name` is
   * then what the field is called aloud (`Left`). `live`: the value follows the typing, for a field something else waits on
   * (what is not a length holds nothing); otherwise it is taken when the field is left. */
  let { value = $bindable<number | null>(null), id, label = '', min, placeholder = '', prefix = '', name = '', live = false }: { value?: number | null; id: string; label?: string; min?: number; placeholder?: string; prefix?: string; name?: string; live?: boolean } = $props();

  let text = $state('');
  let bad = $state(false);
  let editing = false;

  // Show the held value in the current unit, unless the person is in the middle of typing.
  $effect(() => {
    const u = cave.units;
    const v = value ?? null; // a bound value that is not there yet is no value
    if (!editing) {
      text = v === null ? '' : lengthText(v, u);
      bad = false;
    }
  });

  function typing() {
    editing = true;
    if (!live) return;
    const m = text.trim() === '' ? null : parseLength(text, cave.units);
    value = m === null || (min !== undefined && m < min) ? null : m;
  }

  function commit() {
    editing = false;
    if (text.trim() === '') {
      value = null;
      bad = false;
      return;
    }
    const m = parseLength(text, cave.units);
    if (m === null || (min !== undefined && m < min)) {
      bad = true;
      return;
    }
    bad = false;
    value = m;
    text = lengthText(m, cave.units);
  }
</script>

{#snippet entry()}
  <input {id} use:numpad={{ signed: min === undefined || min < 0, enter: 'done' }} autocomplete="off" {placeholder} bind:value={text} oninput={typing} onblur={commit} onkeydown={(e) => e.key === 'Enter' && commit()} aria-invalid={bad} aria-label={prefix && !label ? name || prefix : undefined} />
{/snippet}

<span class="field" class:bad>
  {#if label}<label for={id}>{label}</label>{/if}
  {#if prefix}
    <!-- the short label inside the box: tapping it still lands in the field -->
    <label class="box" for={id}><i>{prefix}</i>{@render entry()}</label>
  {:else}
    {@render entry()}
  {/if}
  <span class="unit">{unitName(cave.units)}</span>
  {#if bad}<span class="msg" role="alert">Not a length{cave.units === 'imperial' ? " (try 12.5 or 5'6\")" : ' (try 12.5 or 30 cm)'}</span>{/if}
</span>

<style>
  .field { display: inline-flex; align-items: center; gap: 6px; font-size: var(--small, 12px); }
  input { width: 7em; font: inherit; padding: 3px 6px; border: 1px solid var(--line); border-radius: var(--sq, 6px); background: var(--panel); color: var(--text); text-align: right; }
  .bad input { border-color: var(--danger); }
  .box { display: inline-flex; align-items: center; gap: 4px; min-width: 0; flex: 1 1 0; padding: 0 6px; border: 1px solid var(--line); border-radius: var(--sq, 6px); background: var(--panel); }
  .box i { flex: none; font-style: normal; color: var(--muted); }
  .box input { flex: 1 1 0; width: auto; min-width: 0; padding: 3px 0; border: 0; background: none; }
  .bad .box { border-color: var(--danger); }
  .unit { color: var(--muted); }
  .msg { color: var(--danger); }
</style>
