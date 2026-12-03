<script lang="ts">
  // The Sheets tab's groups: paper and scale, the title block's words, which pieces to show, and saving.
  import { onMount } from 'svelte';
  import { Download, Printer, FileImage, Grid3x3 } from '@lucide/svelte';
  import { cave } from '../lib/cave.svelte';
  import { engine, loadEngine, type SheetOptions } from '../lib/engine';
  import { choosePaper, followUnits, orderedScales, sheet, setSheet, sheetInk, setSheetColour } from '../lib/sheet.svelte';
  import { downloadSheet, printSheet } from '../lib/sheet-export';
  import { showPanel } from '../lib/workspace.svelte';
  import { grid, newSectionGrid, openGrid } from '../lib/section-grid.svelte';

  let { part }: { part: 'paper' | 'title' | 'pieces' | 'save' | 'sections' } = $props();
  let opts = $state<SheetOptions | null>(null);
  onMount(() => {
    loadEngine().then(() => {
      opts = engine.sheetOptions();
      showPanel('sheet');
    });
  });
  // the scales of the units the cave is shown in (and the one in use, whatever its kind)
  const scales = $derived(opts ? orderedScales(opts.scales, cave.units, sheet.feetPerInch) : []);
  const tell = (m: string) => engine.log('info', 'sheet', m);
  // the paper follows the units until one is picked
  $effect(() => followUnits(cave.units));
  /** A grid of every sketched station at the best fit, on this tab's paper; the Sheet panel shows its first sheet and its tab opens. */
  function newGrid() {
    const paper = opts?.papers[sheet.paper]?.name ?? '';
    const g = newSectionGrid(paper, cave.units === 'metric');
    if (g.startsWith('error')) return tell(g);
    // the Sheet panel shows its first sheet; a grid with no sections yet has none, so only its tab opens (to Pick stations)
    if (engine.sheetsList().some((d) => d.auto?.group === g)) grid.show = g;
    openGrid(g);
    showPanel('sheet');
  }
</script>

{#if part === 'paper'}
  <div class="col">
    <label class="row"><span class="name">Paper</span>
      <select value={sheet.paper} onchange={(e) => choosePaper(Number(e.currentTarget.value))} aria-label="Paper">
        {#each opts?.papers ?? [] as p, i}<option value={i}>{p.name}</option>{/each}
      </select>
    </label>
    <div class="row">
      <select value={sheet.turned} onchange={(e) => setSheet({ turned: Number(e.currentTarget.value) as 0 | 1 | 2 })} aria-label="Way up">
        <option value={2}>Best way up</option><option value={0}>Landscape</option><option value={1}>Portrait</option>
      </select>
      <select value={sheet.feetPerInch} onchange={(e) => setSheet({ feetPerInch: Number(e.currentTarget.value) })} aria-label="Scale">
        <option value={0}>Scale: best fit</option>
        {#each scales as s}<option value={s.feet_per_inch}>{s.label}</option>{/each}
      </select>
    </div>
  </div>
{:else if part === 'title'}
  <div class="col wide">
    <label class="row"><span class="name">Name</span><input type="text" value={sheet.name} placeholder="The cave's name" maxlength="80" oninput={(e) => setSheet({ name: e.currentTarget.value })} aria-label="Cave name" /></label>
    <label class="row"><span class="name">Notes</span><input type="text" value={sheet.lines.join('; ')} placeholder="Location; surveyed by; date" maxlength="300" oninput={(e) => setSheet({ lines: e.currentTarget.value.split(';').map((x) => x.trim()) })} aria-label="Title block notes" /></label>
  </div>
{:else if part === 'pieces'}
  <div class="col">
    <label class="row"><input type="checkbox" checked={sheet.title} onchange={(e) => setSheet({ title: e.currentTarget.checked })} /> Title block</label>
    <div class="row">
      <label class="row"><input type="checkbox" checked={sheet.bar} onchange={(e) => setSheet({ bar: e.currentTarget.checked })} /> Scale bar</label>
      <label class="row"><input type="checkbox" checked={sheet.north} onchange={(e) => setSheet({ north: e.currentTarget.checked })} /> North</label>
    </div>
  </div>
{:else if part === 'sections'}
  <div class="btns">
    <button class="tool" title="A sheet of cross sections in a grid, all at one scale: every station with a section sketch to start with" onclick={newGrid}><Grid3x3 size={22} strokeWidth={1.6} /><span>New section grid</span></button>
  </div>
{:else}
  <div class="btns">
    <div class="ink" role="group" aria-label="Print in">
      <button class="pick" class:on={!sheetInk.colour} aria-pressed={!sheetInk.colour} onclick={() => setSheetColour(false)}>Black</button>
      <button class="pick" class:on={sheetInk.colour} aria-pressed={sheetInk.colour} onclick={() => setSheetColour(true)}>Colour</button>
    </div>
    <button class="tool" onclick={() => tell(downloadSheet())}><FileImage size={22} strokeWidth={1.6} /><span>PNG</span></button>
    <button class="tool" onclick={() => tell(printSheet())}><Printer size={22} strokeWidth={1.6} /><span>Print</span></button>
  </div>
{/if}

<style>
  .col { display: flex; flex-direction: column; gap: 4px; justify-content: center; height: 100%; min-width: 230px; font-size: 12px; overflow: hidden; }
  .col.wide { min-width: 300px; }
  .row { display: flex; align-items: center; gap: 6px; height: 22px; color: var(--text); white-space: nowrap; }
  .name { min-width: 44px; }
  select, input[type='text'] { flex: 1; min-width: 0; height: 22px; box-sizing: border-box; padding: 0 6px; background: var(--panel-2); color: var(--text); border: 1px solid var(--line); border-radius: var(--radius); font: inherit; }
  .ink { display: flex; flex-direction: column; justify-content: center; gap: 3px; padding: 0 6px; }
  .pick { height: 22px; min-width: 64px; padding: 0 8px; font: inherit; font-size: 12px; color: var(--text); background: var(--panel-2); border: 1px solid var(--line); border-radius: var(--radius); cursor: pointer; }
  .pick.on { border-color: var(--accent); background: color-mix(in srgb, var(--accent) 22%, var(--panel-2)); }
  .btns { display: flex; gap: 4px; align-items: center; height: 100%; }
  .tool { display: flex; flex-direction: column; align-items: center; gap: 4px; min-width: 58px; box-sizing: border-box; height: calc(var(--ribbon-body) - 1px); justify-content: center; overflow: hidden; padding: 4px 8px; background: none; border: 0; border-radius: var(--radius); cursor: pointer; font-size: 12px; color: var(--text); }
  .tool:hover { background: var(--panel-2); }
</style>
