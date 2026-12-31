<script lang="ts">
  import { dlog } from '../lib/native-bluetooth';
  import { ask } from '../lib/ask';
  import { caveMode } from '../lib/cave-mode.svelte';
  import { HOLDS, setViewHold, viewHold } from '../lib/view-hold';
  import { padCave } from '../lib/pad-cave.svelte';
  import { LOOK_FROM, mapCommands } from '../lib/map-commands';
  import { tapLetsGo } from '../lib/pick-run';
  import { offerCommands } from '../lib/panel-commands.svelte';
  import { moveToOtherLevel } from '../lib/line-level';
  import { looks } from '../lib/ink';
  import { onMount, untrack } from 'svelte';
  import { LocateFixed, ChevronDown, Home, Maximize, Box, Square, Eye, Library, Lock, Pin, X } from '@lucide/svelte';
  import PanelUndo from './PanelUndo.svelte';
  import { isSymbolKind, needsWords, symbolDef, withLabelSpot } from '../lib/symbols';
  import { drawing, liveStyle } from '../lib/line-style.svelte';
  import { cursorsFor, presence as room, reportCursor } from '../lib/presence.svelte';
  import { parseStyle, styleText } from '../lib/line-style-text';
  import TripTimeline from './TripTimeline.svelte';
  import { GRID_OPACITY_DEFAULT, gridChoice } from '../lib/sketch-grid';
  import { engine, loadEngine, SCAN_LOOK_DEFAULT, type Scene, type TypeStyle } from '../lib/engine';
  import { CaveView, type Projection } from '../lib/viewport/cave-view';
  import { CAPTURE } from '../lib/capture-build';
  import { fitPlane, heightSurface } from '../lib/plane';
  import { markViewUsed, registerSelectAll } from '../lib/select-all';
  import { copyGhost, copyOp, copyPress, endCopy, endPaste, pasteGhost, pasteOp, pastePlace, registerClipView } from '../lib/view-clip.svelte';
  import { openNewText, openTextEdit } from '../lib/text-edit.svelte';
  import { openContextMenu } from '../lib/context-menu.svelte';
  import { lineCandidate, lineItems, stationItems, viewItems } from '../lib/context-items';
  import { closeCycle, offerStack, type Candidate } from '../lib/cycle.svelte';
  import { phone } from '../lib/phone.svelte';
  import { isClipInfo, isStill, mediaLayerKind, photoCounts } from '../lib/photo-files';
  import { photos } from '../lib/photos.svelte';
  import { lens, shownDirections } from '../lib/photo-directions.svelte';
  import { playingCloud, restingClouds } from '../lib/clip-clouds.svelte';
  import { clipsAt, currentOptions, guideSets, openClipWalls } from '../lib/clip-walls.svelte';
  import type { MenuEntry } from '../lib/context-menu.svelte';
  import { snapEase, zoomKeep } from '../lib/depth-view';
  import { snap, clearPick, cycle, escapePick, pickBuiltUp, toggleSnap } from '../lib/snap.svelte';
  import SnapButton from './SnapButton.svelte';
  import type { PickKind } from '../lib/cave.svelte';
  import { gatherSelected, cave, changed, haloFade, haloOn, haloReach, option, setOption, selectedIds, selectIds, toggleSelected, setPick, togglePick, addPick, dropPick, setShowSections, wireFilter, toolStyle } from '../lib/cave.svelte';
  import { layersData, scanTripShown, switchLayers, switchTrips } from '../lib/layers.svelte';
  import { thawAll } from '../lib/freeze-apply';
  import { tolerancePx } from '../lib/commands';
  import { CUBE_SIZES, ViewCube, cubePx } from '../lib/viewport/view-cube';
  import { onTheme } from '../lib/theme';
  import { panelState, setPanelTitle, showPanel } from '../lib/workspace.svelte';
  import { noteCounts } from '../lib/voice-files';
  import { voice } from '../lib/voice.svelte';
  import { setActiveView } from '../lib/snapshot';
  import { cleanUrl, cleaned, have, mapUrl, refreshCavePages, scans } from '../lib/scans.svelte';
  import { room as caveRoom } from '../lib/room.svelte';
  import { sketchTitle } from '../lib/place-words';
  import { liveSketch, place, take, trying } from '../lib/place.svelte';
  import { liveScans } from '../lib/live-scan';
  import SketchTurn from './SketchTurn.svelte';
  import { SKETCH, parseScanRef, piecePath, placedRef } from '../lib/scan-ref';
  import { locateEntrance, entrancePick, pickEntrance, pickUndoable, surface, undoEntrancePick } from '../lib/surface.svelte';
  import { passageLog } from '../lib/passage-log';
  import { terrainSampler } from '../lib/terrain';
  import { formatLength, unitName } from '../lib/units';
  import { buildVoid, stopVoid, voidState } from '../lib/void.svelte';

  let wrap: HTMLDivElement;
  let gl: HTMLCanvasElement;
  let overlay: HTMLCanvasElement;
  let cubeHost: HTMLDivElement;
  let view: CaveView | null = null;
  /** Bumped when the light or dark theme changes (cleaned scans are drawn in the theme's text colour). */
  let themeTick = $state(0);
  /** Set once the view exists, so the effects that feed it run again then. */
  let viewReady = $state(false);
  /** The view once it is up, for what is laid over it. */
  let drawnView = $state.raw<CaveView | null>(null);

  let depthColor = $state(false);
  // The Show menu's switches are settings that follow the account (Nathan, 2026-12-20: visibility is a preference).
  const walls = $derived(option('showWalls', true));
  const passage = $derived(option('showPassage', true)); // the passage surface (the cave void) shows from the start
  const fillGaps = $derived(option('fillGaps', true));
  const measuredTube = $derived(option('measuredTube', false));
  let projection = $state<Projection>('perspective');
  let status = $state('');
  let loaded = $state(false);
  let scene = $state.raw<Scene | null>(null);
  let palette = $state<TypeStyle[]>([]);
  let showMenu = $state(false);
  /** The Map panel's height, so its menu can scroll instead of running off the bottom. */
  let vpHeight = $state(0);
  let cubeMenu = $state(false);
  let cube: ViewCube | undefined;
  const cubeSize = $derived(String(option('cubeSize', 'medium')));
  $effect(() => {
    const px = cubePx(cubeSize);
    untrack(() => cube?.setSize(px));
  });
  /** The survey's own marks (survey line, splays, sweeps, walls and LRUD from the survey, stations, labels, loop
   *  closures, ties): listed in their own group near the top, apart from drawings, so a cave with many drawn types
   *  never pushes them out of sight. The keys are the survey block of the type palette (crates/cave-style). */
  const SURVEY_KEYS = new Set(['centerline', 'centerline-behind', 'splay', 'sweep', 'splay-feature', 'splay-ridge', 'splay-generic', 'passage-wall', 'lrud', 'station', 'label', 'closure', 'tie', 'closure-note']);
  /** The cave's layers and trips (the phone's Map menu switches their Show in the cave: spec 2026-12-23-layers). */
  const layerData = $derived.by(() => {
    void showMenu;
    return loaded ? layersData() : { rows: [], groups: [], states: [], trips: [] };
  });
  const MEDIA_KINDS = new Set(['scan', 'photo', 'clip', 'voice', 'clip-points', 'profile', 'profile-wall', 'underlying']);
  const surveyListed = $derived(layerData.rows.filter((r) => !!r.kind && SURVEY_KEYS.has(r.kind)));
  /** The Map menu is the Map's: of the drawn layers, the plan's only (Profile and Sections layers are the Layers panel's). */
  const planRows = $derived(layerData.rows.filter((r) => !r.plane || r.plane === 'plan'));
  const drawnListed = $derived(planRows.filter((r) => r.own || (!!r.kind && !SURVEY_KEYS.has(r.kind) && !MEDIA_KINDS.has(r.kind) && !r.kind.startsWith('symfam-'))));
  const symbolTypes = $derived(planRows.filter((r) => !!r.kind?.startsWith('symfam-')));
  /** The media layers' Show (Scans & media): photo, clip and voice-note marks on the Map follow them. */
  const mediaShown = $derived.by(() => {
    void cave.version;
    const rows = loaded ? layersData().rows : [];
    const on = (k: string) => rows.find((r) => r.kind === k)?.show ?? true;
    return { photo: on('photo'), clip: on('clip'), voice: on('voice') };
  });
  /** A media layer's row for the phone's Map menu (absent when the cave has nothing on it). */
  const mediaRow = (k: string) => layerData.rows.find((r) => r.kind === k);
  const anyHidden = $derived(layerData.rows.some((r) => !r.show) || layerData.trips.some((t) => !t.show));
  /** Switches a layer's Show in the cave (one step in Layers). */
  const showLayer = (id: string, on: boolean) => (switchLayers([id], 'show', on), refresh());
  /** Each type's colour now, for the swatches that make the Show menu the map's key (read again when it opens). */
  const swatch = $derived.by(() => {
    void showMenu;
    return looks();
  });

  /** Draws whichever cave the engine has open, framed from the home view. */
  function show() {
    if (!view) return;
    cave.run = '';
    changed();
    scene = engine.scene(cave.adjusted, wireFilter());
    view.setScene(scene);
    view.setShowLabels(scene?.labels !== false);
    loadPassage();
  }

  $effect(() => {
    const u = cave.units; // read first so the effect always tracks it
    view?.setUnits(u);
  });

  // The Map panel's tab names the open cave ("Map - Pitfall Cave"); the phone has no dock, so this does nothing there.
  $effect(() => {
    setPanelTitle('map', cave.hasCave && cave.name ? `Map - ${cave.name}` : 'Map');
  });

  // The view lock (View tab, or the padlock beside the cube): the map cannot be turned by accident while sketching.
  // How the view may move (Free, Pinned, Locked; lib/view-hold.ts), however it changed: the cube menu, the View tab, a key
  const hold = $derived(padCave.on || phone.on ? 'pin' : viewHold()); // in the cave the Map stays seen from the top; a phone is only for that
  const locked = $derived(hold === 'lock');
  $effect(() => {
    const h = hold; // read first so the effect always tracks it
    view?.setViewHold(h);
  });

  // Cross-section sketches sit beside their stations and follow every edit, filter and toggle.
  $effect(() => {
    void cave.version;
    void cave.adjusted;
    const on = cave.showSections.map;
    const profileOn = cave.showSections.profileSketches;
    // the Map's own plan sketches; always shown while a drawing tool is in use, so what is drawn can be seen
    const planOn = cave.showSections.planSketches || !!cave.tool;
    if (!loaded) return; // these settings can change before the engine has loaded; it runs again once it has
    untrack(() => {
      view?.setShowSections(on);
      view?.setShowProfileSketches(profileOn);
      if (view && on) view.setSections(engine.mapSections(cave.adjusted, wireFilter()));
      if (view && profileOn) view.setProfileSketches(engine.mapProfileSketches(cave.adjusted, wireFilter()));
      view?.setMapLines(planOn ? engine.mapLines(cave.adjusted, wireFilter()) : []);
    });
  });

  // On the phone a tap adds a line to the selection (or takes it out); only a tap on nothing clears it.
  // On the desktop, as in CAD programs, a click adds, Shift-click takes out, and Escape clears.
  $effect(() => {
    const on = phone.on;
    void viewReady;
    untrack(() => {
      if (view) {
        view.appendSelect = on;
        view.cadSelect = !on;
      }
    });
  });

  // The ground grid (the same choice as the Profile and Cross Section) under the map.
  $effect(() => {
    const spec = gridChoice(option('sketchGrid', '2'));
    const opacity = Number(option('gridOpacity', GRID_OPACITY_DEFAULT));
    void viewReady;
    void cave.version;
    void cave.adjusted;
    untrack(() => {
      // the grid's 0,0 is the entrance station when the engine knows it; the view falls back to the first station
      const e = loaded ? engine.geoEntranceXyz(cave.adjusted) : [];
      view?.setGrid(spec, opacity, e.length >= 2 ? [e[0], e[1]] : null);
    });
  });

  // Microphone marks (with counts) beside the stations that have voice notes; the Voice notes layer's Show hides them,
  // never the stations.
  $effect(() => {
    const list = voice.list;
    const on = mediaShown.voice;
    const ready = loaded;
    untrack(() => {
      if (!view || !ready) return;
      view.setVoiceMarks(on ? noteCounts(list) : {});
    });
  });

  type ScanPlacement = ReturnType<typeof engine.scanPlacements>[number];
  type ScanItem = Parameters<CaveView['setScans']>[0][number];
  /** Counts the view's drawings while a sketch is picked, so the handle over it moves along. */
  let frames = $state(0);
  /** Draws the placed scans again as they stand now. */
  let drawScans = () => {};
  // Scans placed under the map follow every edit, adjustment, filter, and the settings in the Scans panel.
  $effect(() => {
    void cave.version;
    void cave.adjusted;
    void scans.paths.length;
    void scans.fetched; // a page of the cave arrived from the server
    // the Scans layer (and each trip on it) decides which scans show: scanTripShown below
    // each scan's look (clean paper, strength, opacity) is its own, kept in the cave; a cleaned scan is drawn in the
    // theme's text colour (follows a theme change); a picked scan is tinted
    void cleaned.ready;
    void themeTick;
    const pickedScans = new Set(cave.picks.filter((p) => p.kind === 'scan').map((p) => p.id));
    const halo = haloOn();
    const ink = option('handInk', false); // Ink style: the lines are redrawn
    const byLayer = option('layerLooks', false); // Layer looks: every line in its layer's look
    const shade = option('depthShade', false);
    const haloM = haloReach();
    const haloF = haloFade();
    // the surface photo rides with the scans, under all of them
    void viewReady;
    const layers = surface.layers;
    const photoUrl = surface.photoUrl;
    const photoActual = photoSize;
    const terrain = surface.terrain;
    const photoOn = option('surfacePhoto', true);
    const profileOn = cave.showSections.profileSketches; // the Profile's scans stand up along their runs with its lines
    const engineLoaded = loaded; // nothing can be asked of the engine before it has loaded
    untrack(() => {
      if (!view || !engineLoaded) return;
      view.setHalo(halo, haloM, haloF);
      view.setHandInk(ink);
      view.setLayerLooks(byLayer);
      view.setDepthShade(shade);
      // A scan lies in the plane of the stations it is matched to, so it touches them (and lies level when it has none, at the survey's average height).
      const all = scene?.stations ?? [];
      const surveyZ = all.length ? all.reduce((t, st) => t + st.at[2], 0) / all.length : (scene?.bounds?.[2] ?? 0);
      const planeFor = (ids: string[] | undefined): [number, number, number] => {
        const pts = (ids ?? []).map((id) => all.find((st) => st.id === id)?.at).filter((v): v is [number, number, number] => !!v);
        return fitPlane(pts, surveyZ);
      };
      // ...and rises and falls with them: the picture is carried over a surface through those stations
      const heightFor = (ids: string[] | undefined) => {
        const pts = (ids ?? []).map((id) => all.find((st) => st.id === id)?.at).filter((v): v is [number, number, number] => !!v);
        return pts.length >= 3 ? heightSurface(pts, surveyZ) : null;
      };
      const scanInk = getComputedStyle(document.documentElement).getPropertyValue('--text').trim();
      const item = (p: ScanPlacement): ScanItem | null => {
        const look = p.look ?? SCAN_LOOK_DEFAULT;
        const named = piecePath(p.path, p.piece);
        const ref = placedRef(p, 'map');
        const url = look.clean ? cleanUrl(p.path, look.strength, scanInk) : mapUrl(p.path);
        // a cleaned page gets its own key, so the view loads it as a new picture
        return url ? { key: `${p.trip}/${named}${look.clean ? `#clean${look.strength}${scanInk}` : ''}`, url, matrix: p.matrix, z: surveyZ, plane: planeFor(p.stations), height: heightFor(p.stations), opacity: look.opacity, trim: p.trim, warp: p.warp, ref, selected: pickedScans.has(ref) } : null;
      };
      const placedMap = engine.scanPlacements('map', cave.adjusted).filter((p) => scanTripShown(p.trip) && have(p.path));
      // what each placement comes to is worked out once, so a drag works out only the sketch that moves
      const items = new WeakMap<ScanPlacement, ScanItem | null>();
      const list: ScanItem[] = []; // what is under or over the placed scans: the Profile's, the surface photo
      for (const { run, axes, scans: placed } of profileOn ? engine.scanProfilePlacements(cave.adjusted) : []) {
        for (const p of placed) {
          if (!scanTripShown(p.trip) || !have(p.path)) continue;
          const look = p.look ?? SCAN_LOOK_DEFAULT;
          const ref = placedRef(p, `profile:${run}`);
          const url = look.clean ? cleanUrl(p.path, look.strength, scanInk) : mapUrl(p.path);
          if (url) list.push({ key: `${ref}${look.clean ? `#clean${look.strength}${scanInk}` : ''}`, url, matrix: p.matrix, z: surveyZ, stand: axes, opacity: look.opacity, trim: p.trim, warp: p.warp, ref, selected: pickedScans.has(ref) });
        }
      }
      if (photoOn && photoUrl && layers?.photo_matrix) {
        // The picture must cover the recorded window whatever size the service sent: scale the pixel columns by recorded / actual.
        const m = layers.photo_matrix.slice();
        const rec = layers.photo_size;
        if (rec && photoActual && photoActual.url === photoUrl && photoActual.w > 0 && photoActual.h > 0 && (photoActual.w !== rec[0] || photoActual.h !== rec[1])) {
          const kx = rec[0] / photoActual.w;
          const ky = rec[1] / photoActual.h;
          m[0] *= kx; m[3] *= kx; // a, d: per pixel across
          m[1] *= ky; m[4] *= ky; // b, e: per pixel down
        }
        // On the ground when its heights are known, else level at the survey's height like a scan.
        const ground = terrain ? terrainSampler(terrain) : null;
        const height = ground ? (x: number, y: number) => ground(x, y) ?? surveyZ : null;
        list.push({ key: 'surface-photo', url: photoUrl, matrix: m, z: surveyZ, plane: null, height, opacity: 0.5, trim: null, warp: null, order: -11 });
      }
      drawScans = () => {
        const own = liveScans(placedMap, 'map', liveSketch()).map((p) => {
          if (!items.has(p)) items.set(p, item(p));
          return items.get(p) ?? null;
        });
        view?.setScans([...own.filter((i) => i !== null), ...list]);
      };
      drawScans();
    });
  });

  // A sketch being dragged on its page, or turned here, is drawn where it stands on every move.
  $effect(() => {
    void trying.now;
    void place.dragging;
    untrack(() => drawScans());
  });

  // The photo's received size, read once per picture (it may differ from the size recorded).
  let photoSize = $state<{ url: string; w: number; h: number } | null>(null);
  $effect(() => {
    const url = surface.photoUrl;
    if (!url) {
      photoSize = null;
      return;
    }
    const img = new Image();
    let live = true;
    img.onload = () => { if (live) photoSize = { url, w: img.naturalWidth, h: img.naturalHeight }; };
    img.src = url;
    return () => { live = false; };
  });

  // The ground above the cave: contours (labelled in the display unit) and the terrain, each with its own switch.
  const surfaceShown = $derived(surface.layers !== null);
  $effect(() => {
    void viewReady;
    const layers = surface.layers;
    const terrain = surface.terrain;
    const contoursOn = option('surfaceContours', true);
    const terrainOn = option('surfaceTerrain', false);
    const unit = unitName(cave.units);
    untrack(() => {
      view?.setContours(layers?.contours ?? [], unit, contoursOn);
      view?.setTerrain(terrain, terrainOn);
    });
  });

  // "Pick entrance on surface" (the ribbon's Pick entrance button): press for the centre, drag for the
  // radius, let go. Escape gives up. It runs while the pointer is down on the map, so the keys are
  // heard on the window: the press does not reach the map's own handlers to give it focus.
  $effect(() => {
    const on = entrancePick.on;
    void viewReady;
    untrack(() => {
      view?.setCirclePick(on);
      if (on) entrancePick.message = 'Drag a circle round the entrance on the map; Escape to stop.';
      else if (entrancePick.message.startsWith('Drag a circle')) entrancePick.message = '';
    });
    if (!on) return;
    const esc = (e: KeyboardEvent) => {
      if (e.key !== 'Escape') return;
      e.preventDefault();
      entrancePick.on = false;
    };
    window.addEventListener('keydown', esc);
    return () => window.removeEventListener('keydown', esc);
  });
  async function circlePicked(cx: number, cy: number, r: number) {
    if (r < 1) {
      entrancePick.message = `Drag a bigger circle: at least ${formatLength(1, cave.units, 1)} across from the centre.`;
      return; // stays on for another try
    }
    entrancePick.on = false;
    entrancePick.message = 'Moving the entrance and downloading the surface for it…';
    entrancePick.message = await pickEntrance(cx, cy, r);
  }
  /** One button: GPS fix as the entrance (A1 is made in a cave with no stations), the ground there, the entrance to the lowest ground nearby. */
  async function locate() {
    if (entrancePick.locating) return;
    entrancePick.locating = true;
    showMenu = false;
    entrancePick.canUndo = false;
    entrancePick.message = 'Getting your location…';
    try {
      entrancePick.message = await locateEntrance((t) => (entrancePick.message = t));
    } finally {
      entrancePick.locating = false;
    }
    void refresh();
  }
  function undoPick() {
    entrancePick.message = undoEntrancePick();
  }
  // The message's Undo goes once anything else is edited or undone (the Map's Undo may already have taken the pick back).
  $effect(() => {
    void cave.version;
    void cave.opened;
    untrack(() => {
      if (entrancePick.canUndo && !pickUndoable()) entrancePick.canUndo = false;
    });
  });

  // Something asks the Map to centre on a station (a right-click's Show on the map, the survey).
  let handledFocus = cave.focus.seq;
  $effect(() => {
    const f = cave.focus;
    if (f.seq === handledFocus) return;
    handledFocus = f.seq;
    untrack(() => view?.focusStation(f.id));
  });

  // The selected map line is fitted again at another detail.
  let handledRefit = cave.refit.seq;
  $effect(() => {
    const r = cave.refit;
    if (r.seq === handledRefit) return;
    handledRefit = r.seq;
    untrack(() => view?.refitLine(r.id, r.detail));
  });

  // Other people's pointers on the plan.
  $effect(() => {
    for (const o of Object.values(room.cursors)) void o.seen;
    void room.people.length;
    const list = cursorsFor('map', '').map((o) => ({ x: o.x, y: o.y, name: o.person?.name ?? '', color: o.person?.color ?? '#888888', avatar: o.person?.avatar ?? null }));
    untrack(() => view?.setRemoteCursors(list));
  });

  // A new drawing scale sizes the dashes and fills again.
  $effect(() => {
    void drawing.scale;
    view?.refreshDrawing();
  });

  // A style being dragged in the ribbon shows at once.
  $effect(() => {
    void liveStyle.v;
    view?.requestRender();
  });

  // The Copy command on the map: running, and its base point.
  $effect(() => {
    const on = copyOp.on && copyOp.view === 'map';
    const base = copyOp.base ? ([copyOp.base[0], copyOp.base[1]] as [number, number]) : null;
    view?.setCopy(on, base);
  });
  $effect(() => {
    const pasting = pasteOp.on && pasteOp.view === 'map';
    view?.setPaste(pasting);
  });

  // The selected line gets a halo and, on the map, handles; Delete removes a selected map line.
  $effect(() => {
    const ids = selectedIds();
    void cave.also;
    view?.setSelectedLine(ids.length === 1 ? ids[0] : '');
    view?.setSelectedLines(ids);
  });
  /** Opens or closes the Show menu; opening re-reads what the cave has, so what was just drawn is listed. */
  function openMenu() {
    showMenu = !showMenu;
    if (showMenu) scene = engine.scene(cave.adjusted, wireFilter());
  }
  function onKey(e: KeyboardEvent) {
    if (e.key === 'Escape' && showMenu) {
      showMenu = false;
      return;
    }
    if (e.key === 'Escape' && view?.cancelPlacing()) return; // a point being placed from a grip's menu is dropped
    // Object snap: F3 switches it, Tab moves to the next thing in reach, Escape drops what a pick built up (track points, acquired points).
    if (e.key === 'F3') {
      e.preventDefault();
      toggleSnap();
      view?.requestRender();
      return;
    }
    if (e.key === 'Tab' && view?.wantsPoint() && snap.on) {
      e.preventDefault();
      cycle();
      view.requestRender();
      return;
    }
    if (e.key === 'Escape' && pickBuiltUp()) {
      escapePick();
      view?.requestRender();
      return;
    }
    if ((e.metaKey || e.ctrlKey) && e.key.toLowerCase() === 'z') {
      e.preventDefault();
      if ((e.shiftKey ? engine.redo('map') : engine.undo('map'))) changed();
      return;
    }
    if ((e.key === 'Delete' || e.key === 'Backspace') && cave.selected && selectedIds().some((id) => view?.hasMapLine(id))) {
      e.preventDefault();
      const ids = selectedIds().filter((id) => view?.hasMapLine(id));
      cave.selected = '';
      for (const id of ids) engine.deleteLine(id);
      changed();
    } else if (e.key === 'Escape' && cave.selected && !copyOp.on) {
      cave.selected = '';
    }
  }

  // How a stroke drawn on the map becomes a curve follows the running command's settings.
  $effect(() => {
    const tol = tolerancePx(option('detail', 5));
    const pressure = option('pressure', true);
    const close = option('close', false);
    const finger = option('finger', true);
    const symbolSize = option('symbolSize', 1.5);
    const label = option('label', '');
    view?.setDrawOptions({ tolerancePx: tol, pressure, close, finger, symbolSize, label });
    view?.setBrushRadius(option('brushSize', 3) / 2);
  });

  // The picked drawing tool: drawing on the map goes to its plan, from the Top or Bottom view.
  let drawHint = $state('');
  $effect(() => {
    const tool = cave.tool;
    view?.setDrawTool(tool);
    untrack(() => clearPick()); // a new tool starts with a clean pick: no track points, no last point (untracked: it reads and writes the snap state)
    drawHint = '';
  });

  // The station the Cross Section panel shows is ringed on the map, while that panel can be seen.
  $effect(() => {
    const id = cave.pick.kind === 'station' ? cave.pick.id : '';
    view?.setSelected(id);
    view?.setSelectedShot(cave.pick.kind === 'leg' || cave.pick.kind === 'splay' ? cave.pick.id : '');
    // everything picked on a touch screen is lit, not only the first
    view?.setPicked(cave.picks.filter((p) => p.kind === 'station').map((p) => p.id), cave.picks.filter((p) => p.kind === 'leg' || p.kind === 'splay').map((p) => p.id));
  });

  // Depth points of station clips: every card-placed clip at rest, the playing one filling in with its camera and path.
  // Thinned until zoomed close. Map menu > Survey > Clip depth points hides them (and the Profile's and Section's dots).
  let clipKeep = $state(0.15);
  /** Where a clip's station is drawn (as the view shows it: adjusted or not); its own survey position otherwise. */
  const shownAt = (station: string, own: [number, number, number]): [number, number, number] => scene?.stations.find((s) => s.id === station)?.at ?? own;
  const snaps = new Map<string, { yaw: number; shift: [number, number, number] } | null>();
  $effect(() => {
    void photos.list;
    void photos.place;
    void scene;
    const on = option('showClipPoints', true);
    const keep = clipKeep;
    const ready = loaded;
    untrack(() => {
      if (!view || !ready) return;
      view.setShowClipPoints(on);
      view.setClipClouds(on ? restingClouds(keep).flatMap((c) => { const at = shownAt(c.station, c.origin); return [{ id: c.id, at, points: c.points, colours: c.colours, faint: c.faint }]; }) : []);
    });
  });
  // Walls from clips: the plan guides at the cut height over each station as the view shows it (the engine cuts them in
  // the adjusted positions, so they move with the station when the view shows it unadjusted). The open station's, and
  // those kept while the Clip depth points layer is on. Derived, never stored.
  $effect(() => {
    void scene;
    const ready = loaded;
    const sets = ready ? guideSets() : []; // reads the options, the clips, the layer and the cave: a change redraws
    const height = currentOptions().height;
    untrack(() => {
      if (!view || !ready) return;
      view.setClipGuides(
        sets.flatMap((g) => {
          const clip = clipsAt(g.station).find((id) => photos.place[id]?.origin);
          const own = clip ? photos.place[clip]!.origin! : null;
          if (!own || !g.plan.length) return [];
          const at = shownAt(g.station, own);
          const [dx, dy] = [at[0] - own[0], at[1] - own[1]];
          return [{ lines: g.plan.map((l) => ({ points: l.points.map(([x, y]) => [x + dx, y + dy] as [number, number]), closed: l.closed })), z: at[2] + height, snap: g.snap }];
        }),
      );
    });
  });
  /** "Walls from clips at A4…", where the station has clips with depth (none otherwise). */
  const wallsItems = (station: string, label: string): MenuEntry[] => (clipsAt(station).length ? ['separator', { label: `Walls from clips at ${label}…`, run: () => void openClipWalls(station, label) }] : []);

  // the selected clip's phone path at rest (Map and 3D; the playing clip draws its own as it goes)
  $effect(() => {
    const sel = photos.selected;
    const place = sel ? photos.place[sel] : null;
    const playing = photos.playing?.id === sel;
    void scene;
    void cave.version;
    const ready = loaded;
    untrack(() => {
      if (!view || !ready) return;
      if (!sel || !place?.origin || !place.station || playing) return view.setSelectedClipPath(null);
      view.setSelectedClipPath({ at: shownAt(place.station, place.origin), path: engine.clipPath(sel, Infinity) });
    });
  });
  $effect(() => {
    const play = photos.playing;
    const on = option('showClipPoints', true);
    const keep = clipKeep;
    untrack(() => {
      if (!view) return;
      const pc = on && play ? playingCloud(keep) : null;
      if (!pc || !play) return view.setClipPlayback(null);
      if (!snaps.has(play.id)) snaps.set(play.id, engine.clipSnap(play.id));
      const half = lens();
      view.setClipPlayback({
        id: play.id, at: shownAt(pc.cloud.station, pc.cloud.origin), points: pc.cloud.points, colours: pc.cloud.colours, faint: pc.cloud.faint, path: pc.path,
        heading: play.heading, tilt: play.tilt, half: [half.h, half.v], snap: snaps.get(play.id) ?? null, k: snapEase(pc.t, pc.cloud.firstCard),
      });
    });
  });

  // Camera marks (with counts) beside stations that have photos; the selected station's photo and clip directions
  // (following a playing clip). The Photos and Clips layers' Show hide them, never the stations.
  const photoDirs = $derived.by(() => shownDirections());
  $effect(() => {
    const list = photos.list;
    const dirs = photoDirs;
    const shown = mediaShown;
    const ready = loaded;
    untrack(() => {
      if (!view || !ready) return;
      view.setPhotoMarks(photoCounts(list.filter((p) => shown[mediaLayerKind(p)])));
      const half = lens().h;
      view.setPhotoDirections(dirs.filter((d) => d.now.map !== null && shown[d.layer]).map((d) => ({ station: d.station, bearing: d.now.map!, half, wedge: d.mapSweep })));
    });
  });

  // A plain click on a station picks it for the Cross Section panel (a drag orbits, as always).
  let down: { x: number; y: number } | null = null;
  /** What was selected when the press began (before it added anything): what the selection cycling list builds on. */
  let pressBase: { lines: string[]; picks: { kind: PickKind; id: string }[] } = { lines: [], picks: [] };
  // in the cave (phone or iPad) a tap on a station picks it; the cross sections beside stations are not dragged there
  $effect(() => {
    const on = caveMode.on;
    const naming = !!place.ask; // a click on a station names a spot on a scan page, even under a cross section
    const inPad = padCave.on;
    if (view) {
      view.dragSections = !on && !inPad && !naming;
      view.bottomInset = on ? 52 : 0;
      view.requestRender();
    }
  });
  function onDown(e: PointerEvent) {
    showMenu = false; // a press on the map closes the Show menu
    cubeMenu = false;
    wrap.focus({ preventScroll: true }); // so Delete and Escape reach the map
    // a second finger makes it a pinch or a twist, never a tap
    down = e.button === 0 && e.isPrimary ? { x: e.clientX, y: e.clientY } : null;
  }
  function onUp(e: PointerEvent) {
    const d = down;
    down = null;
    const lines = view?.takePressStack() ?? [];
    // a click during Copy or Paste is a point for that command: it picks nothing under it (picking would end the Copy)
    if (!d || !view || cave.tool || copyOp.on || pasteOp.on || Math.hypot(e.clientX - d.x, e.clientY - d.y) > (e.pointerType === 'mouse' ? 4 : 10)) return; // a finger is never quite still
    // a spot on a scan page is waiting for its station's name: the station clicked is it, and nothing is picked
    if (place.ask) {
      const st = view.stationsAt(e.clientX, e.clientY)[0];
      if (st) take(st.label);
      return;
    }
    // Everything under the click, topmost first: drawn lines (drawn over the survey), then stations, then legs and splays.
    // The first is selected; when there is more than one, the selection cycling list offers the rest.
    // the nearest station within the usual reach, and others only when they truly sit on the same spot (two levels in plan)
    const stations = view.stationsAt(e.clientX, e.clientY, e.pointerType !== 'mouse' && !phone.on ? 20 : undefined).filter((st, i) => i === 0 || st.d <= 7);
    const same = (a: number[], b: number[]) => a[0] === b[0] && a[1] === b[1] && a[2] === b[2];
    // a leg or splay running out of a station under the click is that station's own, not something stacked on it
    const shots = view.shotsAt(e.clientX, e.clientY).filter((sh) => !stations.some((st) => same(st.at, sh.from) || same(st.at, sh.to)));
    const labelAt = (p: number[]) => scene?.stations.find((st) => same(st.at, p))?.label ?? '?';
    // the phone: a tap adds or takes out. The desktop, as in CAD programs: a click adds, Shift-click takes out.
    const pick = (kind: PickKind, id: string) => (phone.on ? togglePick(kind, id) : e.shiftKey ? dropPick(kind, id) : addPick(kind, id));
    const pickStationNow = (id: string, label: string, final: boolean) => {
      cave.station = id;
      pick('station', id);
      // an open Cross Section turns to a station picked on its own; a closed one stays closed (no panel opens another)
      if (!final || phone.on || e.shiftKey || cave.picks.length + selectedIds().length !== 1) return;
      engine.log('info', 'section', `cross section at ${label}`);
    };
    const items: (Candidate & { z: number })[] = [
      // a station's camera mark: picks the station and shows its photos (stills) or its videos (clips)
      ...(() => {
        const m = view.photoMarkAt(e.clientX, e.clientY);
        if (!m) return [];
        const at = photos.list.filter((p) => p.station === m.id);
        const go = (panel: string) => () => ((cave.station = m.id), pick('station', m.id), showPanel(panel));
        return [
          ...(at.some(isStill) ? [{ key: `photos:${m.id}`, label: `Photos at ${m.label}`, choose: go('photos'), z: Infinity }] : []),
          ...(at.some(isClipInfo) ? [{ key: `videos:${m.id}`, label: `Videos at ${m.label}`, choose: go('videos'), z: Infinity }] : []),
        ];
      })(),
      // a station's microphone mark: picks the station and shows its voice notes
      ...(() => {
        const m = view.voiceMarkAt(e.clientX, e.clientY);
        return m ? [{ key: `notes:${m.id}`, label: `Voice notes at ${m.label}`, choose: () => ((cave.station = m.id), pick('station', m.id), showPanel('notes')), z: Infinity }] : [];
      })(),
      ...lines.map((k) => ({ ...lineCandidate(k.id, k.kind ?? '', k.text, () => (setPick('', ''), selectIds([k.id]))), z: k.points[0]?.[2] ?? 0 })),
      ...stations.map((st) => ({ key: `station:${st.id}`, label: `Station ${st.label}`, choose: (final: boolean) => pickStationNow(st.id, st.label, final), z: st.at[2] })),
      ...shots.map((sh) => ({ key: `${sh.kind}:${sh.id}`, label: sh.kind === 'leg' ? `Leg ${labelAt(sh.from)} – ${labelAt(sh.to)}` : `Splay from ${labelAt(sh.from)}`, choose: () => pick(sh.kind, sh.id), z: (sh.from[2] + sh.to[2]) / 2 })),
      // an LRUD dimension belongs to its station: picking it picks the station, whose tab edits it
      ...view
        .lrudAt(e.clientX, e.clientY)
        .filter((t) => !stations.some((st) => st.id === t.station))
        .map((t) => ({ key: `lrud:${t.station}:${t.side}`, label: `LRUD ${t.side} at ${labelAt(t.from)}`, choose: () => pickStationNow(t.station, labelAt(t.from), false), z: t.from[2] })),
      // a placed scan lies under everything: picked when nothing else is there (Shift adds to the picked scans)
      ...view.scansAt(e.clientX, e.clientY).map((ref) => ({
        key: `scan:${ref}`,
        label: parseScanRef(ref)?.trip === SKETCH ? sketchTitle(engine.sketchList(cave.adjusted).find((k) => k.id === parseScanRef(ref)!.path) ?? { kind: null, names: [] }) : `Scan ${(parseScanRef(ref)?.path ?? '').split('/').pop()?.replace(/\|#(\d+)$/, ' (sketch $1)')}`,
        choose: () => pick('scan', ref),
        z: -Infinity,
      })),
    ];
    const touch = e.pointerType !== 'mouse';
    // A finger on the iPad: a station can be tapped only where it is, a line anywhere along itself, so the station is first.
    if (touch && !phone.on) {
      const st = (k: { key: string }) => (k.key.startsWith('station:') ? 0 : 1);
      if (items.every((k) => Number.isFinite(k.z) || k.key.startsWith('scan:'))) items.sort((a, b) => st(a) - st(b)); // (a photo mark keeps its place on top)
    }
    const top = items[0];
    // A touch screen has no Escape: a tap away from things lets go of the selection (Nathan, 2026-12-31), on the phone and
    // the iPad, in the cave and out. With a mouse, Escape does. A command gathering its objects keeps what it has.
    const lets = phone.on || ((e.pointerType !== 'mouse' || padCave.on) && !cave.gathering);
    if (lets && !e.shiftKey && tapLetsGo(items.map((it) => it.key), pressBase.picks, pressBase.lines.length)) {
      setPick('', '');
      if (!cave.gathering) selectIds([]);
      closeCycle();
      return;
    }
    if (!top) return closeCycle();
    if (!phone.on) {
      // The desktop: a click adds the topmost thing to the selection (Shift takes out), and when several things are
      // stacked under it the selection cycling list opens, as in AutoCAD, to add another of them instead. Each row
      // puts back what was selected before the click plus that one thing, so trying rows never piles them up.
      if (e.shiftKey || items.length < 2) {
        if (!lines.length) top.choose(true); // a drawn line was already selected by the press
        closeCycle();
        return;
      }
      // By touch the choice moves from one stacked thing to another: none of the others stays selected (there is no Shift).
      const stacked = new Set(items.map((it) => it.key));
      const base = touch ? { lines: pressBase.lines.filter((id) => !stacked.has(`line:${id}`)), picks: pressBase.picks.filter((p) => !stacked.has(`${p.kind}:${p.id}`)) } : pressBase;
      const rows: Candidate[] = items.map((it) => {
        const cut = it.key.indexOf(':');
        const kind = it.key.slice(0, cut);
        const rest = it.key.slice(cut + 1);
        const line = kind === 'line' ? rest : '';
        const picked: { kind: PickKind; id: string } | null = kind === 'line' ? null : kind === 'lrud' ? { kind: 'station', id: rest.slice(0, rest.lastIndexOf(':')) } : { kind: kind as PickKind, id: rest };
        return {
          key: it.key,
          label: it.label,
          detail: it.detail,
          alive: () => (line ? !!engine.lineInfo(line) : picked?.kind === 'station' ? !!scene?.stations.some((s) => s.id === picked.id) : picked?.kind === 'leg' || picked?.kind === 'splay' ? !!engine.shotDetail(picked.id) : true),
          choose: (final: boolean) => {
            selectIds(line ? [...base.lines.filter((id) => id !== line), line] : base.lines);
            const picks = picked ? [...base.picks.filter((p) => !(p.kind === picked.kind && p.id === picked.id)), picked] : base.picks;
            cave.picks = picks.map((p) => ({ ...p }));
            cave.pick = picks[0] ? { ...picks[0] } : { kind: '', id: '' };
            if (picked?.kind !== 'station') return;
            cave.station = picked.id;
            if (final && picks.length + selectedIds().length === 1) engine.log('info', 'section', `cross section at ${it.label.replace(/^Station /, '')}`);
          },
        };
      });
      const zs = items.map((it) => it.z).filter(Number.isFinite);
      if (zs.length && Math.max(...zs) - Math.min(...zs) > 0.5) rows.forEach((r, i) => Number.isFinite(items[i].z) && (r.detail = [r.detail, formatLength(items[i].z, cave.units, 1)].filter(Boolean).join(' · ')));
      rows[0].choose(false); // the topmost, exactly as a row would select it (the press had added a line already)
      offerStack(e.clientX, e.clientY, rows, touch);
      return;
    }
    if (!lines.length) top.choose(true); // a drawn line was already selected by the press
    // (a tapped line joins what is picked: nothing is let go)
    if (lines.length) {
      closeCycle(); // a tap that adds to the selection offers no list to choose from
      return;
    }
    // when the things under the click are on different levels, each row says how high it is
    const zs = items.map((it) => it.z).filter(Number.isFinite); // a scan has no height of its own
    if (zs.length && Math.max(...zs) - Math.min(...zs) > 0.5) for (const it of items) if (Number.isFinite(it.z)) it.detail = [it.detail, formatLength(it.z, cave.units, 1)].filter(Boolean).join(' · ');
    offerStack(e.clientX, e.clientY, items);
  }

  // The cave's scan pages on the server, read when a cave opens or its room comes up, so placed scans show under the Map,
  // Profile and Section wherever this view is (the phone has no Scans panel, which otherwise reads them).
  $effect(() => {
    void cave.opened;
    void caveRoom.status;
    untrack(() => void refreshCavePages());
  });

  // The passage is rebuilt on every edit: its notes reach the log only when they change.
  const passageNotes = passageLog(engine.log);
  // A cave opened from a file replaces the one on screen.
  let seenOpen = 0;
  $effect(() => {
    const n = cave.opened;
    untrack(() => {
      if (n === seenOpen) return;
      seenOpen = n;
      status = '';
      // a new cave's passage notes are logged afresh
      passageNotes.reset();
      show();
    });
  });

  /** The passage surface follows the Passage (void or survey tube), Adjusted and colour settings. */
  function loadPassage() {
    // the phone computes no 3D passage, survey tube or void (Nathan, 2026-12-23): too heavy for what is needed underground;
    // nor does the iPad while it is in the cave (Nathan, 2026-12-31: the shell and the void are never seen there)
    if (phone.on || padCave.on) {
      stopVoid();
      view?.setGhost(null);
      view?.setPassage(null);
      return;
    }
    const colour = option<string>('color3d', 'surface') as 'surface' | 'source' | 'trip' | 'depth';
    const tubeColour = colour === 'depth' || depthColor ? 'depth' : 'trip';
    // The plan overlays walk every triangle each frame: they get the light measured tube, not the dense surface.
    const footprint = () => engine.passageMesh(cave.adjusted, tubeColour, fillGaps, wireFilter(), true);
    if (option<string>('passage3d', 'void') === 'tube' || !loaded) {
      stopVoid();
      view?.setGhost(null);
      const buffers = engine.passageMesh(cave.adjusted, tubeColour, fillGaps, wireFilter(), measuredTube);
      view?.setPassage(buffers, measuredTube ? buffers : footprint());
      passageNotes.report(buffers);
      return;
    }
    const filter = wireFilter();
    const plan = footprint();
    // the survey tube's outline for the Source colour, made once per build
    const ghost = colour === 'source' ? engine.passageMesh(cave.adjusted, 'trip', fillGaps, filter, false) : null;
    // the plain tube at once, while the void is built (the passage comes again as patches finish)
    const tube = engine.passageMesh(cave.adjusted, tubeColour, fillGaps, filter, false);
    view?.setPassage(tube, plan);
    view?.setGhost(null); // drawn again if clips cut the passage back
    passageNotes.report(tube);
    buildVoid(cave.adjusted, filter, colour, (buffers) => {
      view?.setPassage(buffers, plan);
      const cut = (voidState.whole?.cut_back_m3 ?? 0) > 0.05;
      view?.setGhost(cut ? ghost : null);
      passageNotes.report(buffers);
    });
  }

  // The Passage, 3D colour, Fill gaps and Measured tube settings (Map menu, View tab, another device) redraw at once.
  $effect(() => {
    void phone.on;
    void padCave.on;
    void option<string>('passage3d', 'void');
    void option<string>('color3d', 'surface');
    void fillGaps;
    void measuredTube;
    if (loaded) untrack(loadPassage);
  });
  // Walls and Passage shown or hidden, however the setting changed
  $effect(() => {
    const w = walls;
    const p = passage;
    if (!viewReady) return;
    untrack(() => {
      view?.setShowWalls(w);
      view?.setShowPassage(p);
    });
  });

  // Every edit (a notebook reading, a station, an undo) redraws the survey, without re-framing it.
  let rereadFrame = 0;
  $effect(() => {
    void cave.version;
    void cave.adjusted;
    untrack(() => {
      if (!view || !loaded || rereadFrame) return;
      rereadFrame = requestAnimationFrame(() => {
        rereadFrame = 0;
        if (!view) return;
        scene = engine.scene(cave.adjusted, wireFilter());
        view.setShowLabels(scene?.labels !== false);
        view.setScene(scene, false);
        loadPassage();
        hidden = engine.hiddenDrawings(cave.adjusted).length;
      });
    });
  });

  let levelChoice = $state<{ id: string; other: [string, string] } | null>(null);
  let levelTimer = 0;
  /** Drawings nothing can show because the shot they hang on was deleted. */
  let hidden = $state(0);

  async function deleteHidden() {
    const n = hidden;
    if (!await ask(`${n} drawing${n === 1 ? '' : 's'} hang${n === 1 ? 's' : ''} on survey shots that were deleted, so ${n === 1 ? 'it' : 'they'} cannot be shown anywhere. Putting the shot back (Undo, or typing it again) brings ${n === 1 ? 'it' : 'them'} back.\n\nDelete ${n === 1 ? 'it' : 'them'}?`)) return;
    const r = engine.deleteHiddenDrawings(cave.adjusted);
    if (!r.startsWith('ok')) engine.log('warn', 'draw', r);
    changed();
  }

  /** Glows the legs a map line took and offers the other level when its start was ambiguous. */
  function showLevel(id: string) {
    const info = engine.mapLineLevel(id, cave.adjusted);
    view?.setAttachedLegs(info?.legs ?? []);
    levelChoice = info?.other ? { id, other: info.other } : null;
    clearTimeout(levelTimer);
    levelTimer = window.setTimeout(() => {
      view?.setAttachedLegs([]);
      levelChoice = null;
    }, 6000);
  }

  /** Moves the line just drawn onto the other level; offered again, so it can go back. */
  function flipLevel() {
    if (!levelChoice) return;
    const id = levelChoice.id;
    const r = moveToOtherLevel(id);
    if (r !== 'ok') engine.log('warn', 'draw', r);
    showLevel(id);
  }

  /** The trips the survey timeline is playing through (in survey order), or null when it is closed. */
  let timelineTrips = $state<{ id: string; name: string }[] | null>(null);
  // another cave closes the timeline (its trips are not this cave's; caves.ts clears the filter itself)
  $effect(() => {
    void cave.opened;
    untrack(() => (timelineTrips = null));
  });

  function refresh() {
    if (!view) return;
    scene = engine.scene(cave.adjusted, wireFilter());
    view.setShowLabels(scene?.labels !== false);
    view.setScene(scene, false);
    loadPassage();
    changed();
  }

  onMount(() => {
    const offSelectAll = registerSelectAll('map', () => selectIds(view?.mapLineIds() ?? []));
    const offClip = registerClipView('map', {
      lines: () => (view?.ownedMapLines() ?? []).map((k) => ({ id: k.id, kind: k.kind, points: k.points, widths: k.widths, closed: k.closed, text: k.text, style: k.style, straight: k.straight, layer: k.layer })),
      target: () => '',
      cursor: () => view?.lastPlanPoint() ?? null,
      centre: () => view?.centreXY() ?? null,
    });
    const v = new CaveView(gl, overlay);
    const cubeView = new ViewCube(cubeHost, (dir) => v.snapTo(dir), (da, dp) => v.orbitBy(da, dp));
    cube = cubeView;
    cubeView.setSize(cubePx(option('cubeSize', 'medium')));
    v.onRender = (camera, target) => {
      if (place.sel) frames += 1; // the turn handle follows the view
      cubeView.sync(camera, target);
      const hint = cave.tool && !v.canDrawHere ? 'Top view to draw' : '';
      if (hint !== drawHint) drawHint = hint;
      const k = zoomKeep(v.pixelsPerMetreAt([target.x, target.y, target.z]) ?? 0); // clip depth points in full when close
      if (k !== clipKeep) clipKeep = k;
      if (padCave.on && Math.abs(v.north - padCave.north) > 0.002) padCave.north = v.north; // its compass
    };
    v.onHandleTap = (x, y) => (down = { x, y }); // onUp, which runs next, picks there
    v.onSelectLine = (id, how) => {
      if (place.ask) return; // the click names a spot on a scan page
      if (how === 'add') selectIds([...selectedIds(), id]);
      else if (how === 'remove') selectIds(selectedIds().filter((i) => i !== id));
      else if (how && id) toggleSelected(id);
      else if (cave.gathering) gatherSelected(id);
      else selectIds(id ? [id] : []);
    };
    v.onLineMenu = (x, y, id, similar, editWords) => {
      if (!selectedIds().includes(id)) selectIds([id]);
      openContextMenu(x, y, lineItems('map', () => similar, editWords));
    };
    v.onHold = (kind, id) => {
      if (kind === 'line') {
        if (!selectedIds().includes(id)) (setPick('', ''), selectIds([id]));
      } else setPick('station', id);
      phone.objectSettings = true; // the phone has no right click: a long press shows the object's settings again
    };
    v.onStationMenu = (x, y, id, label) => openContextMenu(x, y, [...stationItems(id, label), ...wallsItems(id, label)]);
    v.onClipMenu = (x, y, id) => {
      const station = photos.place[id]?.station ?? photos.list.find((p) => p.id === id)?.station ?? '';
      const label = photos.list.find((p) => p.id === id)?.station_label ?? '';
      if (station) openContextMenu(x, y, [{ heading: `Clip at ${label}` }, ...wallsItems(station, label).slice(1)]);
    };
    v.onViewMenu = (x, y) => openContextMenu(x, y, viewItems('map', () => v.fit()));
    v.onEditText = (id, text, kind, x, y, size, angle) => openTextEdit(id, text, x, y, size, kind === 'text' ? 'Type the text' : kind === 'callout' ? 'Type the note' : kind === 'name' ? 'Passage name' : 'Label', angle);
    v.copyLines = (cursor) => copyGhost('map', cursor)?.lines ?? null;
    v.onCopyPress = (p) => copyPress('map', p);
    v.onEndCopy = () => endCopy();
    v.pasteLines = (cursor) => pasteGhost('map', cursor);
    v.onPastePress = (p) => pastePlace('map', p);
    v.onEndPaste = () => endPaste();
    v.arrowOp = () => cave.arrowOp;
    v.onArrowDone = () => (cave.arrowOp = { id: '', op: '' });
    v.onEndCommand = () => (cave.tool = '');
    v.onSnapMenu = (x, y) => (snap.menu = { x, y });
    v.onLeaderEdited = (id, points, style) => {
      const r = engine.editLeader(id, points, style, cave.adjusted);
      if (r !== 'ok') engine.log('warn', 'draw', r);
      changed();
    };
    v.onLineEdited = (id, points, widths, straight) => {
      const r = engine.commitLine(id, points, widths, cave.adjusted, straight);
      if (r !== 'ok') engine.log('warn', 'draw', r);
      changed();
    };
    v.onLineStraight = (id, straight) => {
      const r = engine.setLineStraight(id, straight);
      if (r !== 'ok') engine.log('warn', 'draw', r);
      changed();
    };
    v.onCursor = (x, y) => reportCursor('map', '', x, y, cave.tool);
    v.onErased = () => changed(); // the eraser's edit is made; everything that shows the cave reads it again
    v.onBrushDrawn = (points) => {
      // the breakdown brush: the ground swept (stopped at every wall) is stored as plain area fill, one area per piece
      const kind = cave.tool === 'brush-debris' ? 'fill-debris' : 'fill-blocks';
      const radius = option('brushSize', 3) / 2;
      const pieces = engine.brushOutlines(points, radius, view?.planWalls() ?? []);
      if (pieces.length === 0) {
        engine.log('warn', 'draw', 'The brush covered no open ground: start the stroke inside a passage.');
        return;
      }
      const density = option('brushDensity', 1);
      const style = styleText({ ...parseStyle(''), density });
      let made = 0;
      for (const outline of pieces) {
        const r = engine.addMapLine(kind, outline, null, true, cave.adjusted, '', style);
        if (r === 'ok') made++;
        else engine.log('warn', 'draw', r);
      }
      if (pieces.length > 1) engine.log('info', 'draw', `The brush crossed a wall: ${made} separate areas made, one on each side.`);
      changed();
    };
    v.onLineDrawn = (points, widths, closed, text = '') => {
      if (points.length === 0) {
        engine.log('warn', 'draw', 'A fill needs a loop: draw all the way around the area.');
        return;
      }
      if (cave.tool === 'name' && !text.trim()) {
        // a passage name: the curve is drawn first, then its words are typed in place (none typed: nothing is made)
        const spot = view?.wordsSpotAtPlan('name', points);
        const style = toolStyle();
        if (spot)
          openNewText(spot.x, spot.y, spot.size, (words) => {
            const made = engine.addMapLine('name', points, widths, false, cave.adjusted, words, style);
            if (made !== 'ok') engine.log('warn', 'draw', made);
            changed();
          }, 'Type the passage name', 0);
        return;
      }
      if (needsWords(cave.tool) && !text.trim()) {
        // the words are typed in place, after the click and drag that set where, how big and which way
        const spot = view?.wordsSpotAtPlan(cave.tool, points);
        const tool = cave.tool;
        const style = toolStyle();
        if (spot)
          openNewText(spot.x, spot.y, spot.size, (words) => {
            const made = engine.addMapLine(tool, points, widths, closed, cave.adjusted, words, style);
            if (made !== 'ok') engine.log('warn', 'draw', made);
            changed();
          }, 'Type the text', spot.angle);
        return;
      }
      const r = engine.addMapLine(cave.tool, withLabelSpot(cave.tool, points, text), widths, closed, cave.adjusted, text, toolStyle());
      if (r !== 'ok') engine.log('warn', 'draw', r);
      changed();
      if (r === 'ok') showLevel(engine.lastAddedId());
      // a leader placed without words asks for them at once
      if (r === 'ok' && cave.tool === 'callout' && !text.trim()) view?.editWordsAtPlan(engine.lastAddedId(), 'callout', '', points);
    };
    let palmLogged = 0;
    v.onPalm = (why) => {
      if (Date.now() - palmLogged < 10_000) return;
      palmLogged = Date.now();
      engine.log('warn', 'touch', `A touch was ignored: ${why}.`);
      dlog(`touch ignored: ${why}`);
    };
    v.onProjection = (p) => (projection = p);
    v.setUnits(cave.units);
    v.setViewHold(hold);
    v.onSectionPlaced = (id, offset) => {
      const r = engine.placeSection(id, 'map', offset);
      if (r !== 'ok') engine.log('warn', 'section', r);
      changed();
    };
    v.onCirclePicked = (cx, cy, r) => void circlePicked(cx, cy, r);
    v.shadingFor = (dir, persp) => engine.shading(cave.adjusted, dir, persp, wireFilter());
    view = v;
    v.dragSections = !caveMode.on;
    v.bottomInset = caveMode.on ? 52 : 0;
    viewReady = true;
    drawnView = view;
    v.setShowPassage(passage);
    v.setShowWalls(walls);
    if (CAPTURE) (window as unknown as { __view: CaveView }).__view = v; // for tests and the Handbook's clips
    setActiveView(v);
    mapCommands.fit = () => v.fit();
    mapCommands.look = (dir) => v.snapTo(dir);
    mapCommands.faceNorth = () => v.faceNorth();
    mapCommands.frame = (box, opts) => v.frame(box, opts);
    mapCommands.drawingSection = () => v.drawingSection();
    mapCommands.refresh = refresh;
    mapCommands.where = (p) => {
      if (!scene?.stations.length) return null; // no cave in it yet
      const at = v.project(p.map((n, i) => n / 10 + Math.min(...scene!.stations.map((s) => s.at[i])))), r = wrap.getBoundingClientRect();
      return at && r.width ? [at[0] + r.left, at[1] + r.top] : null;
    };
    mapCommands.room = () => wrap.getBoundingClientRect();
    mapCommands.closeIn = (station) => v.closeIn(station);
    mapCommands.follow = (station) => v.follow(station);
    mapCommands.drawLeg = (from, to) => v.drawLeg(from, to);
    // the Map tab's View group (components/tabs/MapTab.svelte) switches the projection through the view
    const offCommands = offerCommands('map', { projection: () => projection, setProjection: (p) => v.setProjection(p) }); // Fit is mapCommands.fit

    // sliding in or out of the cave (lib/pad-cave.svelte.ts) the cave keeps its size on screen
    const ro = new ResizeObserver(() => v.resize(wrap.clientWidth, wrap.clientHeight, padCave.on || padCave.moving));
    ro.observe(wrap);
    const offTheme = onTheme(() => {
      v.applyTheme();
      themeTick++; // cleaned scans take the new text colour
    });
    loadEngine().then(() => {
      loaded = true;
      palette = engine.palette();
      v.setPalette(palette);
      show(); // a clean slate until a cave is chosen from the Cave Shelf
    });

    return () => {
      offCommands();
      stopVoid();
      offSelectAll();
      offClip();
      ro.disconnect();
      offTheme();
      cubeView.dispose();
      cube = undefined;
      v.dispose();
      view = null;
      viewReady = false;
    };
  });
</script>

<!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
<div class="vp flight-room" role="application" aria-label="Map" bind:this={wrap} bind:clientHeight={vpHeight} tabindex="-1" onkeydown={onKey} onpointerdowncapture={() => (markViewUsed('map'), (pressBase = { lines: selectedIds(), picks: cave.picks.map((p) => ({ ...p })) }))}>
  <canvas bind:this={gl} onpointerdown={onDown} onpointerup={onUp}></canvas>
  <canvas bind:this={overlay} class="overlay"></canvas>
  <SketchTurn view={drawnView} stations={scene?.stations ?? []} frame={frames} />
  {#if timelineTrips}
    <TripTimeline trips={timelineTrips} onChange={refresh} onClose={() => (timelineTrips = null)} />
  {/if}
  {#if (phone.on && !caveMode.on) || hidden > 0 || levelChoice || drawHint || entrancePick.message || status}
  <div class="bar">
    <!-- The phone has no ribbon: one dropdown named for the cave holds the map's controls (undo, snap on/off, what is
         shown). The desktop has them in the Map's contextual tab (components/tabs/map-tab.ts) and names the cave in the
         panel's title; there the bar keeps only the map's status. -->
    {#if phone.on && !caveMode.on}
    <!-- not in cave mode (lib/cave-mode.svelte.ts): underground the map keeps only its view controls -->
    <div class="menu">
      <button class="caves" class:on={showMenu || anyHidden} title="The map's controls: undo, snap on/off, what is shown" aria-expanded={showMenu} aria-haspopup="true" onclick={openMenu}><Library size={15} /> {cave.hasCave ? cave.name || 'Cave' : 'Caves'} <ChevronDown size={14} /></button>
      {#if showMenu}
        <!-- never taller than the Map panel: a long menu scrolls inside it -->
        <div class="pop mainpop" role="group" aria-label="Map menu" style="max-height: {Math.max(120, vpHeight - 64)}px">
          <div class="toprow">
            <PanelUndo scope="map" label="on the map" />
            <button disabled={entrancePick.locating} title="Use this device's GPS as the cave's entrance (making station A1 in a new cave), download the ground there, and move the entrance to the lowest ground nearby" onclick={locate}><LocateFixed size={15} /> {entrancePick.locating ? 'Locating…' : 'Use Current Location'}</button>
            <SnapButton toggleOnly />
          </div>
          <div class="showlist" role="group" aria-label="Show or hide">
          {#if phone.on}
          <h4>On the map</h4>
          <label title="Show the survey with loop errors spread out (least-squares adjusted) instead of as measured"><input type="checkbox" bind:checked={cave.adjusted} onchange={refresh} /> Adjusted</label>
          <label><input type="checkbox" checked={walls} onchange={(e) => setOption('showWalls', e.currentTarget.checked)} /> Walls</label>
          <label><input type="checkbox" checked={passage} onchange={(e) => setOption('showPassage', e.currentTarget.checked)} /> Passage</label>
          <label title="Show what is drawn on the Map (walls, rocks, symbols, notes). Always shown while you draw."><input type="checkbox" checked={cave.showSections.planSketches} onchange={(e) => setShowSections('planSketches', e.currentTarget.checked)} /> Plan sketches</label>
          <label title="Show the Profile's scans and sketches standing up along their runs in a 3D view. Seen straight from above they are edge-on, so they fade out there."><input type="checkbox" checked={cave.showSections.profileSketches} onchange={(e) => setShowSections('profileSketches', e.currentTarget.checked)} /> Profile sketches (3D)</label>
          <label title="Show the cross sections drawn at stations, next to their stations (drag one to place it)"><input type="checkbox" checked={cave.showSections.map} onchange={(e) => setShowSections('map', e.currentTarget.checked)} /> Sections</label>
          <!-- no Fill gaps, Measured tube, Passage or Colour here: the phone draws no 3D passage -->
          {/if}
          {#if surveyListed.length > 0}
            <h4>Survey</h4>
            {#each surveyListed as t}
              <label><input type="checkbox" checked={t.show} onchange={(e) => showLayer(t.id, e.currentTarget.checked)} /> <span class="sw" style:background={swatch(t.kind ?? '').color}></span>{t.name}</label>
              {#if t.kind === 'station'}
                {#each ['scan', 'photo', 'clip', 'voice'] as k (k)}
                  {@const m = mediaRow(k)}
                  {#if m}<label><input type="checkbox" checked={m.show} onchange={(e) => showLayer(m.id, e.currentTarget.checked)} /> {m.name}</label>{/if}
                {/each}
                {#if phone.on}
                  <label title="The depth points of station clips: in 3D, and as dots in the Profile and Cross Section (screen only). Clips placed by the compass alone are paler."><input type="checkbox" checked={option('showClipPoints', true)} onchange={(e) => setOption('showClipPoints', e.currentTarget.checked)} /> Clip depth points</label>
                {/if}
              {/if}
            {/each}
          {/if}
          {#if surfaceShown && phone.on}
            <h4>Surface</h4>
            <label title="The aerial photo under the cave, at half strength"><input type="checkbox" checked={option('surfacePhoto', true)} onchange={(e) => setOption('surfacePhoto', e.currentTarget.checked)} /> Photo</label>
            <label title="Contour lines of the ground; the thicker ones are labelled with their height"><input type="checkbox" checked={option('surfaceContours', true)} onchange={(e) => setOption('surfaceContours', e.currentTarget.checked)} /> Contours</label>
            <label title="The ground as a see-through surface, best seen from the side"><input type="checkbox" checked={option('surfaceTerrain', false)} onchange={(e) => setOption('surfaceTerrain', e.currentTarget.checked)} /> Terrain</label>
          {/if}
          {#if drawnListed.length > 0}<h4>Types</h4>{/if}
          {#each drawnListed as t}
            <label><input type="checkbox" checked={t.show} onchange={(e) => showLayer(t.id, e.currentTarget.checked)} /> <span class="sw" style:background={t.look?.color ?? swatch(t.kind ?? '').color}></span>{t.name}</label>
          {/each}
          {#if symbolTypes.length > 0}
            <h4>Symbols</h4>
            {#each symbolTypes as t}
              <label><input type="checkbox" checked={t.show} onchange={(e) => showLayer(t.id, e.currentTarget.checked)} /> <span class="sw" style:background={t.look?.color ?? swatch(t.kind ?? '').color}></span>{t.name}</label>
            {/each}
          {/if}
          {#if layerData.trips.length > 0}
            <h4>Trips</h4>
            {#each layerData.trips as trip (trip.id)}
              <label><input type="checkbox" checked={trip.show} onchange={(e) => (switchTrips([trip.id], 'show', e.currentTarget.checked), refresh())} /> {trip.name}</label>
            {/each}
          {/if}
          {#if anyHidden}
            <button onclick={() => (thawAll(), refresh())}>Show everything</button>
          {/if}
          </div>
        </div>
      {/if}
    </div>
    {/if}
    <!-- The elevation-colour (palette) button is out for now; `depthColor` and `setElevationColors` are kept. -->
    {#if hidden > 0}
      <button class="warn" title="Drawings that hang on survey shots that were deleted, so nothing can show them. Putting the shot back brings them back; or delete them." onclick={deleteHidden}>{hidden} hidden drawing{hidden === 1 ? '' : 's'}</button>
    {/if}
    {#if levelChoice}
      <button class="on" title="This line starts where two passages overlap. Move it to the other level." onclick={flipLevel}>Other level</button>
    {/if}
    {#if drawHint}<button class="warn" title="Drawing on the map works in the Top view" onclick={() => mapCommands.look?.(LOOK_FROM.top)}><Square size={14} /> {drawHint}</button>{:else if entrancePick.message}<span class="status pick">{entrancePick.message}{#if entrancePick.canUndo}<button title="Put the entrance and its surface back as they were before this pick" onclick={undoPick}>Undo</button>{/if}<button title="Dismiss" aria-label="Dismiss" onclick={() => ((entrancePick.message = ''), (entrancePick.canUndo = false))}><X size={13} /></button></span>{:else if status}<span class="status">{status}</span>{/if}
  </div>
  {/if}
  <div class="cube" class:gone={phone.on} class:locked={hold !== 'free'}>
    <div bind:this={cubeHost} class="cubehost" class:gone={cubeSize === 'hidden'}></div>
    <div class="cubemenu">
      <button class:on={locked || cubeMenu} aria-expanded={cubeMenu} aria-haspopup="menu" title={phone.on ? 'View controls: lock, home, fit, projection and the size of this cube' : 'Home view and fit (lock, projection and cube size are in the Map tab)'} onclick={() => (cubeMenu = !cubeMenu)}>
        {#if hold === 'lock'}<Lock size={14} />{:else if hold === 'pin'}<Pin size={14} />{/if}<ChevronDown size={14} />
      </button>
      {#if cubeMenu}
        <div class="pop cubepop" role="menu">
          {#if phone.on}
          <div class="holds" role="radiogroup" aria-label="View">
            {#each HOLDS as h (h.id)}
              <button role="radio" aria-checked={hold === h.id} class:on={hold === h.id} title={h.title} onclick={() => setViewHold(h.id)}><h.icon size={14} /> {h.name}</button>
            {/each}
          </div>
          {/if}
          <button role="menuitem" disabled={hold === 'lock'} onclick={() => (view?.home(), (cubeMenu = false))}><Home size={14} /> Home view</button>
          <button role="menuitem" onclick={() => (view?.fit(), (cubeMenu = false))}><Maximize size={14} /> Fit to cave</button>
          {#if phone.on}
          <button role="menuitem" onclick={() => view?.setProjection(projection === 'perspective' ? 'orthographic' : 'perspective')}>
            {#if projection === 'perspective'}<Box size={14} /> Orthographic{:else}<Square size={14} /> Perspective{/if}
          </button>
          <h4>Cube size</h4>
          {#each [...CUBE_SIZES, { key: 'hidden', label: 'Hidden' }] as c}
            <button role="menuitemradio" aria-checked={cubeSize === c.key} class:on={cubeSize === c.key} onclick={() => setOption('cubeSize', c.key)}>{c.label}</button>
          {/each}
          {/if}
        </div>
      {/if}
    </div>
  </div>
</div>

<style>
  .sw { display: inline-block; width: 14px; height: 4px; border-radius: var(--sq, 2px); margin: 0 6px 2px 2px; vertical-align: middle; }
  .vp { outline: none; position: relative; height: 100%; overflow: hidden; background: var(--panel-2); }
  canvas { position: absolute; inset: 0; display: block; touch-action: none; }
  .overlay { pointer-events: none; }
  /* z-index 20: over the phone's favourite chips (10), under the symbol sheet (30), so the open dropdown is never hidden by them */
  .bar { z-index: 20; position: absolute; top: 4px; left: 4px; max-width: calc(100% - 120px); flex-wrap: wrap; display: flex; gap: 6px 10px; align-items: center; padding: 6px 8px; background: var(--panel); border: 1px solid var(--line); border-radius: var(--radius); font-size: var(--small, 12px); }
  .cube { z-index: 20; position: absolute; top: 4px; right: 4px; display: flex; flex-direction: column; align-items: flex-end; }
  .cubehost.gone, .cube.gone { display: none; }
  .cubemenu { position: relative; }
  .cubemenu > button { padding: 2px 6px; grid-auto-flow: column; gap: 2px; }
  .pop.cubepop { left: auto; right: 0; top: calc(100% + 4px); min-width: 150px; }
  .pop.cubepop button { justify-content: start; grid-auto-flow: column; gap: 6px; text-align: left; }
  .holds { display: grid; grid-template-columns: repeat(3, 1fr); gap: 2px; }
  .pop.cubepop .holds button { justify-content: center; grid-auto-flow: row; gap: 2px; padding: 4px 2px; font-size: var(--small, 12px); text-align: center; }
  .cube.locked > .cubehost { opacity: 0.45; } /* the cube shows which way the view faces but no longer turns it */
  button { font: inherit; padding: 3px 8px; border: 1px solid var(--line); border-radius: var(--sq, 6px); background: var(--panel); color: var(--text); cursor: pointer; display: inline-grid; place-items: center; }
  button.caves { display: inline-flex; gap: 5px; align-items: center; font-weight: 600; max-width: 100%; }
  button:disabled { opacity: 0.4; cursor: default; }
  button.on { background: var(--accent-bg); }
  button.warn { color: var(--warn); border-color: var(--warn); }
  label { display: flex; gap: 4px; align-items: center; color: var(--muted); white-space: nowrap; }
  .status { color: var(--muted); }
  .status.pick { display: inline-flex; flex-wrap: wrap; gap: 6px; align-items: center; color: var(--text); max-width: 46em; }
  .menu { position: relative; }
  .menu > button { gap: 5px; grid-auto-flow: column; }
  .pop { position: absolute; top: calc(100% + 10px); left: 0; z-index: 5; min-width: 200px; max-height: 60vh; overflow: auto; display: flex; flex-direction: column; gap: 4px; padding: 8px 10px; background: var(--panel); border: 1px solid var(--line); border-radius: var(--radius); box-shadow: 0 6px 20px rgb(0 0 0 / 0.25); }
  .mainpop { overflow-y: auto; overscroll-behavior: contain; min-width: 230px; padding: 6px 8px; }
  .mainpop > :global(*) { flex-shrink: 0; } /* rows keep their height; the menu scrolls instead */
  .toprow { display: flex; flex-wrap: wrap; align-items: center; gap: 4px; padding-bottom: 6px; border-bottom: 1px solid var(--line); margin-bottom: 4px; }
  .showlist { display: flex; flex-direction: column; gap: 4px; max-height: 55vh; overflow: auto; }
  .pop h4 { margin: 4px 0 0; font-size: var(--small, 11px); text-transform: uppercase; letter-spacing: 0.05em; color: var(--muted); }
  .pop label { color: var(--text); }
</style>
