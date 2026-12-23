<script module lang="ts">
  import type { Component } from 'svelte';

  /** One button of a ribbon group. */
  export interface Item {
    label: string;
    icon: Component<any>;
    run: () => void;
    pressed?: () => boolean;
    /** Greyed out while this says so. */
    disabled?: () => boolean;
    /** Says more than the label, on hover. */
    title?: string;
    /** A count shown on the button (unread notes); 0 shows none. */
    badge?: () => number;
  }
  /** One group of a ribbon tab. */
  export interface Group {
    name: string;
    /** What the ribbon tells groups apart by (folding, widths, keyed lists) when the name alone may repeat; the name by default. */
    key?: string;
    items: Item[];
    /** A group that draws itself instead of a row of buttons. */
    custom?: Component<any>;
    /** What the custom component is given. */
    props?: Record<string, unknown>;
    /** Never folded when the ribbon is too narrow (a picked clip's or voice note's player). */
    keep?: boolean;
  }
</script>

<script lang="ts">
  import { engine, loadEngine } from '../lib/engine';
  import { caveFolder, openCave, saveCave } from '../lib/files';
  import { syncFromFile, syncToFile } from '../lib/handoff-flow';
  import { folder } from '../lib/cavefolder.svelte';
  import ProjectFiles from './ProjectFiles.svelte';
  import { shelf } from '../lib/shelf.svelte';
  import { cave, changed, clearPick, haloOn, selectedIds, selectIds, setPick, setUnits, option, setOption, setTool } from '../lib/cave.svelte';
  import DrawTools from './DrawTools.svelte';
  import ContextOptions from './ContextOptions.svelte';
  import CopyIcon from './CopyIcon.svelte';
  import { copyOp, endCopy, endPaste, pasteOp, startCopy } from '../lib/view-clip.svelte';
  import LayoutGroup from './LayoutGroup.svelte';
  import PanelsGroup from './PanelsGroup.svelte';
  import { surveyGroups } from './survey-groups';
  import { showInstruments } from '../lib/features';
  import FillTools from './FillTools.svelte';
  import EraseTools from './EraseTools.svelte';
  import SheetGroup from './SheetGroup.svelte';
  import MapStyleGroup from './MapStyleGroup.svelte';
  import { inspectorFor } from '../lib/inspectors';
  import RegistryGroup from './RegistryGroup.svelte';
  import PickWhat from './PickWhat.svelte';
  import PickActions from './PickActions.svelte';
  import MediaPlayer from './MediaPlayer.svelte';
  import { factsOf } from '../lib/pick-facts';
  import { tabTitle, whatName } from '../lib/ribbon-groups';
  import { byGroup } from '../lib/properties';
  import { loadSubjects, sharedProps } from '../lib/property-defs';
  import DrawingScale from './DrawingScale.svelte';
  import UserMenu from './UserMenu.svelte';
  import PresenceBar from './PresenceBar.svelte';
  import { unreadRooms } from '../lib/room-notes.svelte';
  import RoomStatus from './RoomStatus.svelte';
  import { can } from '../lib/can.svelte';
  import { symbolDef } from '../lib/symbols';
  import { fillLabel } from '../lib/fills';
  import { onMount, untrack } from 'svelte';
  import { PANELS, panelState, resetLayout, showPanel, surveyLayout, workLayout } from '../lib/workspace.svelte';
  import { CONTEXT_ID, PANEL_PREFIX, contextTabs, onPanelActive, onPanelLeave } from '../lib/panel-tabs';
  import { Check, Trash2, Library, FilePlus, FolderOpen, FolderTree, Save, Ruler, Footprints, Scissors, Map as MapIcon, LayoutDashboard, Activity, Shapes, ScanLine, ChevronDown, Mountain, SlidersHorizontal, Crosshair, Tent, Cloud, MessageSquare, PenTool, Brush, SprayCan, Layers, Keyboard, EyeOff, Eye, Send, FolderInput } from '@lucide/svelte';
  import { entrancePick, surface } from '../lib/surface.svelte';
  import { aliases } from '../lib/aliases.svelte';
  import { anyFrozen, applyFreeze, thawAll } from '../lib/freeze-apply';
  import ClipWallsTab from './ClipWallsTab.svelte';
  import { clipWalls, closeClipWalls, makeWallLines } from '../lib/clip-walls.svelte';
  import { BrickWall, Ellipsis, Magnet, Box, Cylinder, Route, ArrowDownWideNarrow } from '@lucide/svelte';

  /**
   * The app shows the ribbon as it is. A host that is only a part of the app (the survey harness) can give its own
   * tabs, built from the same groups (`DrawTools`, `ContextOptions`, ...): the running tool's options tab, the
   * selected line's Edit tab and Escape work the same.
   */
  let { tabs: given }: { tabs?: Record<string, Group[]> } = $props();

  /** Says what happened in the console (and as an error when it did not work). */
  const tell = (r: { ok: boolean; message: string } | string | null) => {
    if (r === null) return;
    const ok = typeof r === 'string' || r.ok;
    engine.log(ok ? 'info' : 'error', 'file', typeof r === 'string' ? r : r.message);
  };
  const run = (job: Promise<{ ok: boolean; message: string } | string | null>) => job.then(tell, (e) => engine.log('error', 'file', String(e)));
  const open = () => run(openCave());
  const save = () => run(saveCave());
  const saveAs = () => run(saveCave(true));

  const own: Record<string, Group[]> = $derived({
    Home: [
      { name: 'File', items: [{ label: 'Caves', icon: Library, run: () => (shelf.open = true) }, { label: 'New', icon: FilePlus, run: () => (cave.newDialog = true) }, { label: 'Open', icon: FolderOpen, run: open }, { label: 'Save a copy', icon: Save, title: 'Your cave is kept as you work. This saves a copy of it as a CaveCAD file wherever you choose.', run: saveAs }, { label: 'Sync to phone…', icon: Send, title: 'The whole cave (its file, scans, photos, clips and voice notes) as one sync file, to open on a phone with Sync from another device', run: () => run(syncToFile()), disabled: () => !cave.hasCave }, { label: 'Sync from phone…', icon: FolderInput, title: 'A sync file made on a phone (Sync to another device): its changes and files go into the same cave here, or it is added as a new cave', run: () => run(syncFromFile()) }, { label: 'Folder', icon: FolderTree, title: "Give the cave a folder on this computer (or show the one it has)", run: () => run(caveFolder()), pressed: () => folder.label !== '' }] },
      { name: 'Import and export', items: [], custom: ProjectFiles },
      {
        name: 'Surface',
        items: [
          { label: 'Surface Data', icon: Mountain, title: 'Download the aerial photo and ground elevation above the cave', run: () => (surface.dialog = true), pressed: () => surface.dialog },
          { label: 'Pick entrance', icon: Crosshair, title: 'Pick entrance on surface: drag a circle on the Map round the entrance (needs the ground elevation)', run: () => ((entrancePick.on = !entrancePick.on), entrancePick.on && showPanel('map')), pressed: () => entrancePick.on, disabled: () => !surface.tiff || surface.busy },
        ],
      },
      ...(can('rooms') ? [{
        name: 'Rooms',
        items: [
          { label: 'Rooms', icon: Cloud, run: () => showPanel('rooms'), pressed: () => !!panelState.open.rooms },
          { label: 'Chat', icon: MessageSquare, title: 'Notes left in this cave\'s rooms for the others on the project', run: () => showPanel('chat'), pressed: () => !!panelState.open.chat, badge: () => unreadRooms().length },
        ],
      }] : []),
    ],
    Draw: [
      { name: 'Linework', items: [], custom: DrawTools, props: { group: 'Linework' } },
      { name: 'Passage lines', items: [], custom: DrawTools, props: { group: 'Passage lines' } },
      { name: 'Geology and relief', items: [], custom: DrawTools, props: { group: 'Geology and relief' } },
      { name: 'Symbols', items: [{ label: 'Symbols', icon: Shapes, run: () => showPanel('symbols'), pressed: () => !!panelState.visible.symbols }] },
      { name: 'Notes and leaders', items: [], custom: DrawTools, props: { group: 'Annotation' } },
      { name: 'Area fill', items: [], custom: FillTools },
      {
        name: 'Brushes',
        items: [
          { label: 'Boulder brush', icon: Brush, title: 'Boulder brush: drag through a passage on the Map and boulders are strewn where you swept. They stop at the walls. Width and thickness are in the tab that opens', run: () => setTool('brush-blocks'), pressed: () => cave.tool === 'brush-blocks' },
          { label: 'Rubble brush', icon: SprayCan, title: 'Rubble brush: drag through a passage on the Map and small rubble is strewn where you swept. It stops at the walls', run: () => setTool('brush-debris'), pressed: () => cave.tool === 'brush-debris' },
        ],
      },
      { name: 'Erase', items: [], custom: EraseTools },
    ],
    // connecting an instrument is future work: its tab shows only where showInstruments says so
    ...(showInstruments ? { Survey: surveyGroups({ inCave: surveyLayout }) } : {}),
    Sheets: [
      { name: 'Paper and scale', items: [], custom: SheetGroup, props: { part: 'paper' } },
      { name: 'Title block', items: [], custom: SheetGroup, props: { part: 'title' } },
      { name: 'Show', items: [], custom: SheetGroup, props: { part: 'pieces' } },
      { name: 'Style', items: [], custom: MapStyleGroup, props: { part: 'style' } },
      { name: 'Kind', items: [], custom: MapStyleGroup, props: { part: 'kind' } },
      { name: 'Passage', items: [], custom: MapStyleGroup, props: { part: 'passage' } },
      { name: 'Overlaps', items: [], custom: MapStyleGroup, props: { part: 'overlaps' } },
      { name: 'Page', items: [], custom: MapStyleGroup, props: { part: 'page' } },
      { name: 'Ink', items: [], custom: MapStyleGroup, props: { part: 'ink' } },
      { name: 'Section grid', items: [], custom: SheetGroup, props: { part: 'sections' } },
      { name: 'Save', items: [], custom: SheetGroup, props: { part: 'save' } },
    ],
    View: [
      { name: 'Units', items: [{ label: 'Metric', icon: Ruler, run: () => setUnits('metric'), pressed: () => cave.units === 'metric' }, { label: 'Imperial', icon: Footprints, run: () => setUnits('imperial'), pressed: () => cave.units === 'imperial' }] },
      { name: 'Panels', items: [], custom: PanelsGroup },
      { name: 'Drawing scale', items: [], custom: DrawingScale },
      {
        name: 'Map display',
        items: [
          { label: 'Ink style', icon: PenTool, title: 'Ink style: every line drawn as if inked by hand (wobble, thick and thin, tapered ends). Changes only the picture, on screen and on printed sheets', run: () => setOption('handInk', !option('handInk', false)), pressed: () => option('handInk', false) },
          { label: 'Depth shading', icon: Layers, title: 'Depth shading: the passage floor is washed darker the deeper it lies, from the survey itself, with a key in the corner. Seen on the Map from the top', run: () => setOption('depthShade', !option('depthShade', false)), pressed: () => option('depthShade', false) },
          { label: 'Rock halo', icon: Mountain, title: 'Rock halo: kept in the cave, so everyone sees the same (one undo step in Settings)', run: () => (engine.setHalo('show', haloOn() ? 0 : 1), changed()), pressed: () => haloOn() },
          { label: 'Halo settings', icon: SlidersHorizontal, run: () => setPick('halo', 'halo'), pressed: () => cave.pick.kind === 'halo' },
          { label: 'Thaw all', icon: Eye, title: 'Thaw all: show every type that Freeze (or the Map menu) has hidden', run: thawAll, disabled: () => !anyFrozen() },
        ],
      },
      {
        name: 'Passage',
        items: [
          { label: 'Void', icon: Box, title: 'The cave void: the survey passage joined with what clips measured', run: () => setOption('passage3d', 'void'), pressed: () => option<string>('passage3d', 'void') === 'void' },
          { label: 'Survey tube', icon: Cylinder, title: 'The passage from the survey only', run: () => setOption('passage3d', 'tube'), pressed: () => option<string>('passage3d', 'void') === 'tube' },
        ],
      },
      {
        name: '3D colour',
        items: [
          { label: 'Surface', icon: Layers, title: 'Floor, wall and ceiling', run: () => setOption('color3d', 'surface'), pressed: () => option<string>('color3d', 'surface') === 'surface' },
          { label: 'Source', icon: ScanLine, title: 'What shaped each part: clips, drawn sections, LRUD, filled in', run: () => setOption('color3d', 'source'), pressed: () => option<string>('color3d', 'surface') === 'source' },
          { label: 'Trip', icon: Route, title: 'One colour per trip', run: () => setOption('color3d', 'trip'), pressed: () => option<string>('color3d', 'surface') === 'trip' },
          { label: 'Depth', icon: ArrowDownWideNarrow, title: 'Shallow to deep', run: () => setOption('color3d', 'depth'), pressed: () => option<string>('color3d', 'surface') === 'depth' },
        ],
      },
      { name: 'Layout', items: [{ label: 'Reset', icon: LayoutDashboard, run: resetLayout }, ...(showInstruments ? [{ label: 'In-Cave Survey', icon: Tent, run: surveyLayout }] : []), { label: 'Scans', icon: ScanLine, run: workLayout }, { label: 'Aliases', icon: Keyboard, title: 'Aliases and shortcuts: give any function letters to type or keys to press', run: () => (aliases.open = true), pressed: () => aliases.open }] },
      { name: 'Saved layouts', items: [], custom: LayoutGroup },
    ],
  });
  const tabs = $derived(given ?? own);
  /** The tab shown first: the first of the host's own, else Home. */
  const firstTab = untrack(() => (given ? Object.keys(given)[0] : 'Home'));
  let active = $state(firstTab);

  // A running command gets its own tab, in front, with its settings and a way to finish it.
  const CONTEXT = CONTEXT_ID;
  /** A fixed tab (Home, Draw, ...), not a contextual one. */
  const fixedTab = (id: string) => !id.startsWith('\u0000');
  let toolLabels = $state<Record<string, string>>({});
  onMount(() => {
    loadEngine().then(() => (toolLabels = { ...Object.fromEntries(engine.drawTools().map((t) => [t.key, t.label])), eraser: 'Eraser', trim: 'Trim', 'brush-blocks': 'Boulder brush', 'brush-debris': 'Rubble brush' })); // the Eraser draws nothing, so the engine's list does not name it
  });
  // A selected line gets one too, with what can be done to it, so it is easy to adjust.
  let loaded = $state(false);
  onMount(() => {
    loadEngine().then(() => (loaded = true));
  });
  const selections = $derived.by(() => {
    void cave.version;
    void cave.also;
    return loaded && !cave.tool ? selectedIds().map((id) => ({ id, info: engine.lineInfo(id) })) : [];
  });
  $effect(() => {
    // Selected lines that are gone (undone, deleted elsewhere) are dropped from the selection.
    if (loaded && !cave.tool && selections.some((s) => s.info === null)) selectIds(selections.filter((s) => s.info).map((s) => s.id));
  });
  $effect(() => {
    if (copyOp.on && !selections.length) endCopy();
  });
  // Picked things (stations, legs, splays, drawn lines, photos, clips and voice notes, in any mix) share one tab drawn
  // from the property registry: What, a voice note's Playback, one group per registry group they share (a clip's Clip
  // group holds its player), Actions, and Command when lines are among them (specs 2026-12-13-ribbon-registry and
  // 2026-12-14-media-registry). One measurement keeps its own tab;
  // the rock halo, viewframes, section grids and sheets (spec 2026-12-14-sheets-frames-registry),
  // trips, members, scan pages and placed scans come from the registry (spec 2026-12-14-trips-scans-registry).
  const lineIds = $derived(cave.selected && !cave.tool ? selectedIds() : []);
  const pickCount = $derived(cave.picks.length + lineIds.length);
  const BY_REGISTRY = new Set(['station', 'leg', 'splay', 'photo', 'voice', 'trip', 'member', 'scanpage', 'scan', 'halo', 'viewframe', 'sectiongrid', 'sheet']);
  const ownInspector = $derived(!lineIds.length && cave.picks.length === 1 && !BY_REGISTRY.has(cave.picks[0].kind));
  const bySubjects = $derived(!cave.tool && pickCount > 0 && !ownInspector);
  const pickSubjects = $derived.by(() => {
    void cave.version; // read again after a change
    if (!bySubjects) return [];
    const of = (...k: string[]) => cave.picks.filter((p) => k.includes(p.kind)).map((p) => p.id);
    return loadSubjects({ stations: of('station'), shots: of('leg', 'splay'), drawn: lineIds, scans: of('scan'), photos: of('photo'), voiceNotes: of('voice'), measures: of('measure'), trips: of('trip'), members: of('member'), scanPages: of('scanpage'), frames: of('viewframe'), grids: of('sectiongrid'), sheets: of('sheet'), halo: cave.picks.some((p) => p.kind === 'halo') });
  });
  const kindName = (k: string): string => toolLabels[k] ?? symbolDef(k)?.name ?? fillLabel(k) ?? k;
  const facts = $derived(factsOf(pickSubjects, kindName));
  /** One picked voice note: its Playback group. */
  const oneVoice = $derived(pickSubjects.length === 1 && pickSubjects[0].type === 'voice' ? pickSubjects[0] : null);
  // Walls from clips keeps its tab while it is open, behind a running tool (drawing walls along its guides) and a selection
  const mode = $derived(cave.tool ? 'command' : bySubjects || cave.pick.kind ? 'pick' : clipWalls.station ? 'walls' : '');
  // a tool takes over from what is picked
  $effect(() => {
    if (cave.tool) clearPick();
  });
  const contextName = $derived(
    mode === 'command' ? (toolLabels[cave.tool] ?? symbolDef(cave.tool)?.name ?? fillLabel(cave.tool) ?? cave.tool) : mode === 'pick' ? (bySubjects ? tabTitle(facts) : (inspectorFor(cave.pick.kind)?.title ?? '')) : mode === 'walls' ? `Walls from clips at ${clipWalls.label}` : '',
  );
  const commandGroups: Group[] = [
    { name: 'Settings', items: [], custom: ContextOptions },
    { name: 'Command', items: [{ label: 'Done', icon: Check, run: () => (cave.tool = '') }] },
  ];
  const commandGroup: Group = {
    name: 'Command',
    items: [
      {
        label: 'Delete',
        icon: Trash2,
        run: () => {
          const ids = selectedIds();
          cave.selected = '';
          for (const id of ids) engine.deleteLine(id);
          cave.version += 1;
        },
      },
      { label: 'Copy', icon: CopyIcon, run: () => (copyOp.on ? endCopy() : startCopy()), pressed: () => copyOp.on },
      { label: 'Freeze', icon: EyeOff, title: 'Freeze: hide everything of the selected type in every view (the same switch as its tick box in the Map menu). Thaw all, or the Map menu, brings it back', run: () => { endCopy(); applyFreeze(); } },
      { label: 'Done', icon: Check, run: () => { endCopy(); cave.selected = ''; clearPick(); } },
    ],
  };
  // Walls from clips (spec 2026-12-12-clip-lidar, Decision 2): which views get guides, the cut, snapping and Make wall lines
  const wallToggle = (id: string, label: string, icon: Component<any>, title: string): Item => ({ label, icon, title, run: () => setOption(id, !option(id, true)), pressed: () => option(id, true) });
  const wallsGroups: Group[] = $derived([
    { name: 'Views', items: [wallToggle('wallsPlan', 'Plan', MapIcon, 'Wall guides on the Map'), wallToggle('wallsProfile', 'Profile', Activity, 'Floor and ceiling guides in the Profile'), wallToggle('wallsSection', 'Section', Scissors, 'The outline in the Cross Section')] },
    { name: 'Cut', items: [], custom: ClipWallsTab, props: { part: 'cut' } },
    {
      name: 'Use',
      items: [
        wallToggle('wallsSnap', 'Snap to guides', Magnet, 'Points you pick in the Map, Profile and Cross Section snap to the guides'),
        { label: 'Make wall lines', icon: BrickWall, title: 'Turn the guides into wall lines you can edit: one undo step in each panel', run: () => void makeWallLines() },
      ],
    },
    ...(clipWalls.message ? [{ name: 'Result', items: [], custom: ClipWallsTab, props: { part: 'result' } }] : []),
    { name: 'Command', items: [{ label: 'Done', icon: Check, run: closeClipWalls }] },
  ]);
  // what a picked thing's tab holds: the registry for stations, shots and lines; its own inspector otherwise
  const pickGroups = $derived<Group[]>(
    bySubjects
      ? [
          { name: whatName(facts), key: 'pick:what', items: [], custom: PickWhat, props: { subjects: pickSubjects, kindName } },
          ...(oneVoice ? [{ name: 'Playback', key: 'pick:play', items: [], custom: MediaPlayer, props: { subject: oneVoice }, keep: true }] : []),
          ...byGroup(sharedProps(pickSubjects)).map((g) => ({ name: g.group, key: `pick:reg:${g.group}`, items: [], custom: RegistryGroup, props: { part: g.group, subjects: pickSubjects }, keep: g.group === 'Clip' })),
          { name: 'Actions', key: 'pick:actions', items: [], custom: PickActions, props: { subjects: pickSubjects, facts } },
          ...(facts.drawn.length ? [commandGroup] : []),
        ]
      : (() => {
          const own = inspectorFor(cave.pick.kind);
          return own ? own.groups.map((g) => ({ name: g.name, items: [], custom: own.component, props: { part: g.part, kind: cave.pick.kind } })) : [];
        })(),
  );
  let before = firstTab;
  // The active panel's own tab (spec 2026-12-23-panel-tabs-design), listed after the command or pick tab.
  const panelTab = $derived.by(() => {
    const id = panelState.active;
    const def = id ? PANELS[id] : undefined;
    return def?.tab ? { id, title: def.title, groups: def.tab() } : null;
  });
  const commandOn = $derived(mode === 'command' || mode === 'walls');
  const listed = $derived(contextTabs({ command: commandOn ? contextName : '', pick: mode === 'pick' ? contextName : '', panel: panelTab ? { id: panelTab.id, title: panelTab.title } : null }));
  // Clicking into a panel brings its tab to the front; leaving it goes back to the fixed tab. While a command, a pick or
  // Walls from clips is on, the front is left alone (the pick tab is pinned in front, so moving it would flicker): the
  // panel tab stays listed and comes to the front when it ends.
  let lastPanel = '';
  $effect(() => {
    const id = panelState.active;
    untrack(() => {
      let s = { active, before };
      if (lastPanel && lastPanel !== id) s = onPanelLeave(s, lastPanel);
      if (id) s = onPanelActive(s, id, { commandRunning: !!mode, hasTab: !!PANELS[id]?.tab });
      lastPanel = id;
      active = s.active;
      before = s.before;
    });
  });
  // Walls from clips' tab comes to the front when it opens (or comes back after a tool), but other tabs can be opened
  // while it stays open: the Draw tab's Wall tool draws along its guides.
  let wallsFront = false;
  $effect(() => {
    if (mode === 'walls') {
      if (!wallsFront)
        untrack(() => {
          if (fixedTab(active)) before = active;
          active = CONTEXT;
        });
      wallsFront = true;
      return;
    }
    wallsFront = false;
    if (mode) {
      if (fixedTab(active)) before = active;
      active = CONTEXT;
    } else if (active === CONTEXT) {
      // the command or pick ended: back to the active panel's tab, else the fixed tab
      active = untrack(() => (panelTab ? PANEL_PREFIX + panelTab.id : before));
    }
  });
  const shownGroups = $derived(
    active === CONTEXT
      ? mode === 'pick'
        ? pickGroups
        : mode === 'walls'
          ? wallsGroups
          : commandGroups
      : active.startsWith(PANEL_PREFIX)
        ? panelTab && active === PANEL_PREFIX + panelTab.id
          ? panelTab.groups
          : (tabs[before] ?? [])
        : (tabs[active] ?? []),
  );

  // Groups that do not fit the width fold into one button each (the rightmost first); the button opens
  // a popup under it with the group's buttons, two to a row.
  const FOLDED = 96; // width of a folded group
  let barW = $state(0);
  // how wide each group wants to be, by name (a selection's groups come and go, so an index would go stale)
  const groupKey = (g: Group): string => g.key ?? g.name;
  let widths = $state<Record<string, number>>({});
  let openAt = $state<{ i: number; x: number; y: number; w: number } | null>(null);
  const collapsed = $derived.by(() => {
    const out = new Set<number>();
    const w = (i: number) => widths[groupKey(shownGroups[i])] ?? 0;
    const foldable = (i: number) => !out.has(i) && !shownGroups[i].keep && w(i) > FOLDED;
    if (cave.compactRibbon) {
      shownGroups.forEach((_, i) => foldable(i) && out.add(i));
      return out;
    }
    // Fold as few groups as will fit, and among those the ones furthest right (the leftmost groups are the ones used most).
    const need = shownGroups.reduce((n, _, i) => n + w(i), 0) - (barW - 20);
    if (need <= 0) return out;
    const can = shownGroups.map((_, i) => i).filter(foldable).slice(-14);
    let best = -1;
    let bestCount = Infinity;
    let bestRight = -1;
    for (let mask = 1; mask < 1 << can.length; mask++) {
      let saved = 0;
      let count = 0;
      let right = 0;
      for (let b = 0; b < can.length; b++) {
        if (mask & (1 << b)) {
          saved += w(can[b]) - FOLDED;
          count++;
          right += can[b];
        }
      }
      if (saved >= need && (count < bestCount || (count === bestCount && right > bestRight))) {
        best = mask;
        bestCount = count;
        bestRight = right;
      }
    }
    // not even folding everything fits: fold everything that can be
    const chosen = best > 0 ? can.filter((_, b) => best & (1 << b)) : can;
    for (const i of chosen) out.add(i);
    return out;
  });
  // When even folding every group that can fold still leaves the bar too wide (a narrow window with many groups), the
  // rightmost groups that can fold go behind one More button, placed last: as few as needed, so the leftmost keep
  // their own buttons. A group that never folds (`keep`) never goes in. Its popup lists each group under its name.
  const MORE = -1; // `openAt.i` of the More button's popup
  const overflow = $derived.by(() => {
    const out = new Set<number>();
    const shown = (i: number) => (collapsed.has(i) ? FOLDED : (widths[groupKey(shownGroups[i])] ?? 0));
    const room = barW - 20;
    let total = shownGroups.reduce((n, _, i) => n + shown(i), 0);
    if (!barW || total <= room) return out;
    total += FOLDED; // the More button itself
    for (let i = shownGroups.length - 1; i >= 0 && total > room; i--) {
      if (shownGroups[i].keep) continue;
      out.add(i);
      total -= shown(i);
    }
    return out;
  });
  $effect(() => {
    void active;
    void collapsed;
    if (openAt && (openAt.i === MORE ? !overflow.size : !collapsed.has(openAt.i) || overflow.has(openAt.i))) openAt = null;
  });
  function toggleMore(i: number, button: HTMLElement) {
    if (openAt?.i === i) {
      openAt = null;
      return;
    }
    const r = button.closest('section')!.getBoundingClientRect();
    // As wide as the widest group it shows (a registry group lays its fields out in rows, wider than two buttons), on screen.
    const want = i === MORE ? Math.max(0, ...shownGroups.map((g, k) => (overflow.has(k) ? (widths[groupKey(g)] ?? 0) : 0))) : (widths[groupKey(shownGroups[i])] ?? 0);
    const w = Math.min(Math.max(330, want + 14), window.innerWidth - 8);
    openAt = { i, x: Math.max(4, Math.min(r.left, window.innerWidth - w - 4)), y: r.bottom + 2, w };
  }
  function outside(e: PointerEvent) {
    if (openAt && !(e.target as Element).closest('.more, section.collapsed')) openAt = null;
  }

  function keys(e: KeyboardEvent) {
    if (e.key === 'Escape' && pasteOp.on) {
      endPaste(); // Escape drops a waiting paste
      return;
    }
    if (e.key === 'Escape' && copyOp.on) {
      endCopy(); // Escape finishes the Copy command first; the selection stays
      return;
    }
    if (e.key === 'Escape' && openAt) {
      openAt = null;
      return;
    }
    // Escape ends a command first, then empties the whole selection: lines and survey things alike
    if (e.key === 'Escape' && cave.tool) {
      cave.tool = '';
      return;
    }
    if (e.key === 'Escape' && (cave.selected || cave.pick.kind) && !(e.target as Element | null)?.closest?.('input, select, textarea')) {
      cave.selected = '';
      clearPick();
      return;
    }
    if (e.key === 'Escape' && clipWalls.station && !(e.target as Element | null)?.closest?.('input, select, textarea')) {
      closeClipWalls(); // Walls from clips is the last thing Escape ends
      return;
    }
    if (!(e.ctrlKey || e.metaKey) || e.altKey) return;
    const k = e.key.toLowerCase();
    if (k === 'o') (e.preventDefault(), open());
    else if (k === 's') (e.preventDefault(), e.shiftKey ? saveAs() : save());
  }
</script>

<!-- a group's controls in a popup (a folded group's, or each of the More button's), two to a row -->
{#snippet popupGroup(g: Group)}
  <div class="grid">
    {#if g.custom}<g.custom {...(g.props ?? {})} />{/if}
    {#each g.items as item}
      <button class="tool" data-tour={`tool-${item.label}`} class:pressed={item.pressed?.()} disabled={item.disabled?.()} title={item.title} role="menuitem" onclick={() => { item.run(); openAt = null; }}>
        <item.icon size={16} strokeWidth={1.6} />
        <span>{item.label}</span>
      </button>
    {/each}
  </div>
{/snippet}

{#snippet full(g: Group)}
  <section>
    <div class="btns">
      {#if g.custom}<g.custom {...(g.props ?? {})} />{/if}
      {#each g.items as item}
        <button class="tool" data-tour={`tool-${item.label}`} class:pressed={item.pressed?.()} disabled={item.disabled?.()} title={item.title} onclick={item.run}>
          <span class="ico"><item.icon size={22} strokeWidth={1.6} />{#if item.badge?.()}<b class="badge" aria-label="{item.badge?.()} new">{item.badge?.()}</b>{/if}</span>
          <span>{item.label}</span>
        </button>
      {/each}
    </div>
    <div class="gname">{g.name}</div>
  </section>
{/snippet}

<svelte:window onkeydown={keys} onpointerdown={outside} onresize={() => (openAt = null)} />

<header>
  <nav class="tabs">
    {#each Object.keys(tabs) as t}
      <button class:on={t === active} data-tour={`tab-${t}`} onclick={() => (active = before = t)}>{t}</button>
    {/each}
    {#each listed as t, i (t.id)}
      <button class="ctx" class:first={i === 0} data-tour={t.id === CONTEXT ? 'tab-context' : `tab-panel-${t.id.slice(PANEL_PREFIX.length)}`} class:on={active === t.id} onclick={() => (active = t.id)}>{t.label}</button>
    {/each}
    <div class="account">
      {#if can('server')}<PresenceBar /><RoomStatus />{/if}
      <UserMenu />
    </div>
  </nav>
  <div class="bar" data-tour="ribbon-body" bind:clientWidth={barW}>
    {#each shownGroups as g, i (groupKey(g))}
      {#if overflow.has(i)}
        <!-- behind the More button -->
      {:else if collapsed.has(i)}
        <section class="collapsed">
          <div class="btns">
            <button class="tool" data-tour={`group-${g.name}`} class:pressed={openAt?.i === i} aria-haspopup="true" aria-expanded={openAt?.i === i} title={`${g.name}: show the buttons`} onclick={(e) => toggleMore(i, e.currentTarget)}>
              <ChevronDown size={22} strokeWidth={1.6} />
              <span>{g.name}</span>
            </button>
          </div>
          <div class="gname">{g.name}</div>
        </section>
      {:else}
        {@render full(g)}
      {/if}
    {:else}
      <p class="empty">Nothing here yet.</p>
    {/each}
    {#if overflow.size}
      <section class="collapsed">
        <div class="btns">
          <button class="tool" data-tour="group-More" class:pressed={openAt?.i === MORE} aria-haspopup="true" aria-expanded={openAt?.i === MORE} title="More groups that do not fit" onclick={(e) => toggleMore(MORE, e.currentTarget)}>
            <Ellipsis size={22} strokeWidth={1.6} />
            <span>More</span>
          </button>
        </div>
        <div class="gname">More</div>
      </section>
    {/if}
    <!-- every group at full size, unseen, so we know how wide each wants to be -->
    <div class="measure" aria-hidden="true" inert>
      {#each shownGroups as g, i (groupKey(g))}
        <section bind:offsetWidth={widths[groupKey(g)]}>
          <div class="btns">
            {#if g.custom}<g.custom {...(g.props ?? {})} measure={true} />{/if}
            {#each g.items as item}
              <button class="tool" tabindex="-1"><item.icon size={22} strokeWidth={1.6} /><span>{item.label}</span></button>
            {/each}
          </div>
          <div class="gname">{g.name}</div>
        </section>
      {/each}
    </div>
  </div>
  {#if openAt?.i === MORE && overflow.size}
    <div class="more" role="menu" style:left="{openAt.x}px" style:top="{openAt.y}px" style:width="{openAt.w}px">
      {#each shownGroups as g, i (groupKey(g))}
        {#if overflow.has(i)}
          <h4>{g.name}</h4>
          {@render popupGroup(g)}
        {/if}
      {/each}
    </div>
  {:else if openAt && shownGroups[openAt.i]}
    <div class="more" role="menu" style:left="{openAt.x}px" style:top="{openAt.y}px" style:width="{openAt.w}px">
      {@render popupGroup(shownGroups[openAt.i])}
    </div>
  {/if}
</header>

<style>
  header { background: var(--panel); }
  .tabs { display: flex; gap: 2px; padding: 6px 10px 0; align-items: flex-end; }
  .account { margin-left: auto; align-self: center; display: flex; align-items: center; min-width: 0; }
  .tabs button { background: none; border: 0; padding: 6px 14px; color: var(--muted); border-radius: var(--radius) var(--radius) 0 0; cursor: pointer; }
  .tabs button.ctx { color: var(--accent); box-shadow: inset 0 2px 0 var(--accent); }
  .tabs button.ctx.first { margin-left: 10px; }
  .tabs button.on { color: var(--text); background: var(--accent-bg); font-weight: 500; }
  .bar { position: relative; display: flex; box-sizing: border-box; height: var(--ribbon-h); overflow: hidden; padding: 6px 10px; border-top: 1px solid var(--line); }
  section { display: flex; flex-direction: column; align-items: center; height: 100%; padding: 0 12px; border-right: 1px solid var(--line); }
  .btns { display: flex; align-items: center; gap: 4px; height: var(--ribbon-body); overflow: hidden; }
  .ico { position: relative; display: grid; place-items: center; }
  .badge { position: absolute; top: -5px; right: -9px; min-width: 15px; height: 15px; padding: 0 3px; box-sizing: border-box; border-radius: 8px; background: var(--danger); color: #fff; font-size: 10px; font-weight: 700; line-height: 15px; text-align: center; }
  .tool { display: flex; flex-direction: column; align-items: center; gap: 4px; min-width: 58px; box-sizing: border-box; height: calc(var(--ribbon-body) - 1px); justify-content: center; overflow: hidden; padding: 4px 8px; background: none; border: 0; border-radius: var(--radius); cursor: pointer; font-size: 12px; }
  .tool:hover { background: var(--panel-2); }
  .tool:disabled { opacity: 0.45; cursor: default; background: none; }
  .tool:active, .tool.pressed { background: var(--accent-bg); }
  .gname { height: var(--ribbon-name); line-height: var(--ribbon-name); font-size: 11px; color: var(--muted); white-space: nowrap; }
  section.collapsed { width: 96px; box-sizing: border-box; padding: 0 8px; }
  .measure { position: absolute; left: 0; top: 0; display: flex; visibility: hidden; pointer-events: none; white-space: nowrap; height: 100%; padding: 6px 10px; box-sizing: border-box; }
  .more { position: fixed; z-index: 100; /* over dockview's sashes (99) */ width: 330px; box-sizing: border-box; padding: 6px; background: var(--panel); border: 1px solid var(--line); border-radius: var(--radius); box-shadow: 0 6px 20px rgb(0 0 0 / 0.3); max-height: 70vh; overflow: auto; }
  .more h4 { margin: 8px 4px 4px; font-size: 11px; font-weight: 500; color: var(--muted); }
  .more h4:first-child { margin-top: 2px; }
  .more .grid { display: grid; grid-template-columns: 1fr 1fr; gap: 2px; }
  .more .grid > .tool, .more :global(.tools) > :global(.tool) { flex-direction: row; justify-content: flex-start; gap: 8px; min-width: 0; height: 30px; padding: 4px 10px; font-size: 13px; text-align: left; }
  .more :global(.tools) { display: grid; grid-template-columns: 1fr 1fr; gap: 2px; height: auto; grid-column: 1 / -1; }
  .more .grid > :global(div) { grid-column: 1 / -1; }
  .empty { color: var(--muted); margin: 0; align-self: center; }
</style>
