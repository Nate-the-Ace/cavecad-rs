<script lang="ts">
  // One shortcut in the Aliases window: what is typed, what is pressed, and the options the function starts with.
  // A change is kept the moment it is valid; one that would clash is shown with who has it and is not kept.
  import { Trash2, RotateCcw, X, Plus, Keyboard } from '@lucide/svelte';
  import { untrack } from 'svelte';
  import { aliasProblem, browserKeeps, comboLabel, comboOf, comboProblem, describe, firstValue, holder, normalizeAlias, valueLabel, type FunctionDef, type FunctionOption, type OptionValue, type Shortcut, type Shown } from '../lib/aliases.ts';
  import { putShortcut, removeShortcut, restoreShortcut } from '../lib/aliases.svelte';
  import { isDesktop } from '../lib/desktop';

  let { shortcut, fn, list, catalog, mac, focus = false }: { shortcut: Shown; fn: FunctionDef | undefined; list: Shown[]; catalog: FunctionDef[]; mac: boolean; focus?: boolean } = $props();

  /** The shortcut as it is kept (without where it came from). */
  const plain = (): Shortcut => ({ id: shortcut.id, fn: shortcut.fn, alias: shortcut.alias, keys: shortcut.keys, options: { ...shortcut.options } });

  // --- typed alias ---
  let aliasText = $state(untrack(() => shortcut.alias));
  let aliasEditing = $state(false);
  /** Who has the alias being typed, when someone does. */
  let aliasClash = $state<Shown | null>(null);
  let aliasError = $state('');
  $effect(() => {
    const kept = shortcut.alias;
    untrack(() => {
      if (!aliasEditing) aliasText = kept;
    });
  });
  function typeAlias(text: string) {
    aliasText = normalizeAlias(text);
    aliasError = aliasProblem(aliasText);
    aliasClash = aliasError ? null : ((holder(list, shortcut.id, 'alias', aliasText) as Shown | undefined) ?? null);
    if (!aliasError && !aliasClash && aliasText !== shortcut.alias) putShortcut({ ...plain(), alias: aliasText });
  }
  function leaveAlias() {
    aliasEditing = false;
    // what could not be kept is not left in the field looking as if it was
    if (aliasError || aliasClash) {
      aliasText = shortcut.alias;
      aliasError = '';
      aliasClash = null;
    }
  }
  /** Takes the alias from the shortcut that has it and gives it to this one. */
  function takeAlias() {
    if (!aliasClash) return;
    const { origin: _o, ...other } = aliasClash;
    putShortcut({ ...other, alias: '' });
    putShortcut({ ...plain(), alias: aliasText });
    aliasClash = null;
  }

  // --- key combination ---
  let recording = $state(false);
  let keysError = $state('');
  let keysClash = $state<{ who: Shown; combo: string } | null>(null);
  function record(e: KeyboardEvent) {
    if (!recording) return;
    e.preventDefault();
    e.stopPropagation();
    if (e.key === 'Escape') return stopRecording();
    const combo = comboOf(e, mac);
    if (!combo) return; // only modifiers so far
    keysClash = null;
    keysError = comboProblem(combo);
    if (keysError) return;
    const who = holder(list, shortcut.id, 'keys', combo) as Shown | undefined;
    if (who) {
      keysClash = { who, combo };
      return;
    }
    putShortcut({ ...plain(), keys: combo });
    recording = false;
  }
  function stopRecording() {
    recording = false;
    keysError = '';
    keysClash = null;
  }
  function takeKeys() {
    if (!keysClash) return;
    const { origin: _o, ...other } = keysClash.who;
    putShortcut({ ...other, keys: '' });
    putShortcut({ ...plain(), keys: keysClash.combo });
    stopRecording();
  }

  // --- options the function starts with ---
  const known = (id: string): FunctionOption | undefined => fn?.options.find((o) => o.id === id);
  const set = $derived(Object.entries(shortcut.options));
  const unset = $derived((fn?.options ?? []).filter((o) => !(o.id in shortcut.options)));
  const setOption = (id: string, value: OptionValue) => putShortcut({ ...plain(), options: { ...shortcut.options, [id]: value } });
  function dropOption(id: string) {
    const options = { ...shortcut.options };
    delete options[id];
    putShortcut({ ...plain(), options });
  }
  /** A choice's values by their group, in the order given (no group: one unnamed group). */
  const grouped = (o: Extract<FunctionOption, { kind: 'choice' }>) => {
    const out: { group: string; items: { value: string; label: string }[] }[] = [];
    for (const c of o.choices) {
      const g = c.group ?? '';
      const at = out.find((x) => x.group === g);
      if (at) at.items.push(c);
      else out.push({ group: g, items: [c] });
    }
    return out;
  };

  const untriggered = $derived(!shortcut.alias && !shortcut.keys);
  const browserOnly = $derived(!!shortcut.keys && browserKeeps(shortcut.keys) && !isDesktop());
  const how = $derived([shortcut.alias ? `type ${shortcut.alias} then Space or Enter` : '', shortcut.keys ? `press ${comboLabel(shortcut.keys, mac)}` : ''].filter(Boolean).join(', or '));

  function focusAlias(el: HTMLInputElement) {
    if (focus) queueMicrotask(() => el.focus());
  }
</script>

<div class="card" class:untriggered data-shortcut={shortcut.id}>
  <div class="triggers">
    <label class="field">
      <span>Type</span>
      <input
        class="alias"
        class:bad={!!aliasError || !!aliasClash}
        type="text"
        value={aliasText}
        placeholder="alias"
        maxlength="12"
        spellcheck="false"
        autocomplete="off"
        autocapitalize="characters"
        aria-label="Typed alias"
        use:focusAlias
        onfocus={() => (aliasEditing = true)}
        onblur={leaveAlias}
        oninput={(e) => (typeAlias(e.currentTarget.value), (e.currentTarget.value = aliasText))}
        onkeydown={(e) => e.key === 'Enter' && e.currentTarget.blur()}
      />
    </label>
    <span class="or">or</span>
    <div class="field">
      <span>Press</span>
      <div class="keys">
        <button class="recorder" class:recording class:empty={!shortcut.keys && !recording} aria-label="Key combination" title="Click, then press the keys" onclick={() => ((recording = !recording), (keysError = ''), (keysClash = null))} onkeydown={record} onblur={stopRecording}>
          {#if recording}<Keyboard size={14} /> Press the keys… <small>Esc to stop</small>{:else if shortcut.keys}<kbd>{comboLabel(shortcut.keys, mac)}</kbd>{:else}Set keys{/if}
        </button>
        {#if shortcut.keys && !recording}<button class="icon" title="No key combination" aria-label="Clear the key combination" onclick={() => putShortcut({ ...plain(), keys: '' })}><X size={14} /></button>{/if}
      </div>
    </div>
    <span class="grow"></span>
    <span class="origin" class:mine={shortcut.origin !== 'default'}>{shortcut.origin === 'default' ? "CaveCAD's" : shortcut.origin === 'changed' ? 'Changed by you' : 'Yours'}</span>
    {#if shortcut.origin === 'changed'}<button class="icon" title="Back to how it came" aria-label="Back to how it came" onclick={() => restoreShortcut(shortcut.id)}><RotateCcw size={15} /></button>{/if}
    <button class="icon danger" title="Remove this shortcut" aria-label="Remove this shortcut" onclick={() => removeShortcut(shortcut.id)}><Trash2 size={15} /></button>
  </div>

  {#if aliasError}<p class="err" role="alert">{aliasError}</p>{/if}
  {#if aliasClash}
    <p class="err" role="alert">
      <b>{aliasText}</b> already runs {describe(aliasClash, catalog)}.
      <button class="take" onmousedown={(e) => e.preventDefault()} onclick={takeAlias}>Use it here instead</button>
    </p>
  {/if}
  {#if keysError}<p class="err" role="alert">{keysError}</p>{/if}
  {#if keysClash}
    <p class="err" role="alert">
      <b>{comboLabel(keysClash.combo, mac)}</b> already runs {describe(keysClash.who, catalog)}.
      <button class="take" onmousedown={(e) => e.preventDefault()} onclick={takeKeys}>Use it here instead</button>
    </p>
  {/if}
  {#if browserOnly}<p class="note">Desktop app only: a browser keeps {comboLabel(shortcut.keys, mac)} for itself</p>{/if}

  <div class="options">
    <span class="with">Starts with</span>
    {#each set as [id, value] (id)}
      {@const o = known(id)}
      <span class="opt" class:unknown={!o}>
        <span class="name" title={o?.hint}>{o?.label ?? id}</span>
        {#if !o}
          <span class="val" title="This version of CaveCAD does not have this option. It is kept as it is.">{String(value)}</span>
        {:else if o.kind === 'choice'}
          <select value={String(value)} aria-label={o.label} onchange={(e) => setOption(id, e.currentTarget.value)}>
            {#if !o.choices.some((c) => c.value === value)}<option value={String(value)}>{String(value)} (not in this version)</option>{/if}
            {#each grouped(o) as g}
              {#if g.group}
                <optgroup label={g.group}>{#each g.items as c}<option value={c.value}>{c.label}</option>{/each}</optgroup>
              {:else}
                {#each g.items as c}<option value={c.value}>{c.label}</option>{/each}
              {/if}
            {/each}
          </select>
        {:else if o.kind === 'toggle'}
          <span class="seg" role="group" aria-label={o.label}>
            <button class:pressed={value === true} aria-pressed={value === true} onclick={() => setOption(id, true)}>On</button>
            <button class:pressed={value === false} aria-pressed={value === false} onclick={() => setOption(id, false)}>Off</button>
          </span>
        {:else if o.kind === 'range'}
          <input type="range" min={o.min} max={o.max} step={o.step} value={Number(value)} aria-label={o.label} oninput={(e) => setOption(id, Number(e.currentTarget.value))} />
          <span class="val">{valueLabel(o, value)}</span>
        {:else}
          <input class="words" type="text" value={String(value)} placeholder={o.placeholder ?? ''} maxlength="200" aria-label={o.label} onchange={(e) => setOption(id, e.currentTarget.value)} />
        {/if}
        <button class="icon" title="Do not set {o?.label ?? id}" aria-label="Do not set {o?.label ?? id}" onclick={() => dropOption(id)}><X size={13} /></button>
      </span>
    {/each}
    {#if unset.length}
      <label class="add">
        <Plus size={13} />
        <select aria-label="Set an option" value="" onchange={(e) => { const o = known(e.currentTarget.value); if (o) setOption(o.id, firstValue(o)); e.currentTarget.value = ''; }}>
          <option value="">{set.length ? 'Another option' : 'Set an option'}</option>
          {#each unset as o}<option value={o.id}>{o.label}</option>{/each}
        </select>
      </label>
    {:else if !set.length}
      <span class="none">no options</span>
    {/if}
  </div>

  <p class="says">
    {#if untriggered}
      <b>No way to run it yet</b>
    {:else}
      To run <b>{describe(shortcut, catalog)}</b>: {how}.
    {/if}
  </p>
</div>

<style>
  .card { border-bottom: 1px solid var(--line); padding: 10px 14px; display: flex; flex-direction: column; gap: 8px; background: var(--panel); }
  .card.untriggered { background: var(--bg); }
  .triggers { display: flex; align-items: flex-end; gap: 10px; }
  .field { display: flex; flex-direction: column; gap: 3px; font-size: var(--small, 11px); color: var(--muted); }
  .or { font-size: var(--small, 12px); color: var(--dim); padding-bottom: 7px; }
  .grow { flex: 1; }
  .alias { width: 9.5em; font-family: var(--mono); font-size: 15px; font-weight: 600; letter-spacing: 0.04em; padding: 5px 8px; border: 1px solid var(--line); border-radius: var(--sq, 6px); background: var(--field); color: var(--text-strong); text-transform: uppercase; }
  .alias::placeholder { font-weight: 400; letter-spacing: 0; text-transform: none; color: var(--dim); }
  .alias.bad { border-color: var(--danger); outline-color: var(--danger); }
  .keys { display: flex; align-items: center; gap: 2px; }
  .recorder { display: inline-flex; align-items: center; gap: 6px; min-width: 9.5em; height: 31px; padding: 0 10px; font-size: var(--fs, 13px); border: 1px solid var(--line); border-radius: var(--sq, 6px); background: var(--field); color: var(--text); cursor: pointer; }
  .recorder.empty { color: var(--dim); border-style: dashed; }
  .recorder.recording { border-color: var(--accent); background: var(--accent-bg); color: var(--text-strong); }
  .recorder small { color: var(--muted); font-size: var(--small, 11px); }
  kbd { font-family: var(--mono); font-size: 14px; font-weight: 600; color: var(--text-strong); }
  .origin { font-size: var(--small, 11px); color: var(--dim); padding-bottom: 8px; white-space: nowrap; }
  .origin.mine { color: var(--accent); }
  .icon { display: inline-grid; place-items: center; width: 28px; height: 28px; padding: 0; border: 0; border-radius: var(--sq, 6px); background: none; color: var(--muted); cursor: pointer; }
  .icon:hover { background: var(--panel-2); color: var(--text); }
  .icon.danger:hover { color: var(--danger); }
  .err { margin: 0; font-size: var(--small, 12px); color: var(--danger); display: flex; align-items: center; gap: 8px; flex-wrap: wrap; }
  .take { font-size: var(--small, 12px); padding: 2px 8px; border: 1px solid var(--line); border-radius: var(--sq, 6px); background: var(--panel-2); color: var(--text); cursor: pointer; }
  .note { margin: 0; font-size: var(--small, 12px); color: var(--warn); }
  .options { display: flex; align-items: center; flex-wrap: wrap; gap: 6px; font-size: var(--fs, 13px); }
  .with { font-size: var(--small, 11px); color: var(--muted); margin-right: 2px; }
  .opt { display: inline-flex; align-items: center; gap: 6px; padding: 2px 2px 2px 8px; border: 1px solid var(--line); border-radius: var(--sq, 6px); background: var(--panel-2); min-height: 30px; }
  .opt.unknown { border-style: dashed; color: var(--muted); }
  .opt .name { font-size: var(--small, 12px); color: var(--muted); }
  .opt select, .opt .words { font: inherit; font-size: var(--fs, 13px); padding: 2px 4px; border: 1px solid var(--line); border-radius: var(--sq, 5px); background: var(--field); color: var(--text); max-width: 15em; }
  .opt input[type='range'] { width: 90px; }
  .val { font-size: var(--small, 12px); min-width: 4.5em; }
  .seg { display: inline-flex; border: 1px solid var(--line); border-radius: var(--sq, 5px); overflow: hidden; }
  .seg button { font-size: var(--small, 12px); padding: 2px 8px; border: 0; background: var(--field); color: var(--text); cursor: pointer; }
  .seg button + button { border-left: 1px solid var(--line); }
  .seg button.pressed { background: var(--accent); color: var(--on-accent); font-weight: 600; }
  .add { display: inline-flex; align-items: center; gap: 2px; color: var(--accent); border: 1px dashed var(--line); border-radius: var(--sq, 6px); padding: 0 6px; min-height: 30px; }
  .add select { font: inherit; font-size: var(--fs, 13px); border: 0; background: none; color: var(--accent); cursor: pointer; padding: 2px 0; }
  .none { font-size: var(--small, 12px); color: var(--dim); }
  .says { margin: 0; font-size: var(--small, 12px); color: var(--muted); }
  .says b { color: var(--text); font-weight: 600; }
</style>
