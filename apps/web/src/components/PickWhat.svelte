<script lang="ts">
  // The first group of a picked selection's tab (spec 2026-12-13-ribbon-registry): what is picked. One station: its
  // label, elevation, legs and kind of place; one leg or splay: where it runs and its trip; one drawn object: its kind;
  // several: how many of each. A plan position is never shown (elevation only).
  import { cave } from '../lib/cave.svelte';
  import { formatLength } from '../lib/units';
  import { copyOp } from '../lib/view-clip.svelte';
  import type { AnySubject, DrawnInfo } from '../lib/property-defs';
  import type { PhotoInfo, ShotDetail, StationDetail, VoiceNoteInfo } from '../lib/engine';
  import { photoMeta } from '../lib/photo-files';
  import { noteMeta, noteTitle } from '../lib/voice-files';
  import type { TripData, MemberData } from '../lib/trip-props';
  import { scanWhat, viewWords, type ScanPageData } from '../lib/scan-props';
  import { sketchTitle } from '../lib/place-words';
  import type { ScanSketch } from '../lib/engine';
  import type { ScanSubject } from '../lib/property-defs';
  import type { HaloData } from '../lib/halo-props';
  import { gridName, ratioText, type FrameData, type GridData, type SheetData } from '../lib/sheet-props';
  import type { LayerData } from '../lib/layer-props';

  let { subjects, kindName }: { subjects: AnySubject[]; kindName: (kind: string) => string; part?: string } = $props();

  const KIND: Record<string, string> = { lead: 'Lead', openEnd: 'Open end', junction: 'Junction', control: 'Control', loop: 'Loop', noted: 'Noted', flagged: 'Flagged' };
  const one = $derived(subjects.length === 1 ? subjects[0] : null);
  const counts = $derived.by(() => {
    const n = { station: 0, shot: 0, drawn: 0, photo: 0, clip: 0, voice: 0, trip: 0, member: 0, page: 0, scan: 0, viewframe: 0, sectiongrid: 0, sheet: 0, layer: 0, other: 0 };
    for (const s of subjects) {
      if (s.type === 'photo') n[(s.data as PhotoInfo).seconds !== null ? 'clip' : 'photo'] += 1;
      else if (s.type === 'scanpage') n.page += 1;
      else if (s.type === 'sketch') n.scan += 1;
      else n[s.type === 'station' || s.type === 'shot' || s.type === 'drawn' || s.type === 'voice' || s.type === 'trip' || s.type === 'member' || s.type === 'scan' || s.type === 'viewframe' || s.type === 'sectiongrid' || s.type === 'sheet' || s.type === 'layer' ? s.type : 'other'] += 1;
    }
    return n;
  });
  const plural = (n: number, w: string) => `${n} ${w}${n === 1 ? '' : 's'}`;
  const what = $derived(
    [counts.station && plural(counts.station, 'station'), counts.shot && plural(counts.shot, 'shot'), counts.drawn && `${counts.drawn} drawn`, counts.photo && plural(counts.photo, 'photo'), counts.clip && plural(counts.clip, 'clip'), counts.voice && plural(counts.voice, 'voice note'), counts.trip && plural(counts.trip, 'trip'), counts.member && plural(counts.member, 'member'), counts.page && plural(counts.page, 'page'), counts.scan && plural(counts.scan, 'scan'), counts.viewframe && plural(counts.viewframe, 'viewframe'), counts.sectiongrid && plural(counts.sectiongrid, 'section grid'), counts.sheet && plural(counts.sheet, 'sheet'), counts.layer && plural(counts.layer, 'layer'), counts.other && `${counts.other} other`].filter(Boolean).join(' · '),
  );
  /** Picked on their own: Shift-click adds (a trip, member, page, frame, grid or sheet is never mixed with other kinds). */
  const own = $derived(subjects.length > 0 && subjects.every((s) => s.type === 'trip' || s.type === 'member' || s.type === 'scanpage' || s.type === 'viewframe' || s.type === 'sectiongrid' || s.type === 'sheet' || s.type === 'layer'));
</script>

<div class="col info">
  {#if one?.type === 'station'}
    {@const d = one.data as StationDetail}
    <div class="row"><strong class="label">{d.label}</strong>{#if d.benchmark}<span class="tag">Benchmark</span>{/if}<span class="muted">{d.z === null ? '' : formatLength(d.z, cave.units) + ' elevation'}</span></div>
    <div class="row muted" title={d.flags.join('; ')}>{d.degree} {d.degree === 1 ? 'leg' : 'legs'} · {d.kinds.map((k) => KIND[k] ?? k).join(', ') || 'Plain station'}</div>
  {:else if one?.type === 'shot'}
    {@const d = one.data as ShotDetail}
    <div class="row"><strong class="label">{d.splay ? `${d.from} splay` : `${d.from} → ${d.to}`}</strong></div>
    <div class="row muted" title={d.problem}>{d.trip_name || `Trip ${d.trip + 1}`}{d.problem ? ` · ${d.problem}` : ''}</div>
  {:else if one?.type === 'drawn'}
    <div class="row"><strong class="label">{kindName((one.data as DrawnInfo).kind)}</strong></div>
  {:else if one?.type === 'photo'}
    {@const d = one.data as PhotoInfo}
    <div class="row"><strong class="label">{d.seconds !== null ? 'Clip' : 'Photo'} at {d.station_label || 'no station yet'}</strong></div>
    <div class="row muted">{photoMeta(d)}</div>
  {:else if one?.type === 'voice'}
    {@const d = one.data as VoiceNoteInfo}
    <div class="row"><strong class="label">{noteTitle(d)}</strong>{#if d.station_label}<span class="muted">at {d.station_label}</span>{/if}</div>
    <div class="row muted">{noteMeta(d)}</div>
  {:else if one?.type === 'trip'}
    {@const d = one.data as TripData}
    <div class="row"><strong class="label">{d.name || 'Untitled trip'}</strong>{#if d.prefix}<span class="tag">{d.prefix}</span>{/if}</div>
    <div class="row muted">Trip {d.index + 1} of {d.count} · {d.shots} shots · {formatLength(d.length, cave.units, 1)}</div>
  {:else if one?.type === 'member'}
    {@const d = one.data as MemberData}
    <div class="row"><strong class="label">{d.name}</strong></div>
    <div class="row muted">on {d.tripName || 'Untitled trip'}{d.tripDate ? ` · ${d.tripDate}` : ''}</div>
  {:else if one?.type === 'scanpage'}
    {@const d = one.data as ScanPageData}
    <div class="row" title={d.path}><strong class="label">{d.path.slice(d.path.lastIndexOf('/') + 1)}</strong>{#if d.hidden}<span class="tag">hidden</span>{/if}</div>
    <div class="row muted">{d.at ? `${viewWords(d.at.ref.view)} · ${d.at.matches} matches` : 'Not placed'}</div>
  {:else if one?.type === 'sketch'}
    <div class="row"><strong class="label">{sketchTitle(one.data as ScanSketch)}</strong> <span class="muted">{(one.data as ScanSketch).page.split('/').pop()}</span></div>
  {:else if one?.type === 'scan'}
    <div class="row"><strong class="label">{scanWhat((one.data as ScanSubject['data']).ref)}</strong></div>
  {:else if one?.type === 'halo'}
    {@const h = one.data as HaloData}
    <div class="row"><strong class="label">Rock halo</strong><span class="muted">{h.show ? 'shown' : 'off'}</span></div>
    <div class="row muted">Kept in the cave: the same on every device</div>
  {:else if one?.type === 'viewframe'}
    {@const d = one.data as FrameData}
    {@const cell = d.frame.shows.startsWith('section:')}
    <div class="row"><strong class="label">{cell ? `Cell ${d.frame.label}` : d.frame.label || (d.frame.id === 'main' ? 'Main frame' : 'Viewframe')}</strong>{#if d.frame.locked}<span class="tag">Locked</span>{/if}</div>
    <div class="row muted">{cell ? gridName(d.group) : d.sheetName} · {ratioText(d.frame.feet_per_inch)}</div>
  {:else if one?.type === 'sectiongrid'}
    {@const d = one.data as GridData}
    <div class="row"><strong class="label">{gridName(d.group)}</strong></div>
    <div class="row muted">{d.cells} cell{d.cells === 1 ? '' : 's'} · {d.sheets} sheet{d.sheets === 1 ? '' : 's'}</div>
  {:else if one?.type === 'sheet'}
    {@const d = one.data as SheetData}
    <div class="row"><strong class="label">{d.name}</strong></div>
    <div class="row muted">{d.paper}{d.turned ? ' · portrait' : ''}</div>
  {:else if one?.type === 'layer'}
    {@const d = one.data as LayerData}
    <div class="row"><strong class="label">{d.full || d.name}</strong>{#if !d.show}<span class="tag">hidden</span>{/if}{#if d.lock}<span class="tag">locked</span>{/if}</div>
    <div class="row muted">{d.own ? 'Your layer' : 'Built-in layer'} · {d.count} {d.count === 1 ? 'thing' : 'things'}</div>
  {:else}
    <div class="row" title={own ? 'Shift-click adds · Esc clears' : 'Click adds · Shift-click removes · Esc clears'}>{what}</div>
  {/if}
  {#if copyOp.on}<div class="row tip" role="status">{copyOp.base ? 'Click to drop copies' : 'Pick a base point'}</div>{/if}
</div>

<style>
  .col { display: flex; flex-direction: column; gap: 4px; justify-content: center; height: 100%; font-size: var(--small, 12px); min-width: 160px; overflow: hidden; }
  .row { display: flex; align-items: center; gap: 8px; height: 20px; white-space: nowrap; }
  .label { font-size: 15px; color: var(--text-strong); }
  .muted { color: var(--muted); }
  .tag { padding: 0 6px; border-radius: var(--sq, 9px); background: var(--accent-bg); color: var(--accent); }
  .tip { color: var(--accent); }
</style>
