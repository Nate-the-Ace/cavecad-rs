<script lang="ts">
  // Settings > Display: dark, light or follow the system, the highlight colour, and the global drawing defaults.
  import { Moon, Sun, MonitorCog } from '@lucide/svelte';
  import { onMount } from 'svelte';
  import { PRESETS, choose, currentChoice, load, onTheme, type Choice, type Mode } from '../lib/theme';
  import { option, setOption } from '../lib/cave.svelte';
  import './settings.css';

  let c = $state<Choice>(load());
  onMount(() => onTheme(() => (c = { ...currentChoice() })));
  const set = (patch: Partial<Choice>) => choose({ ...c, ...patch });
  const modes: { id: Mode; label: string; icon: typeof Moon }[] = [
    { id: 'dark', label: 'Dark', icon: Moon },
    { id: 'light', label: 'Light', icon: Sun },
    { id: 'auto', label: 'Auto', icon: MonitorCog },
  ];
</script>

<div class="set">
  <h3>Theme</h3>
  <div class="seg" role="group" aria-label="Dark or light">
    {#each modes as m}
      <button class="mode" class:on={c.mode === m.id} aria-pressed={c.mode === m.id} onclick={() => set({ mode: m.id })}><m.icon size={20} strokeWidth={1.7} /> {m.label}</button>
    {/each}
  </div>
  <h3>Colour</h3>
  <div class="swatches" role="group" aria-label="Colour">
    {#each PRESETS as p}
      <button class="sw" class:on={c.id === p.id} title={p.name} aria-label={p.name} aria-pressed={c.id === p.id} onclick={() => set({ id: p.id })}><i style="--sw:{p.accent}"></i></button>
    {/each}
    <label class="sw custom" class:on={c.id === 'custom'} title="Your own colour">
      <i style="--sw:{c.custom}" class:wheel={c.id !== 'custom'}></i>
      <input type="color" value={c.custom} aria-label="Custom colour" oninput={(e) => set({ id: 'custom', custom: e.currentTarget.value })} />
    </label>
  </div>
  <h3>Drawing</h3>
  <label class="chk"><input type="checkbox" checked={option('finger', true)} onchange={(e) => setOption('finger', e.currentTarget.checked)} /> <span>Draw with finger<small>Off: draw with a pen only, pan with one finger</small></span></label>
  <label class="chk"><input type="checkbox" checked={option('pressure', true)} onchange={(e) => setOption('pressure', e.currentTarget.checked)} /> <span>Pen pressure<small>Pressing harder draws a thicker line</small></span></label>
</div>

<style>
  .mode { display: inline-flex; align-items: center; justify-content: center; gap: 6px; }
  .swatches { display: grid; grid-template-columns: repeat(6, 1fr); gap: 6px; flex: none; }
  .sw { position: relative; display: grid; place-items: center; height: 44px; padding: 0; border: 2px solid transparent; border-radius: 10px; background: none; cursor: pointer; }
  .sw.on { border-color: var(--text-strong); }
  .sw i { width: 28px; height: 28px; border-radius: 50%; background: var(--sw); box-shadow: 0 0 0 1px var(--line); display: block; }
  .sw i.wheel { background: conic-gradient(from 0deg, #e5484d, #f0a020, #2fb86a, #188cff, #8e6cef, #e5484d); }
  .custom input { position: absolute; inset: 0; opacity: 0; width: 100%; height: 100%; cursor: pointer; }
</style>
