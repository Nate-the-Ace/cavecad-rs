<script lang="ts">
  // The Sheet panel tab's Map Style groups (mockup docs/prototypes/map-style-mockup.html): Style (preset, Save as preset,
  // paper, Colour or B&W printing). Each kind's look is its layer's, set in the Layers panel and on a picked layer
  // (lib/layer-props.ts; spec 2026-12-23-layers-design: the Kind group went). Map Style changes sheets only; each change is one undo step in Settings and the Sheet panel redraws (it listens to the ink).
  // Passage (fill mode, tint, strength, darker near walls, paper texture) and Overlaps (Gap, Dashed, Shadow, Covers, the
  // shadow's light and softness) set the sheet look (docs/prototypes/sheet-passage-mockup.html). Page (title block, north
  // arrow and scale bar styles, and Add profile / Add inset frames on the shown stored sheet) follows
  // docs/prototypes/sheet-layout-mockup.html. Ink sets hand ink on sheets (docs/prototypes/sheet-words-ink-mockup.html). Two short rows each, to fit the ribbon's fixed height.
  import { onMount } from 'svelte';
  import { ChartSpline, Copy, Ellipsis, Layers, PenTool, PictureInPicture2, Save, Scissors } from '@lucide/svelte';
  import { engine, engineLoaded, loadEngine, onPalette, type PageLook, type SheetLookPart } from '../lib/engine';
  import { sheet, setSheet, sheetInk, setSheetColour, sheetShown } from '../lib/sheet.svelte';
  import { changed } from '../lib/cave.svelte';
  import { pickFrame } from '../lib/viewframe.svelte';
  import { setShownPiece } from '../lib/sheet-export';
  import { FILL_MODES, LIGHT_DIRECTIONS, TEXTURES, isWash, nearestLight } from '../lib/sheet-look-options';
  import { mapStyleStore, saveOwnPreset } from '../lib/map-style.svelte';
  import { ownPresetFrom } from '../lib/map-style-presets';

  let { part }: { part: 'style' | 'passage' | 'overlaps' | 'page' | 'ink'; measure?: boolean } = $props();

  // bumped whenever the palette is resolved again (a style edit, undo, a cave opened or synced)
  let version = $state(0);
  onMount(() => {
    const off = onPalette(() => version++);
    if (!engineLoaded()) loadEngine().then(() => version++);
    return off;
  });

  const style = $derived.by(() => {
    void version;
    return engineLoaded() ? engine.mapStyle() : null;
  });

  const tell = (r: string) => r !== 'ok' && engine.log('warn', 'map style', r);

  function pickPreset(v: string) {
    if (v.startsWith('own:')) {
      const p = mapStyleStore.own[Number(v.slice(4))];
      if (p) tell(engine.applyOwnPreset({ base: p.base, paper: p.paper, parts: p.parts }));
    } else tell(engine.applyPreset(v));
  }

  // Save as preset: the preset row turns into a name box (Enter or Save keeps it, Escape puts it back)
  let naming = $state(false);
  let name = $state('');
  function startNaming() {
    name = '';
    naming = true;
  }
  function keepPreset() {
    const n = name.trim();
    if (!n || !style) return;
    saveOwnPreset(ownPresetFrom(n, { preset: style.preset, paper: style.paper, kinds: engine.mapStyleParts() }));
    naming = false;
  }
  const focus = (el: HTMLInputElement) => el.focus();

  // the sheet look (Passage and Overlaps): each change is one setting and one undo step, written on change so a drag is one
  const sl = $derived.by(() => {
    void version;
    if (!engineLoaded()) return null;
    try {
      return engine.sheetLook();
    } catch {
      return null;
    }
  });
  const setLook = (p: SheetLookPart, v: string) => tell(engine.setSheetLook(p, v));
  function pickFill(mode: string) {
    setLook('fill.mode', mode);
    // a wash turns the key on (Decision 4): the quick sheet's, and the shown stored sheet's key piece (one step in
    // Sheets); moving away from one leaves the key as the person set it
    if (!isWash(mode)) return;
    if (!sheet.key) setSheet({ key: true });
    const r = setShownPiece('key', true);
    if (r !== 'ok') tell(r);
  }
  // Page: the title block, north arrow and scale bar styles (one setting and one undo step each, in Settings)
  const page = $derived.by((): PageLook | null => {
    void version;
    if (!engineLoaded()) return null;
    try {
      return engine.pageLook();
    } catch {
      return null;
    }
  });
  const setPage = (p: keyof PageLook, v: string) => tell(engine.setPageLook(p, v));
  const TITLES: [PageLook['title'], string][] = [['boxed', 'Boxed'], ['banner', 'Banner'], ['minimal', 'Minimal']];
  const NORTHS: [PageLook['north'], string][] = [['arrow', 'Arrow'], ['rose', 'Compass rose'], ['minimal', 'Minimal']];
  const BARS: [PageLook['bar'], string][] = [['blocks', 'Blocks'], ['line', 'Line'], ['dual', 'Metres + feet']];
  /** Adds a profile or inset frame to the shown stored sheet (one undo step in Sheets) and picks it. */
  function addFrame(what: 'profile' | 'inset') {
    const id = sheetShown.id;
    if (!id) return;
    const r = what === 'profile' ? engine.sheetAddProfile(id, '') : engine.sheetAddInset(id);
    if (r.startsWith('error')) return engine.log('warn', 'sheet', r);
    changed();
    pickFrame(id, r);
  }
  const noFrames = 'Save the sheet first to add frames';
  const pct = (v: number | undefined) => Math.round((v ?? 0) * 100);
  type InkPart = 'wobble' | 'swell' | 'taper';
  const INK_SLIDERS: { k: InkPart; label: string; tip: string }[] = [
    { k: 'wobble', label: 'Wobble', tip: 'How much lines wobble' },
    { k: 'swell', label: 'Swell', tip: 'How much lines swell and thin' },
    { k: 'taper', label: 'Taper', tip: 'How much line ends taper' },
  ];
  type Switch = 'gap' | 'dashed' | 'shadow' | 'covers';
  const SWITCHES: { k: Switch; label: string; tip: string; icon: typeof Scissors }[] = [
    { k: 'gap', label: 'Gap', tip: 'Gap: the lower walls break where the upper passage crosses', icon: Scissors },
    { k: 'dashed', label: 'Dashed', tip: 'Dashed: the lower walls dashed and lighter under the upper passage', icon: Ellipsis },
    { k: 'shadow', label: 'Shadow', tip: 'Shadow: a soft shadow under the upper passage', icon: Copy },
    { k: 'covers', label: 'Covers', tip: 'Covers: the upper fill hides the lower one', icon: Layers },
  ];
</script>

{#if part === 'style'}
  <div class="col">
    <div class="row">
      {#if naming}
        <input class="nm" type="text" bind:value={name} maxlength="40" placeholder="Preset name" aria-label="Preset name" use:focus onkeydown={(e) => (e.key === 'Enter' ? keepPreset() : e.key === 'Escape' && (naming = false))} />
        <button class="ib" title="Save as preset" disabled={!name.trim()} onclick={keepPreset}><Save size={16} strokeWidth={1.6} /></button>
      {:else}
        <select class="preset" value={style?.preset ?? ''} onchange={(e) => pickPreset(e.currentTarget.value)} aria-label="Map style" title="Map style">
          {#each style?.presets ?? [] as p}<option value={p}>{p}{p === style?.preset && style?.changed ? ' (changed)' : ''}</option>{/each}
          {#if mapStyleStore.own.length}
            <option disabled>──────</option>
            {#each mapStyleStore.own as p, i}<option value={`own:${i}`}>{p.name}</option>{/each}
          {/if}
        </select>
        <button class="ib" title="Save as preset" onclick={startNaming}><Save size={16} strokeWidth={1.6} /></button>
      {/if}
    </div>
    <div class="row">
      <span class="lbl">Paper</span>
      <input type="color" class="sw" value={style?.paper ?? '#ffffff'} onchange={(e) => tell(engine.setPaper(e.currentTarget.value))} title="Paper colour" aria-label="Paper colour" />
      <span class="seg" role="group" aria-label="Print in">
        <button class:on={sheetInk.colour} aria-pressed={sheetInk.colour} onclick={() => setSheetColour(true)}>Colour</button>
        <button class:on={!sheetInk.colour} aria-pressed={!sheetInk.colour} onclick={() => setSheetColour(false)}>B&amp;W</button>
      </span>
    </div>
  </div>
{:else if part === 'passage'}
  {@const none = !sl || sl.fillMode === 'none'}
  <div class="col">
    <div class="row">
      <select class="fill" value={sl?.fillMode ?? 'none'} disabled={!sl} onchange={(e) => pickFill(e.currentTarget.value)} title="Fill" aria-label="Fill">
        {#each FILL_MODES as [v, t]}<option value={v}>{t}</option>{/each}
      </select>
      <input type="color" class="sw" value={sl?.fillColor ?? '#e7dcc3'} disabled={sl?.fillMode !== 'flat'} onchange={(e) => setLook('fill.color', e.currentTarget.value)} title="Tint" aria-label="Tint" />
      <input type="range" min="10" max="100" step="5" value={pct(sl?.fillOpacity)} disabled={none} onchange={(e) => setLook('fill.opacity', String(Number(e.currentTarget.value) / 100))} title={`Fill strength ${pct(sl?.fillOpacity)} %`} aria-label="Fill strength" />
    </div>
    <div class="row">
      <span class="lbl">Walls</span>
      <input type="range" min="0" max="100" step="5" value={pct(sl?.edge)} disabled={none} onchange={(e) => setLook('fill.edge', String(Number(e.currentTarget.value) / 100))} title={`Darker near walls ${pct(sl?.edge)} %`} aria-label="Darker near walls" />
      <select class="tex" value={sl?.texture ?? 'none'} disabled={!sl} onchange={(e) => setLook('texture', e.currentTarget.value)} title="Texture" aria-label="Texture">
        {#each TEXTURES as [v, t]}<option value={v}>{t}</option>{/each}
      </select>
    </div>
  </div>
{:else if part === 'page'}
  <div class="ovl">
    <div class="col">
      <div class="row">
        <span class="lbl pl">Title</span>
        <select class="ttl" value={page?.title ?? 'boxed'} disabled={!page} onchange={(e) => setPage('title', e.currentTarget.value)} title="Title block" aria-label="Title block">
          {#each TITLES as [v, t]}<option value={v}>{t}</option>{/each}
        </select>
      </div>
      <div class="row">
        <span class="lbl pl">North</span>
        <select class="nth" value={page?.north ?? 'arrow'} disabled={!page} onchange={(e) => setPage('north', e.currentTarget.value)} title="North arrow" aria-label="North arrow">
          {#each NORTHS as [v, t]}<option value={v}>{t}</option>{/each}
        </select>
        <select class="bar" value={page?.bar ?? 'blocks'} disabled={!page} onchange={(e) => setPage('bar', e.currentTarget.value)} title="Scale bar" aria-label="Scale bar">
          {#each BARS as [v, t]}<option value={v}>{t}</option>{/each}
        </select>
      </div>
    </div>
    <button class="tg big" disabled={!sheetShown.id} title={sheetShown.id ? 'Add a profile frame' : noFrames} onclick={() => addFrame('profile')}><ChartSpline size={20} strokeWidth={1.6} /><span>Profile</span></button>
    <button class="tg big" disabled={!sheetShown.id} title={sheetShown.id ? 'Add an inset map' : noFrames} onclick={() => addFrame('inset')}><PictureInPicture2 size={20} strokeWidth={1.6} /><span>Inset</span></button>
  </div>
{:else if part === 'ink'}
  {@const on = !!sl?.ink.on}
  <div class="ovl">
    <button class="tg big" class:on aria-pressed={on} disabled={!sl} title="Hand ink on sheets" onclick={() => setLook('ink.on', on ? '0' : '1')}><PenTool size={20} strokeWidth={1.6} /><span>Hand ink</span></button>
    <div class="col">
      {#each [INK_SLIDERS.slice(0, 1), INK_SLIDERS.slice(1)] as row}
        <div class="row">
          {#each row as s (s.k)}
            {@const v = pct(sl?.ink[s.k] ?? 0.5)}
            <span class="lbl">{s.label}</span>
            <input type="range" class="ink" min="0" max="100" step="5" value={v} disabled={!on} onchange={(e) => setLook(`ink.${s.k}`, String(Number(e.currentTarget.value) / 100))} title={`${s.tip} ${v} %`} aria-label={s.label} />
          {/each}
        </div>
      {/each}
    </div>
  </div>
{:else if part === 'overlaps'}
  {@const shadow = !!sl?.overlap.shadow}
  <div class="ovl">
    {#each SWITCHES as s (s.k)}
      {@const on = !!sl?.overlap[s.k]}
      {@const Icon = s.icon}
      <button class="tg" class:on aria-pressed={on} disabled={!sl} title={s.tip} onclick={() => setLook(`overlap.${s.k}`, on ? '0' : '1')}><Icon size={20} strokeWidth={1.6} /><span>{s.label}</span></button>
    {/each}
    <div class="col">
      <div class="row">
        <span class="lbl">Light</span>
        <select class="light" value={String(nearestLight(sl?.overlap.light ?? 315))} disabled={!shadow} onchange={(e) => setLook('overlap.light', e.currentTarget.value)} title="Light comes from" aria-label="Light comes from">
          {#each LIGHT_DIRECTIONS as [d, t]}<option value={String(d)}>{t}</option>{/each}
        </select>
      </div>
      <div class="row">
        <span class="lbl">Soft</span>
        <input type="range" min="1" max="12" step="1" value={sl?.overlap.soft ?? 5} disabled={!shadow} onchange={(e) => setLook('overlap.soft', e.currentTarget.value)} title={`Shadow softness ${sl?.overlap.soft ?? 5}`} aria-label="Shadow softness" />
      </div>
    </div>
  </div>
{/if}

<style>
  .col { display: flex; flex-direction: column; justify-content: center; gap: 4px; height: var(--ribbon-body); padding: 0 4px; font-size: 12px; overflow: hidden; }
  .row { display: flex; align-items: center; gap: 5px; height: 24px; color: var(--text); white-space: nowrap; }
  .lbl { color: var(--muted); font-size: 11px; }
  select, input[type='text'] { height: 24px; box-sizing: border-box; padding: 0 5px; background: var(--panel-2); color: var(--text); border: 1px solid var(--line); border-radius: var(--radius); font: inherit; }
  .preset, .nm { width: 170px; }
  .ink { width: 70px; }
  .fill { width: 120px; }
  .tex { width: 110px; }
  .light { width: 104px; }
  .pl { width: 32px; }
  .ttl { width: 160px; }
  .nth { width: 78px; }
  .bar { width: 78px; }
  .tg.big { width: 58px; }
  select:disabled, input:disabled { opacity: 0.4; cursor: default; }
  .ovl { display: flex; align-items: center; gap: 2px; height: var(--ribbon-body); padding: 0 4px; overflow: hidden; }
  .ovl .col { padding-left: 6px; }
  .tg { display: inline-flex; flex-direction: column; align-items: center; justify-content: center; gap: 3px; width: 52px; height: calc(var(--ribbon-body) - 1px); box-sizing: border-box; padding: 0; border: 1px solid transparent; border-radius: var(--radius); background: none; color: var(--text); font: inherit; font-size: 11px; cursor: pointer; }
  .tg:hover:not(:disabled) { background: var(--panel-2); }
  .tg:disabled { opacity: 0.45; cursor: default; }
  .tg.on { border-color: var(--accent); background: var(--accent-bg); }
  input[type='range'] { width: 84px; accent-color: var(--accent); }
  .sw { width: 24px; height: 24px; box-sizing: border-box; padding: 0; border: 1px solid var(--line); border-radius: var(--radius); background: none; cursor: pointer; }
  input[type='color'].sw { -webkit-appearance: none; appearance: none; }
  input[type='color'].sw::-webkit-color-swatch-wrapper { padding: 0; }
  input[type='color'].sw::-webkit-color-swatch { border: none; border-radius: 3px; }
  .ib { display: inline-flex; align-items: center; justify-content: center; width: 26px; height: 24px; box-sizing: border-box; padding: 0; border: 1px solid var(--line); border-radius: var(--radius); background: var(--panel-2); color: var(--text); cursor: pointer; font: inherit; font-size: 11px; }
  .ib:hover:not(:disabled) { background: var(--hover, var(--panel-2)); }
  .ib:disabled { opacity: 0.4; cursor: default; }
  .seg { display: inline-flex; height: 24px; box-sizing: border-box; border: 1px solid var(--line); border-radius: var(--radius); overflow: hidden; }
  .seg button { padding: 0 8px; border: 0; background: none; color: var(--muted); font: inherit; font-size: 12px; cursor: pointer; }
  .seg button.on { background: var(--accent-bg); color: var(--text); }
</style>
