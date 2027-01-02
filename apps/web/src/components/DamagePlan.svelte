<script lang="ts">
  // A small plan (top view, north up) of a damaged cave kept on the shelf: the survey as far as it can still be read, with
  // what the damaged changes belonged to in red, and what was changed after the damage (what going back gives up) in amber.
  import { damagePlanOf, type DamagePlanData } from '../lib/caves';
  import PlanPicture from './PlanPicture.svelte';

  let { id, updated }: { id: string; updated: number } = $props();

  let plan = $state<DamagePlanData | null>(null);
  let failed = $state('');
  let busy = $state(true);

  $effect(() => {
    const want = `${id}@${updated}`;
    plan = null;
    failed = '';
    busy = true;
    void damagePlanOf(id).then((r) => {
      if (want !== `${id}@${updated}`) return; // another cave was picked meanwhile
      busy = false;
      if (typeof r === 'string') failed = r;
      else plan = r;
    });
  });

  /** Everything the legend stands for, in sentences (shown on hover). */
  function explain(p: DamagePlanData): string {
    const lines = [
      p.pieced ? 'The file itself is damaged and no longer opens as it should; its changes were read straight off its pages.' : '',
      p.readable !== undefined ? `${count(p.readable, 'change', 'changes')} can be recovered.` : '',
      p.damagedCount ? `Red: what the ${count(p.damagedCount, 'damaged change', 'damaged changes')} belonged to.` : '',
      p.damaged.unplaced ? `${p.damaged.unplaced} of them belonged to things with no place on a plan (a trip's name or date, a setting).` : '',
      p.afterCount ? `Amber: what the ${count(p.afterCount, 'sound change', 'sound changes')} made after the damage belonged to. Going back to before the damage gives these up; keeping everything readable keeps them.` : '',
      p.missingCount ? `${count(p.missingCount, 'change is', 'changes are')} gone from the file altogether: only another copy can bring ${p.missingCount === 1 ? 'it' : 'them'} back, and where ${p.missingCount === 1 ? 'it was' : 'they were'} cannot be shown.` : '',
      !p.damagedCount && !p.missingCount && !p.missing ? 'None of its changes is damaged or missing.' : '',
    ];
    return lines.filter(Boolean).join(' ');
  }
  const count = (n: number, one: string, many: string) => `${n} ${n === 1 ? one : many}`;
  const shown = (m: { segs: unknown[]; dots: unknown[]; lines: unknown[] }) => m.segs.length + m.dots.length + m.lines.length;
</script>

<figure class="plan" aria-label="Where the damage is in this cave">
  {#if busy}
    <p class="quiet">Looking for where the damage is…</p>
  {:else if failed}
    <p class="quiet">{failed}</p>
  {:else if plan}
    <PlanPicture {plan} label="Plan of the cave with the damaged parts marked" />
    <figcaption title={explain(plan)}>
      {#if plan.damagedCount}<span class="key hurt">Damaged ({plan.damagedCount})</span>{/if}
      {#if plan.afterCount}<span class="key after">After the damage ({plan.afterCount})</span>{/if}
      {#if plan.missingCount}<span class="key gone">Missing ({plan.missingCount})</span>{/if}
      {#if plan.pieced}<span class="key gone">File will not open</span>{/if}
      {#if plan.readable !== undefined}<span class="says">{plan.readable} recoverable</span>{/if}
    </figcaption>
  {/if}
</figure>

<style>
  .plan { margin: 0; flex: 0 1 200px; display: flex; flex-direction: column; gap: 6px; min-width: 0; }
  figcaption { font-size: var(--small, 11px); color: var(--muted); display: flex; flex-direction: column; gap: 4px; }
  .key { font-weight: 600; }
  .key::before { content: ''; display: inline-block; width: 14px; height: 4px; border-radius: var(--sq, 2px); margin-right: 6px; vertical-align: middle; }
  .key.hurt { color: var(--danger); stroke: none; }
  .key.hurt::before { background: var(--danger); }
  .key.after { color: var(--warn); stroke: none; }
  .key.after::before { background: var(--warn); }
  .key.gone { color: var(--muted); }
  .key.gone::before { background: var(--muted); }
  .quiet { margin: 0; font-size: var(--small, 12px); color: var(--muted); white-space: normal; overflow: visible; }
  .says { white-space: normal; }
</style>
