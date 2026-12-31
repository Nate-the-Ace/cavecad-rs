<script lang="ts">
  // Typed aliases, beside the cursor (the way AutoCAD's Dynamic Input shows a command as it is typed). Letters typed
  // anywhere that is not a field open a small box at the pointer with what was typed and the aliases it could be;
  // Enter or Space runs the one on top (Up and Down choose another), Escape or Backspace past the start drops it.
  // With nothing typed, Up brings back earlier commands one by one, as in a terminal (Down comes forward again).
  // With nothing typed and no tool running, Space or Enter runs the last function again. Key combinations
  // (Ctrl+Shift+W, F8) run their shortcut at once. Only CaveCAD's own functions run from here: there is no command
  // line, and nothing typed is ever a coordinate or a generic CAD command.
  import { onMount } from 'svelte';
  import { aliases } from '../lib/aliases.svelte';
  import { DEFAULTS, MAX_TYPED, parseHistory, recall, remember, candidates, comboLabel, comboOf, describe, effective, isNameShortcut, matchKeys, nameShortcuts, type FunctionDef, type Shortcut } from '../lib/aliases.ts';
  import { buildCatalog } from '../lib/function-catalog.ts';
  import { optionsFor } from '../lib/commands.ts';
  import { cave } from '../lib/cave.svelte';
  import { engine, loadEngine } from '../lib/engine';
  import { fillDefs } from '../lib/fills';
  import { PANELS } from '../lib/workspace.svelte';
  import { shelf } from '../lib/shelf.svelte';
  import { surface } from '../lib/surface.svelte';
  import { cancelPending, confirmPending, pendingReady, repeatLast, runShortcut, selectedCount } from '../lib/run-function';
  import { pending, stopWaiting } from '../lib/pending.svelte';
  import { cancelPlacement } from '../lib/placing';
  import { cycle } from '../lib/cycle.svelte';
  import { copyOp } from '../lib/view-clip.svelte';
  import { account } from '../lib/account.svelte';
  import { mayOpenPanel } from '../lib/run-function';
  import { cursorNote } from '../lib/cursor-note.svelte';

  const mac = typeof navigator !== 'undefined' && /Mac|iPhone|iPad/.test(navigator.platform);
  /** How many aliases the box lists at once. */
  const SHOWN = 6;
  /**
   * Combinations the panels already act on themselves (undo in the panel in use, copy and paste through the
   * clipboard, select all, delete, snap). While one still runs its shipped function it is left to them, so it is not
   * done twice; given to another function by the person, it runs from here.
   */
  const NATIVE = new Map(DEFAULTS.filter((s) => ['d.undo', 'd.redo', 'd.copy', 'd.paste', 'd.selectall', 'd.delete', 'd.snap'].includes(s.id)).map((s) => [s.keys, s.fn]));

  /** The panel-handled functions that are run from here when the keyboard is on no panel (copy, paste and select all are heard by the window itself). */
  const UNHEARD = new Set(['edit.undo', 'edit.redo', 'edit.delete', 'snap.toggle']);

  let typed = $state('');
  let chosen = $state(0);
  let at = $state({ x: 0, y: 0 });
  let said = $state('');
  let saidTimer = 0;
  let known = false; // the pointer has been seen
  let catalog = $state.raw<FunctionDef[]>([]);

  // What was typed and run before, for the Up arrow (as in a terminal). Kept on this device only.
  const HISTORY_KEY = 'cavecad.aliasHistory';
  let history = ((): string[] => {
    try {
      return parseHistory(localStorage.getItem(HISTORY_KEY));
    } catch {
      return [];
    }
  })();
  /** How far back the Up arrow has gone (0: not looking back, the box holds what is being typed). */
  let back = $state(0);
  function keepHistory(entry: string) {
    history = remember(history, entry);
    try {
      localStorage.setItem(HISTORY_KEY, JSON.stringify(history));
    } catch {
      // private window: lasts until the page closes
    }
  }
  /** Steps through earlier commands: `by` 1 goes back, -1 comes forward (past the newest, the box empties). */
  function look(by: number) {
    back = Math.max(0, Math.min(history.length, back + by));
    typed = recall(history, back);
    chosen = 0;
    said = '';
  }

  const list = $derived(effective(aliases.stored));
  /** Every function by its own full name: typing the whole name runs it. */
  const names = $derived(nameShortcuts(catalog));
  const offered = $derived(candidates(list, typed, names));
  const open = $derived(typed !== '');
  /** What the waiting command says beside the cursor: what it needs, how much is selected, and how to carry on. */
  const waiting = $derived.by(() => {
    if (!pending.shortcut) return null;
    void cave.version;
    const n = selectedCount();
    return { name: pending.name, ask: pending.ask, n, ready: pendingReady() };
  });

  // The functions by name: read once the engine is up, and again when who this is changes (a member has more panels).
  // A panel this person may not have is not listed, so it is neither offered nor run by its name.
  let builtFor = '';
  $effect(() => {
    const who = `${account.phase}:${account.member?.role ?? ''}`;
    if (catalog.length && who === builtFor) return;
    loadEngine().then(() => {
      builtFor = who;
      catalog = buildCatalog({ lineGroups: engine.drawToolGroups(), fills: fillDefs(), customFills: engine.patternLibrary().fills.map((f) => f.name), symbols: engine.symbols(), panels: Object.entries(PANELS).filter(([id]) => mayOpenPanel(id)).map(([id, p]) => ({ id, title: p.title })), optionsFor, show: (d, v) => (d.kind === 'range' ? d.show(v, cave.units) : String(v)) });
    });
  });

  // a tool picked from the ribbon while a command waits takes its place (clicks draw again, not select); so does the
  // same job done another way (the ribbon's Join, Freeze, Delete or Copy): an edit, or the Copy command starting
  $effect(() => {
    if (pending.shortcut && (cave.tool || cave.version !== pending.version || copyOp.on)) stopWaiting();
  });

  // a tool picked while a vertex from a grip's menu is still following the pointer drops that vertex too
  $effect(() => {
    if (cave.tool) cancelPlacement();
  });

  /** True while typing belongs to something else: a field, or a window over the app. */
  function elsewhere(e: KeyboardEvent): boolean {
    const t = e.target as HTMLElement | null;
    if (t && (t.isContentEditable || /^(input|textarea|select)$/i.test(t.tagName))) return true;
    if (aliases.open || shelf.open || cave.newDialog || surface.dialog) return true;
    return !!document.querySelector('[role="dialog"][aria-modal="true"], [data-account-gate], [role="menu"]');
  }

  /**
   * True when Enter, Space and the arrows belong to where the keyboard is, not to the cursor box: a button or list
   * with the focus, the selection-cycle list while it is open, and the panels that use those keys themselves (the
   * Device Capture panel takes a shot on Space, Scans closes an outline on Enter: both are `.panel` regions. Not
   * every `region`: the dock wraps each group of panels in one, the Map's included).
   */
  function theirKeys(e: KeyboardEvent): boolean {
    if (cycle.open) return true;
    return !!(e.target as HTMLElement | null)?.closest?.('button, a, [role="button"], [role="option"], [role="listbox"], [role="tab"], [role="slider"], .panel[role="region"]');
  }

  function tell(message: string) {
    said = message;
    clearTimeout(saidTimer);
    if (message) saidTimer = window.setTimeout(() => (said = ''), 3200);
  }
  // words said from elsewhere (a shortcut's Layer the cave does not have)
  $effect(() => {
    if (cursorNote.n) tell(cursorNote.text);
  });

  function run(s: Shortcut | undefined) {
    const was = typed;
    typed = '';
    chosen = 0;
    back = 0;
    if (!s) return tell(`No function or alias ${was}. View → Aliases lists them.`);
    keepHistory(s.alias);
    tell(runShortcut(s));
  }

  function take(e: KeyboardEvent) {
    e.preventDefault();
    e.stopPropagation();
  }

  function onkeydown(e: KeyboardEvent) {
    if (e.isComposing || e.defaultPrevented || elsewhere(e)) return; // (a key something earlier already used is not used twice)
    // Escape drops a point being placed from a grip's menu, wherever the keyboard is (the click on the menu took it off the view)
    if (e.key === 'Escape' && !open && cancelPlacement()) return take(e);
    const mods = e.metaKey || e.ctrlKey || e.altKey;

    // a key combination runs its shortcut at once
    const combo = comboOf(e, mac);
    if (combo && (mods || /^F\d+$/.test(combo) || !/^.$/.test(combo.replace(/^Shift\+/, '')))) {
      const s = matchKeys(list, combo);
      // a combination a panel acts on itself is left to it, unless the keyboard is on no panel at all (the page body,
      // after a click on a menu or a button that has gone): then nothing would hear it, so it runs from here
      const unheard = e.target === document.body && UNHEARD.has(s?.fn ?? '');
      if (s && (NATIVE.get(combo) !== s.fn || unheard)) {
        take(e);
        typed = '';
        tell(runShortcut(s));
        return;
      }
    }
    if (mods) return;

    if (open) {
      if (e.key === 'Escape') return (take(e), (typed = ''), (chosen = 0), (back = 0));
      if (e.key === 'Backspace') return (take(e), (typed = typed.slice(0, -1)), (chosen = 0), (back = 0));
      // looking back through earlier commands: Up goes further back, Down comes forward again
      if (back && e.key === 'ArrowUp') return (take(e), look(1));
      if (back && e.key === 'ArrowDown') return (take(e), look(-1));
      if (e.key === 'Enter' || e.key === ' ') return (take(e), run(offered[chosen]));
      if (e.key === 'ArrowDown') return (take(e), (chosen = Math.min(chosen + 1, Math.min(offered.length, SHOWN) - 1)));
      if (e.key === 'ArrowUp') return (take(e), (chosen = Math.max(chosen - 1, 0)));
      if (e.key === 'Tab') return (take(e), offered[chosen] && (typed = offered[chosen].alias), (chosen = 0));
    } else if (pending.shortcut && (e.key === 'Enter' || e.key === ' ' || e.key === 'Escape')) {
      // a command is waiting for its objects: Enter or Space carries it out on what is selected, Escape drops it
      if (e.key !== 'Escape' && theirKeys(e)) return;
      take(e);
      if (e.key === 'Escape') return (cancelPending(), tell(''));
      return tell(confirmPending());
    } else if (e.key === 'ArrowUp' && history.length) {
      // nothing typed: Up brings back the last command run, as in a terminal (a list or button with the focus keeps its own arrows)
      if (theirKeys(e)) return;
      take(e);
      return look(1);
    } else if ((e.key === 'Enter' || e.key === ' ') && !cave.tool) {
      // nothing typed, nothing running: the last function again (a button with the focus keeps its own Space and Enter)
      if (theirKeys(e)) return;
      take(e);
      return tell(repeatLast());
    }

    // a letter starts or carries on an alias; a digit only carries one on
    if (e.key.length === 1 && (/[a-z]/i.test(e.key) || (open && /[0-9]/.test(e.key))) && typed.length < MAX_TYPED) {
      take(e);
      typed += e.key.toUpperCase();
      chosen = 0;
      back = 0;
      said = '';
    }
  }

  function onpointermove(e: PointerEvent) {
    at = { x: e.clientX, y: e.clientY };
    known = true;
  }

  onMount(() => {
    // capture: typing is taken before a panel's own key handling sees it, so a letter never also acts there
    window.addEventListener('keydown', onkeydown, { capture: true });
    window.addEventListener('pointermove', onpointermove, { passive: true });
    window.addEventListener('pointerdown', onpointermove, { passive: true });
    return () => {
      window.removeEventListener('keydown', onkeydown, { capture: true });
      window.removeEventListener('pointermove', onpointermove);
      window.removeEventListener('pointerdown', onpointermove);
      clearTimeout(saidTimer);
    };
  });

  // beside the pointer, kept on the screen; in the middle when the pointer has not been seen yet
  let boxW = $state(0);
  let boxH = $state(0);
  const place = $derived.by(() => {
    const vw = typeof window === 'undefined' ? 0 : window.innerWidth;
    const vh = typeof window === 'undefined' ? 0 : window.innerHeight;
    const p = known ? at : { x: vw / 2, y: vh / 2 };
    return { x: Math.max(4, Math.min(p.x + 18, vw - boxW - 4)), y: Math.max(4, Math.min(p.y + 22, vh - boxH - 4)) };
  });
</script>

{#if open || said || waiting}
  <div class="dyn" role="status" aria-live="polite" style:left="{place.x}px" style:top="{place.y}px" bind:clientWidth={boxW} bind:clientHeight={boxH}>
    {#if open}
      <div class="typed"><span>{typed}</span><i></i>{#if back}<small>{back} back · ↑↓</small>{/if}</div>
      {#if offered.length}
        <ul>
          {#each offered.slice(0, SHOWN) as s, i (s.id)}
            <li class:on={i === chosen} class:name={isNameShortcut(s)}>
              <b>{s.alias}</b>
              <span>{catalog.length ? describe(s, catalog) : s.fn}</span>
              {#if s.keys}<kbd>{comboLabel(s.keys, mac)}</kbd>{/if}
            </li>
          {/each}
          {#if offered.length > SHOWN}<li class="more">{offered.length - SHOWN} more…</li>{/if}
        </ul>
      {:else}
        <p class="none">No function or alias starts with {typed}</p>
      {/if}
    {:else if said}
      <p class="said">{said}</p>
    {:else if waiting}
      <p class="wait"><b>{waiting.name}</b> {waiting.ask}</p>
      <p class="keys">{waiting.n ? `${waiting.n} selected · ` : ''}{waiting.ready ? 'Enter or Space to carry on' : 'click to select'} · Esc cancels</p>
    {/if}
  </div>
{/if}

<style>
  .dyn { position: fixed; z-index: 45; pointer-events: none; min-width: 120px; max-width: 420px; background: var(--panel); color: var(--text); border: 1px solid var(--accent); border-radius: var(--sq, 6px); box-shadow: 0 6px 20px rgba(0, 0, 0, 0.35); font-size: var(--fs, 13px); overflow: hidden; }
  .typed { display: flex; align-items: center; padding: 4px 8px; font-family: var(--mono); font-size: 15px; font-weight: 600; letter-spacing: 0.04em; color: var(--text-strong); background: var(--accent-bg); }
  .typed small { margin-left: auto; padding-left: 12px; font-family: system-ui, sans-serif; font-size: var(--small, 11px); font-weight: 400; letter-spacing: 0; color: var(--muted); }
  .typed i { width: 1px; height: 1.1em; margin-left: 1px; background: var(--text-strong); animation: blink 1s steps(1) infinite; }
  @keyframes blink { 50% { opacity: 0; } }
  ul { list-style: none; margin: 0; padding: 3px; }
  li { display: flex; align-items: baseline; gap: 8px; padding: 2px 6px; border-radius: var(--sq, 4px); white-space: nowrap; }
  li.on { background: var(--accent); color: #fff; }
  li b { font-family: var(--mono); min-width: 3.2em; }
  li.name b { font-weight: 500; }
  li span { flex: 1; overflow: hidden; text-overflow: ellipsis; color: var(--muted); }
  li.on span { color: #fff; }
  li kbd { font-family: var(--mono); font-size: var(--small, 11px); color: var(--dim); }
  li.on kbd { color: #fff; }
  li.more { color: var(--dim); font-size: var(--small, 12px); }
  .none, .said { margin: 0; padding: 5px 8px; color: var(--muted); }
  .said { color: var(--text); }
  .wait { margin: 0; padding: 5px 8px 1px; color: var(--text); white-space: nowrap; }
  .wait b { color: var(--text-strong); margin-right: 4px; }
  .keys { margin: 0; padding: 0 8px 5px; font-size: var(--small, 11px); color: var(--muted); white-space: nowrap; }
</style>
