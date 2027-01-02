<script lang="ts">
  // The right-click menu (see lib/context-menu.svelte.ts): whatever list was opened, at the pointer, kept on
  // screen (a menu taller than the window scrolls). A line with `items` opens a submenu beside it, also kept on
  // screen. Arrow keys move through a menu, Right opens a submenu, Left goes back, Enter runs, Escape or a press
  // outside closes it.
  import { tick } from 'svelte';
  import { Check, ChevronRight } from '@lucide/svelte';
  import { closeContextMenu, contextMenu, suppressPageMenu, type MenuEntry } from '../lib/context-menu.svelte';

  type Action = Extract<MenuEntry, { run: () => void }>;
  type Sub = Extract<MenuEntry, { items: MenuEntry[] }>;

  let box = $state<HTMLDivElement>();
  let w = $state(0);
  let h = $state(0);
  let subBox = $state<HTMLDivElement>();
  let sw = $state(0);
  let sh = $state(0);
  /** The open submenu: its line's place in the menu and that line's box on screen. */
  let sub = $state<{ at: number; rect: DOMRect } | null>(null);

  const isAction = (it: MenuEntry): it is Action => it !== 'separator' && 'run' in it;
  const isSub = (it: MenuEntry): it is Sub => it !== 'separator' && 'items' in it;
  const subItems = $derived.by(() => {
    const it = sub ? contextMenu.items[sub.at] : undefined;
    return it && isSub(it) ? it.items : [];
  });

  // the first action takes the keyboard, so arrows and Enter work at once; a new menu has no submenu open
  $effect(() => {
    if (!contextMenu.open) return;
    void contextMenu.items;
    sub = null;
    void tick().then(() => box?.querySelector<HTMLButtonElement>('button:not([disabled])')?.focus());
  });

  function pick(it: MenuEntry) {
    if (!isAction(it) || it.disabled) return;
    closeContextMenu();
    it.run();
  }

  function openSub(at: number, el: HTMLElement, focus = false) {
    const it = contextMenu.items[at];
    if (!isSub(it) || it.disabled) return;
    sub = { at, rect: el.getBoundingClientRect() };
    if (focus) void tick().then(() => subBox?.querySelector<HTMLButtonElement>('button:not([disabled])')?.focus());
  }

  function closeSub(refocus: boolean) {
    const at = sub?.at;
    sub = null;
    if (refocus && at !== undefined) box?.querySelector<HTMLButtonElement>(`button[data-at="${at}"]`)?.focus();
  }

  // the submenu sits right of its line, or left of the menu when the window has no room; never off the bottom
  const subLeft = $derived.by(() => {
    if (!sub) return 0;
    const right = sub.rect.right + 2;
    return right + sw + 4 <= innerWidth ? right : Math.max(4, sub.rect.left - sw - 2);
  });
  const subTop = $derived(sub ? Math.max(4, Math.min(sub.rect.top - 5, innerHeight - sh - 4)) : 0);

  function keys(e: KeyboardEvent) {
    if (!contextMenu.open) return;
    const inSub = !!subBox && subBox.contains(document.activeElement);
    if (e.key === 'Escape') {
      e.preventDefault();
      e.stopPropagation();
      if (inSub) closeSub(true);
      else closeContextMenu();
      return;
    }
    if (e.key === 'ArrowLeft' && inSub) {
      e.preventDefault();
      closeSub(true);
      return;
    }
    if (e.key === 'ArrowRight' && !inSub) {
      const el = document.activeElement as HTMLElement | null;
      const at = Number(el?.dataset?.at);
      if (el && box?.contains(el) && isSub(contextMenu.items[at] ?? 'separator')) {
        e.preventDefault();
        openSub(at, el, true);
      }
      return;
    }
    if (e.key !== 'ArrowDown' && e.key !== 'ArrowUp') return;
    e.preventDefault();
    const list = inSub ? subBox : box;
    const all = [...(list?.querySelectorAll<HTMLButtonElement>('button:not([disabled])') ?? [])];
    const at = all.indexOf(document.activeElement as HTMLButtonElement);
    const next = e.key === 'ArrowDown' ? (at + 1) % all.length : (at - 1 + all.length) % all.length;
    all[next]?.focus();
  }
</script>

<!-- this menu is the app's only right-click menu: a right click nothing answered gets no browser page menu either -->
<svelte:window onkeydown={keys} onresize={closeContextMenu} oncontextmenu={suppressPageMenu} />

{#snippet line(it: Action)}
  <button role={it.checked === undefined ? 'menuitem' : 'menuitemcheckbox'} aria-checked={it.checked} class:danger={it.danger} disabled={it.disabled} onclick={() => pick(it)}>
    <span>{#if it.checked}<Check size={13} /> {/if}{it.label}</span>{#if it.keys}<kbd>{it.keys}</kbd>{/if}
  </button>
{/snippet}

{#if contextMenu.open}
  <div class="veil" role="presentation" onpointerdown={closeContextMenu} oncontextmenu={(e) => { e.preventDefault(); closeContextMenu(); }}></div>
  <div
    class="menu menu-rows"
    role="menu"
    tabindex="-1"
    bind:this={box}
    bind:offsetWidth={w}
    bind:offsetHeight={h}
    style="left: {Math.max(4, Math.min(contextMenu.x, innerWidth - w - 4))}px; top: {Math.max(4, Math.min(contextMenu.y, innerHeight - h - 4))}px"
    oncontextmenu={(e) => e.preventDefault()}
  >
    {#each contextMenu.items as it, at}
      {#if it === 'separator'}
        <hr />
      {:else if 'heading' in it}
        <div class="heading">{it.heading}</div>
      {:else if isSub(it)}
        <button
          role="menuitem"
          aria-haspopup="menu"
          aria-expanded={sub?.at === at}
          class:open={sub?.at === at}
          data-at={at}
          disabled={it.disabled}
          onpointerenter={(e) => openSub(at, e.currentTarget)}
          onclick={(e) => openSub(at, e.currentTarget, true)}
        >
          <span>{it.label}</span><ChevronRight size={13} />
        </button>
      {:else}
        <!-- resting on a plain line closes an open submenu -->
        <div class="row" role="none" onpointerenter={() => sub && closeSub(false)}>{@render line(it)}</div>
      {/if}
    {/each}
  </div>
  {#if sub}
    <div
      class="menu sub menu-rows"
      role="menu"
      tabindex="-1"
      bind:this={subBox}
      bind:offsetWidth={sw}
      bind:offsetHeight={sh}
      style="left: {subLeft}px; top: {subTop}px"
      oncontextmenu={(e) => e.preventDefault()}
    >
      {#each subItems as it}
        {#if it === 'separator'}
          <hr />
        {:else if 'heading' in it}
          <div class="heading">{it.heading}</div>
        {:else if isAction(it)}
          {@render line(it)}
        {/if}
      {/each}
    </div>
  {/if}
{/if}

<style>
  .veil { position: fixed; inset: 0; z-index: 90; }
  .menu { -webkit-user-select: none; user-select: none; position: fixed; z-index: 91; min-width: 190px; max-height: calc(100vh - 8px); overflow-y: auto; padding: 4px; display: flex; flex-direction: column; background: var(--panel); border: 1px solid var(--line); border-radius: var(--radius); box-shadow: 0 6px 20px rgba(0, 0, 0, 0.35); }
  .menu.sub { z-index: 92; min-width: 160px; }
  .row { display: flex; flex-direction: column; }
  .menu button { display: flex; justify-content: space-between; align-items: center; gap: 18px; font: inherit; font-size: var(--fs, 13px); text-align: left; padding: 6px 10px; border: 0; border-radius: var(--sq, 4px); background: none; color: var(--text); cursor: pointer; flex-shrink: 0; }
  .menu button:hover, .menu button:focus-visible, .menu button.open { background: var(--panel-2); outline: none; }
  .menu button:disabled { opacity: 0.45; cursor: default; }
  .menu button.danger { color: var(--danger); }
  .heading { padding: 4px 10px 2px; font-size: var(--small, 11px); font-weight: 600; color: var(--muted); flex-shrink: 0; }
  kbd { font: inherit; font-size: var(--small, 11px); color: var(--muted); }
  hr { border: 0; border-top: 1px solid var(--line); margin: 4px 2px; flex-shrink: 0; }
</style>
