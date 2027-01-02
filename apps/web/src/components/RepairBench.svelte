<script lang="ts">
  // The Repair window. By the time it opens, Repair has done everything that needs no decision (lib/repair.svelte.ts),
  // so it opens on a plain summary: what was wrong, what was put back, and the few changes that could not be saved, each
  // with a box to type its value in again. It asks for a report to be sent to CaveCAD. Nothing here has to be done: the
  // cave is already open and usable.
  //
  // Behind "Details" is the damaged stretch itself, worked on apart from the cave and then put back. On the left the section is walked one step (one edit) at a time, from the first damaged step to the last, with the
  // sound steps between them. For the step in view: a plan of the cave as it was at that step (with what is staged
  // counted in) and each of its changes, with what is left of a damaged one, what is ready to go back in its place, and
  // the ways still open for it. Nothing here changes the cave until "Put back into the cave".
  import { keeper } from '../lib/where';
  import { ChevronDown, ChevronLeft, ChevronRight } from '@lucide/svelte';
  import PlanPicture from './PlanPicture.svelte';
  import { cave } from '../lib/cave.svelte';
  import type { RepairChange, RepairHow, RepairStep } from '../lib/engine';
  import { goBackToBeforeTheDamage } from '../lib/caves';
  import { shelf } from '../lib/shelf.svelte';
  import { actOn, addCopy, closeRepair, goToStep, hasServerHistory, lookInKeptCopies, lookOnServer, putBack, recoveryReport, repair, repairReportText, saveRepairReport, searchByHash, sendRepairReport, typeIn } from '../lib/repair.svelte';

  const section = $derived(repair.section);
  const steps = $derived(section?.steps ?? []);
  const step = $derived<RepairStep | undefined>(steps[repair.at]);
  const many = (n: number, one: string, more: string) => `${n.toLocaleString()} ${n === 1 ? one : more}`;
  /** What the recovery found and did (read again whenever the section is). */
  const was = $derived((void repair.section, repair.open ? recoveryReport() : null));
  /** Every damaged or restored change of the section, with the step it is in (the report lists them). */
  const entries = $derived(steps.flatMap((st, step) => st.changes.filter((c) => c.state !== 'sound').map((c) => ({ c, step, restored: false }))));
  /** Changes that were damaged in the file (something was left of them to read): the engine says which. */
  const damagedEntries = $derived(entries.filter((e) => e.c.lost !== 'missing'));
  /** Changes the file had lost altogether and a copy gave back. */
  const missingEntries = $derived(entries.filter((e) => e.c.lost === 'missing'));
  /** Anything left to work on, look for or put back. */
  const work = $derived(!!section && (steps.length > 0 || section.missing > 0 || section.staged > 0));

  const HOW: Record<RepairHow, { name: string; sure: string }> = {
    copy: { name: 'From another copy', sure: 'Exact: the same change, found whole.' },
    hash: { name: 'Found by its hash', sure: 'Exact: its hash matches again, which proves it.' },
    accepted: { name: 'Accepted as it reads', sure: 'Not proven: nothing shows this is what was written.' },
    retyped: { name: 'Typed again', sure: 'Your own value. It goes back as a new edit.' },
    'left-out': { name: 'Left out', sure: 'This change will not come back.' },
  };
  const stateWord = { sound: 'Sound', damaged: 'Damaged', staged: 'Ready' } as const;
  const stepTitle = (s: RepairStep) => (s.label === 'undo' ? 'An undo' : s.label === 'redo' ? 'A redo' : s.scope ? `An edit in ${s.scope}` : 'An edit');
  const when = (ms: number | null) => (ms ? new Date(ms).toLocaleString(undefined, { dateStyle: 'medium', timeStyle: 'short' }) : '');
  const did = (c: RepairChange) => (c.kind === 'create' ? `${c.what}: made` : c.kind === 'remove' ? `${c.what}: removed` : `${c.what}: ${c.field || 'a setting'}`);

  /** The changes Repair could not save: damaged, with nothing found for them. */
  const unsaved = $derived(entries.filter((e) => e.c.state === 'damaged'));
  /** Damaged or missing changes put back exactly, as far as this browser knows. */
  const fixed = $derived((was?.fromCopy ?? 0) + (was?.byHash ?? 0));
  const stillMissing = $derived(section?.missing ?? 0);
  const whole = $derived(!!section && !section.open && !stillMissing && !section.staged && was?.wentBack === undefined);
  /** Whole, but only because the person typed something in again: the headline does not claim nothing was lost. */
  const byHand = $derived(whole && !!was?.typed);
  /** Something of the change can still be read (not only the marks left where its bytes were). */
  const legible = (c: RepairChange) => /[\p{L}\p{N}]{2,}/u.test(c.value);
  /** What a lost change was, as far as can be told. */
  const where = (c: RepairChange) =>
    !c.reads && !c.retype && !legible(c) ? 'A change too damaged to tell what it was' : c.kind === 'create' ? `${c.what} (made here)` : c.kind === 'remove' ? `${c.what} (removed here)` : `${c.what}: ${c.field || 'a setting'}`;

  let saving = $state('');
  async function saveTyped(c: RepairChange) {
    saving = c.key;
    try {
      refused = { ...refused, [c.key]: await typeIn(c.key, typing[c.key] ?? '') };
    } finally {
      saving = '';
    }
  }

  /** The report for CaveCAD: shown on request, sent or saved. */
  let showReport = $state(false);
  let sending = $state(false);
  let sent = $state<{ ok: boolean; message: string } | null>(null);
  async function sendReport() {
    sending = true;
    try {
      sent = await sendRepairReport();
    } finally {
      sending = false;
    }
  }
  $effect(() => {
    if (!repair.open) {
      sent = null;
      showReport = false;
    }
  });

  /** The value being typed for a change, by its key. */
  let typing = $state<Record<string, string>>({});
  let refused = $state<Record<string, string>>({});
  function act(action: 'accept' | 'retype' | 'leave-out' | 'unstage', c: RepairChange) {
    const why = actOn(action, c.key, typing[c.key] ?? '');
    refused = { ...refused, [c.key]: why };
  }

  let picker = $state<HTMLInputElement | null>(null);
  async function picked() {
    const file = picker?.files?.[0];
    if (picker) picker.value = '';
    if (file) await addCopy(file);
  }

  /** The cave this copy was recovered from is still on the shelf: going back to before the damage can be chosen instead. */
  const hasBackup = $derived.by(() => {
    const from = shelf.records.find((r) => r.id === shelf.currentId)?.recoveredFrom?.id;
    return !!from && shelf.records.some((r) => r.id === from);
  });
  const canGoBack = $derived(hasBackup && steps.length > 0);
  let goBackAsked = $state(false);
  let goBackFailed = $state('');
  async function goBack() {
    goBackAsked = false;
    goBackFailed = (await goBackToBeforeTheDamage()) ?? '';
  }

  let putting = $state(false);
  async function put() {
    putting = true;
    try {
      await putBack();
    } finally {
      putting = false;
    }
  }

  function key(e: KeyboardEvent) {
    if (!repair.open) return;
    const typingNow = (e.target as HTMLElement | null)?.tagName === 'INPUT';
    if (e.key === 'Escape') closeRepair();
    else if (repair.details && !typingNow && (e.key === 'ArrowDown' || e.key === 'ArrowRight')) goToStep(repair.at + 1);
    else if (repair.details && !typingNow && (e.key === 'ArrowUp' || e.key === 'ArrowLeft')) goToStep(repair.at - 1);
    else return;
    e.preventDefault();
  }
</script>

<svelte:window onkeydown={key} />

{#if repair.open}
  <div class="veil" onclick={closeRepair} role="presentation"></div>
  <div class="bench" class:done={!repair.details || !steps.length} class:plain={!repair.details} role="dialog" aria-modal="true" aria-label="Repair {cave.name}">
    <header>
      <h3>Repair {cave.name}</h3>
      <button class="x" onclick={closeRepair} aria-label="Close">Close</button>
    </header>

    <div class="sum" class:good={whole} role="status">
      <p class="head">{#if repair.busy || repair.working}Repairing…{:else if was?.wentBack !== undefined}Put back to before the damage.{:else if was?.fromEarlier && whole}Repaired from an earlier copy.{:else if !section}Nothing needs repair.{:else if byHand}Repaired.{:else if whole}Repaired. Nothing was lost.{:else if section.open}Repaired, except {many(section.open, 'change', 'changes')}.{:else if section.staged}{many(section.staged, 'repair is', 'repairs are')} waiting in Details.{:else}Repaired, but {many(stillMissing, 'change is', 'changes are')} missing.{/if}</p>
      {#if !repair.details}
      <ul>
        {#if was}
          <li>{was.fromEarlier ? 'The newest save could not be read at all, so the cave was rebuilt from an earlier copy.' : was.pieced ? 'The file would not open. Its changes were read straight off its pages.' : was.damaged || was.missing ? 'The file opened, but some of its changes were damaged.' : 'The file check found nothing wrong.'}</li>
          <li>{many(was.kept, 'change was', 'changes were')} {was.wentBack !== undefined ? 'kept' : 'fine'}.</li>
          {#if was.wentBack !== undefined}<li class="bad">Everything from the first damaged change on was left out{was.wentBack ? `, with ${many(was.wentBack, 'sound change', 'sound changes')} made after it` : ''}.</li>{/if}
          {#if was.fromJournal}<li title="CaveCAD writes every change a second time, into a small journal kept apart from the cave's file. These changes were made after the newest good copy and came back from there, each checked by its hash.">{many(was.fromJournal, 'change', 'changes')} made after the last good copy came back from the change journal.</li>{/if}
          {#if was.fromEarlier && !was.fromJournal}<li class="bad">Changes made after that copy, if there were any, could not be found.</li>{/if}
          {#if fixed - (was.fromJournal ?? 0) > 0}<li title="Exact: each one was found whole in an earlier copy of the cave, or found again until its hash matched, which proves it.">{many(fixed - (was.fromJournal ?? 0), 'damaged or missing change was', 'damaged or missing changes were')} put back exactly{was.fromCopy && was.byHash ? '' : was.fromCopy ? ', from an earlier copy' : ', proven by hash'}.</li>{/if}
        {/if}
        {#if was?.typed}<li>{many(was.typed, 'lost value was', 'lost values were')} typed in again by hand.</li>{/if}
        {#if section?.open}<li class="bad">{many(section.open, 'change', 'changes')} could not be saved. {section.open === 1 ? 'It is' : 'They are'} listed below.</li>{/if}
        {#if stillMissing}<li class="bad" title="The damaged file no longer held these at all, so there is nothing of them to show. Only another copy of the cave can bring them back.">{many(stillMissing, 'change is', 'changes are')} gone from the file, and no copy here has {stillMissing === 1 ? 'it' : 'them'}.</li>{/if}
        {#if hasBackup}<li>The damaged original is kept as a backup on this cave's card in the Cave Shelf.</li>{/if}
      </ul>
      {/if}
    </div>

    {#if unsaved.length && !repair.details}
      <div class="lost" aria-label="Changes that could not be saved">
        <h4>Could not be saved</h4>
        <ul>
          {#each unsaved as e (e.c.key)}
            <li>
              <span class="what">{where(e.c)}</span>
              {#if legible(e.c)}<span class="reads" title="What is left of this change in the damaged file">reads <q>{e.c.value}</q></span>{/if}
              {#if e.c.retype}
                <span class="type">
                  <input type={e.c.retype === 'number' ? 'number' : 'text'} step="any" placeholder="Type it in" bind:value={typing[e.c.key]} aria-label="Type the value in again" onkeydown={(ev) => ev.key === 'Enter' && typing[e.c.key] && void saveTyped(e.c)} />
                  <button onclick={() => void saveTyped(e.c)} disabled={saving === e.c.key || typing[e.c.key] === undefined || typing[e.c.key] === ''} title="Puts your value into the cave as a new edit">Save</button>
                </span>
              {/if}
              {#if refused[e.c.key]}<span class="err" role="alert">{refused[e.c.key]}</span>{/if}
            </li>
          {/each}
        </ul>
        <p class="note">The cave works without {unsaved.length === 1 ? 'it' : 'them'}.</p>
      </div>
    {/if}
    {#if (unsaved.length || stillMissing) && !repair.details}
      <p class="note have">
        <button onclick={() => picker?.click()} disabled={!!repair.busy} title="Another copy of this cave (a backup, a file you sent someone): what it has whole is put back">Add a copy from a file…</button>
      </p>
    {/if}
    {#if (repair.busy || repair.working) && !repair.details}<p class="note working" role="status">{repair.busy || 'Working'}…</p>{/if}

    {#if was && (was.damaged || was.missing || was.pieced || was.fromEarlier) && !repair.details}
      <div class="tell">
        <p title="The report says what was wrong with the file and how each damaged change was dealt with, with the app's log. Numbers and kinds of setting only: no names, no values, nothing from your cave.">
          <b>Help make Repair better.</b> Send CaveCAD a report of what went wrong with this file. Nothing from your cave is in it.
        </p>
        <span class="acts">
          {#if sent?.ok}<span class="good">{sent.message}</span>{:else}<button class="go" onclick={() => void sendReport()} disabled={sending}>{sending ? 'Sending…' : 'Send report'}</button>{/if}
          <button onclick={() => (showReport = !showReport)}>{showReport ? 'Hide it' : 'See it'}</button>
          {#if sent && !sent.ok}<button onclick={() => void saveRepairReport()}>Save report</button>{/if}
        </span>
        {#if sent && !sent.ok}<p class="err" role="alert">{sent.message}</p>{/if}
        {#if showReport}<pre>{repairReportText()}</pre>{/if}
      </div>
    {/if}

    <input bind:this={picker} type="file" accept=".cavecad,.zip" onchange={() => void picked()} hidden />
    {#if section && (steps.length || section.missing)}
      <button class="more" onclick={() => (repair.details = !repair.details)} aria-expanded={repair.details} title="The damaged stretch of the cave's history, step by step: where each change came back from, the other ways to deal with one, and going back to before the damage.">{#if repair.details}<ChevronDown size={14} />{:else}<ChevronRight size={14} />{/if} Details</button>
    {/if}

    {#if repair.details}
    {#if was}
      <table class="report" aria-label="What was wrong and what was done">
        <thead>
          <tr>
            <th title={was.pieced ? 'The file could not be opened as a database (its structure was damaged), so its changes were read straight off its pages.' : was.damaged || was.missing ? 'The file opened, but the check of its changes found damage.' : 'The file check found nothing wrong with its changes.'}>Problem</th>
            <th class="n" title="Changes read from the damaged file whose content still matches its hash. They are all in this copy.">Recovered</th>
            <th class="n" title="Changes whose content no longer matched their hash. Each is listed below until it is put back, accepted, retyped or left out.">Damaged</th>
            <th class="n" title="Changes the damaged file no longer held at all. Only another copy of the cave can bring them back: the ones found in a copy are listed below.">Missing</th>
            <th title={work ? 'Something is still open, missing or waiting to be put back.' : 'Every change in this cave checks out and nothing is waiting. The damaged original is kept as its backup.'}>This copy</th>
          </tr>
        </thead>
        <tbody>
          <tr>
            <td>{was.pieced ? 'The file would not open' : was.damaged || was.missing ? 'Damaged changes in the file' : 'None found'}</td>
            <td class="n">{was.kept.toLocaleString()}</td>
            <td class="n" class:bad={was.damaged > 0 && damagedEntries.some((e) => e.c.state === 'damaged')}>{was.damaged.toLocaleString()}</td>
            <td class="n" class:bad={was.missing > 0 && !missingEntries.length && !!section?.missing}>{was.missing.toLocaleString()}</td>
            <td class:good={!work} class:bad={!!section?.open}>{!section ? '' : section.open ? `${many(section.open, 'change needs', 'changes need')} you` : section.staged ? `${many(section.staged, 'repair', 'repairs')} ready to put back` : section.missing && was.missing ? 'whole, apart from what is missing' : 'whole: nothing to repair'}</td>
          </tr>
        </tbody>
      </table>
      {#if damagedEntries.length || missingEntries.length}
        <table class="report entries" aria-label="Each damaged or missing change">
          <thead>
            <tr><th>Entry</th><th>Change</th><th>Reads in the damaged file</th><th>Goes back as</th><th>Status</th></tr>
          </thead>
          <tbody>
            {#each [...damagedEntries.map((e) => ({ ...e, was: 'Damaged' })), ...missingEntries.map((e) => ({ ...e, was: 'Missing' }))] as e (e.c.key)}
              <tr class="entry {e.c.state}" class:on={e.step === repair.at} onclick={() => goToStep(e.step)} title="Step {section!.before + e.step + 1}. Click to work on it.">
                <td>{e.was}</td>
                <td>{did(e.c)}</td>
                <td>{#if e.was === 'Damaged'}<q>{e.c.value}</q>{:else}<span class="reads">not in the file</span>{/if}</td>
                <td>{#if e.c.state === 'staged' && e.c.how !== 'left-out' && e.c.proposed !== null}<q>{e.c.proposed}</q>{:else if e.c.how === 'left-out'}<span class="reads">left out</span>{/if}</td>
                <td class="st">{e.c.state === 'staged' && e.c.how ? `Ready: ${HOW[e.c.how].name.toLowerCase()}` : 'Open'}</td>
              </tr>
            {/each}
          </tbody>
        </table>
      {/if}
    {/if}
    {#if !section || !steps.length}
      {#if !was}<p class="note">{section?.missing ? `Nothing set aside · ${many(section.missing, 'change', 'changes')} missing` : 'Nothing needs repair'}</p>{/if}
    {:else}
      <p class="note" title="The cave builds cleanly from the steps before the damaged section. The section runs from the first damaged step to the last, with the sound steps between them. Repairs are collected here and change nothing until you put them back.{section.missing ? ' Missing changes were not in the damaged file at all: only another copy can bring them back.' : ''}">
        {many(section.before, 'sound step', 'sound steps')} · damaged section: {many(steps.length, 'step', 'steps')}{section.after ? ` · ${many(section.after, 'sound step', 'sound steps')} after` : ''}
      </p>
    {/if}

    {#if work}
    <div class="ways" aria-label="Ways to get changes back, surest first">
      <span class="way"><b>1</b> Another copy
        <button onclick={() => void lookInKeptCopies()} disabled={!!repair.busy} title="The copies {keeper()} keeps of the damaged cave: a change damaged in one may be whole in another">Look in kept copies</button>
        <button onclick={() => picker?.click()} disabled={!!repair.busy} title="A backup, a file you sent someone, the copy on another computer: any CaveCAD file of this cave">Add a copy from a file…</button>
        {#if hasServerHistory()}<button onclick={() => void lookOnServer()} disabled={!!repair.busy} title="The server keeps every edit made to a cave it holds">Ask the server</button>{/if}
      </span>
      <span class="way"><b>2</b> Its own hash
        <button onclick={() => void searchByHash()} disabled={!!repair.busy || !section?.open} title="Small damage (a flipped bit, one wrong byte) is searched for until the change's hash matches again. A match is proof.">Search</button>
      </span>
      <span class="way quiet" title="The ways that need you are on each damaged change below: accept it as it reads now (not proven to be what was written), type its value again (goes back as a new edit), or leave it out."><b>3</b> Accept · <b>4</b> Retype</span>
    </div>
    {/if}
    {#if repair.busy}<p class="note working" role="status">{repair.busy}…</p>{/if}
    {#if repair.said.length}
      <ul class="said" aria-label="What was tried">{#each repair.said as line}<li>{line}</li>{/each}</ul>
    {/if}

    {#if steps.length}
      <div class="work">
        <div class="steps" role="listbox" aria-label="The steps of the damaged section, oldest first">
          <div class="edge">{many(section!.before, 'sound step', 'sound steps')} before</div>
          {#each steps as s, i (s.actor + ':' + s.txn)}
            <button class="step {s.state}" class:on={i === repair.at} role="option" aria-selected={i === repair.at} onclick={() => goToStep(i)}>
              <span class="n">Step {section!.before + i + 1}</span>
              <span class="t">{stepTitle(s)}{s.who ? ` · ${s.who}` : ''}</span>
              <span class="badge {s.state}">{stateWord[s.state]}</span>
            </button>
          {/each}
          <div class="edge">{many(section!.after, 'sound step', 'sound steps')} after</div>
        </div>

        {#if step}
          <div class="one">
            <div class="top">
              <div class="nav">
                <button onclick={() => goToStep(repair.at - 1)} disabled={repair.at === 0}><ChevronLeft size={14} /> Earlier step</button>
                <strong>Step {section!.before + repair.at + 1}</strong>
                <button onclick={() => goToStep(repair.at + 1)} disabled={repair.at >= steps.length - 1}>Later step <ChevronRight size={14} /></button>
              </div>
              <p class="note">{stepTitle(step)}{step.who ? ` by ${step.who}` : ''}{step.when ? ` · recorded ${when(step.when)}` : ''} · {many(step.changes.length + step.more, 'change', 'changes')}</p>
            </div>
            <div class="body">
              <figure>
                {#if repair.plan}
                  <PlanPicture plan={repair.plan} width={260} height={180} label="The cave as it was at this step" />
                {/if}
                <figcaption title="The cave as it was at this step, with repairs that are ready counted in. Red: what this step's damaged or repaired changes belonged to. Amber: what its sound changes belonged to.">
                  <span class="key hurt">Damaged or repaired</span>
                  <span class="key after">Sound</span>
                </figcaption>
              </figure>
              <ul class="changes">
                {#each step.changes as c (c.key + c.state)}
                  <li class={c.state}>
                    <div class="what"><span class="badge {c.state}">{stateWord[c.state]}</span> {did(c)}</div>
                    {#if c.state === 'sound'}
                      {#if c.kind === 'set'}<div class="val">{c.value}</div>{/if}
                    {:else}
                      <div class="val" title="What is left of this change in the damaged file">Reads: <q>{c.value}</q></div>
                      {#if c.state === 'staged' && c.how}
                        <div class="ready">
                          <b title="{HOW[c.how].sure}{c.source && c.how === 'copy' ? ` From: ${c.source}.` : ''}">{HOW[c.how].name}</b>{c.how !== 'left-out' && c.proposed !== null ? ': ' : ''}{#if c.how !== 'left-out' && c.proposed !== null}<q>{c.proposed}</q>{/if}
                          <span class="sure"></span>
                          <button onclick={() => act('unstage', c)}>Take off</button>
                        </div>
                      {/if}
                      {#if c.state === 'damaged' || (c.how !== 'copy' && c.how !== 'hash')}
                        <div class="acts">
                          {#if c.reads && c.how !== 'accepted'}<button onclick={() => act('accept', c)} title="Use the change as it reads now. Nothing proves it is what was written, and history will say it was accepted.">Accept as it reads</button>{/if}
                          {#if c.retype}
                            <span class="type">
                              <input type={c.retype === 'number' ? 'number' : 'text'} step="any" placeholder={c.retype === 'number' ? 'the number' : 'the text'} bind:value={typing[c.key]} aria-label="The value to put in its place" onkeydown={(e) => e.key === 'Enter' && act('retype', c)} />
                              <button onclick={() => act('retype', c)} disabled={typing[c.key] === undefined || typing[c.key] === ''}>Use this instead</button>
                            </span>
                          {/if}
                          {#if c.how !== 'left-out'}<button onclick={() => act('leave-out', c)} title="Give this change up. The cave stays as it is without it.">Leave it out</button>{/if}
                        </div>
                      {/if}
                      {#if refused[c.key]}<div class="err" role="alert">{refused[c.key]}</div>{/if}
                    {/if}
                  </li>
                {/each}
                {#if step.more}<li class="sound"><div class="val">and {many(step.more, 'more sound change', 'more sound changes')}</div></li>{/if}
              </ul>
            </div>
          </div>
        {/if}
      </div>
    {/if}

    {#if canGoBack}
      <div class="keep" aria-label="What to keep">
        <span title="This copy keeps every change that still reads, also the sound steps made after the damage began. The other choice keeps only the cave as it was before the damage: a state it was really in, but later work is given up."><b>Keeping:</b> everything that reads</span>
        {#if !goBackAsked}
          <button onclick={() => (goBackAsked = true)} title="Keep only the cave as it was before the first damaged or missing change. Replaces this cave; the damaged original stays its backup.">Go back to before the damage…</button>
        {:else}
          <button class="danger" onclick={() => void goBack()} title="Gives up everything from step {section!.before + 1} on, sound or not, and replaces this cave. The damaged original stays its backup.">Go back to step {section!.before}</button>
          <button onclick={() => (goBackAsked = false)}>Keep this cave</button>
        {/if}
      </div>
    {/if}
    {/if}
    {#if goBackFailed}<p class="err" role="alert">{goBackFailed}</p>{/if}
    <footer>
      <span class="tally">
        {#if section?.staged}{many(section.staged, 'repair', 'repairs')} ready to put back{/if}
      </span>
      {#if section?.staged}<button class="go" onclick={() => void put()} disabled={putting} title="Puts every repair that is ready into the cave, each where it belonged, and saves the cave">Put back into the cave</button>{/if}
      <button class:go={!section?.staged} onclick={closeRepair} disabled={repair.working}>Done</button>
    </footer>
  </div>
{/if}

<style>
  .veil { position: fixed; inset: 0; background: rgba(0, 0, 0, 0.55); z-index: 60; }
  .bench { position: fixed; z-index: 61; inset: 5vh 16px; max-width: 980px; margin: 0 auto; display: flex; flex-direction: column; gap: 8px; padding: 14px 16px; background: var(--panel); color: var(--text); border: 1px solid var(--line); border-radius: var(--sq, 10px); }
  /* nothing left to work on: only as tall as what it says */
  .bench.done { bottom: auto; }
  header { display: flex; align-items: center; justify-content: space-between; gap: 8px; }
  h3 { margin: 0; font-size: 16px; }
  .note { margin: 0; color: var(--muted); font-size: var(--small, 12px); }
  .bench.plain { max-width: 640px; }
  .sum { padding: 10px 12px; border: 1px solid var(--line); border-left: 4px solid var(--warn); border-radius: var(--sq, 8px); }
  .sum.good { border-left-color: var(--accent); }
  .sum .head { margin: 0; font-size: 15px; font-weight: 700; }
  .sum ul { margin: 6px 0 0; padding-left: 18px; font-size: var(--fs, 13px); display: flex; flex-direction: column; gap: 2px; }
  .sum li.bad { color: var(--danger); }
  .lost { display: flex; flex-direction: column; gap: 6px; min-height: 0; }
  .lost h4 { margin: 0; font-size: var(--small, 12px); text-transform: uppercase; letter-spacing: 0.05em; color: var(--danger); }
  .lost ul { margin: 0; padding: 0; list-style: none; display: flex; flex-direction: column; gap: 4px; max-height: 30vh; overflow: auto; }
  .lost li { display: flex; flex-wrap: wrap; gap: 4px 10px; align-items: center; padding: 6px 10px; border: 1px solid var(--line); border-radius: var(--sq, 8px); font-size: var(--fs, 13px); }
  .lost .what { font-weight: 600; flex: 1 1 180px; }
  .lost .reads { color: var(--muted); font-size: var(--small, 12px); overflow-wrap: anywhere; flex: 1 1 160px; }
  .have { display: flex; flex-wrap: wrap; gap: 6px 10px; align-items: center; }
  .tell { display: flex; flex-wrap: wrap; gap: 6px 12px; align-items: center; padding: 8px 10px; border: 1px solid var(--line); border-radius: var(--sq, 8px); font-size: var(--small, 12px); }
  .tell p { margin: 0; flex: 1 1 280px; color: var(--muted); }
  .tell p b { color: var(--text); }
  .tell .good { color: var(--accent); font-weight: 600; }
  .tell pre { flex: 1 1 100%; margin: 0; padding: 8px; max-height: 160px; overflow: auto; background: var(--bg); border: 1px solid var(--line); border-radius: var(--sq, 6px); font-size: var(--small, 11px); white-space: pre-wrap; }
  .more { align-self: flex-start; border: 0; background: none; padding: 2px 0; color: var(--muted); }
  .more:hover { color: var(--text); }
  .report { width: 100%; border-collapse: collapse; font-size: var(--small, 12px); border: 1px solid var(--line); }
  .report th, .report td { padding: 3px 10px; text-align: left; vertical-align: baseline; border: 1px solid var(--line); }
  .report th { font-size: var(--small, 10px); font-weight: 600; letter-spacing: 0.05em; text-transform: uppercase; color: var(--muted); white-space: nowrap; }
  .report td { font-weight: 600; }
  .report .n { text-align: right; font-variant-numeric: tabular-nums; width: 1%; white-space: nowrap; }
  .report td.bad { color: var(--danger); }
  .report td.good { color: var(--accent); }
  .report.entries td { font-weight: 400; border-top: 0; border-bottom: 0; overflow-wrap: anywhere; }
  .report.entries tr:last-child td { border-bottom: 1px solid var(--line); }
  .report .st { width: 1%; white-space: nowrap; color: var(--muted); }
  .report tr.entry { cursor: pointer; }
  .report tr.entry:hover td, .report tr.entry.on td { background: var(--accent-bg); }
  .report tr.entry.damaged .st { color: var(--danger); font-weight: 600; }
  .report tr.entry.staged .st { color: var(--accent); }
  .report .reads { color: var(--muted); }
  .working { color: var(--text); }
  button { padding: 4px 10px; border: 1px solid var(--line); border-radius: var(--sq, 6px); background: var(--panel-2); color: var(--text); font: inherit; font-size: var(--small, 12px); cursor: pointer; }
  button:disabled { opacity: 0.5; cursor: default; }
  .ways { display: flex; flex-wrap: wrap; gap: 6px 18px; align-items: center; font-size: var(--small, 12px); padding: 8px 10px; border: 1px solid var(--line); border-radius: var(--sq, 8px); }
  .way { display: inline-flex; flex-wrap: wrap; gap: 6px; align-items: center; }
  .way b { display: inline-grid; place-items: center; width: 18px; height: 18px; border-radius: 50%; background: var(--panel-2); border: 1px solid var(--line); font-size: var(--small, 11px); }
  .way.quiet { color: var(--muted); }
  .said { margin: 0; padding: 0 0 0 16px; font-size: var(--small, 12px); color: var(--muted); max-height: 64px; overflow: auto; }
  .said li:last-child { color: var(--text); }
  .work { flex: 1 1 0; min-height: 0; display: flex; gap: 12px; }
  .steps { flex: 0 0 250px; min-height: 0; overflow: auto; display: flex; flex-direction: column; gap: 3px; }
  .edge { font-size: var(--small, 11px); color: var(--muted); padding: 4px 8px; border-left: 2px dashed var(--line); margin-left: 8px; }
  .step { display: grid; grid-template-columns: auto 1fr auto; gap: 8px; align-items: baseline; text-align: left; padding: 7px 8px; border-left-width: 3px; }
  .step.damaged { border-left-color: var(--danger); }
  .step.staged { border-left-color: var(--accent); }
  .step.on { outline: 1px solid var(--accent); background: var(--accent-bg); }
  .step .n { color: var(--muted); }
  .step .t { min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .badge { font-size: 10px; font-weight: 600; text-transform: uppercase; letter-spacing: 0.03em; padding: 0 5px; border-radius: 3px; border: 1px solid var(--line); color: var(--muted); }
  .badge.damaged { color: var(--danger); border-color: var(--danger); }
  .badge.staged { color: var(--accent); border-color: var(--accent); }
  .one { flex: 1 1 0; min-width: 0; min-height: 0; display: flex; flex-direction: column; gap: 8px; }
  .nav { display: flex; align-items: center; gap: 10px; }
  .body { flex: 1 1 0; min-height: 0; overflow: auto; display: flex; flex-wrap: wrap; gap: 12px; align-items: flex-start; }
  figure { margin: 0; flex: 0 1 260px; display: flex; flex-direction: column; gap: 6px; }
  figcaption { font-size: var(--small, 11px); color: var(--muted); display: flex; flex-direction: column; gap: 3px; }
  .key::before { content: ''; display: inline-block; width: 14px; height: 4px; border-radius: var(--sq, 2px); margin-right: 6px; vertical-align: middle; }
  .key.hurt::before { background: var(--danger); }
  .key.after::before { background: var(--warn); }
  .changes { flex: 1 1 320px; min-width: 0; margin: 0; padding: 0; list-style: none; display: flex; flex-direction: column; gap: 6px; }
  .changes li { padding: 8px 10px; border: 1px solid var(--line); border-radius: var(--sq, 8px); display: flex; flex-direction: column; gap: 5px; font-size: var(--small, 12px); }
  .changes li.damaged { border-color: var(--danger); }
  .changes li.staged { border-color: var(--accent); }
  .what { font-weight: 600; }
  .val { color: var(--muted); overflow-wrap: anywhere; }
  q { color: var(--text); }
  .ready { display: flex; flex-wrap: wrap; gap: 6px; align-items: baseline; }
  .sure { color: var(--muted); flex: 1 1 200px; }
  .acts { display: flex; flex-wrap: wrap; gap: 6px; align-items: center; }
  .type { display: inline-flex; gap: 4px; }
  .type input { min-width: 0; width: 160px; padding: 4px 6px; border: 1px solid var(--line); border-radius: var(--sq, 6px); background: var(--bg); color: var(--text); font: inherit; font-size: var(--small, 12px); }
  .err { color: var(--danger); }
  .keep { display: flex; flex-wrap: wrap; gap: 6px 10px; align-items: center; font-size: var(--small, 12px); color: var(--muted); padding: 8px 10px; border: 1px solid var(--line); border-radius: var(--sq, 8px); }
  .keep span { flex: 1 1 300px; }
  .keep b { color: var(--text); }
  .keep .ask { color: var(--text); }
  .danger { border-color: var(--danger); color: var(--danger); }
  footer { display: flex; align-items: center; gap: 8px; }
  .tally { flex: 1; font-size: var(--small, 12px); color: var(--muted); }
  footer button { min-height: 34px; padding: 0 14px; }
  .go { background: var(--accent); border-color: var(--accent); color: var(--on-accent, #fff); font-weight: 600; }
  @media (max-width: 700px) {
    .work { flex-direction: column; }
    .steps { flex: 0 0 auto; max-height: 30%; }
  }
</style>
