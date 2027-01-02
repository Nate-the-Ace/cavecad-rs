// The 3D canvas: camera, orbit controls and drawing of a cave scene. Z is up, y is north.
// It knows nothing about documents: it receives a `Scene` from the Rust engine and draws it.
import { compassTurn } from '../compass';
import * as THREE from 'three';
import { OrbitControls } from 'three/addons/controls/OrbitControls.js';
import { LineSegments2 } from 'three/addons/lines/LineSegments2.js';
import { LineSegmentsGeometry } from 'three/addons/lines/LineSegmentsGeometry.js';
import { LineMaterial } from 'three/addons/lines/LineMaterial.js';
import type { MapSection, PassageBuffers, Pt, ProfileSketch3d, Scene, TypeStyle } from '../engine';
import { PenGuard, SideButtonMenu, isEraser, widthFor } from '../pen';
import { EraserDrag, eraserRadiusPx, isEraseTool, paintEraser, type EraseLine } from '../eraser-drag';
import { option } from '../cave.svelte';
import { arrowAt, attachOf, resolveLeaders, withArrow, withoutArrow } from '../leader-edit';
import { acquireHover, chosen, clearPick, commit, overrideName, query, snap, snapping } from '../snap.svelte';
import { drawAperture, drawSnap } from '../snap-draw';
import { phone } from '../phone.svelte';
import { still } from '../motion';
import { sceneThings } from '../snap-scene';
import { drawingSection } from '../drawing-section';
import { cameraOf, planFrame, type SnapScene, type SnapThing } from '../snap-types';
import { guideThings } from '../clip-walls';
import { withAttach } from '../line-style-text';
import { drawStampHalo, liveWords, stampEditSpot, drawStamp, drawStationMarker, hitsLabelNote, hitsStamp, isStampKind, leaderLook, placement, symbolDef, withLabelSpots } from '../symbols';
import { placeSymbol } from '../symbol-placement';
import { paintCopy } from '../copy-ghost';
import type { ClipLine } from '../clip';
import { drawMarks, drawsALoop, isFillKind, marksFor } from '../fills';
import { inkCurve } from '../hand-ink';
import { drawCurveWords, WORD_FAMILY } from '../curve-text';
import { handInkOn } from '../hand-ink-option';
import { drawing, fillLength, parseStyle, patternName, styleFor } from '../line-style.svelte';
import { lineMarksPx, strokeMarksPx } from '../pattern-draw';
import { dashMetres } from '../dash';
import { affineWarp, warpGrid, type Warp } from '../scan-warp';
import { standUp, type RunPoint } from '../scan-stand';
import { drawHalo, type HaloLine } from '../halo';
import { LOCKED_ALPHA, ornamentFor, refreshFlipped } from '../section-glyph';
import { drawCursor } from '../presence-draw';
import { PHOTO_AIM_PX, PHOTO_MARK_DX, PHOTO_MARK_DY, drawCameraMark, drawViewDirection, onPhotoMark } from './photo-mark';
import { drawGrips, gripAt, gripItems, gripsOf, sameGrip, startAction, type Grip } from '../grips';
import { hoverGrip } from '../grip-menu.svelte';
import { setPlacement } from '../placing';
import { defaultMapOffset, drawHandles, drawStrokes, glyphCurves, hits, leaderEnd } from '../section-glyph';
import { FIT_SPACING, distanceToCurve, distanceToPolyline, fitStroke, insideCurve, nearestPoint, refit, smooth } from '../spline';
import { PICKUP_REACH, endsOnItsStart, joinFit } from '../line-editor';
import { looks, screenStyle, viewKindLook } from '../ink';
import { elevationColor, inkColor, readTheme, type ViewTheme } from './theme';
import { metresPer, niceNumber, unitName, type Units } from '../units';
import { thinTerrain, type Terrain } from '../terrain';
import { cameraAim, cloudOpacity } from '../depth-view';
import { VOICE_COLOR, VOICE_MARK_DY, drawMicMark, onVoiceMark, voiceMarkDx } from './voice-mark';

export type Projection = 'perspective' | 'orthographic';
/** Tilt from straight down (degrees) the plan grid stays at full strength up to... */
const GRID_FADE_FROM = 4;
/** ...and is gone by. */
const GRID_FADE_TO = 20;
export type Dir = [number, number, number];

/** Where the camera is: what it looks at, from which direction, half the height it shows (metres) and the window's shape. */
export interface CameraState {
  target: [number, number, number];
  dir: [number, number, number];
  half: number;
  aspect: number;
  ortho: boolean;
}

const FOV = 45;
/** The colour of wall guides from clips (dashed; the approved mockup's guide colour). */
const GUIDE_COLOUR = 0xd9480f;
/** Default "home" view: straight down (plan), north up. Every cave opens here. */
export const HOME_DIR: Dir = [0, 0, 1];

/** A tiny tilt so straight-down views keep north at the top of the screen. */
const TILT = 1e-3;

/** Camera direction (from the cave toward the camera) for a view-cube pick. */
export function viewDirection(d: Dir): THREE.Vector3 {
  const v = new THREE.Vector3(...d);
  if (d[0] === 0 && d[1] === 0) v.y = d[2] > 0 ? -TILT : TILT;
  return v.normalize();
}

export class CaveView {
  readonly renderer: THREE.WebGLRenderer;
  readonly controls: OrbitControls;
  private readonly scene = new THREE.Scene();
  private readonly persp = new THREE.PerspectiveCamera(FOV, 1, 0.01, 1e6);
  private readonly ortho = new THREE.OrthographicCamera(-1, 1, 1, -1, -1e5, 1e5);
  private camera: THREE.PerspectiveCamera | THREE.OrthographicCamera = this.persp;
  private content = new THREE.Group();
  /** The ground grid under the cave (Map), or none. */
  private gridGroup = new THREE.Group();
  private gridSpec: { minorM: number; majorM: number } | null = null;
  private gridOpacity = 0.3;
  /** The grid's 0,0: the entrance station, when the engine knows it (else the first station). */
  private gridOrigin: [number, number] | null = null;
  /** The window the grid is drawn over now: its centre and half-width (metres), or null when it must be drawn again. */
  private gridBuilt: { cx: number; cy: number; half: number; step: number } | null = null;
  private materials: LineMaterial[] = [];
  /** The ground above the cave (contours, terrain): beside `content`, never cleared by `rebuild()`. */
  private surfaceGroup = new THREE.Group();
  private surfaceMaterials: LineMaterial[] = [];
  /** "Pick entrance on surface": on, and the circle being dragged (centre on the plan, and on screen). */
  private circlePick: { at: [number, number]; px: [number, number]; now: [number, number] } | null = null;
  private circlePickOn = false;
  /** A circle was let go: its centre and radius in cave metres on the plan. */
  onCirclePicked: (cx: number, cy: number, r: number) => void = () => {};
  /** Where each major contour's level is written (its run's middle point) and what it says. */
  private contourLabels: { at: [number, number, number]; text: string }[] = [];
  private data: Scene | null = null;
  /** Stations with voice notes and how many: a microphone mark is drawn beside each (empty when Map menu > Notes is off). */
  private voiceMarks = new Map<string, number>();
  private theme: ViewTheme = readTheme();
  private width = 1;
  private height = 1;
  private pending = 0;
  private anim = 0;
  private extent = 1;
  private elevationColors = false;
  private showWalls = true;
  private halo = true;
  private haloReachM = 5;
  private haloFade = 0.5;
  private showLabels = true;
  /** Stations with photos and how many: a camera mark is drawn beside each (empty when Map menu > Photos is off). */
  private photoMarks = new Map<string, number>();
  /** Directions to draw: the station, its true bearing, the cone's half-width and a clip's sweep (degrees). */
  private photoDirs: { station: string; bearing: number; half: number; wedge: [number, number] | null }[] = [];
  private selected = '';
  /** Every station and every leg or splay picked (a touch screen picks several), each lit on the map. */
  private pickedStations = new Set<string>();
  private pickedShots = new Set<string>();
  /** Cross-section sketches drawn beside their stations, and whether they are shown. */
  private sections: MapSection[] = [];
  private showSections = true;
  /** Profile sketches in place along their runs; they stand in a vertical plane, so they fade out
   *  as the camera looks along it (straight down or up) and are hidden from the top or bottom. */
  private profileSketches: ProfileSketch3d[] = [];
  private showProfileSketches = true;
  /** Linework drawn in plan, lifted to the passage's elevation. */
  private mapLines: ProfileSketch3d[] = [];
  /** The drawing tool picked on the Draw tab (a palette type), or empty. */
  private drawTool = '';
  /** The breakdown brush's reach, in metres (half its width). */
  private brushRadius = 1.5;
  /** A brush stroke (a `brush-` tool) has ended: its points in plan metres, as dragged. */
  onBrushDrawn: (points: [number, number][]) => void = () => {};
  private liveLine: { pts: [number, number][]; widths: number[]; pressure: boolean; z: number } | null = null;
  /** A symbol being placed: where it was pressed and where the pointer is now (the live line shows it placed). */
  private stamp: { press: [number, number]; release: [number, number] } | null = null;
  /** The line selected for editing (a feature id), shown with a halo and, for a map line, handles. */
  private selectedLine = '';
  /** Every selected line (a multiple selection shows a halo on each, but handles only on a lone one). */
  private selectedSet = new Set<string>();
  /** A fit point of a map line being moved: which line, which point, and the line's points now. */
  /** Where the finger went down on a handle: on a touch screen a tap there (no drag) takes the line out of the selection. */
  private lineEditFrom: { x: number; y: number } | null = null;
  private lineEdit: { id: string; index: number; pts: [number, number, number][]; stamp: boolean; leader: boolean; widths?: number[] | null; placing?: boolean; straight?: string; bar?: { x: number; y: number } } | null = null;
  /** The grip of the selected map line the pointer is on (drawn filled), or null. */
  private hotGrip: Grip | null = null;
  /** Called when a map line's fit points have been moved (plan metres) or a line is picked or put down. */
  /** A leader waiting for its next press to add or remove an arrow, and the call that says it was used. */
  arrowOp: () => { id: string; op: '' | 'add' | 'remove' } = () => ({ id: '', op: '' });
  onArrowDone: () => void = () => {};
  /** A leader's moved points and its style (where its arrows are fastened), saved as one edit. */
  onLeaderEdited: (id: string, points: [number, number][], style: string) => void = () => {};
  onLineEdited: (id: string, points: [number, number][], widths: number[] | null, straight?: string) => void = () => {};
  /** Which stretches of a map line are straight changed (its points did not). */
  onLineStraight: (id: string, straight: string) => void = () => {};
  /** A handle was tapped, not dragged (touch): the view's click handling takes it as a plain tap. */
  onHandleTap: (x: number, y: number) => void = () => {};
  /** A line clicked: `true` toggles it (a phone tap), `add`/`remove` change the selection (a desktop click / Shift-click), else it alone is selected (`''` clears). */
  onSelectLine: (id: string, how?: boolean | 'add' | 'remove') => void = () => {};
  /** The lines under the last press that selected, topmost first (see `takePressStack`). */
  /** A touch screen: a press adds to the line selection (or takes a line out) and only a press on nothing clears it. */
  appendSelect = false;
  /** Desktop, as in CAD programs: a click adds what is under it to the selection, Shift-click takes it out, a click on nothing keeps it (Escape clears). */
  cadSelect = false;
  /** The selection change a press waits to make until the finger lifts without having moved. */
  private tapPending: { id: string; x: number; y: number } | null = null;
  private pressStack: ProfileSketch3d[] = [];
  /** Called on a right click on a map line: where, which line, and the ids of the map lines of its kind. */
  onLineMenu: (x: number, y: number, id: string, similar: string[], editWords: (() => void) | null) => void = () => {};
  /** A right click on a station (nothing drawn under the pointer). */
  onStationMenu: (x: number, y: number, id: string, label: string) => void = () => {};
  /** A finger held still on a line or a station (phone): which one. The phone shows its settings again. */
  onHold: (kind: 'line' | 'station', id: string) => void = () => {};
  /** A right click on a clip's depth points (nothing drawn under the pointer): which clip. */
  onClipMenu: (x: number, y: number, id: string) => void = () => {};
  /** A right click on empty space. */
  onViewMenu: (x: number, y: number) => void = () => {};
  /** Called when a right click (not a right drag, which pans) asks to end the running command. */
  onEndCommand: () => void = () => {};
  private rightDown: { x: number; y: number } | null = null;
  /** Where the pointer last was on the map plan (for paste and the Copy command). */
  private lastPlan: [number, number] | null = null;
  /** The pointer on the canvas (pixels), for the snap feedback. */
  private cursorPx: [number, number] | null = null;
  private hoverTimer: ReturnType<typeof setTimeout> | undefined;
  /** What the snap in reach for the pointer's latest move was, as a pick would take it. */
  private lastPick: { p: [number, number]; z: number | null; snapped: boolean } | null = null;
  /** Opens the one-pick snap menu at a client position (Shift or Ctrl right click). */
  onSnapMenu: (x: number, y: number) => void = () => {};
  /** The Copy command: running, its base point once picked, what it would drop at a pointer spot, and the calls for a press and an end. */
  private copyOn = false;
  private copyBase: [number, number] | null = null;
  copyLines: (cursor: [number, number]) => ClipLine[] | null = () => null;
  onCopyPress: (p: [number, number]) => void = () => {};
  onEndCopy: () => void = () => {};
  /** A paste waiting for a press: running, what it would drop at a pointer spot, and the calls for a press and an end. */
  private pasteOn = false;
  pasteLines: (cursor: [number, number]) => ClipLine[] | null = () => null;
  onPastePress: (p: [number, number]) => void = () => {};
  onEndPaste: () => void = () => {};
  /** Called to edit a stamp's words in place: its id, words, kind, and where (page pixels) and how tall they are. */
  onEditText: (id: string, text: string, kind: string, x: number, y: number, size: number, angle: number) => void = () => {};
  /** Where the next stroke would carry an open line on from, on screen, while a tool waits. */
  private pickupAt: [number, number] | null = null;
  /** How a drawn stroke is turned into a curve: the fit tolerance in pixels, and whether pen pressure counts. */
  private drawOptions = { tolerancePx: 2.5, pressure: true, close: false, finger: true, symbolSize: 1.5, label: '' };
  /** Fingers on the map now: a second one means a gesture, so a stroke the first began is dropped. */
  private fingers = new Set<number>();
  /** Where each finger on the map is now (page pixels), so the orbit controls can be told about one they never saw. */
  private fingerAt = new Map<number, { x: number; y: number }>();
  /** Cross sections drawn beside their stations can be dragged into place (off in phone cave mode, where a tap is for the station under it). */
  dragSections = true;
  /** Pixels at the bottom of the canvas covered by a bar over it (phone cave mode's drawing bar): the scale bar sits above them. */
  bottomInset = 0;
  /** The two-finger twist under way: the angle between the fingers last seen (radians, page pixels), null when none. */
  private twistAngle: number | null = null;
  /** Fingers whose press reached the orbit controls (a stroke, an eraser drag or a handle drag keeps it from them). */
  private orbitFingers = new Set<number>();
  setDrawOptions(o: { tolerancePx: number; pressure: boolean; close: boolean; finger: boolean; symbolSize: number; label: string }) {
    this.drawOptions = o;
  }
  /** Called with a plan stroke (east, north metres) when the person lifts the pen. */
  /** Centres the Map on a station (keeping the camera's distance and direction) and rings it. */
  focusStation(id: string) {
    const st = this.data?.stations.find((s) => s.id === id);
    if (!st) return;
    const offset = this.camera.position.clone().sub(this.controls.target);
    this.controls.target.set(st.at[0], st.at[1], st.at[2]);
    this.camera.position.copy(this.controls.target).add(offset);
    this.controls.update();
    this.setSelected(id);
  }
  /**
   * Centres the Map on a station by its label and says where it now is on screen (page pixels), or null. Used by the
   * Handbook's clip recorder (lib/handbook-clip.ts) to find its way round a cave whatever the panel's size.
   */
  centreOnLabel(label: string): [number, number] | null {
    const st = this.data?.stations.find((s) => s.label === label);
    if (!st) return null;
    const offset = this.camera.position.clone().sub(this.controls.target);
    this.controls.target.set(st.at[0], st.at[1], st.at[2]);
    this.camera.position.copy(this.controls.target).add(offset);
    this.controls.update();
    this.requestRender();
    return this.labelOnScreen(label);
  }
  /** Whether a station has a camera mark beside it, so its microphone mark sits right of the camera. */
  private hasCameraMark(id: string): boolean {
    return this.photoMarks.has(id);
  }

  /** The stations with voice notes (station id to count), whose microphone marks are drawn beside them. */
  setVoiceMarks(counts: Record<string, number>) {
    this.voiceMarks = new Map(Object.entries(counts));
    this.requestRender();
  }

  /** The station whose microphone mark is under a screen point, or null. */
  voiceMarkAt(clientX: number, clientY: number): { id: string; label: string } | null {
    const s = this.data;
    if (!s || !this.voiceMarks.size) return null;
    const rect = this.canvas.getBoundingClientRect();
    const x = clientX - rect.left;
    const y = clientY - rect.top;
    for (const st of s.stations) {
      if (!this.voiceMarks.has(st.id)) continue;
      const p = this.project(st.at);
      if (p && onVoiceMark(x, y, p[0], p[1], this.hasCameraMark(st.id))) return { id: st.id, label: st.label };
    }
    return null;
  }

  /** Where a station is on screen (page pixels), by its label, or null. */
  labelOnScreen(label: string): [number, number] | null {
    const st = this.data?.stations.find((s) => s.label === label);
    const p = st && this.project(st.at);
    if (!p) return null;
    const r = this.renderer.domElement.getBoundingClientRect();
    return [r.left + p[0], r.top + p[1]];
  }
  /** Where a station's LRUD dimensions end on screen (page pixels), by its label: one per side measured. */
  lrudOnScreen(label: string): { side: string; at: [number, number] }[] {
    const st = this.data?.stations.find((s) => s.label === label);
    if (!st) return [];
    const r = this.renderer.domElement.getBoundingClientRect();
    const out: { side: string; at: [number, number] }[] = [];
    for (const t of this.data?.lrud ?? []) {
      if (t.station !== st.id) continue;
      const q = this.project(t.to);
      if (q) out.push({ side: t.side, at: [r.left + q[0], r.top + q[1]] });
    }
    return out;
  }
  /** How many screen pixels a metre takes at a station, by its label, or null. */
  labelScale(label: string): number | null {
    const st = this.data?.stations.find((s) => s.label === label);
    return st ? this.pixelsPerMetreAt(st.at) : null;
  }
  /** Fits a map line again at another curve detail (1 to 10), as one edit. */
  refitLine(id: string, detail: number): boolean {
    const line = this.mapLines.find((k) => k.id === id);
    if (!line || isStampKind(line.kind) || line.points.length < 3) return false;
    const f = refit(line.points.map((p) => [p[0], p[1]] as [number, number]), line.widths, line.closed, detail);
    if (f.pts.length === line.points.length && f.pts.every((p, i) => p[0] === line.points[i][0] && p[1] === line.points[i][1])) return false;
    this.onLineEdited(id, f.pts, f.widths);
    return true;
  }
  /** Where this pointer is on the plan, in the map's metres: told to the others when sharing. */
  onCursor: (x: number, y: number) => void = () => {};
  private remoteCursors: { x: number; y: number; name: string; color: string; avatar?: string | null }[] = [];
  /** Other people's pointers on the plan. */
  setRemoteCursors(list: { x: number; y: number; name: string; color: string; avatar?: string | null }[]) {
    this.remoteCursors = list;
    this.requestRender();
  }
  /** An eraser drag changed the map's linework (one undoable edit, already made). */
  onErased: () => void = () => {};
  private guard = new PenGuard();
  /** Told why a touch was ignored (a palm), so it can be shown. */
  onPalm: (why: string) => void = () => {};
  /** The Eraser is the running tool (it is not a drawing tool, so `drawTool` stays empty while it runs). */
  private eraserArmed = false;
  /** The armed erase tool is Trim (a tap cuts a line back to its crossings), not the Eraser. */
  private trimArmed = false;
  /** One eraser drag, by the Eraser tool or a pen's eraser end (or side button): its path is in plan metres. */
  private eraser = new EraserDrag();
  /** Where the eraser's circle is drawn (screen pixels), while erasing or while the Eraser waits. */
  private eraserAt: [number, number] | null = null;
  private sideMenu = new SideButtonMenu();
  onLineDrawn: (points: [number, number][], widths: number[] | null, closed: boolean, text?: string) => void = () => {};
  /** Offsets being dragged right now, before they are saved. */
  private liveOffsets = new Map<string, [number, number, number]>();
  private dragging: { id: string; x: number; y: number } | null = null;
  /** Called when a section has been dropped where the person wants it. */
  onSectionPlaced: (id: string, offset: [number, number, number]) => void = () => {};
  private units: Units = 'metric';
  /** How each type looks; set once from the engine's palette. */
  private palette = new Map<string, TypeStyle>();
  private passage: THREE.Mesh | null = null;
  /** The passage seen from above, for the plan overlays (depth shading, the wall glow) that walk every triangle on the 2D
   *  canvas each frame: the light measured tube, never the dense smooth surface (which would take seconds a frame). */
  private footprint: THREE.BufferAttribute | null = null;
  private showPassage = false;
  private readonly headlamp = new THREE.DirectionalLight(0xffffff, 2.2);
  /** Called after every render so the view cube can follow the camera. */
  onRender: (camera: THREE.Camera, target: THREE.Vector3) => void = () => {};
  onProjection: (p: Projection) => void = () => {};

  constructor(
    private readonly canvas: HTMLCanvasElement,
    private readonly overlay: HTMLCanvasElement,
  ) {
    this.renderer = new THREE.WebGLRenderer({ canvas, antialias: true });
    this.renderer.setPixelRatio(window.devicePixelRatio || 1);
    this.persp.up.set(0, 0, 1);
    this.ortho.up.set(0, 0, 1);
    this.persp.position.copy(viewDirection(HOME_DIR).multiplyScalar(50));
    this.scene.add(this.content);
    this.scene.add(this.gridGroup);
    this.scene.add(this.surfaceGroup);
    this.scene.add(this.clipGroup);
    this.scene.add(this.guideGroup);
    this.scene.add(new THREE.AmbientLight(0xffffff, 0.9));
    this.scene.add(this.headlamp);
    this.controls = new OrbitControls(this.persp, canvas);
    this.controls.screenSpacePanning = true;
    // The wheel zooms toward the point under the mouse, not toward the turning point.
    this.controls.zoomToCursor = true;
    // CAD mouse: middle drag pans, wheel zooms, left drag orbits (right drag pans too).
    this.controls.mouseButtons = { LEFT: THREE.MOUSE.ROTATE, MIDDLE: THREE.MOUSE.PAN, RIGHT: THREE.MOUSE.PAN };
    // Stops the browser's middle-click autoscroll from taking over the drag.
    // A double middle-click is Zoom Everything (frames the whole cave).
    let lastMiddle = { time: 0, x: 0, y: 0 };
    canvas.addEventListener('mousedown', (e) => {
      if (e.button !== 1) return;
      e.preventDefault();
      const quick = e.timeStamp - lastMiddle.time < 350 && Math.hypot(e.clientX - lastMiddle.x, e.clientY - lastMiddle.y) < 8;
      lastMiddle = { time: quick ? 0 : e.timeStamp, x: e.clientX, y: e.clientY };
      if (quick) this.fit();
    });
    // Turning the view turns the cave about what is in the middle of the view, not about the cave's middle: a left
    // press (the orbit button) first moves the turning point along the line of sight onto the passage there.
    canvas.addEventListener(
      'pointerdown',
      (e) => {
        if (e.button === 0 && !this.drawTool && this.fingers.size === 0) this.pivotAtViewCenter();
      },
      { capture: true },
    );
    this.controls.addEventListener('start', () => {
      this.autoFit = false; // the person moved the view: it is theirs now
      cancelAnimationFrame(this.anim); // and a glide under way stops where it is
    });
    this.controls.addEventListener('change', () => {
      this.requestRender();
      // Which lines run under another passage depends on where the camera is: ask again once it settles.
      clearTimeout(this.shadingTimer);
      this.shadingTimer = window.setTimeout(() => this.reshade() && this.rebuild(), 150);
    });
    canvas.addEventListener(
      'pointerdown',
      (e) => {
        if (e.pointerType === 'pen') {
          this.guard.pen(e);
          if (this.fingers.size) {
            // A pen landing means what a resting hand started was never a gesture.
            this.fingers.clear();
            this.fingerAt.clear();
            this.liveLine = null;
            this.lineEdit = null;
            this.controls.enabled = true;
          }
          // the eraser end, or the side button when it erases: only from straight above or below, as drawing is
          if (isEraser(e, option('penButtonErases', false)) && this.canDrawHere && this.startErase(e) && !isEraser(e)) this.sideMenu.used();
          return;
        }
        if (e.pointerType !== 'touch') return;
        // The first finger of a new touch: no other finger is on the glass, whatever was remembered.
        if (e.isPrimary) this.dropStaleFingers(e.pointerId);
        if (!this.guard.touchDown(e)) {
          this.onPalm(this.guard.lastRejected);
          // A palm or a fist: keep it from the orbit controls too.
          e.stopImmediatePropagation();
          e.stopPropagation();
          return;
        }
        this.fingers.add(e.pointerId);
        this.fingerAt.set(e.pointerId, { x: e.pageX, y: e.pageY });
        this.twistAngle = null; // a finger more or less: the twist starts again from here
        if (this.fingers.size >= 2) {
          if (this.dragging) {
            // the first finger had picked a section up: it goes back where it was
            this.liveOffsets.delete(this.dragging.id);
            this.dragging = null;
            this.requestRender();
          }
          if (this.liveLine || this.lineEdit || this.eraser.active) {
            // A second finger: that was the start of a pinch or pan, not a line. The gesture goes to the orbit controls.
            this.liveLine = null;
            this.lineEdit = null;
            this.eraser.cancel();
            this.requestRender();
          }
          this.controls.enabled = true;
          this.handFingersToOrbit(e.pointerId);
        }
      },
      true,
    );
    // A rejected touch is ignored for its whole life, not only when it lands: its moves would otherwise reach the
    // orbit controls (they listen on the document) as moves of the finger they track, and the map jumps and spins.
    const swallowIgnored = (e: PointerEvent) => {
      if (e.pointerType !== 'touch' || !this.guard.ignored(e)) return;
      if (e.type !== 'pointermove') this.guard.touchUp(e);
      e.stopImmediatePropagation();
      e.stopPropagation();
    };
    for (const type of ['pointermove', 'pointerup', 'pointercancel'] as const) canvas.addEventListener(type, swallowIgnored, true);
    // Which presses the orbit controls took: they listen on the canvas too, registered before this, so a press that
    // gets here (not stopped by a stroke, an eraser or a handle) reached them as well, when they were on.
    canvas.addEventListener('pointerdown', (e) => {
      if (e.pointerType === 'touch' && this.controls.enabled) this.orbitFingers.add(e.pointerId);
    });
    canvas.addEventListener(
      'pointermove',
      (e) => {
        if (e.pointerType === 'touch' && this.fingerAt.has(e.pointerId)) {
          this.fingerAt.set(e.pointerId, { x: e.pageX, y: e.pageY });
          this.twistMove();
        }
      },
      true,
    );
    const lift = (e: PointerEvent) => {
      if (e.pointerType === 'touch') {
        this.fingers.delete(e.pointerId);
        this.fingerAt.delete(e.pointerId);
        this.orbitFingers.delete(e.pointerId);
        this.twistAngle = null;
        this.guard.touchUp(e);
      }
      if (e.pointerType === 'pen') this.guard.pen(e);
    };
    canvas.addEventListener('pointerup', lift);
    canvas.addEventListener('pointerup', (e) => {
      const t = this.tapPending;
      this.tapPending = null;
      if (!t || Math.hypot(e.clientX - t.x, e.clientY - t.y) > 10) return;
      // a tap on a station or leg is for picking it, not for clearing what is selected
      if (!t.id && (this.stationsAt(e.clientX, e.clientY).length || this.shotsAt(e.clientX, e.clientY).length || this.scansAt(e.clientX, e.clientY).length)) return;
      this.onSelectLine(t.id, !!t.id);
    });
    canvas.addEventListener('pointercancel', (e) => {
      lift(e);
      if (e.pointerType === 'touch' && this.liveLine) {
        this.liveLine = null;
        this.controls.enabled = true;
        this.requestRender();
      }
    });
    // A finger held still (about half a second) on a line or a station: its settings show again (the phone has no right click).
    let hold: { id: number; x: number; y: number; timer: ReturnType<typeof setTimeout> } | null = null;
    const endHold = () => {
      if (hold) clearTimeout(hold.timer);
      hold = null;
    };
    canvas.addEventListener('pointerdown', (e) => {
      endHold();
      if (e.pointerType !== 'touch' || this.guard.ignored(e) || this.fingers.size !== 1) return;
      if (this.drawTool || this.eraserArmed || this.copyOn || this.pasteOn) return;
      const at = { x: e.clientX, y: e.clientY };
      hold = {
        id: e.pointerId,
        ...at,
        timer: setTimeout(() => {
          hold = null;
          const rect = canvas.getBoundingClientRect();
          const k = this.lineAt(at.x - rect.left, at.y - rect.top);
          if (k) this.onHold('line', k.id);
          else {
            const st = this.pickStation(at.x, at.y);
            if (st) this.onHold('station', st.id);
          }
        }, 500),
      };
    });
    canvas.addEventListener('pointermove', (e) => {
      if (hold && e.pointerId === hold.id && Math.hypot(e.clientX - hold.x, e.clientY - hold.y) > 8) endHold();
    });
    canvas.addEventListener('pointerup', endHold);
    canvas.addEventListener('pointercancel', endHold);
    // A right click ends the running command; a right drag still pans.
    canvas.addEventListener('pointerdown', (e) => {
      if (e.button === 2) this.rightDown = { x: e.clientX, y: e.clientY };
    });
    // (Decided on release, not on the context-menu event, which some systems send on press.)
    canvas.addEventListener('pointerup', (e) => {
      const d = this.rightDown;
      if (e.button !== 2 || !d) return;
      this.rightDown = null;
      if (Math.hypot(e.clientX - d.x, e.clientY - d.y) >= 5) return;
      this.rightClick(e);
    });
    // A Mac's Control-click is a right click that arrives as a left button: only the context-menu event says so.
    canvas.addEventListener('contextmenu', (e) => {
      e.preventDefault();
      if (this.sideMenu.swallow(e)) return; // the pen's side button erased: it was not a right click
      if (e.button === 0 && e.ctrlKey) this.rightClick(e);
    });

    // A double click on a symbol, a text, a leader or a passage name edits its words in place.
    canvas.addEventListener('dblclick', (e) => {
      if (this.drawTool || this.eraserArmed || this.copyOn || this.pasteOn || e.button !== 0) return;
      const rect = canvas.getBoundingClientRect();
      const k = this.lineAt(e.clientX - rect.left, e.clientY - rect.top);
      if (k && (isStampKind(k.kind) || k.kind === 'name')) this.editWordsOf(k);
    });
    // A section can be dragged by hand: this runs before the orbit controls see the press.
    canvas.addEventListener(
      'pointerdown',
      (e) => {
        if (e.button !== 0) return;
        if (this.circlePickOn) {
          // Picking the entrance: the press is the circle's centre; nothing else gets it.
          e.stopImmediatePropagation();
          e.stopPropagation();
          const at = this.planPoint(e.clientX, e.clientY);
          if (!at) return;
          const rect = canvas.getBoundingClientRect();
          const px: [number, number] = [e.clientX - rect.left, e.clientY - rect.top];
          this.circlePick = { at, px, now: px };
          this.controls.enabled = false;
          canvas.setPointerCapture(e.pointerId);
          this.requestRender();
          return;
        }
        if (this.eraserArmed) {
          // The Eraser: from straight above or below a press erases; from any other angle, or with a second finger, it turns the view.
          if (!this.canDrawHere || this.fingers.size > 1 || (e.pointerType === 'touch' && !this.drawOptions.finger)) return;
          this.startErase(e);
          return;
        }
        if (this.drawTool) {
          // Drawing on the map: only from straight above or below, where plan is what is seen.
          if (!this.canDrawHere || this.fingers.size > 1 || (e.pointerType === 'touch' && !this.drawOptions.finger)) return;
          const pick = this.pickPoint(e);
          if (!pick) return;
          const used = this.land(pick);
          e.stopImmediatePropagation();
          e.stopPropagation();
          if (!used) {
            // The pick only set something up (a track point, a base point): no stroke starts.
            this.requestRender();
            return;
          }
          const p: [number, number] = [used[0], used[1]];
          this.controls.enabled = false;
          canvas.setPointerCapture(e.pointerId);
          if (isStampKind(this.drawTool)) {
            // A symbol: press where it attaches (its middle, or the end it grows from: lib/symbol-placement.ts), drag
            // to say which way it goes and how big.
            this.stamp = { press: p, release: [p[0], p[1]] };
            this.liveLine = { pts: [p, [p[0], p[1]]], widths: [1, 1], pressure: false, z: this.controls.target.z };
            this.requestRender();
            return;
          }
          this.liveLine = { pts: [p], widths: [e.pointerType === 'pen' && this.drawOptions.pressure ? widthFor(e.pressure) : 1], pressure: e.pointerType === 'pen' && this.drawOptions.pressure, z: this.controls.target.z };
          this.requestRender();
          return;
        }
        // a second finger is a pinch, wherever it lands: it never picks a section up
        const id = this.dragSections && this.fingers.size < 2 ? this.sectionAt(e.clientX, e.clientY) : null;
        if (!id) {
          this.pressLine(e);
          return;
        }
        e.stopImmediatePropagation();
        e.stopPropagation();
        this.dragging = { id, x: e.clientX, y: e.clientY };
        this.controls.enabled = false;
        canvas.setPointerCapture(e.pointerId);
        canvas.style.cursor = 'grabbing';
      },
      true,
    );
    canvas.addEventListener('pointermove', (e) => {
      if (this.circlePickOn) {
        canvas.style.cursor = 'crosshair';
        const c = this.circlePick;
        if (c) {
          const rect = canvas.getBoundingClientRect();
          c.now = [e.clientX - rect.left, e.clientY - rect.top];
          this.requestRender();
        }
        return;
      }
      if (e.pointerType !== 'touch') {
        const cp = this.planPoint(e.clientX, e.clientY);
        this.lastPlan = cp;
        if (cp) this.onCursor(cp[0], cp[1]);
        if (this.copyOn || this.pasteOn) this.requestRender();
      }
      if (e.pointerType === 'pen') this.guard.pen(e);
      if (this.eraser.active || ((this.eraserArmed || isEraser(e, option('penButtonErases', false))) && this.canDrawHere)) {
        // the eraser's circle follows the pointer; during a drag every sample the pointer gave extends its path
        const r = this.canvas.getBoundingClientRect();
        this.eraserAt = [e.clientX - r.left, e.clientY - r.top];
        if (this.eraser.active) {
          for (const ev of e.getCoalescedEvents?.().length ? e.getCoalescedEvents() : [e]) {
            const p = this.planPoint(ev.clientX, ev.clientY);
            if (p) this.eraser.move(p);
          }
        }
        this.requestRender();
        if (this.eraser.active) return;
      } else if (this.eraserAt) {
        this.eraserAt = null;
        this.requestRender();
      }
      // What a pick here would snap to (the thing being edited is not snapped to).
      const here = this.pickPoint(e, this.lineEdit?.id ?? '');
      if (this.wantsPoint()) this.requestRender();
      const edit = this.lineEdit;
      if (edit) {
        const p = here?.p ?? null;
        if (p && edit.stamp && edit.index === 0 && !edit.leader) {
          // A symbol's insertion point carries the whole symbol, its size and turn handle with it.
          const dx = p[0] - edit.pts[0][0];
          const dy = p[1] - edit.pts[0][1];
          edit.pts = edit.pts.map((q) => [q[0] + dx, q[1] + dy, q[2]] as [number, number, number]);
        } else if (p && edit.leader && edit.index !== 1) {
          // a leader's arrow snaps to another thing's point, and is then fastened to it
          edit.pts[edit.index] = here?.snapped ? [p[0], p[1], here.z ?? edit.pts[edit.index][2]] : [p[0], p[1], edit.pts[edit.index][2]];
        } else if (p) edit.pts[edit.index] = [p[0], p[1], edit.pts[edit.index][2]];
        this.requestRender();
        return;
      }
      this.hoverGrips(e); // resting on a grip of the selected line opens its menu
      const line = this.liveLine;
      if (line && isStampKind(this.drawTool)) {
        const p = here?.p ?? null;
        if (p && this.stamp) {
          this.stamp.release = p;
          line.pts = placeSymbol(this.drawTool, symbolDef(this.drawTool)?.prims, this.stamp.press, p, this.drawOptions.symbolSize);
        }
        this.requestRender();
        return;
      }
      if (line) {
        for (const ev of e.getCoalescedEvents?.().length ? e.getCoalescedEvents() : [e]) {
          const p = this.planPoint(ev.clientX, ev.clientY);
          const last = line.pts[line.pts.length - 1];
          if (!p || (Math.hypot(p[0] - last[0], p[1] - last[1]) * (this.pixelsPerMetreAt([p[0], p[1], line.z]) ?? 1)) < 1.5) continue;
          line.pts.push(p);
          // Pressure only changes how thick the line is drawn, never where it goes.
          line.widths.push(line.pressure ? widthFor(ev.pressure) : 1);
        }
        this.requestRender();
        return;
      }
      if (this.drawTool && this.canDrawHere && !this.dragging) {
        const r = this.canvas.getBoundingClientRect();
        const hit = this.openEndNear(e.clientX - r.left, e.clientY - r.top);
        const next = hit ? hit.at : null;
        if ((next?.[0] ?? -1) !== (this.pickupAt?.[0] ?? -1) || (next?.[1] ?? -1) !== (this.pickupAt?.[1] ?? -1)) {
          this.pickupAt = next;
          this.requestRender();
        }
      }
      const d = this.dragging;
      if (d) {
        this.moveSection(d.id, e.clientX - d.x, e.clientY - d.y);
        d.x = e.clientX;
        d.y = e.clientY;
      } else {
        canvas.style.cursor = this.sectionAt(e.clientX, e.clientY) ? 'grab' : '';
      }
    });
    const drop = (e: PointerEvent) => {
      if (this.eraser.active) {
        // the eraser lifts: the whole drag is applied at once, as one undoable edit (a cancelled pointer erases nothing)
        this.controls.enabled = true;
        if (e.type === 'pointercancel') this.eraser.cancel();
        else if (this.eraser.finish(this.erasableLines(), 'map', '')) this.onErased();
        this.sideMenu.lifted();
        if (e.pointerType !== 'mouse' && !this.eraserArmed) this.eraserAt = null; // a pen or finger left: no circle stays behind
        this.requestRender();
        return;
      }
      const circle = this.circlePick;
      if (circle) {
        this.circlePick = null;
        this.controls.enabled = true;
        this.requestRender();
        if (e.type !== 'pointerup') return; // a cancelled press picks nothing
        const end = this.planPoint(e.clientX, e.clientY);
        if (end) this.onCirclePicked(circle.at[0], circle.at[1], Math.hypot(end[0] - circle.at[0], end[1] - circle.at[1]));
        return;
      }
      const edit = this.lineEdit;
      // (a point still following the pointer from a grip's menu is not put down by a button lifting: only by the press that places it)
      if (edit && !edit.placing) {
        const from = this.lineEditFrom;
        this.lineEditFrom = null;
        if (this.appendSelect && from && Math.hypot(e.clientX - from.x, e.clientY - from.y) <= 10) {
          // a tap on the object's handle, not a drag: nothing moved, so nothing is saved; the tap takes it out of the selection
          this.lineEdit = null;
          this.controls.enabled = true;
          this.onSelectLine(edit.id, true);
          this.requestRender();
          return;
        }
        this.lineEdit = null;
        clearPick();
        this.controls.enabled = true;
        if (e.pointerType !== 'mouse' && from && Math.hypot(e.clientX - from.x, e.clientY - from.y) <= (e.pointerType === 'pen' ? 5 : 10)) {
          // a finger or pencil is never quite still: a tap on a handle moves nothing, and picks what is there (a handle often
          // sits right on a station)
          const r = canvas.getBoundingClientRect();
          this.pressStack = this.linesAt(e.clientX - r.left, e.clientY - r.top);
          if (e.type === 'pointerup') this.onHandleTap(e.clientX, e.clientY);
          this.requestRender();
          return;
        }
        if (edit.bar && Math.hypot(e.clientX - edit.bar.x, e.clientY - edit.bar.y) <= 4) {
          // a click on a midpoint bar with no drag: nothing is added, nothing is saved
          this.requestRender();
          return;
        }
        const was = this.mapLines.find((k) => k.id === edit.id);
        if (edit.leader) this.onLeaderEdited(edit.id, edit.pts.map((p) => [p[0], p[1]] as [number, number]), withAttach(was?.style, attachOf(edit.pts, this.displayMapLines(), edit.id)));
        else this.onLineEdited(edit.id, edit.pts.map((p) => [p[0], p[1]] as [number, number]), edit.widths !== undefined ? edit.widths : (was?.widths ?? null), edit.straight);
        this.requestRender();
        return;
      }
      const line = this.liveLine;
      if (line) {
        this.liveLine = null;
        this.controls.enabled = true;
        // The end of the stroke snaps like its start (the points between follow the pen).
        const end = this.pickPoint(e);
        if (end && line.pts.length >= 2) line.pts[line.pts.length - 1] = end.p;
        clearPick();
        if (this.drawTool.startsWith('brush-')) {
          // the breakdown brush: the swept ground (stopped at the walls) becomes area fill
          this.onBrushDrawn(line.pts.map((p) => [p[0], p[1]] as [number, number]));
          this.requestRender();
          return;
        }
        if (isStampKind(this.drawTool) && line.pts.length === 2) {
          const st = this.stamp ?? { press: line.pts[0], release: line.pts[1] };
          this.stamp = null;
          const a = this.project([st.press[0], st.press[1], line.z]);
          const b = this.project([st.release[0], st.release[1], line.z]);
          // Just a click: a symbol of the chosen size, its usual way up (north), attached where it was clicked.
          const tap = !a || !b || Math.hypot(a[0] - b[0], a[1] - b[1]) < 6;
          const placed = placeSymbol(this.drawTool, symbolDef(this.drawTool)?.prims, st.press, tap ? null : st.release, this.drawOptions.symbolSize);
          this.onLineDrawn(placed, null, false, this.drawOptions.label);
          this.requestRender();
          return;
        }
        if (line.pts.length >= 2) {
          // A freehand stroke becomes a smooth curve through a few fit points.
          const px = this.pixelsPerMetreAt([line.pts[0][0], line.pts[0][1], line.z]) ?? 1;
          // Starting on the end of an open line of the same kind carries that line on.
          const first = this.project([line.pts[0][0], line.pts[0][1], line.z]);
          const pickup = first ? this.openEndNear(first[0], first[1]) : null;
          if (pickup) {
            const fit = fitStroke(line.pts, line.pressure ? line.widths : null, this.drawOptions.tolerancePx / px, false, FIT_SPACING);
            const own = { id: pickup.line.id, points: pickup.line.points.map((p) => [p[0], p[1]] as [number, number]), widths: pickup.line.widths };
            const joined = joinFit(own, fit, pickup.atStart);
            this.onLineEdited(pickup.line.id, joined.pts, joined.widths);
          } else {
            // an area fill or a stone outline is always a loop, and so is a line drawn back onto its own start
            const onScreen = line.pts.map((q) => this.project([q[0], q[1], line.z])).filter((q): q is [number, number] => !!q);
            const loop = this.drawTool !== 'name' && (this.drawOptions.close || drawsALoop(this.drawTool) || endsOnItsStart(onScreen)); // a passage name never closes
            const fit = fitStroke(line.pts, line.pressure ? line.widths : null, this.drawOptions.tolerancePx / px, loop, FIT_SPACING);
            if (isFillKind(this.drawTool) && fit.pts.length < 3) {
              this.onLineDrawn([], null, false); // too small to enclose anything
            } else {
              this.onLineDrawn(fit.pts, fit.widths, loop && fit.pts.length >= 3);
            }
          }
        }
        this.requestRender();
        return;
      }
      const d = this.dragging;
      if (!d) return;
      this.dragging = null;
      this.controls.enabled = true;
      canvas.style.cursor = '';
      const offset = this.liveOffsets.get(d.id);
      if (offset) this.onSectionPlaced(d.id, offset);
    };
    canvas.addEventListener('pointerup', drop);
    canvas.addEventListener('pointercancel', drop);
    this.applyTheme();
  }

  /**
   * A second finger landed. The first finger's press may never have reached the orbit controls (a stroke took it), and
   * then they would see the second finger alone, take it for a one-finger drag and turn the view off the plan, where
   * nothing can be drawn. So the controls are told now, before the second finger's press reaches them, about every
   * finger they missed, at where it is now: they then see two fingers and pinch and pan as they should.
   */
  private handFingersToOrbit(landing: number) {
    const down = (this.controls as unknown as { _onPointerDown?: (e: object) => void })._onPointerDown;
    if (!down) return;
    for (const id of this.fingers) {
      if (id === landing || this.orbitFingers.has(id)) continue;
      const at = this.fingerAt.get(id);
      if (!at) continue;
      this.orbitFingers.add(id);
      down({ pointerId: id, pointerType: 'touch', pageX: at.x, pageY: at.y, clientX: at.x, clientY: at.y, button: 0, buttons: 1 });
    }
  }

  /**
   * A first finger landed (`isPrimary`: no other finger is touching), yet fingers are still remembered, here or in the
   * orbit controls: their lift never arrived (a phone can lose it, for one when the app is sent away mid-touch). Left
   * there, every new finger would count as a second one, so nothing could be drawn and one finger would pan the map.
   * Each is cancelled as the system would have, which every listener (these and the orbit controls) already handles.
   */
  private dropStaleFingers(landing: number) {
    const orbit = (this.controls as unknown as { _pointers?: number[] })._pointers ?? [];
    const stale = new Set([...this.fingers, ...orbit].filter((id) => id !== landing));
    if (!stale.size) return;
    const canvas = this.canvas;
    // the orbit controls release their capture of the last finger; for a finger already gone that throws
    canvas.releasePointerCapture = (id: number) => {
      try {
        HTMLElement.prototype.releasePointerCapture.call(canvas, id);
      } catch {
        /* that finger is gone already */
      }
    };
    try {
      for (const id of stale) {
        canvas.dispatchEvent(new PointerEvent('pointercancel', { pointerId: id, pointerType: 'touch', bubbles: true }));
      }
    } finally {
      delete (canvas as { releasePointerCapture?: unknown }).releasePointerCapture; // back to the browser's own
    }
    // whatever a cancel did not reach
    this.fingers.clear();
    this.fingerAt.clear();
    this.orbitFingers.clear();
  }

  /** Camera position relative to the target (for tests and the view cube). */
  get cameraOffset(): THREE.Vector3 {
    return this.camera.position.clone().sub(this.controls.target);
  }

  get projection(): Projection {
    return this.camera === this.persp ? 'perspective' : 'orthographic';
  }

  // ---- sizing ------------------------------------------------------------------------------

  /** Takes a new size. `keepScale`: the cave keeps its size on screen and more or less of it shows, drawn at once so no
   *  blank frame is seen; otherwise the same height of cave is fitted to the new height. */
  resize(w: number, h: number, keepScale = false) {
    const grew = keepScale && this.height > 1 ? Math.max(1, h) / this.height : 1;
    const half = this.visibleHalfHeight() * grew;
    this.width = Math.max(1, w);
    this.height = Math.max(1, h);
    this.renderer.setSize(this.width, this.height, false);
    this.canvas.style.width = `${this.width}px`;
    this.canvas.style.height = `${this.height}px`;
    const dpr = window.devicePixelRatio || 1;
    this.overlay.width = Math.round(this.width * dpr);
    this.overlay.height = Math.round(this.height * dpr);
    this.overlay.style.width = `${this.width}px`;
    this.overlay.style.height = `${this.height}px`;
    for (const m of this.materials) m.resolution.set(this.width, this.height);
    for (const m of this.surfaceMaterials) m.resolution.set(this.width, this.height);
    for (const c of this.guideGroup.children) ((c as LineSegments2).material as LineMaterial).resolution.set(this.width, this.height);
    this.persp.aspect = this.width / this.height;
    this.persp.updateProjectionMatrix();
    if (grew !== 1 && this.camera === this.persp) this.persp.position.sub(this.controls.target).multiplyScalar(grew).add(this.controls.target);
    this.setOrthoHeight(half);
    if (keepScale) this.renderNow();
    else this.requestRender();
  }

  // ---- projection --------------------------------------------------------------------------

  /** Half the height of the world slice the screen currently shows, in metres. */
  private visibleHalfHeight(): number {
    if (this.camera === this.persp) {
      return this.persp.position.distanceTo(this.controls.target) * Math.tan((FOV * Math.PI) / 360);
    }
    return (this.ortho.top - this.ortho.bottom) / 2 / this.ortho.zoom;
  }

  private setOrthoHeight(half: number) {
    const aspect = this.width / this.height;
    this.ortho.left = -half * aspect;
    this.ortho.right = half * aspect;
    this.ortho.top = half;
    this.ortho.bottom = -half;
    this.ortho.zoom = 1;
    this.ortho.updateProjectionMatrix();
  }

  setProjection(kind: Projection) {
    if (kind === this.projection) return;
    const half = this.visibleHalfHeight();
    const target = this.controls.target.clone();
    const dir = this.camera.position.clone().sub(target).normalize();
    if (kind === 'orthographic') {
      this.setOrthoHeight(half);
      this.ortho.position.copy(target).addScaledVector(dir, Math.max(half * 4, this.extent));
      this.camera = this.ortho;
    } else {
      this.persp.position.copy(target).addScaledVector(dir, half / Math.tan((FOV * Math.PI) / 360));
      this.camera = this.persp;
    }
    this.controls.object = this.camera;
    this.controls.update();
    this.onProjection(kind);
    if (this.reshade()) this.rebuild();
    this.requestRender();
  }

  /** Moves the orbit's turning point along the line of sight to the passage, line or station under the middle of
   *  the view, so turning keeps that in place. The camera does not move and the picture does not change: the point
   *  only slides along the ray the camera already looks down. Nothing there: the turning point stays where it is. */
  private pivotAtViewCenter() {
    const ray = new THREE.Raycaster();
    ray.params.Line = { threshold: this.visibleHalfHeight() * 0.02 };
    ray.params.Points = { threshold: this.visibleHalfHeight() * 0.02 };
    ray.setFromCamera(new THREE.Vector2(0, 0), this.camera);
    const targets: THREE.Object3D[] = [this.content];
    if (this.passage) targets.push(this.passage);
    if (this.clipGroup.visible && this.clipGroup.children.length) targets.push(this.clipGroup); // the clips' depth points (the LiDAR)
    const hit = ray.intersectObjects(targets, true).find((h) => h.object.visible);
    if (!hit) return;
    const offset = this.camera.position.clone().sub(this.controls.target);
    const along = hit.point.clone().sub(this.camera.position).dot(offset.clone().normalize().negate());
    if (!(along > 0)) return;
    // the new turning point: on the camera's line of sight, at the depth of what was hit
    const dir = offset.clone().normalize().negate();
    this.controls.target.copy(this.camera.position).addScaledVector(dir, along);
    this.controls.update();
  }

  // ---- views -------------------------------------------------------------------------------

  /** A stretch of passage to draw a wall along (lib/drawing-section.ts), as a box for `frame`; null with no cave. */
  drawingSection(): number[] | null {
    return this.data ? drawingSection(this.data) : null;
  }

  /** Frames the whole cave, keeping the current viewing direction. */
  fit() {
    const b = this.data?.bounds;
    if (!b) return;
    const center = new THREE.Vector3((b[0] + b[3]) / 2, (b[1] + b[4]) / 2, (b[2] + b[5]) / 2);
    const radius = Math.max(0.5, Math.hypot(b[3] - b[0], b[4] - b[1], b[5] - b[2]) / 2);
    this.extent = radius * 2;
    const dir = this.camera.position.clone().sub(this.controls.target).normalize();
    this.controls.target.copy(center);
    if (this.camera === this.persp) {
      this.persp.position.copy(center).addScaledVector(dir, (radius / Math.sin((FOV * Math.PI) / 360)) * 1.1);
    } else {
      this.setOrthoHeight((radius * 1.15) / Math.min(1, this.width / this.height));
      this.ortho.position.copy(center).addScaledVector(dir, radius * 4);
    }
    this.persp.far = radius * 200;
    this.persp.near = radius / 500;
    this.persp.updateProjectionMatrix();
    this.controls.update();
    this.updateDashes();
    this.requestRender();
  }

  /**
   * Frames `box` ([x0, y0, z0, x1, y1, z1], scene metres) so it fills the view, looking from `from` when given (a flat
   * face goes orthographic, as with the view cube) or the current way otherwise. `animate` glides there (about 0.7 s,
   * eased in and out); grabbing the view, a view-cube pick or another frame stops the glide where it is.
   */
  frame(box: number[], opts: { animate?: boolean; from?: Dir } = {}) {
    if (box.length < 6 || !box.every(Number.isFinite)) return;
    const from = this.locked ? undefined : opts.from;
    if (from && from.filter((c) => c !== 0).length === 1) this.setProjection('orthographic');
    cancelAnimationFrame(this.anim);
    const center = new THREE.Vector3((box[0] + box[3]) / 2, (box[1] + box[4]) / 2, (box[2] + box[5]) / 2);
    const target0 = this.controls.target.clone();
    const dir0 = this.camera.position.clone().sub(target0).normalize();
    const dir1 = from ? viewDirection(from) : dir0.clone();
    // how far the box reaches across the line of sight it will be seen along
    let r = 0;
    for (const x of [box[0], box[3]])
      for (const y of [box[1], box[4]])
        for (const z of [box[2], box[5]]) {
          const d = new THREE.Vector3(x, y, z).sub(center);
          r = Math.max(r, d.sub(dir1.clone().multiplyScalar(d.dot(dir1))).length());
        }
    r = Math.max(0.5, r);
    const half0 = Math.max(1e-3, this.visibleHalfHeight());
    const half1 = (r * 1.1) / Math.min(1, this.width / this.height);
    const turn = new THREE.Quaternion().setFromUnitVectors(dir0, dir1);
    this.persp.near = Math.min(this.persp.near, r / 500);
    this.persp.far = Math.max(this.persp.far, r * 200);
    this.persp.updateProjectionMatrix();
    const put = (t: number) => {
      const target = target0.clone().lerp(center, t);
      const dir = dir0.clone().applyQuaternion(new THREE.Quaternion().slerp(turn, t));
      const half = Math.exp(Math.log(half0) + (Math.log(half1) - Math.log(half0)) * t); // zoom at an even pace
      this.controls.target.copy(target);
      if (this.camera === this.persp) {
        this.persp.position.copy(target).addScaledVector(dir, half / Math.tan((FOV * Math.PI) / 360));
      } else {
        this.setOrthoHeight(half);
        this.ortho.position.copy(target).addScaledVector(dir, Math.max(half * 4, this.extent));
      }
      this.controls.update();
      this.updateDashes();
      this.requestRender();
    };
    if (!opts.animate) return put(1);
    const began = performance.now();
    const step = (now: number) => {
      const t = Math.min(1, (now - began) / 700);
      put(t < 0.5 ? 4 * t * t * t : 1 - Math.pow(-2 * t + 2, 3) / 2);
      if (t < 1) this.anim = requestAnimationFrame(step);
    };
    this.anim = requestAnimationFrame(step);
  }

  private stationAt(label: string): number[] | null {
    return this.data?.stations.find((s) => s.label === label)?.at ?? null;
  }

  /** Glides in on a station until about 30 m of cave fills the view (lib/motion.ts); a closer view stays as close. */
  closeIn(label: string) {
    const at = this.stationAt(label);
    if (at) this.glide(at, Math.min(this.visibleHalfHeight(), 15 / Math.min(1, this.width / this.height)), 500);
  }

  /** Glides to a station, as large as the cave is shown now. */
  follow(label: string): boolean {
    const at = this.stationAt(label);
    if (at && !this.liveLine && !this.fingers.size) this.glide(at, this.visibleHalfHeight(), 400);
    return !!at;
  }

  private glide(at: number[], half: number, ms: number) {
    cancelAnimationFrame(this.anim);
    const from = this.controls.target.clone(), to = new THREE.Vector3(at[0], at[1], at[2]);
    const away = this.camera.position.clone().sub(from);
    const half0 = Math.max(1e-3, this.visibleHalfHeight());
    const began = performance.now();
    const step = (now: number) => {
      const t = still() ? 1 : Math.min(1, Math.max(0, (now - began) / ms));
      const e = t < 0.5 ? 4 * t * t * t : 1 - Math.pow(-2 * t + 2, 3) / 2;
      const zoom = Math.exp(Math.log(half / half0) * e);
      this.controls.target.lerpVectors(from, to, e);
      if (this.camera === this.persp) this.persp.position.copy(this.controls.target).addScaledVector(away, zoom);
      else {
        this.setOrthoHeight(half0 * zoom);
        this.ortho.position.copy(this.controls.target).add(away);
      }
      this.controls.update();
      this.updateDashes();
      this.requestRender();
      if (t < 1) this.anim = requestAnimationFrame(step);
    };
    this.anim = requestAnimationFrame(step);
  }

  /** A leg being drawn out over the survey's own line. */
  private leg: { from: string; to: string; began: number } | null = null;

  /** Draws a leg out from `from` to `to` in the accent colour, then lets it fade into the survey's own line. */
  drawLeg(from: string, to: string): boolean {
    if (still()) return true;
    if (!this.stationAt(from) || !this.stationAt(to)) return false;
    this.leg = { from, to, began: performance.now() };
    this.requestRender();
    return true;
  }

  private paintLeg(g: CanvasRenderingContext2D) {
    if (!this.leg) return;
    const t = performance.now() - this.leg.began;
    if (t > 1000) return void (this.leg = null);
    requestAnimationFrame(() => this.requestRender());
    const a = this.stationAt(this.leg.from), b = this.stationAt(this.leg.to);
    const A = a && this.project(a), B = b && this.project(b);
    if (!A || !B) return;
    const k = 1 - (1 - Math.min(1, t / 400)) ** 3;
    g.save();
    g.globalAlpha = 1 - Math.max(0, (t - 500) / 500);
    g.strokeStyle = getComputedStyle(this.overlay).getPropertyValue('--accent').trim() || '#188cff';
    g.lineWidth = 4;
    g.lineCap = 'round';
    g.beginPath();
    g.moveTo(A[0], A[1]);
    g.lineTo(A[0] + (B[0] - A[0]) * k, A[1] + (B[1] - A[1]) * k);
    g.stroke();
    g.restore();
  }

  private locked = false;
  private pinned = false;

  /** True while the view is locked: it cannot be turned (pan and zoom still work). */
  get viewLocked(): boolean {
    return this.locked;
  }

  /**
   * How freely the view moves (Nathan, 2026-12-23), three states:
   * - `free`: it turns every way (orbit, view cube, Home).
   * - `pin`: it stays a flat plan seen from straight above: pan, zoom and the two-finger twist, but it never tips into
   *   3D (left drag and one finger pan; the view cube and Home only face it north up again). Pinning a 3D view swings it
   *   to Top first.
   * - `lock`: pan and zoom only; nothing turns, the twist included. The way the view is looking stays as it is.
   */
  setViewHold(mode: 'free' | 'pin' | 'lock') {
    const was = this.locked || this.pinned;
    this.locked = mode === 'lock';
    this.pinned = mode === 'pin';
    const hold = mode !== 'free';
    const c = this.controls;
    c.enableRotate = !hold;
    c.mouseButtons.LEFT = hold ? THREE.MOUSE.PAN : THREE.MOUSE.ROTATE;
    c.touches.ONE = hold ? THREE.TOUCH.PAN : THREE.TOUCH.ROTATE;
    if (this.locked) cancelAnimationFrame(this.anim); // a swing under way stops where it is
    if (this.pinned) {
      const off = this.cameraOffset;
      if (off.length() && off.z / off.length() < 0.999) this.snapTo(HOME_DIR, true);
    }
    void was;
  }

  /** The old two-state lock: `true` is `lock`, `false` is `free`. */
  setViewLocked(on: boolean) {
    this.setViewHold(on ? 'lock' : 'free');
  }

  /** Swings the camera to look from `dir` (a view-cube pick). A flat face view goes orthographic. Does nothing while the
   * view is locked; while it is pinned only Top is taken (north up). `force`: the pin itself swinging to Top. */
  snapTo(dir: Dir, force = false) {
    if (this.locked) return;
    if (this.pinned && !force && !(dir[0] === 0 && dir[1] === 0 && dir[2] > 0)) return;
    const flat = dir.filter((c) => c !== 0).length === 1;
    if (flat) this.setProjection('orthographic');
    const to = viewDirection(dir);
    const target = this.controls.target.clone();
    const from = this.camera.position.clone().sub(target);
    const dist = from.length();
    const start = from.clone().normalize();
    const turn = new THREE.Quaternion().setFromUnitVectors(start, to);
    const began = performance.now();
    cancelAnimationFrame(this.anim);
    const step = (now: number) => {
      const t = Math.min(1, (now - began) / 280);
      const eased = 1 - Math.pow(1 - t, 3);
      const q = new THREE.Quaternion().slerp(turn, eased);
      this.camera.position.copy(target).addScaledVector(start.clone().applyQuaternion(q), dist);
      this.controls.update();
      this.requestRender();
      if (t < 1) this.anim = requestAnimationFrame(step);
    };
    this.anim = requestAnimationFrame(step);
  }

  /**
   * Two fingers on a view from straight above (or below) twist it: the plan turns with the fingers about the point
   * between them, while they pinch and pan as before (the orbit controls). Only a gesture the orbit controls hold (not a
   * stroke) twists.
   */
  private twistMove() {
    if (this.locked || this.fingerAt.size !== 2 || this.liveLine || this.lineEdit || this.eraser.active) return void (this.twistAngle = null);
    const ids = [...this.fingerAt.keys()];
    if (!ids.every((id) => this.orbitFingers.has(id))) return void (this.twistAngle = null);
    const [a, b] = ids.map((id) => this.fingerAt.get(id)!);
    const angle = Math.atan2(b.y - a.y, b.x - a.x);
    const was = this.twistAngle;
    this.twistAngle = angle;
    if (was === null) return;
    let d = angle - was;
    if (d > Math.PI) d -= 2 * Math.PI;
    if (d < -Math.PI) d += 2 * Math.PI;
    if (Math.abs(d) < 1e-4) return;
    this.twistBy(d, (a.x + b.x) / 2 - window.scrollX, (a.y + b.y) / 2 - window.scrollY);
  }

  /**
   * Turns a view from straight above or below about the line of sight through a screen point (client pixels), by
   * `angle` radians clockwise on screen: the drawing turns with it. Nothing for any other view, and nothing while the
   * view is locked (Nathan, 2026-12-23: a locked view does not turn at all).
   */
  twistBy(angle: number, clientX: number, clientY: number) {
    if (this.locked) return;
    const target = this.controls.target;
    const offset = this.cameraOffset;
    const dist = offset.length();
    if (!dist || Math.abs(offset.z / dist) < 0.999) return;
    cancelAnimationFrame(this.anim);
    const s = offset.z > 0 ? 1 : -1;
    // the drawing turns clockwise on screen when the camera's own up turns the other way about the line of sight
    const turn = s * angle;
    const rect = this.canvas.getBoundingClientRect();
    const ndc = new THREE.Vector2(((clientX - rect.left) / rect.width) * 2 - 1, -((clientY - rect.top) / rect.height) * 2 + 1);
    const ray = new THREE.Raycaster();
    ray.setFromCamera(ndc, this.camera);
    const pivot = ray.ray.intersectPlane(new THREE.Plane(new THREE.Vector3(0, 0, 1), -target.z), new THREE.Vector3()) ?? target.clone();
    const rot = new THREE.Matrix4().makeRotationZ(turn);
    target.sub(pivot).applyMatrix4(rot).add(pivot);
    // which way is up on the screen now (horizontal), turned; the camera sits a hair off the pole on the other side
    // (from above; the same side from below), which is what makes the orbit controls keep that way up
    const up = new THREE.Vector3(0, 1, 0).applyQuaternion(this.camera.quaternion).setZ(0);
    if (up.lengthSq() < 1e-12) up.set(0, 1, 0);
    up.normalize().applyMatrix4(rot);
    const tilt = Math.max(1e-3, Math.acos(Math.min(1, Math.abs(offset.z) / dist)));
    offset.set(-s * up.x * Math.sin(tilt), -s * up.y * Math.sin(tilt), s * Math.cos(tilt)).multiplyScalar(dist);
    this.camera.position.copy(target).add(offset);
    this.controls.update();
    this.requestRender();
  }

  /** Where north is on the screen, in radians clockwise from up. */
  get north(): number {
    // the way up the screen on the ground: ahead of a tilted camera, its own up when it looks straight down
    const ahead = this.cameraOffset.negate().normalize();
    const up = new THREE.Vector3(0, 1, 0).applyQuaternion(this.camera.quaternion);
    const g = Math.hypot(ahead.x, ahead.y) > 0.05 ? ahead : up;
    return -Math.atan2(g.x, g.y);
  }

  /** Where the compass's turn under way ends, so quick taps each count. */
  private compassGoal = { north: 0, until: 0 };

  /** A tap on the compass: turns the view about the middle of the screen until north is up, or a quarter turn on when it
   *  is square already (`compassTurn`). A plan turns flat, at the same size and place; any other view swings to Top.
   *  Nothing while the view is locked. */
  faceNorth() {
    if (this.locked) return;
    const off = this.cameraOffset;
    if (!off.length() || off.z / off.length() < 0.999) return this.snapTo(HOME_DIR);
    const from = this.north;
    const began = performance.now();
    const at = began < this.compassGoal.until ? this.compassGoal.north : from;
    const goal = at + compassTurn(at);
    this.compassGoal = { north: goal, until: began + 280 };
    // from where it is now: the rest of a turn under way and this one
    const turn = goal - at + Math.atan2(Math.sin(at - from), Math.cos(at - from));
    let done = 0;
    const step = (now: number) => {
      const t = Math.max(0, Math.min(1, (now - began) / 280));
      const want = turn * (1 - Math.pow(1 - t, 3));
      const r = this.canvas.getBoundingClientRect();
      this.twistBy(want - done, r.left + r.width / 2, r.top + r.height / 2);
      done = want;
      if (t < 1) this.anim = requestAnimationFrame(step);
    };
    cancelAnimationFrame(this.anim);
    this.anim = requestAnimationFrame(step);
  }

  /** Turns the camera around the cave: `dAzimuth` about the vertical axis, `dPolar` toward or away
   *  from straight down. Radians. Used when the view cube is dragged. */
  orbitBy(dAzimuth: number, dPolar: number) {
    if (this.locked || this.pinned) return;
    cancelAnimationFrame(this.anim);
    const offset = this.cameraOffset;
    const dist = offset.length();
    const azimuth = Math.atan2(offset.y, offset.x) - dAzimuth;
    const polar = Math.min(Math.PI - 1e-3, Math.max(1e-3, Math.acos(offset.z / dist) - dPolar));
    offset.set(Math.sin(polar) * Math.cos(azimuth), Math.sin(polar) * Math.sin(azimuth), Math.cos(polar)).multiplyScalar(dist);
    this.camera.position.copy(this.controls.target).add(offset);
    this.controls.update();
    this.requestRender();
  }

  /** Jumps (no animation) to the home view (Top, north up) and frames the cave. Used when a cave opens. */
  resetView() {
    // Plan view is orthographic: a measured drawing, not a perspective picture.
    this.setProjection('orthographic');
    const dist = Math.max(this.cameraOffset.length(), 1);
    this.camera.position.copy(this.controls.target).addScaledVector(viewDirection(HOME_DIR), dist);
    this.controls.update();
    this.fit();
  }

  home() {
    this.snapTo(HOME_DIR);
  }

  /** Where the camera is, as plain rounded data (what it looks at, from which way, and how much it shows),
   *  so another window can be put in the same place. */
  getCamera(): CameraState {
    const target = this.controls.target;
    const dir = this.camera.position.clone().sub(target).normalize();
    const r = (v: number, k = 1000) => Math.round(v * k) / k;
    return {
      target: [r(target.x), r(target.y), r(target.z)],
      dir: [r(dir.x, 10000), r(dir.y, 10000), r(dir.z, 10000)],
      half: r(this.visibleHalfHeight()),
      aspect: r(this.width / this.height, 100),
      ortho: this.camera === this.ortho,
    };
  }

  /** Puts the camera where `getCamera` found another window's. Shows at least what that window showed, even in a
   *  window of another shape. */
  setCamera(c: CameraState) {
    cancelAnimationFrame(this.anim);
    this.setProjection(c.ortho ? 'orthographic' : 'perspective');
    const target = new THREE.Vector3(...c.target);
    const dir = new THREE.Vector3(...c.dir).normalize();
    const half = Math.max(c.half, (c.half * c.aspect) / (this.width / this.height));
    this.controls.target.copy(target);
    if (c.ortho) {
      this.setOrthoHeight(half);
      this.ortho.position.copy(target).addScaledVector(dir, Math.max(half * 4, this.extent));
    } else {
      this.persp.position.copy(target).addScaledVector(dir, half / Math.tan((FOV * Math.PI) / 360));
    }
    this.controls.update();
    this.updateDashes();
    this.requestRender();
  }

  // ---- content -----------------------------------------------------------------------------

  /** The type palette: the one table that decides colour, weight and linetype. */
  setPalette(styles: TypeStyle[]) {
    this.palette = new Map(styles.map((s) => [s.key, s]));
    this.rebuild();
  }

  setElevationColors(on: boolean) {
    this.elevationColors = on;
    this.rebuild();
  }

  private readonly scans = new Map<string, { mesh: THREE.Mesh; url: string }>();
  /** The latest request for each scan, so a picture that finishes loading after a newer request is dropped and the newest placement is the one used. */
  private readonly scanWanted = new Map<string, { sig: string; item: Parameters<CaveView['setScans']>[0][number] }>();
  /** `key|sig` of pictures still loading, so a repeat request does not load them twice. */
  private readonly scanLoading = new Set<string>();
  private static readonly SCAN_MAX = 4096;

  /**
   * Draws scans placed under the map. Each is a picture whose pixels are carried to the map by
   * `matrix` (pixel from the top left, y down, to east and north in metres), shown at `opacity` and
   * at height `z`. Drawn before the lines and without depth, so the passage never hides it and the
   * survey is drawn over it. With `stand` (a run's stations) the picture is a Profile's: `matrix` and `warp` carry its pixels to
   * metres along the run and up, and it stands along the run, fading out seen from above as the Profile's lines do.
   */
  setScans(list: { key: string; url: string; matrix: number[]; z: number; opacity: number; trim?: [number, number][] | null; warp?: Warp | null; plane?: [number, number, number] | null; height?: ((x: number, y: number) => number) | null; stand?: RunPoint[]; order?: number; ref?: string; selected?: boolean }[]) {
    const keep = new Set(list.map((l) => l.key));
    for (const [key, s] of this.scans) {
      if (!keep.has(key)) this.removeScan(key, s);
    }
    for (const key of [...this.scanWanted.keys()]) if (!keep.has(key)) this.scanWanted.delete(key);
    for (const request of list) {
      const have = this.scans.get(request.key);
      if (have && this.scanWanted.get(request.key)?.item === request) continue; // the very same one is there already
      const sig = request.url + '|' + (request.trim ? request.trim.join(';') : '');
      this.scanWanted.set(request.key, { sig, item: request });
      if (have && have.url === sig) {
        this.placeScan(have.mesh, request);
        continue;
      }
      if (have) this.removeScan(request.key, have);
      const loading = `${request.key}|${sig}`;
      if (this.scanLoading.has(loading)) continue; // already on its way; it will use the newest placement
      this.scanLoading.add(loading);
      new THREE.TextureLoader().load(request.url, (loaded) => {
        this.scanLoading.delete(loading);
        // A newer request for this scan (another picture, or none) wins over a load that finished late.
        const want = this.scanWanted.get(request.key);
        if (!want || want.sig !== sig || this.scans.has(request.key)) {
          loaded.dispose();
          return;
        }
        const item = want.item;
        const img = loaded.image as CanvasImageSource & { width: number; height: number };
        const full = { x0: 0, y0: 0, w: img.width as number, h: img.height as number };
        let tex: THREE.Texture = loaded;
        let box = full;
        if (item.trim && item.trim.length >= 3) {
          // Keep only the traced outline: its bounding box is drawn with everything outside it clear.
          const xs = item.trim.map((p) => p[0]);
          const ys = item.trim.map((p) => p[1]);
          const x0 = Math.max(0, Math.floor(Math.min(...xs)));
          const y0 = Math.max(0, Math.floor(Math.min(...ys)));
          const w = Math.max(1, Math.min(full.w, Math.ceil(Math.max(...xs))) - x0);
          const h = Math.max(1, Math.min(full.h, Math.ceil(Math.max(...ys))) - y0);
          const k = Math.min(1, CaveView.SCAN_MAX / Math.max(w, h));
          const canvas = document.createElement('canvas');
          canvas.width = Math.max(1, Math.round(w * k));
          canvas.height = Math.max(1, Math.round(h * k));
          const g = canvas.getContext('2d')!;
          g.scale(k, k);
          g.translate(-x0, -y0);
          g.beginPath();
          item.trim.forEach((p, i) => (i ? g.lineTo(p[0], p[1]) : g.moveTo(p[0], p[1])));
          g.closePath();
          g.clip();
          g.drawImage(img, 0, 0);
          loaded.dispose();
          tex = new THREE.CanvasTexture(canvas);
          box = { x0, y0, w, h };
        }
        tex.colorSpace = THREE.SRGBColorSpace;
        tex.anisotropy = 4;
        const { x0, y0, w, h } = box;
        const geo = new THREE.BufferGeometry();
        geo.setAttribute('position', new THREE.BufferAttribute(new Float32Array([x0, y0, 0, x0 + w, y0, 0, x0 + w, y0 + h, 0, x0, y0 + h, 0]), 3));
        geo.setAttribute('uv', new THREE.BufferAttribute(new Float32Array([0, 1, 1, 1, 1, 0, 0, 0]), 2));
        geo.setIndex([0, 1, 2, 0, 2, 3]);
        const mat = new THREE.MeshBasicMaterial({ map: tex, transparent: true, depthTest: false, depthWrite: false, side: THREE.DoubleSide });
        const mesh = new THREE.Mesh(geo, mat);
        mesh.userData.box = box;
        mesh.userData.flat = geo;
        mesh.userData.trim = item.trim && item.trim.length >= 3 ? item.trim : null;
        mesh.matrixAutoUpdate = false;
        mesh.renderOrder = item.order ?? -10; // the surface photo asks to be lower still, under every scan
        mesh.frustumCulled = false;
        this.scans.set(item.key, { mesh, url: sig });
        this.placeScan(mesh, item);
        this.scene.add(mesh);
        this.requestRender();
      }, undefined, () => this.scanLoading.delete(loading));
    }
    this.requestRender();
  }

  private placeScan(mesh: THREE.Mesh, item: { matrix: number[]; z: number; opacity: number; warp?: Warp | null; plane?: [number, number, number] | null; height?: ((x: number, y: number) => number) | null; stand?: RunPoint[]; ref?: string; selected?: boolean }) {
    // which scan it is (for a click to pick it), and a picked one tinted in the accent colour (it follows any warp)
    mesh.userData.ref = item.ref ?? '';
    (mesh.material as THREE.MeshBasicMaterial).color.copy(item.selected ? this.theme.accent : new THREE.Color(0xffffff));
    const m = item.matrix;
    const flat = mesh.userData.flat as THREE.BufferGeometry;
    // The scan lies in the plane z = a + b x + c y through its stations (flat at `z` when it has no plane).
    const [pa, pb, pc] = item.plane ?? [item.z, 0, 0];
    mesh.userData.opacity = item.opacity;
    mesh.userData.stands = !!item.stand;
    if (item.stand) {
      const box = mesh.userData.box as { x0: number; y0: number; w: number; h: number };
      const { pos, px } = standUp(warpGrid(item.warp ?? affineWarp(m), box, item.warp ? undefined : 1), item.stand);
      const g = new THREE.BufferGeometry();
      g.setAttribute('position', new THREE.BufferAttribute(new Float32Array(pos), 3));
      g.setAttribute('uv', new THREE.BufferAttribute(new Float32Array(px.map((v, i) => (i % 2 ? 1 - (v - box.y0) / box.h : (v - box.x0) / box.w))), 2));
      if (mesh.geometry !== flat) mesh.geometry.dispose();
      mesh.geometry = g;
      mesh.matrix.identity();
    } else if (item.warp || item.height) {
      // A rubber sheet, or a scan laid over ground that rises and falls: a grid over the picture, each node where the warp puts it, so the matrix is only the height.
      const box = mesh.userData.box as { x0: number; y0: number; w: number; h: number };
      const grid = item.warp ? warpGrid(item.warp, box) : warpGrid(affineWarp(m), box);
      const pos = new Float32Array(grid.dst.length * 3);
      const uv = new Float32Array(grid.dst.length * 2);
      grid.dst.forEach((d, i) => {
        pos.set([d[0], d[1], item.height ? item.height(d[0], d[1]) : pa + pb * d[0] + pc * d[1]], i * 3);
        uv.set([(grid.src[i][0] - box.x0) / box.w, 1 - (grid.src[i][1] - box.y0) / box.h], i * 2);
      });
      const index: number[] = [];
      for (let j = 0; j < grid.rows; j++) {
        for (let i = 0; i < grid.cols; i++) {
          const a = j * (grid.cols + 1) + i;
          index.push(a, a + 1, a + grid.cols + 1, a + 1, a + grid.cols + 2, a + grid.cols + 1);
        }
      }
      const g = new THREE.BufferGeometry();
      g.setAttribute('position', new THREE.BufferAttribute(pos, 3));
      g.setAttribute('uv', new THREE.BufferAttribute(uv, 2));
      g.setIndex(index);
      if (mesh.geometry !== flat) mesh.geometry.dispose();
      mesh.geometry = g;
      mesh.matrix.identity();
    } else {
      if (mesh.geometry !== flat) {
        mesh.geometry.dispose();
        mesh.geometry = flat;
      }
      mesh.matrix.set(m[0], m[1], 0, m[2], m[3], m[4], 0, m[5], pb * m[0] + pc * m[3], pb * m[1] + pc * m[4], 0, pa + pb * m[2] + pc * m[5], 0, 0, 0, 1);
    }
    mesh.matrixWorldNeedsUpdate = true;
    (mesh.material as THREE.MeshBasicMaterial).opacity = item.opacity;
    this.requestRender();
  }

  /**
   * Contour lines over the surface photo: minor lines thin and pale, majors thicker and darker, each
   * major run labelled at its middle point. Points are cave metres (z in the survey frame, or level at
   * the entrance's height when the ground's datum is unknown). `unit` is the label's unit name.
   */
  setContours(list: { xyz: number[]; major: boolean; closed: boolean; level: number }[], unit: string, visible: boolean) {
    for (const c of [...this.surfaceGroup.children]) {
      if (c.userData.kind !== 'contour') continue;
      this.surfaceGroup.remove(c);
      (c as LineSegments2).geometry.dispose();
    }
    for (const m of this.surfaceMaterials) m.dispose();
    this.surfaceMaterials = [];
    this.contourLabels = [];
    if (!visible) return this.requestRender();
    for (const major of [false, true]) {
      const segs: number[] = [];
      for (const c of list) {
        if (c.major !== major) continue;
        const p = c.xyz;
        const n = Math.floor(p.length / 3);
        const count = c.closed ? n : n - 1;
        for (let i = 0; i < count; i++) {
          const a = i * 3;
          const b = ((i + 1) % n) * 3;
          segs.push(p[a], p[a + 1], p[a + 2], p[b], p[b + 1], p[b + 2]);
        }
      }
      if (!segs.length) continue;
      const geo = new LineSegmentsGeometry();
      geo.setPositions(segs);
      // Opaque and without depth: drawn first (render order), so the survey's lines always draw over them.
      const mat = new LineMaterial({ color: major ? 0x8a5a2b : 0xb89a78, linewidth: major ? 1.6 : 0.8, depthTest: false, depthWrite: false });
      mat.resolution.set(this.width, this.height);
      const mesh = new LineSegments2(geo, mat);
      mesh.userData.kind = 'contour';
      mesh.renderOrder = -1;
      mesh.frustumCulled = false;
      this.surfaceGroup.add(mesh);
      this.surfaceMaterials.push(mat);
    }
    for (const c of list) {
      const n = Math.floor(c.xyz.length / 3);
      if (!c.major || n === 0) continue;
      const m = Math.floor(n / 2) * 3;
      this.contourLabels.push({ at: [c.xyz[m], c.xyz[m + 1], c.xyz[m + 2]], text: `${+c.level.toFixed(3)} ${unit}` });
    }
    this.requestRender();
  }

  /** Switches the entrance pick: a press and drag on the map draws a circle; letting go calls `onCirclePicked`. */
  setCirclePick(on: boolean) {
    this.circlePickOn = on;
    if (!on && this.circlePick) {
      this.circlePick = null;
      this.controls.enabled = true;
    }
    this.canvas.style.cursor = on ? 'crosshair' : '';
    this.requestRender();
  }

  /** The ground as a translucent surface (a w x h grid of cave-metre points, NaN z = hole), or none. */
  setTerrain(t: Terrain | null, visible: boolean) {
    for (const c of [...this.surfaceGroup.children]) {
      if (c.userData.kind !== 'terrain') continue;
      this.surfaceGroup.remove(c);
      const mesh = c as THREE.Mesh;
      mesh.geometry.dispose();
      (mesh.material as THREE.Material).dispose();
    }
    if (!t || !visible) return this.requestRender();
    // A full 512 x 512 grid is a quarter of a million points: every other one draws the same ground.
    const g = t.w * t.h > 200_000 ? thinTerrain(t, 2) : t;
    const ok = (i: number) => Number.isFinite(g.xyz[i * 3 + 2]);
    const idx: number[] = [];
    for (let r = 0; r + 1 < g.h; r++)
      for (let c = 0; c + 1 < g.w; c++) {
        const a = r * g.w + c;
        const b = a + 1;
        const d = a + g.w;
        const e = d + 1;
        if (ok(a) && ok(b) && ok(d) && ok(e)) idx.push(a, d, b, b, d, e);
      }
    const pos = Float32Array.from(g.xyz, (v) => (Number.isFinite(v) ? v : 0));
    const geo = new THREE.BufferGeometry();
    geo.setAttribute('position', new THREE.BufferAttribute(pos, 3));
    geo.setIndex(idx);
    geo.computeVertexNormals();
    const mat = new THREE.MeshLambertMaterial({ color: 0x9c8f73, transparent: true, opacity: 0.35, depthWrite: false, side: THREE.DoubleSide });
    const mesh = new THREE.Mesh(geo, mat);
    mesh.userData.kind = 'terrain';
    mesh.renderOrder = -2;
    this.surfaceGroup.add(mesh);
    this.requestRender();
  }

  private removeScan(key: string, s: { mesh: THREE.Mesh }) {
    this.scene.remove(s.mesh);
    s.mesh.geometry.dispose();
    (s.mesh.userData.flat as THREE.BufferGeometry | undefined)?.dispose();
    const mat = s.mesh.material as THREE.MeshBasicMaterial;
    mat.map?.dispose();
    mat.dispose();
    this.scans.delete(key);
  }

  /** Shows the passage surface (or clears it with `null`). The buffers are flat triangles. */
  /** Shows the passage surface. `footprint` is a light version of it (the measured tube) for the plan overlays; without
   *  one they use the surface itself. */
  setPassage(buffers: PassageBuffers | null, footprint?: PassageBuffers | null) {
    const plan = footprint ?? buffers;
    this.footprint = plan && plan.positions.length > 0 ? new THREE.BufferAttribute(plan.positions, 3) : null;
    if (this.passage) {
      this.scene.remove(this.passage);
      this.passage.geometry.dispose();
      (this.passage.material as THREE.Material).dispose();
      this.passage = null;
    }
    if (buffers && buffers.positions.length > 0) {
      const geo = new THREE.BufferGeometry();
      geo.setAttribute('position', new THREE.BufferAttribute(buffers.positions, 3));
      geo.setAttribute('normal', new THREE.BufferAttribute(buffers.normals, 3));
      geo.setAttribute('color', new THREE.BufferAttribute(buffers.colors, 3));
      // Pushed slightly back so the wall outlines drawn on the same edges stay visible.
      const mat = new THREE.MeshStandardMaterial({ vertexColors: true, side: THREE.DoubleSide, roughness: 0.92, metalness: 0, polygonOffset: true, polygonOffsetFactor: 1, polygonOffsetUnits: 1 });
      this.passage = new THREE.Mesh(geo, mat);
      this.passage.visible = this.showPassage;
      this.scene.add(this.passage);
    }
    this.requestRender();
  }

  private ghost: THREE.LineSegments | null = null;

  /** The survey tube's outline, dashed and faint, where clips cut the passage back (Source colour); null removes it. */
  setGhost(buffers: PassageBuffers | null) {
    if (this.ghost) {
      this.scene.remove(this.ghost);
      this.ghost.geometry.dispose();
      (this.ghost.material as THREE.Material).dispose();
      this.ghost = null;
    }
    if (buffers && buffers.positions.length > 0) {
      const g = new THREE.BufferGeometry();
      g.setAttribute('position', new THREE.BufferAttribute(buffers.positions, 3));
      const edges = new THREE.EdgesGeometry(g, 40);
      g.dispose();
      const line = new THREE.LineSegments(edges, new THREE.LineDashedMaterial({ color: 0xe8955a, dashSize: 0.25, gapSize: 0.18, transparent: true, opacity: 0.55 }));
      line.computeLineDistances();
      this.ghost = line;
      this.scene.add(line);
    }
    this.requestRender();
  }

  // ---- depth points of station clips (lib/clip-clouds.svelte.ts): the LiDAR. Kept out of fit(). ----
  private clipGroup = new THREE.Group();
  private showClipPoints = true;

  // ---- depth points of station clips (screen only, never printed) ----

  /** The resting clouds: one THREE.Points each, coloured by distance from the camera, faint when compass-placed. */
  setClipClouds(list: { id: string; at: [number, number, number]; points: Float32Array; colours: Float32Array; faint: boolean }[]) {
    for (const c of [...this.clipGroup.children]) {
      if (c.name.startsWith('rest:')) {
        this.clipGroup.remove(c);
        (c as THREE.Points).geometry.dispose();
        ((c as THREE.Points).material as THREE.Material).dispose();
      }
    }
    for (const r of list) this.clipGroup.add(this.cloudObject(`rest:${r.id}`, r.at, r.points, r.colours, cloudOpacity(0.85, r.faint)));
    this.clipGroup.visible = this.showClipPoints;
    this.requestRender();
  }

  private cloudObject(name: string, at: [number, number, number], xyzd: Float32Array, colours: Float32Array, opacity: number): THREE.Points {
    const n = Math.floor(xyzd.length / 4);
    const pos = new Float32Array(n * 3);
    for (let i = 0; i < n; i++) pos.set([xyzd[i * 4], xyzd[i * 4 + 1], xyzd[i * 4 + 2]], i * 3);
    const g = new THREE.BufferGeometry();
    g.setAttribute('position', new THREE.BufferAttribute(pos, 3));
    g.setAttribute('color', new THREE.BufferAttribute(colours, 3));
    g.computeBoundingSphere();
    const p = new THREE.Points(g, new THREE.PointsMaterial({ size: 2.5, sizeAttenuation: false, vertexColors: true, transparent: opacity < 1, opacity, depthWrite: opacity >= 0.8 }));
    p.name = name;
    p.position.set(at[0], at[1], at[2]);
    return p;
  }

  /** The selected clip's whole phone path at rest (grey line, start dot), relative to `at`; null clears it. Only the
   *  selected clip shows one (spec Part G, Views); a playing clip draws its own. */
  setSelectedClipPath(p: null | { at: [number, number, number]; path: Float32Array }) {
    for (const c of [...this.clipGroup.children]) {
      if (!c.name.startsWith('sel:')) continue;
      this.clipGroup.remove(c);
      c.traverse((o) => {
        const m = o as THREE.Mesh;
        m.geometry?.dispose();
        (m.material as THREE.Material | undefined)?.dispose();
      });
    }
    if (p && p.path.length >= 3) {
      const holder = new THREE.Group();
      holder.name = 'sel:path';
      holder.position.set(p.at[0], p.at[1], p.at[2]);
      holder.add(new THREE.Line(new THREE.BufferGeometry().setAttribute('position', new THREE.BufferAttribute(p.path, 3)), new THREE.LineBasicMaterial({ color: 0x8a8f98 })));
      const dot = new THREE.Mesh(new THREE.SphereGeometry(0.06, 10, 8), new THREE.MeshBasicMaterial({ color: 0x8a8f98 }));
      dot.position.set(p.path[0], p.path[1], p.path[2]);
      holder.add(dot);
      this.clipGroup.add(holder);
    }
    this.requestRender();
  }

  /** The playing clip: its points so far, its path (grey, a start dot), the camera as a short wire pyramid and a long faint
   *  cone along its true heading and tilt (half-widths in degrees), and the snap (0 compass … 1 cards). Null clears it. */
  setClipPlayback(p: null | { id: string; at: [number, number, number]; points: Float32Array; colours: Float32Array; faint: boolean; path: Float32Array; heading: number | null; tilt: number | null; half: [number, number]; snap: { yaw: number; shift: [number, number, number] } | null; k: number }) {
    for (const c of [...this.clipGroup.children]) {
      if (!c.name.startsWith('play:')) continue;
      this.clipGroup.remove(c);
      c.traverse((o) => {
        const m = o as THREE.Mesh;
        m.geometry?.dispose();
        (m.material as THREE.Material | undefined)?.dispose();
      });
    }
    if (p) {
      const holder = new THREE.Group();
      holder.name = 'play:holder';
      holder.position.set(p.at[0], p.at[1], p.at[2]);
      // before the first card: shown where the compass put it; eased onto the cards' place (k: 0 → 1)
      if (p.snap) {
        const u = 1 - p.k;
        holder.rotation.z = -p.snap.yaw * u;
        holder.position.add(new THREE.Vector3(-p.snap.shift[0] * u, -p.snap.shift[1] * u, -p.snap.shift[2] * u));
      }
      holder.add(this.cloudObject('play:points', [0, 0, 0], p.points, p.colours, cloudOpacity(0.95, p.faint || p.k < 1)));
      const n = Math.floor(p.path.length / 3);
      if (n >= 1) {
        const line = new THREE.Line(new THREE.BufferGeometry().setAttribute('position', new THREE.BufferAttribute(p.path, 3)), new THREE.LineBasicMaterial({ color: 0x8a8f98 }));
        holder.add(line);
        const dot = new THREE.Mesh(new THREE.SphereGeometry(0.06, 10, 8), new THREE.MeshBasicMaterial({ color: 0x8a8f98 }));
        dot.position.set(p.path[0], p.path[1], p.path[2]);
        holder.add(dot);
        if (p.heading !== null || p.tilt !== null) {
          const cam = new THREE.Vector3(p.path[(n - 1) * 3], p.path[(n - 1) * 3 + 1], p.path[(n - 1) * 3 + 2]);
          holder.add(this.cameraMarks(cam, cameraAim(p.heading, p.tilt), p.half));
        }
      }
      this.clipGroup.add(holder);
    }
    this.requestRender();
  }

  /** A short wire pyramid (0.5 m) and a long faint cone (6 m) from `at`, looking along true `aim`. With no aim (the
   *  heading is unknown, as at a pitch) only a small wire diamond at `at`: no direction is invented. */
  private cameraMarks(at: THREE.Vector3, aim: { heading: number; tilt: number } | null, half: [number, number]): THREE.Group {
    const g = new THREE.Group();
    g.name = 'play:camera';
    if (!aim) {
      const d = 0.15;
      const ends = [[d, 0, 0], [-d, 0, 0], [0, d, 0], [0, -d, 0], [0, 0, d], [0, 0, -d]].map(([x, y, z]) => [at.x + x, at.y + y, at.z + z]);
      const wire: number[] = [];
      for (const [a, b] of [[0, 2], [2, 1], [1, 3], [3, 0], [0, 4], [1, 4], [2, 4], [3, 4], [0, 5], [1, 5], [2, 5], [3, 5]]) wire.push(...ends[a], ...ends[b]);
      g.add(new THREE.LineSegments(new THREE.BufferGeometry().setAttribute('position', new THREE.Float32BufferAttribute(wire, 3)), new THREE.LineBasicMaterial({ color: 0xe8590c })));
      return g;
    }
    const { heading, tilt } = aim;
    const r = Math.PI / 180;
    const dir = (h: number, t: number) => new THREE.Vector3(Math.sin(h * r) * Math.cos(t * r), Math.cos(h * r) * Math.cos(t * r), Math.sin(t * r));
    const corners = [[-1, -1], [1, -1], [1, 1], [-1, 1]].map(([a, b]) => dir(heading + a * half[0], tilt + b * half[1]));
    const wire: number[] = [];
    const tip = (d: THREE.Vector3, len: number) => at.clone().addScaledVector(d, len);
    for (let i = 0; i < 4; i++) {
      const a = tip(corners[i], 0.5);
      const b = tip(corners[(i + 1) % 4], 0.5);
      wire.push(at.x, at.y, at.z, a.x, a.y, a.z, a.x, a.y, a.z, b.x, b.y, b.z);
    }
    g.add(new THREE.LineSegments(new THREE.BufferGeometry().setAttribute('position', new THREE.Float32BufferAttribute(wire, 3)), new THREE.LineBasicMaterial({ color: 0xe8590c })));
    const cone: number[] = [];
    for (let i = 0; i < 4; i++) {
      const a = tip(corners[i], 6);
      const b = tip(corners[(i + 1) % 4], 6);
      cone.push(at.x, at.y, at.z, a.x, a.y, a.z, b.x, b.y, b.z);
    }
    g.add(new THREE.Mesh(new THREE.BufferGeometry().setAttribute('position', new THREE.Float32BufferAttribute(cone, 3)), new THREE.MeshBasicMaterial({ color: 0xe8590c, transparent: true, opacity: 0.1, side: THREE.DoubleSide, depthWrite: false })));
    return g;
  }

  /** Wall guides from clips (lib/clip-walls.svelte.ts): dashed, in the guide colour, drawn over everything. */
  private guideGroup = new THREE.Group();
  /** The guides as object snap sees them while their tab says to snap to them; empty otherwise. */
  private guideSnap: SnapThing[] = [];

  /**
   * Shows the wall guides from clips: for each station, plan polylines (`[east, north]`, as the view draws the survey) at
   * height `z`. With `snap`, every pick in this view can land on them (nearest, end, middle, ...). Derived: never stored.
   */
  setClipGuides(sets: { lines: { points: [number, number][]; closed: boolean }[]; z: number; snap: boolean }[]) {
    for (const c of [...this.guideGroup.children]) {
      this.guideGroup.remove(c);
      (c as LineSegments2).geometry.dispose();
      ((c as LineSegments2).material as LineMaterial).dispose();
    }
    this.guideSnap = [];
    const segs: number[] = [];
    sets.forEach((g, k) => {
      for (const l of g.lines) {
        const pts = l.closed ? [...l.points, l.points[0]] : l.points;
        for (let i = 1; i < pts.length; i++) segs.push(pts[i - 1][0], pts[i - 1][1], g.z, pts[i][0], pts[i][1], g.z);
      }
      if (g.snap) this.guideSnap.push(...guideThings(g.lines, planFrame(g.z), `guide${k}`));
    });
    if (segs.length) {
      const geo = new LineSegmentsGeometry();
      geo.setPositions(segs);
      const mat = new LineMaterial({ color: GUIDE_COLOUR, linewidth: 2, dashed: true, dashSize: 0.3, gapSize: 0.18, depthTest: false, depthWrite: false, transparent: true, opacity: 0.95 });
      mat.resolution.set(this.width, this.height);
      const line = new LineSegments2(geo, mat);
      line.computeLineDistances();
      line.name = 'guides';
      line.renderOrder = 6;
      line.frustumCulled = false;
      this.guideGroup.add(line);
    }
    this.requestRender();
  }

  /** The resting clip whose depth points are under the pointer (within a few pixels), or ''. */
  private clipAt(x: number, y: number): string {
    if (!this.showClipPoints) return '';
    const v = new THREE.Vector3();
    let best = '';
    let bestD = 6;
    for (const c of this.clipGroup.children) {
      if (!c.name.startsWith('rest:')) continue;
      const pos = (c as THREE.Points).geometry.getAttribute('position');
      const step = Math.max(1, Math.floor(pos.count / 4000)); // a quick look: a cloud is thousands of points
      for (let i = 0; i < pos.count; i += step) {
        v.set(pos.getX(i) + c.position.x, pos.getY(i) + c.position.y, pos.getZ(i) + c.position.z);
        const p = this.project([v.x, v.y, v.z]);
        if (!p) continue;
        const d = Math.hypot(p[0] - x, p[1] - y);
        if (d < bestD) {
          bestD = d;
          best = c.name.slice(5);
        }
      }
    }
    return best;
  }

  /** Map menu > Survey > Clip depth points. */
  setShowClipPoints(on: boolean) {
    this.showClipPoints = on;
    this.clipGroup.visible = on;
    this.requestRender();
  }


  setShowPassage(on: boolean) {
    this.showPassage = on;
    if (this.passage) this.passage.visible = on;
    this.requestRender();
  }

  /** Depth shading is on: the passage floor is washed darker the deeper it lies. */
  private depthShade = false;
  setDepthShade(on: boolean) {
    this.depthShade = on;
    this.requestRender();
  }

  /** The Layer looks switch: the survey's 3D lines take their layers' looks (colour 7 for the theme) instead of the
   *  theme's look per kind. */
  private layerLooks = false;
  setLayerLooks(on: boolean) {
    if (on === this.layerLooks) return;
    this.layerLooks = on;
    this.rebuild();
  }

  /** Ink style is on: the survey's walls leave the 3D lines and are drawn by hand in the overlay. */
  private inkWalls = false;
  setHandInk(on: boolean) {
    if (on === this.inkWalls) return this.requestRender();
    this.inkWalls = on;
    this.rebuild();
  }

  /** How far the breakdown brush reaches from the pointer, in metres. */
  setBrushRadius(m: number) {
    this.brushRadius = m > 0 ? m : 1.5;
    this.requestRender();
  }

  /** Every wall in plan (metres): the survey's passage walls and the walls drawn on the map, as polylines. The brush stops at these. */
  planWalls(): [number, number][][] {
    const out: [number, number][][] = [];
    for (const w of this.data?.walls ?? []) out.push(w.map((p) => [p[0], p[1]] as [number, number]));
    for (const k of this.displayMapLines()) {
      if (k.kind !== 'wall' || k.points.length < 2) continue;
      const pts = smooth(k.points.map((p) => [p[0], p[1]] as [number, number]), null, 8, k.closed, k.straight).pts as [number, number][];
      out.push(k.closed ? [...pts, pts[0]] : pts);
    }
    return out;
  }

  /** The drawing tool picked on the Draw tab (a palette type), or empty for none. */
  setDrawTool(key: string) {
    this.eraserArmed = isEraseTool(key);
    this.trimArmed = key === 'trim';
    this.drawTool = this.eraserArmed ? '' : key;
    if (!this.eraserArmed && !this.eraser.active) this.eraserAt = null;
    this.canvas.style.cursor = key && this.canDrawHere ? 'crosshair' : '';
    this.requestRender();
  }

  /** True when the camera looks straight down or up, so a stroke on screen is a stroke in plan. */
  get canDrawHere(): boolean {
    return Math.abs(this.cameraOffset.clone().normalize().z) > 0.985;
  }

  /** True while the map is waiting for a point: a drawing tool, Copy or Paste, a leader tip, or a fit point being dragged. */
  wantsPoint(): boolean {
    return this.canDrawHere && (!!this.drawTool || this.copyOn || this.pasteOn || !!this.lineEdit || !!this.arrowOp().op);
  }

  /** What object snap can snap to in this view, as the engine is told it: the drawn lines, stamps and stations. */
  private snapScene(exclude: string): SnapScene {
    const m = new THREE.Matrix4().multiplyMatrices(this.camera.projectionMatrix, this.camera.matrixWorldInverse);
    const lines = this.displayMapLines().filter((k) => k.id !== exclude && k.kind !== 'name'); // a passage name's curve is words, not a line to snap to
    return {
      camera: cameraOf(m.elements, this.width, this.height),
      things: [...sceneThings(lines, this.data?.stations ?? [], { stamp: isStampKind }), ...this.guideSnap],
      plane: this.canDrawHere ? planFrame(this.controls.target.z) : null,
    };
  }

  /**
   * The point a pick at the pointer lands on: the snap in reach (when a point is wanted and snapping is on), else the plan
   * point under it. Remembers the snap for the overlay, and arms the hover that acquires an end to extend from.
   */
  private pickPoint(e: { clientX: number; clientY: number }, exclude = ''): { p: [number, number]; z: number | null; snapped: boolean } | null {
    const raw = this.planPoint(e.clientX, e.clientY);
    const rect = this.canvas.getBoundingClientRect();
    const x = e.clientX - rect.left;
    const y = e.clientY - rect.top;
    this.cursorPx = [x, y];
    let out: { p: [number, number]; z: number | null; snapped: boolean } | null = raw ? { p: raw, z: null, snapped: false } : null;
    if (this.wantsPoint() && snapping()) {
      query(this.snapScene(exclude), x, y);
      const c = chosen();
      if (c) out = { p: [c.world[0], c.world[1]], z: c.world[2], snapped: true };
      clearTimeout(this.hoverTimer);
      this.hoverTimer = setTimeout(() => {
        acquireHover();
        if (this.cursorPx) query(this.snapScene(exclude), this.cursorPx[0], this.cursorPx[1]);
        this.requestRender();
      }, 300);
    } else if (snap.result) {
      snap.result = null;
    }
    this.lastPick = out;
    return out;
  }

  /** A pick landed: the session takes it. Answers the world point the tool should use, or null when the pick only set something up (a track point, a base point). */
  private land(pick: { p: [number, number]; z: number | null }): [number, number, number] | null {
    return commit([pick.p[0], pick.p[1], pick.z ?? this.controls.target.z]);
  }

  /**
   * The scans under a screen point (their `ref`s as given to `setScans`), for a click to pick one. A trimmed scan
   * counts only inside its outline.
   */
  scansAt(clientX: number, clientY: number): string[] {
    const rect = this.canvas.getBoundingClientRect();
    const ndc = new THREE.Vector2(((clientX - rect.left) / rect.width) * 2 - 1, -((clientY - rect.top) / rect.height) * 2 + 1);
    const ray = new THREE.Raycaster();
    ray.setFromCamera(ndc, this.camera);
    const out: string[] = [];
    for (const { mesh } of this.scans.values()) {
      const ref = mesh.userData.ref as string;
      if (!ref || !mesh.visible || out.includes(ref)) continue;
      for (const hit of ray.intersectObject(mesh, false)) {
        const trim = mesh.userData.trim as [number, number][] | null;
        if (!trim) { out.push(ref); break; }
        const box = mesh.userData.box as { x0: number; y0: number; w: number; h: number };
        if (!hit.uv) continue;
        const px = box.x0 + hit.uv.x * box.w;
        const py = box.y0 + (1 - hit.uv.y) * box.h;
        if (insideOutline(trim, px, py)) { out.push(ref); break; }
      }
    }
    return out;
  }

  /** The plan position (east, north) under a screen point, on the level of what the camera looks at. */
  planPoint(clientX: number, clientY: number): [number, number] | null {
    const rect = this.canvas.getBoundingClientRect();
    const ndc = new THREE.Vector2(((clientX - rect.left) / rect.width) * 2 - 1, -((clientY - rect.top) / rect.height) * 2 + 1);
    const ray = new THREE.Raycaster();
    ray.setFromCamera(ndc, this.camera);
    const hit = ray.ray.intersectPlane(new THREE.Plane(new THREE.Vector3(0, 0, 1), -this.controls.target.z), new THREE.Vector3());
    return hit ? [hit.x, hit.y] : null;
  }

  /** The open map line of the running tool's kind with an end near screen (`x`, `y`): which, which end, where. */
  private openEndNear(x: number, y: number): { line: ProfileSketch3d; atStart: boolean; at: [number, number] } | null {
    let best: { line: ProfileSketch3d; atStart: boolean; at: [number, number] } | null = null;
    let bestD = PICKUP_REACH;
    for (const k of this.mapLines) {
      if (k.closed || k.kind !== this.drawTool || k.points.length < 2 || isStampKind(k.kind) || k.kind === 'name') continue; // a passage name never carries on another
      for (const atStart of [false, true]) {
        const at = this.project(atStart ? k.points[0] : k.points[k.points.length - 1]);
        if (!at) continue;
        const d = Math.hypot(at[0] - x, at[1] - y);
        if (d <= bestD) {
          bestD = d;
          best = { line: k, atStart, at };
        }
      }
    }
    return best;
  }

  /** The line selected for editing (empty for none), from the shared selection. */
  setSelectedLine(id: string) {
    this.selectedLine = id;
    this.requestRender();
  }

  /** The lines drawn on the map itself (not profile sketches shown on it), as copies of what the view holds. */
  ownedMapLines(): ProfileSketch3d[] {
    return this.mapLines.filter((k) => this.hasMapLine(k.id));
  }

  /** Opens the in-place box on a stamp's words. */
  /** A right click at the pointer: it ends a running command (or opens the snap menu); otherwise it opens the menu for what is under it. */
  private rightClick(e: MouseEvent) {
    // Shift or Ctrl right click while a point is wanted: the one-pick snap menu, not the end of the command.
    if ((e.shiftKey || e.ctrlKey) && this.wantsPoint()) {
      this.onSnapMenu(e.clientX, e.clientY);
      return;
    }
    if (this.pasteOn) {
      this.onEndPaste();
      return;
    }
    if (this.copyOn) {
      this.onEndCopy();
      return;
    }
    if (this.drawTool || this.eraserArmed) {
      this.onEndCommand();
      return;
    }
    const rect = this.canvas.getBoundingClientRect();
    const k = this.lineAt(e.clientX - rect.left, e.clientY - rect.top);
    if (k) {
      const similar = this.mapLines.filter((m) => m.kind === k.kind && !m.locked).map((m) => m.id);
      this.onLineMenu(e.clientX, e.clientY, k.id, similar, isStampKind(k.kind) || k.kind === 'name' ? () => this.editWordsOf(k) : null);
      return;
    }
    const st = this.pickStation(e.clientX, e.clientY);
    const clip = st ? '' : this.clipAt(e.clientX - rect.left, e.clientY - rect.top);
    if (st) this.onStationMenu(e.clientX, e.clientY, st.id, st.label);
    else if (clip) this.onClipMenu(e.clientX, e.clientY, clip);
    else this.onViewMenu(e.clientX, e.clientY);
  }

  private editWordsOf(k: ProfileSketch3d) {
    const pts = this.screenPoints(k).filter((p): p is [number, number] => !!p);
    const paperPx = ((this.pixelsPerMetreAt(k.points[0]) ?? 0) * drawing.scale) / 1000;
    const spot = k.kind === 'name' ? nameEditSpot(pts, 3 * paperPx * leaderLook(k.style).size) : stampEditSpot(k.kind, pts, leaderLook(k.style, paperPx));
    if (!spot) return;
    const r = this.canvas.getBoundingClientRect();
    this.onEditText(k.id, k.text ?? '', k.kind, r.left + spot.x, r.top + spot.y, spot.size, spot.angle);
  }

  /** Where a stamp's words start on the page (and how tall they are) for a stamp at these plan points, before the view has read it back. */
  wordsSpotAtPlan(kind: string, plan: [number, number][]): { x: number; y: number; size: number; angle: number } | null {
    const z = this.controls.target.z;
    const pts = plan.map((p) => this.project([p[0], p[1], z])).filter((p): p is [number, number] => !!p);
    const paperPx = ((this.pixelsPerMetreAt([plan[0][0], plan[0][1], z]) ?? 0) * drawing.scale) / 1000;
    const spot = kind === 'name' ? nameEditSpot(pts, 3 * paperPx) : stampEditSpot(kind, pts, leaderLook('', paperPx));
    if (!spot) return null;
    const r = this.canvas.getBoundingClientRect();
    return { x: r.left + spot.x, y: r.top + spot.y, size: spot.size, angle: spot.angle };
  }

  /** Opens the in-place box for a stamp just placed at these plan points. */
  editWordsAtPlan(id: string, kind: string, text: string, plan: [number, number][]) {
    const spot = this.wordsSpotAtPlan(kind, plan);
    if (spot) this.onEditText(id, text, kind, spot.x, spot.y, spot.size, spot.angle);
  }

  /** Where the pointer last was on the plan, or null. */
  lastPlanPoint(): [number, number] | null {
    return this.lastPlan;
  }

  /** The plan point at the middle of what the map is looking at. */
  centreXY(): [number, number] {
    return [this.controls.target.x, this.controls.target.y];
  }

  /** Runs or stops the Copy command here (`base` is its base point once picked). */
  setCopy(on: boolean, base: [number, number] | null) {
    this.copyOn = on;
    this.copyBase = base;
    this.requestRender();
  }

  /** Starts or ends a paste waiting for a press. */
  setPaste(on: boolean) {
    this.pasteOn = on;
    this.requestRender();
  }

  /** Every selected line, for the halos. */
  setSelectedLines(ids: string[]) {
    this.selectedSet = new Set(ids);
    this.requestRender();
  }

  /** The ids of every map line that may be picked (what Select All picks): never a locked layer's or trip's. */
  mapLineIds(): string[] {
    return this.mapLines.filter((k) => k.id && !k.locked).map((k) => k.id as string); // a locked layer's lines are never picked
  }

  /** True when `id` is a line drawn on the map (the only kind edited here). */
  hasMapLine(id: string): boolean {
    return this.mapLines.some((k) => k.id === id);
  }

  /** A map line's grips on screen (lib/grips.ts), or null while some of its points are out of the picture. */
  private gripsOfLine(k: ProfileSketch3d): Grip[] | null {
    const pts = this.screenPoints(k);
    if (pts.some((p) => !p)) return null;
    return gripsOf(pts as [number, number][], !!k.closed, isStampKind(k.kind), k.straight);
  }

  /** The pointer moved over the map with nothing pressed: tells the grip menu which grip of the selected line it is on. */
  private hoverGrips(e: PointerEvent): void {
    const sel = this.selectedLine && this.canDrawHere && !this.drawTool && !this.eraserArmed && !this.copyOn && !this.pasteOn && e.pointerType !== 'touch' && !e.buttons && this.selectedSet.size <= 1 ? this.displayMapLines().find((k) => k.id === this.selectedLine) : undefined;
    const grips = sel && !isStampKind(sel.kind) ? this.gripsOfLine(sel) : null;
    const r = this.canvas.getBoundingClientRect();
    const grip = grips ? gripAt(grips, e.clientX - r.left, e.clientY - r.top, 10) : null;
    if (!sameGrip(grip, this.hotGrip) && (grip || this.hotGrip)) {
      this.hotGrip = grip;
      this.requestRender();
    }
    if (!grip || !sel) return hoverGrip('');
    const at: [number, number] = [r.left + grip.at[0], r.top + grip.at[1]];
    hoverGrip(`map:${sel.id}:${grip.kind}:${grip.index}`, at[0], at[1], gripItems(grip, sel.points.length, !!sel.closed), (action) => this.gripAct(action, grip, at));
  }

  /**
   * Does what a grip's menu item says to the selected map line. Remove is saved at once; the others leave a point
   * following the pointer until the next press puts it down (`cancelPlacing` drops it). `at` is the grip in window pixels.
   */
  private gripAct(action: string, grip: Grip, at: [number, number]): void {
    const sel = this.mapLines.find((k) => k.id === this.selectedLine);
    if (!sel || isStampKind(sel.kind)) return;
    const plan = this.planPoint(at[0], at[1]);
    const z = sel.points[0][2];
    const start: [number, number, number] = plan ? [plan[0], plan[1], z] : [...sel.points[Math.min(grip.index, sel.points.length - 1)]];
    const r = startAction(action, grip, { points: sel.points.map((p) => [...p] as [number, number, number]), widths: sel.widths, straight: sel.straight }, !!sel.closed, start);
    this.hotGrip = null;
    const straight = r.fit.straight ?? '';
    if (r.follow < 0) {
      // done at once: only the flags changed (Make straight, Make curved), or a vertex went (Remove)
      if (r.fit.points.length === sel.points.length) this.onLineStraight(sel.id, straight);
      else this.onLineEdited(sel.id, r.fit.points.map((p) => [p[0], p[1]] as [number, number]), r.fit.widths, straight);
    } else {
      this.lineEdit = { id: sel.id, index: r.follow, pts: r.fit.points, stamp: false, leader: false, widths: r.fit.widths, placing: true, straight };
      setPlacement(() => this.cancelPlacing()); // Escape drops it from anywhere (lib/placing.ts)
    }
    this.requestRender();
  }

  /** Drops a point that is being placed from a grip's menu (Escape). Returns true if there was one. */
  cancelPlacing(): boolean {
    if (!this.lineEdit?.placing) return false;
    setPlacement(null);
    this.lineEdit = null;
    this.requestRender();
    return true;
  }

  /** The map lines to draw: the one being edited shows its live points. */
  private displayMapLines(): ProfileSketch3d[] {
    const e = this.lineEdit;
    return resolveLeaders(this.mapLines.map((k) => (e && k.id === e.id ? { ...k, points: e.pts, widths: e.widths !== undefined ? e.widths : k.widths, straight: e.straight !== undefined ? e.straight : k.straight } : k)));
  }

  /**
   * The map line at a screen point: an edge or symbol within reach first (topmost wins), then an area the point is inside, so the
   * hatch of a fill can be clicked as well as its outline while a wall or symbol over a fill still gets the click. Null if none.
   */
  private lineAt(x: number, y: number): ProfileSketch3d | null {
    return this.linesAt(x, y, true)[0] ?? null;
  }

  /**
   * Every map line at a screen point, in the order `lineAt` ranks them (its first is `lineAt`'s answer): edges and symbols
   * within reach topmost first, then shaped lines by their marks, then areas the point is inside. What selection cycling lists.
   */
  private linesAt(x: number, y: number, firstOnly = false): ProfileSketch3d[] {
    const out: ProfileSketch3d[] = [];
    const lines = [...resolveLeaders(this.mapLines)].reverse().filter((k) => !k.locked); // a locked layer is never picked
    const pts = (k: ProfileSketch3d) => this.screenPoints(k).filter((p): p is [number, number] => !!p);
    for (const k of lines) {
      const p = pts(k);
      if (p.length === k.points.length && (isStampKind(k.kind) ? hitsStamp(k.kind, k.text, p[0], p[1], x, y, 4, leaderLook(k.style, ((this.pixelsPerMetreAt(k.points[0]) ?? 0) * drawing.scale) / 1000), p.slice(2) as [number, number][]) : distanceToCurve(p, x, y, k.closed) <= 7)) {
        out.push(k);
        if (firstOnly) return out;
      }
    }
    // a shaped line (ledge ticks, pit hachures, flowstone, slope, ...) is also picked by any part of its marks
    const stationsXY = (this.data?.stations ?? []).map((s) => [s.at[0], s.at[1]] as [number, number]);
    for (const k of lines) {
      if (out.includes(k) || isStampKind(k.kind) || isFillKind(k.kind) || k.points.length < 2) continue;
      const plan = smooth(k.points.map((q) => [q[0], q[1]] as [number, number]), null, 10, k.closed, k.straight).pts;
      const z = k.points[0][2];
      for (const line of ornamentFor(k.kind, k.id, plan, k.closed, stationsXY, k.style).lines) {
        const screen = line.map((q) => this.project([q[0], q[1], z])).filter((q): q is [number, number] => !!q);
        if (screen.length === line.length && distanceToPolyline(screen, x, y) <= 7) {
          out.push(k);
          if (firstOnly) return out;
          break;
        }
      }
    }
    for (const k of lines) {
      if (out.includes(k)) continue;
      const p = pts(k);
      if (isFillKind(k.kind) && p.length === k.points.length && insideCurve(p, x, y)) {
        out.push(k);
        if (firstOnly) return out;
      }
    }
    return out;
  }

  /** The map lines under the last plain press that selected one, topmost first (what selection cycling offers); reading empties it. */
  takePressStack(): ProfileSketch3d[] {
    const out = this.pressStack;
    this.pressStack = [];
    return out;
  }

  /** The eraser touches down at a pointer (Top or Bottom view): its drag starts, and nothing else gets the press. False when the pointer is off the plan. */
  private startErase(e: PointerEvent): boolean {
    const p = this.planPoint(e.clientX, e.clientY);
    if (!p) return false;
    e.stopImmediatePropagation();
    e.stopPropagation();
    this.controls.enabled = false;
    this.canvas.setPointerCapture(e.pointerId);
    const rect = this.canvas.getBoundingClientRect();
    this.eraserAt = [e.clientX - rect.left, e.clientY - rect.top];
    this.eraser.start(p, this.trimArmed && !isEraser(e)); // a pen's eraser end always erases
    this.requestRender();
    return true;
  }

  /** The map lines an eraser drag sees, in plan metres (east, north): a locked layer's or trip's keeps `locked`, so it is
   *  never cut but still bounds a Trim. */
  private erasableLines(): EraseLine[] {
    return resolveLeaders(this.mapLines).map((k) => ({ id: k.id, kind: k.kind, points: k.points.map((q) => [q[0], q[1]] as [number, number]), widths: k.widths, closed: k.closed, locked: !!k.locked }));
  }

  /** A press in the Top or Bottom view with no tool: pick up a fit point of the selected map line, or select the line there. */
  private pressLine(e: PointerEvent) {
    if (this.lineEdit?.placing && e.button === 0) {
      // the click that puts down a point placed from a grip's menu: it is saved when the button lifts
      e.stopImmediatePropagation();
      e.stopPropagation();
      this.controls.enabled = false;
      this.canvas.setPointerCapture(e.pointerId);
      this.lineEdit.placing = false;
      setPlacement(null);
      return;
    }
    this.pressStack = [];
    this.tapPending = null;
    // Selecting a line works from any angle (its settings are edited in the ribbon); only moving its fit points needs the top view.
    if (this.drawTool || e.button !== 0 || this.fingers.size > 1) return;
    const rect = this.canvas.getBoundingClientRect();
    const x = e.clientX - rect.left;
    const y = e.clientY - rect.top;
    if (this.pasteOn) {
      // a paste waits: the press says where it goes
      const pick = this.canDrawHere ? this.pickPoint(e) : null;
      e.stopImmediatePropagation();
      e.stopPropagation();
      const used = pick ? this.land(pick) : null;
      if (used) this.onPastePress([used[0], used[1]]);
      else this.requestRender();
      return;
    }
    if (this.copyOn) {
      // the Copy command: the first press is the base point (snapping to a point of what is being copied), each after drops a copy
      const pick = this.canDrawHere ? this.pickPoint(e) : null;
      e.stopImmediatePropagation();
      e.stopPropagation();
      if (!pick) return;
      const used = this.land(pick);
      if (!used) {
        this.requestRender();
        return;
      }
      const at: [number, number] = [used[0], used[1]];
      this.onCopyPress(at);
      return;
    }
    const additive = e.shiftKey || e.metaKey || e.ctrlKey; // adds to the selection or takes out of it
    // with several lines selected a tap on one of them takes it out (it does not pick up its handles)
    const sel = additive || (this.appendSelect && this.selectedSet.size > 1) ? undefined : this.displayMapLines().find((k) => k.id === this.selectedLine);
    const pending = this.arrowOp();
    if (sel && sel.kind === 'callout' && pending.id === sel.id && pending.op && this.canDrawHere) {
      const pick = this.pickPoint(e, sel.id);
      const z = sel.points[0][2];
      const used = pick ? this.land(pick) : null;
      const spot: [number, number, number] | null = used ? [used[0], used[1], pick?.snapped ? used[2] : z] : null;
      const next = pending.op === 'add' ? (spot ? withArrow(sel.points, spot) : null) : withoutArrow(sel.points, arrowAt(this.screenPoints(sel).map((p) => p ?? [-1e9, -1e9]) as [number, number][], x, y, 16));
      if (next) this.onLeaderEdited(sel.id, next.map((p) => [p[0], p[1]] as [number, number]), withAttach(sel.style, attachOf(next, this.displayMapLines(), sel.id)));
      this.onArrowDone();
      e.stopImmediatePropagation();
      e.stopPropagation();
      return;
    }
    if (sel && this.canDrawHere) {
      const i = nearestPoint(this.screenPoints(sel).map((p) => p ?? [-1e9, -1e9]), x, y, 10);
      if (i >= 0) {
        e.stopImmediatePropagation();
        e.stopPropagation();
        this.controls.enabled = false;
        this.canvas.setPointerCapture(e.pointerId);
        this.lineEdit = { id: sel.id, index: i, pts: sel.points.map((p) => [...p] as [number, number, number]), stamp: isStampKind(sel.kind), leader: sel.kind === 'callout' };
        this.lineEditFrom = { x: e.clientX, y: e.clientY };
        return;
      }
      // a press on a midpoint bar puts a new vertex there and picks it up
      // (not on a touch screen, where a tap on a selected line takes it out of the selection: Add vertex is in the grip's menu)
      const grips = isStampKind(sel.kind) || this.appendSelect || e.pointerType === 'touch' ? null : this.gripsOfLine(sel);
      const bar = grips ? gripAt(grips, x, y, 10) : null;
      const plan = bar?.kind === 'mid' ? this.planPoint(e.clientX, e.clientY) : null;
      if (bar && plan) {
        const r = startAction('add', bar, { points: sel.points.map((p) => [...p] as [number, number, number]), widths: sel.widths, straight: sel.straight }, !!sel.closed, [plan[0], plan[1], sel.points[0][2]] as [number, number, number]);
        if (r.follow >= 0) {
          e.stopImmediatePropagation();
          e.stopPropagation();
          this.controls.enabled = false;
          this.canvas.setPointerCapture(e.pointerId);
          this.hotGrip = null;
          this.lineEdit = { id: sel.id, index: r.follow, pts: r.fit.points, stamp: false, leader: false, widths: r.fit.widths, straight: r.fit.straight ?? '', bar: { x: e.clientX, y: e.clientY } };
          return;
        }
      }
    }
    if (this.canDrawHere && !additive) {
      // a symbol's label note is picked up where it sits, selected or not
      for (const k of [...resolveLeaders(this.mapLines)].reverse()) {
        if (!k.text || k.points.length < 3) continue;
        const p = this.screenPoints(k);
        if (p.length < 3 || !p[0] || !p[1] || !p[2]) continue;
        if (!hitsLabelNote(k.kind, k.text, p[0], p[1], p[2], x, y, 5, leaderLook(k.style, ((this.pixelsPerMetreAt(k.points[0]) ?? 0) * drawing.scale) / 1000))) continue;
        e.stopImmediatePropagation();
        e.stopPropagation();
        this.controls.enabled = false;
        this.canvas.setPointerCapture(e.pointerId);
        this.onSelectLine(k.id);
        this.lineEdit = { id: k.id, index: 2, pts: k.points.map((q) => [...q] as [number, number, number]), stamp: true, leader: false };
        return;
      }
    }
    const stack = this.linesAt(x, y);
    const k = stack[0];
    if (this.cadSelect) {
      // the line under the press joins the selection (Shift takes it out); the stack tells the click what was hit: everything
      // under an adding click, so the selection cycling list can offer the others, and only the line itself when taking out
      this.pressStack = k ? (e.shiftKey ? [k] : stack) : [];
      if (k) this.onSelectLine(k.id, e.shiftKey ? 'remove' : 'add');
      return;
    }
    const append = !additive && this.appendSelect;
    if (k) {
      this.pressStack = additive || append ? [] : stack;
      if (append) {
        // a tap adds the line (or takes it out): decided when the finger lifts, so a pan changes nothing
        this.tapPending = { id: k.id, x: e.clientX, y: e.clientY };
        return;
      }
      this.onSelectLine(k.id, additive);
      return;
    }
    if (append) {
      this.tapPending = { id: '', x: e.clientX, y: e.clientY }; // a tap on nothing clears the selection
      return;
    }
    if (!additive && [...this.selectedSet].some((id) => this.hasMapLine(id))) this.onSelectLine('');
  }

  setMapLines(list: ProfileSketch3d[]) {
    // a labelled symbol always has its label's note point, so the label has a grip and can be pulled away
    this.mapLines = withLabelSpots(list);
    this.requestRender();
  }

  /** The cross-section sketches to draw beside their stations. */
  setSections(list: MapSection[]) {
    this.sections = list;
    this.liveOffsets.clear();
    this.requestRender();
  }

  setProfileSketches(list: ProfileSketch3d[]) {
    this.profileSketches = list;
    this.requestRender();
  }

  setShowProfileSketches(on: boolean) {
    this.showProfileSketches = on;
    this.requestRender();
  }

  /** How clearly a vertical drawing reads from here: 1 from the side, 0 from straight above or below. */
  get verticalDrawingVisibility(): number {
    const up = Math.abs(this.cameraOffset.clone().normalize().z);
    const SIDE = 0.5; // up to about 30 degrees of tilt reads fully
    const TOP = 0.93; // beyond about 21 degrees from vertical it is hidden
    return up <= SIDE ? 1 : up >= TOP ? 0 : (TOP - up) / (TOP - SIDE);
  }

  setShowSections(on: boolean) {
    this.showSections = on;
    this.requestRender();
  }

  private offsetOf(s: MapSection): [number, number, number] {
    return this.liveOffsets.get(s.id) ?? s.placement ?? defaultMapOffset(s.sketches);
  }

  /** Pixels per metre across the screen at a world point (it varies with depth in perspective). */
  /** How many screen pixels a metre takes at `p` (scene metres), or null. */
  pixelsPerMetreAt(p: [number, number, number]): number | null {
    const a = this.project(p);
    const right = new THREE.Vector3().setFromMatrixColumn(this.camera.matrixWorld, 0);
    const b = this.project([p[0] + right.x, p[1] + right.y, p[2] + right.z]);
    return a && b ? Math.hypot(a[0] - b[0], a[1] - b[1]) : null;
  }

  /**
   * Where a map line's points are on the screen. A symbol is two points (where it sits, and which way is
   * up and how big): its second point is laid out as if the map were seen from straight above (size from
   * the metres between the points, turn from the direction relative to the view's turn), so tilting the
   * view never squashes, shrinks or spins a symbol. Turning the view still turns it with the map.
   */
  private screenPoints(k: { kind: string; points: [number, number, number][] }): ([number, number] | null)[] {
    if (!isStampKind(k.kind) || k.points.length < 2) return k.points.map((p) => this.project(p));
    const a = this.project(k.points[0]);
    const px = this.pixelsPerMetreAt(k.points[0]);
    const right = new THREE.Vector3().setFromMatrixColumn(this.camera.matrixWorld, 0);
    right.z = 0;
    if (!a || !px || right.lengthSq() < 1e-9) return [a, this.project(k.points[1]), ...k.points.slice(2).map((q) => this.project(q))];
    right.normalize();
    const forward = { x: -right.y, y: right.x }; // up the screen when seen from above
    const vx = k.points[1][0] - k.points[0][0];
    const vy = k.points[1][1] - k.points[0][1];
    const sx = (vx * right.x + vy * right.y) * px;
    const sy = (vx * forward.x + vy * forward.y) * px;
    return [a, [a[0] + sx, a[1] - sy], ...k.points.slice(2).map((q) => this.project(q))];
  }

  private sectionAnchor(s: MapSection): { at: [number, number] | null; px: number | null } {
    const o = this.offsetOf(s);
    const world: [number, number, number] = [s.at[0] + o[0], s.at[1] + o[1], s.at[2] + o[2]];
    return { at: this.project(world), px: this.pixelsPerMetreAt(world) };
  }

  /** The section under a screen point, or null. */
  private sectionAt(clientX: number, clientY: number): string | null {
    if (!this.showSections) return null;
    const rect = this.canvas.getBoundingClientRect();
    const x = clientX - rect.left;
    const y = clientY - rect.top;
    for (const s of [...this.sections].reverse()) {
      const { at, px } = this.sectionAnchor(s);
      if (at && px && hits(s.sketches, at, px, x, y)) return s.id;
    }
    return null;
  }

  /** Moves a section by a screen drag, in the plane the camera is looking across. */
  private moveSection(id: string, dx: number, dy: number) {
    const s = this.sections.find((k) => k.id === id);
    if (!s) return;
    const { px } = this.sectionAnchor(s);
    if (!px) return;
    const right = new THREE.Vector3().setFromMatrixColumn(this.camera.matrixWorld, 0);
    const up = new THREE.Vector3().setFromMatrixColumn(this.camera.matrixWorld, 1);
    const o = this.offsetOf(s);
    const d = right.multiplyScalar(dx / px).addScaledVector(up, -dy / px);
    this.liveOffsets.set(id, [o[0] + d.x, o[1] + d.y, o[2] + d.z]);
    this.requestRender();
  }

  /** Strokes 3D lines (projected to the screen) in the look of their kind. */
  /** The Copy command's overlay: the cross to pick a base point with, then the copies faded under the pointer. */
  private drawCopy(g: CanvasRenderingContext2D) {
    if ((!this.copyOn && !this.pasteOn) || !this.lastPlan) return;
    const z = this.controls.target.z;
    const cur = this.project([this.lastPlan[0], this.lastPlan[1], z]);
    if (!cur) return;
    const base = this.copyBase && !this.pasteOn ? this.project([this.copyBase[0], this.copyBase[1], z]) : null;
    const lines = this.pasteOn ? this.pasteLines(this.lastPlan) : this.copyBase ? this.copyLines(this.lastPlan) : null;
    paintCopy(
      g,
      base,
      cur,
      lines,
      (tg, ls) =>
        this.strokeLines(
          tg,
          ls.map((l, i) => ({ id: `copy-${i}`, closed: l.closed, kind: l.kind, run: '', text: l.text, style: l.style, widths: l.widths, points: l.points.map((p) => [p[0], p[1], z] as [number, number, number]) })),
        ),
      this.pasteOn,
    );
  }

  private strokeLines(g: CanvasRenderingContext2D, lines: ProfileSketch3d[]) {
    const look = looks();
    refreshFlipped();
    const stationsXY = (this.data?.stations ?? []).map((s) => [s.at[0], s.at[1]] as [number, number]);
    const base = g.globalAlpha;
    g.lineCap = 'round';
    g.lineJoin = 'round';
    for (const k of lines) {
      const kb = k.locked ? base * LOCKED_ALPHA : base; // a locked layer or trip: drawn at half strength
      const style = styleFor(k.id, k.style);
      const l = look(k.kind, style, this.pixelsPerMetreAt(k.points[0]) ?? undefined, k.look, k.layer);
      g.strokeStyle = l.color;
      g.globalAlpha = kb * l.alpha;
      g.setLineDash(l.dash);
      const projected = this.screenPoints(k);
      if (isStampKind(k.kind)) {
        // A placed symbol: first point where it sits, second says which way is up and how big.
        const [a, b, ...rest] = projected;
        if (a && b) {
          g.setLineDash([]);
          g.lineWidth = Math.max(1, l.weight * 0.7);
          const look = leaderLook(style, ((this.pixelsPerMetreAt(k.points[0]) ?? 0) * drawing.scale) / 1000);
          const restPts = rest.filter((q): q is [number, number] => !!q);
          if (k.id && this.selectedSet.has(k.id) && (k.kind === 'callout' || k.kind === 'text')) {
            // a text or a leader: its lines thickened and a box round its words
            drawStampHalo(g, k.kind, a, b, k.text ?? '', look, restPts, `#${this.theme.accent.getHexString()}`);
            g.setLineDash([]);
          } else if (k.id && this.selectedSet.has(k.id)) {
            const pl = placement(a, b);
            g.strokeStyle = `#${this.theme.accent.getHexString()}`;
            g.globalAlpha = kb * 0.9;
            g.lineWidth = 3;
            g.beginPath();
            g.arc(pl.cx, pl.cy, pl.r + 6, 0, Math.PI * 2);
            g.stroke();
            g.strokeStyle = l.color;
            g.lineWidth = Math.max(1, l.weight * 0.7);
            g.globalAlpha = kb * l.alpha;
          }
          drawStamp(g, k.kind, a, b, k.text, look, restPts);
        }
        continue;
      }
      // A curve through the fit points (straight where part of it is behind the camera).
      const whole = projected.every((p) => !!p);
      let curve: { pts: ([number, number] | null)[]; widths: number[] | null } = whole ? smooth(projected as [number, number][], k.widths, 10, k.closed, k.straight) : { pts: projected, widths: k.widths };
      if (k.kind === 'name') {
        // A passage name (spec W1): its words along the curve in the app's ordinary text look (the ink, sans, a leader's
        // 3 paper mm); the curve itself is drawn, dashed, only while it is picked or being drawn.
        const along = curve.pts.filter((q): q is [number, number] => !!q);
        if (!k.id || this.selectedSet.has(k.id)) {
          g.strokeStyle = k.id ? `#${this.theme.accent.getHexString()}` : l.color;
          g.lineWidth = 1.5;
          g.setLineDash([6, 4]);
          g.beginPath();
          along.forEach((q, i) => (i === 0 ? g.moveTo(q[0], q[1]) : g.lineTo(q[0], q[1])));
          g.stroke();
          g.setLineDash([]);
        }
        const nameMm = ((this.pixelsPerMetreAt(k.points[0]) ?? 0) * drawing.scale) / 1000;
        drawCurveWords(g, along.map(([x, y]) => ({ x, y })), k.text ?? '', { family: WORD_FAMILY.sans, italic: false, sizePx: Math.max(6, 3 * nameMm) * leaderLook(style).size, color: l.color, case: 'as', spacing: 0 });
        continue;
      }
      if (whole && handInkOn() && !isFillKind(k.kind)) {
        // Ink style: the curve wobbles, swells and tapers as if inked by hand (the picture only)
        const pxPerMm = ((this.pixelsPerMetreAt(k.points[0]) ?? 0) * drawing.scale) / 1000;
        curve = inkCurve(curve.pts as [number, number][], curve.widths, k.id, pxPerMm, k.closed);
      }
      const pts = curve.pts;
      const trace = (extra: number, alpha: number, dash: number[]) => {
        g.globalAlpha = kb * alpha;
        g.setLineDash(dash);
        for (let i = 1; i < pts.length; i++) {
          const a = pts[i - 1];
          const b = pts[i];
          if (!a || !b) continue;
          if (!extra && curve.widths && (curve.widths[i - 1] === 0 || curve.widths[i] === 0)) continue; // the pen lifted (Ink style)
          g.lineWidth = l.weight * (curve.widths ? (curve.widths[i - 1] + curve.widths[i]) / 2 : 1) + extra;
          g.beginPath();
          g.moveTo(a[0], a[1]);
          g.lineTo(b[0], b[1]);
          g.stroke();
        }
      };
      if (isFillKind(k.kind) && whole && k.points.length >= 3) {
        // An area fill drawn in plan: the marks are made in plan metres and lifted to the outline's height.
        const z = k.points[0][2];
        const plan = smooth(k.points.map((p) => [p[0], p[1]] as [number, number]), null, 10, true, k.straight).pts as [number, number][];
        g.setLineDash([]);
        g.lineWidth = Math.max(1, l.weight * 0.7);
        drawMarks(g, marksFor(k.kind, k.id, plan, parseStyle(style).density, fillLength(), patternName(parseStyle(style).lt), parseStyle(style).angle), (x, y) => this.project([x, y, z]) ?? [-1e5, -1e5], pts as [number, number][]);
      }
      // A shaped line (ledge, pit, slope, glyphs...): its marks are made from the plan curve and drawn lifted to its height.
      let spine = true;
      if (whole && k.points.length >= 2) {
        const plan = smooth(k.points.map((p) => [p[0], p[1]] as [number, number]), null, 10, k.closed, k.straight).pts;
        const orn = ornamentFor(k.kind, k.id, plan, k.closed, stationsXY, style);
        spine = orn.spine;
        if (orn.lines.length) {
          const z = k.points[0][2];
          g.setLineDash([]);
          g.lineWidth = Math.max(1, l.weight * 0.8);
          for (const line of orn.lines) {
            g.beginPath();
            line.forEach((p, i) => {
              const q = this.project([p[0], p[1], z]);
              if (!q) return;
              if (i === 0) g.moveTo(q[0], q[1]);
              else g.lineTo(q[0], q[1]);
            });
            g.stroke();
          }
        }
      }
      if (k.id && this.selectedSet.has(k.id)) {
        g.strokeStyle = `#${this.theme.accent.getHexString()}`;
        trace(9, 0.6, []);
        if (isFillKind(k.kind) && whole && pts.length >= 3) {
          // a selected area is tinted all through, not only round its edge
          g.save();
          g.globalAlpha = 0.16;
          g.fillStyle = `#${this.theme.accent.getHexString()}`;
          g.beginPath();
          pts.forEach((q, i) => q && (i === 0 ? g.moveTo(q[0], q[1]) : g.lineTo(q[0], q[1])));
          g.closePath();
          g.fill();
          g.restore();
        }
        g.strokeStyle = l.color;
      }
      if (spine && l.custom && whole && pts.length >= 2) {
        // the caver's own linetype: dashes, dots and motifs laid along the curve in pixels
        g.setLineDash([]);
        g.globalAlpha = kb * l.alpha;
        g.fillStyle = g.strokeStyle;
        g.lineWidth = Math.max(1, l.weight);
        strokeMarksPx(g, lineMarksPx(l.custom, pts as [number, number][], l.pxPerMm ?? 0));
      } else if (spine) trace(0, l.alpha, l.dash);
    }
    g.setLineDash([]);
    g.globalAlpha = base;
  }

  private selectedShot = '';
  private attachedLegs: [[number, number, number], [number, number, number]][] = [];

  /** The legs a just-drawn map line hangs on, glowed so it is plain which passage (level) it took. */
  setAttachedLegs(list: [[number, number, number], [number, number, number]][]) {
    this.attachedLegs = list;
    this.requestRender();
  }
  /** The leg or splay (shot id) to light up on the map. */
  setSelectedShot(id: string) {
    this.selectedShot = id;
    this.requestRender();
  }

  /** The leg or splay under a screen point (within `radius` pixels), or null. A leg wins over a splay that is no closer. */
  pickShot(clientX: number, clientY: number, radius = 7): { kind: 'leg' | 'splay'; id: string } | null {
    const s = this.data;
    if (!s) return null;
    const rect = this.canvas.getBoundingClientRect();
    const x = clientX - rect.left;
    const y = clientY - rect.top;
    let best: { kind: 'leg' | 'splay'; id: string } | null = null;
    let bestD = radius;
    const near = (a: [number, number, number], b: [number, number, number], bias: number) => {
      const p = this.project(a);
      const q = this.project(b);
      if (!p || !q) return Infinity;
      const dx = q[0] - p[0];
      const dy = q[1] - p[1];
      const len2 = dx * dx + dy * dy;
      const t = len2 < 1e-9 ? 0 : Math.max(0, Math.min(1, ((x - p[0]) * dx + (y - p[1]) * dy) / len2));
      return Math.hypot(x - (p[0] + t * dx), y - (p[1] + t * dy)) + bias;
    };
    for (const l of s.legs) {
      if (this.lockedIds.has(l.shot)) continue; // a locked layer or trip is never picked
      const d = near(l.from, l.to, 0);
      if (d <= bestD) {
        bestD = d;
        best = { kind: 'leg', id: l.shot };
      }
    }
    s.splays.forEach((sp, i) => {
      const d = near([sp[0], sp[1], sp[2]], [sp[3], sp[4], sp[5]], 1.5);
      if (d <= bestD && s.splay_shots[i] && !this.lockedIds.has(s.splay_shots[i])) {
        bestD = d;
        best = { kind: 'splay', id: s.splay_shots[i] };
      }
    });
    return best;
  }

  /**
   * Every leg and splay within `radius` pixels of a screen point, nearest first (a splay counts 1.5 px farther, as in
   * `pickShot`), with the ends it runs between. What selection cycling lists for the survey under a click.
   */
  shotsAt(clientX: number, clientY: number, radius = 7): { kind: 'leg' | 'splay'; id: string; from: [number, number, number]; to: [number, number, number]; d: number }[] {
    const s = this.data;
    if (!s) return [];
    const rect = this.canvas.getBoundingClientRect();
    const x = clientX - rect.left;
    const y = clientY - rect.top;
    const out: { kind: 'leg' | 'splay'; id: string; from: [number, number, number]; to: [number, number, number]; d: number }[] = [];
    const near = (a: [number, number, number], b: [number, number, number]) => {
      const p = this.project(a);
      const q = this.project(b);
      if (!p || !q) return Infinity;
      const dx = q[0] - p[0];
      const dy = q[1] - p[1];
      const len2 = dx * dx + dy * dy;
      const t = len2 < 1e-9 ? 0 : Math.max(0, Math.min(1, ((x - p[0]) * dx + (y - p[1]) * dy) / len2));
      return Math.hypot(x - (p[0] + t * dx), y - (p[1] + t * dy));
    };
    for (const l of s.legs) {
      if (this.lockedIds.has(l.shot)) continue; // a locked layer or trip is never picked
      const d = near(l.from, l.to);
      if (d <= radius) out.push({ kind: 'leg', id: l.shot, from: l.from, to: l.to, d });
    }
    s.splays.forEach((sp, i) => {
      const from: [number, number, number] = [sp[0], sp[1], sp[2]];
      const to: [number, number, number] = [sp[3], sp[4], sp[5]];
      const d = near(from, to) + 1.5;
      if (d <= radius && s.splay_shots[i] && !this.lockedIds.has(s.splay_shots[i])) out.push({ kind: 'splay', id: s.splay_shots[i], from, to, d });
    });
    return out.sort((a, b) => a.d - b.d);
  }

  /** Every LRUD dimension within `radius` pixels of a screen point, nearest first (it counts 1.5 px farther, like a splay). */
  lrudAt(clientX: number, clientY: number, radius = 7): { station: string; side: string; from: [number, number, number]; to: [number, number, number]; d: number }[] {
    const s = this.data;
    if (!s?.lrud) return [];
    const rect = this.canvas.getBoundingClientRect();
    const x = clientX - rect.left;
    const y = clientY - rect.top;
    const out: { station: string; side: string; from: [number, number, number]; to: [number, number, number]; d: number }[] = [];
    for (const t of s.lrud) {
      const p = this.project(t.from);
      const q = this.project(t.to);
      if (!p || !q) continue;
      const dx = q[0] - p[0];
      const dy = q[1] - p[1];
      const len2 = dx * dx + dy * dy;
      if (len2 < 4) continue; // seen end on (an up or down tick from above): nothing to click
      const k = Math.max(0, Math.min(1, ((x - p[0]) * dx + (y - p[1]) * dy) / len2));
      const d = Math.hypot(x - (p[0] + k * dx), y - (p[1] + k * dy)) + 1.5;
      if (d <= radius) out.push({ station: t.station, side: t.side, from: t.from, to: t.to, d });
    }
    return out.sort((a, b) => a.d - b.d);
  }

  /** Every station within `radius` pixels of a screen point, nearest first (stations of two levels can sit on one spot in plan). */
  stationsAt(clientX: number, clientY: number, radius = 14): { id: string; label: string; at: [number, number, number]; d: number }[] {
    const s = this.data;
    if (!s) return [];
    const rect = this.canvas.getBoundingClientRect();
    const x = clientX - rect.left;
    const y = clientY - rect.top;
    const out: { id: string; label: string; at: [number, number, number]; d: number }[] = [];
    for (const st of s.stations) {
      if (this.lockedIds.has(st.id)) continue; // a locked layer or trip is never picked
      const p = this.project(st.at);
      if (!p) continue;
      const d = Math.hypot(p[0] - x, p[1] - y);
      if (d <= radius) out.push({ id: st.id, label: st.label, at: st.at, d });
    }
    return out.sort((a, b) => a.d - b.d);
  }

  /** The station (id) to ring on the map, e.g. the one the Cross Section panel shows. */
  setSelected(id: string) {
    this.selected = id;
    this.requestRender();
  }

  /** All the stations and the legs and splays (shot ids) picked, to light up together. */
  setPicked(stations: string[], shots: string[]) {
    this.pickedStations = new Set(stations);
    this.pickedShots = new Set(shots);
    this.requestRender();
  }

  /** The station under a screen point (within `radius` pixels), or null: what a click snaps to. */
  pickStation(clientX: number, clientY: number, radius = 14): { id: string; label: string } | null {
    const s = this.data;
    if (!s) return null;
    const rect = this.canvas.getBoundingClientRect();
    const x = clientX - rect.left;
    const y = clientY - rect.top;
    let best: { id: string; label: string } | null = null;
    let bestD = radius;
    for (const st of s.stations) {
      if (this.lockedIds.has(st.id)) continue; // a locked layer or trip is never picked
      const p = this.project(st.at);
      if (!p) continue;
      const d = Math.hypot(p[0] - x, p[1] - y);
      if (d <= bestD) {
        bestD = d;
        best = { id: st.id, label: st.label };
      }
    }
    return best;
  }

  /** The stations with photos (station id to count), whose camera marks are drawn beside them. */
  setPhotoMarks(counts: Record<string, number>) {
    this.photoMarks = new Map(Object.entries(counts));
    this.requestRender();
  }

  /** The photo and clip directions drawn on the Map (none: an empty list). */
  setPhotoDirections(dirs: { station: string; bearing: number; half: number; wedge: [number, number] | null }[]) {
    this.photoDirs = dirs;
    this.requestRender();
  }

  /** The screen angle (radians, counter-clockwise from right) of a true bearing at a point, or null when it points at the viewer. */
  private bearingAngle(at: [number, number, number], bearing: number): number | null {
    const b = (bearing * Math.PI) / 180; // y is north, x is east
    const p0 = this.project(at);
    const p1 = this.project([at[0] + Math.sin(b), at[1] + Math.cos(b), at[2]]);
    if (!p0 || !p1 || Math.hypot(p1[0] - p0[0], p1[1] - p0[1]) < 1e-6) return null;
    return Math.atan2(-(p1[1] - p0[1]), p1[0] - p0[0]);
  }

  /** The station whose camera mark is under a screen point, or null. */
  photoMarkAt(clientX: number, clientY: number): { id: string; label: string } | null {
    const s = this.data;
    if (!s || !this.photoMarks.size) return null;
    const rect = this.canvas.getBoundingClientRect();
    const x = clientX - rect.left;
    const y = clientY - rect.top;
    for (const st of s.stations) {
      if (!this.photoMarks.has(st.id)) continue;
      const p = this.project(st.at);
      if (p && onPhotoMark(x, y, p[0], p[1])) return { id: st.id, label: st.label };
    }
    return null;
  }

  /** Units for the scale bar. */
  setUnits(u: Units) {
    this.units = u;
    this.requestRender();
  }

  /** Station labels follow the "label" type in the view filter. */
  setShowLabels(on: boolean) {
    this.showLabels = on;
    this.requestRender();
  }

  /** Depth shading: the passage seen from above, each piece washed darker the deeper it lies (deepest drawn last, so a
   *  passage under another shows through where it is deeper), and a small key. Seen only when looking down on the plan. */
  private drawDepthShade(g: CanvasRenderingContext2D) {
    const up = Math.abs(this.cameraOffset.clone().normalize().z);
    const strength = Math.min(1, Math.max(0, (up - 0.8) / 0.15));
    const pos = this.passage ? this.footprint : null;
    if (strength <= 0 || !pos || pos.count < 3) return;
    const v = new THREE.Vector3();
    let lo = Infinity;
    let hi = -Infinity;
    const tris: { z: number; p: [number, number][] }[] = [];
    for (let i = 0; i + 2 < pos.count; i += 3) {
      const p: [number, number][] = [];
      let z = 0;
      for (let k = 0; k < 3; k++) {
        v.fromBufferAttribute(pos, i + k);
        z += v.z / 3;
        lo = Math.min(lo, v.z);
        hi = Math.max(hi, v.z);
        v.project(this.camera);
        p.push([(v.x * 0.5 + 0.5) * this.width, (-v.y * 0.5 + 0.5) * this.height]);
      }
      tris.push({ z, p });
    }
    const span = Math.max(hi - lo, 1e-6);
    tris.sort((a, b) => b.z - a.z);
    g.save();
    g.lineJoin = 'round';
    g.lineWidth = 0.6; // a hair of stroke closes the seams between triangles
    for (const t of tris) {
      const depth = (hi - t.z) / span; // 0 at the highest point, 1 at the deepest
      // a grey ramp, pale where high and near-black where deep, so it reads on a dark or light theme and prints in black and white
      const k = Math.round(225 - 190 * depth);
      const shade = `rgba(${k}, ${k}, ${k}, ${(strength * 0.6).toFixed(3)})`;
      g.fillStyle = shade;
      g.strokeStyle = shade;
      g.beginPath();
      g.moveTo(t.p[0][0], t.p[0][1]);
      g.lineTo(t.p[1][0], t.p[1][1]);
      g.lineTo(t.p[2][0], t.p[2][1]);
      g.closePath();
      g.fill();
      g.stroke();
    }
    // the key: highest to deepest, in the view's units, measured down from the highest point
    const w = 120;
    const x = this.width - w - 16;
    const y = this.height - 34;
    const grad = g.createLinearGradient(x, 0, x + w, 0);
    grad.addColorStop(0, `rgba(225, 225, 225, ${0.6 * strength})`);
    grad.addColorStop(1, `rgba(35, 35, 35, ${0.6 * strength})`);
    g.globalAlpha = 1;
    g.fillStyle = `#${this.theme.bg.getHexString()}`;
    g.fillRect(x - 6, y - 18, w + 12, 34);
    g.fillStyle = grad;
    g.fillRect(x, y, w, 8);
    g.strokeStyle = `#${this.theme.accent.getHexString()}`;
    g.lineWidth = 0.5;
    g.strokeRect(x, y, w, 8);
    g.fillStyle = this.theme.css.text ?? '#888';
    g.font = '10px system-ui, sans-serif';
    g.textAlign = 'left';
    g.fillText('Highest', x, y - 5);
    g.textAlign = 'right';
    const deep = this.units === 'imperial' ? `${Math.round(span / 0.3048)} ft deeper` : `${Math.round(span)} m deeper`;
    g.fillText(deep, x + w, y - 5);
    g.restore();
  }

  /** The rock halo: a soft glow from the walls out into the rock, seen when looking down on the plan. */
  setHalo(on: boolean, reachM = 5, fade = 0.5) {
    this.halo = on;
    this.haloReachM = reachM;
    this.haloFade = fade;
    this.requestRender();
  }

  /** The halo in the picture, when looking from above (it is a plan-view picture and fades out as the camera tilts). */
  private drawHaloPlan(g: CanvasRenderingContext2D, walls: Pt[][]) {
    const up = Math.abs(this.cameraOffset.clone().normalize().z);
    const strength = Math.min(1, Math.max(0, (up - 0.8) / 0.15));
    if (strength <= 0 || walls.length === 0) return;
    const z = this.controls.target.z;
    const ray = new THREE.Raycaster();
    const plane = new THREE.Plane(new THREE.Vector3(0, 0, 1), -z);
    const hit = new THREE.Vector3();
    const toWorld = (x: number, y: number): [number, number] => {
      ray.setFromCamera(new THREE.Vector2((x / this.width) * 2 - 1, -(y / this.height) * 2 + 1), this.camera);
      return ray.ray.intersectPlane(plane, hit) ? [hit.x, hit.y] : [0, 0];
    };
    const toScreen = (x: number, y: number): [number, number] => this.project([x, y, z]) ?? [-1e5, -1e5];
    const lines: HaloLine[] = [];
    for (const w of walls) {
      const pts = w.map((p) => this.project(p));
      if (pts.some((p) => !p)) continue;
      lines.push({ pts: pts as [number, number][] });
    }
    // walls drawn on the map count too, as you sketch them
    for (const k of this.displayMapLines()) {
      if (k.kind !== 'wall' || k.points.length < 2) continue;
      const pts = k.points.map((p) => this.project(p));
      if (pts.some((p) => !p)) continue;
      const curve = smooth(pts as [number, number][], null, 8, k.closed, k.straight);
      lines.push({ pts: curve.pts as [number, number][], closed: k.closed });
    }
    // the passage surface, so the glow stays out of it (every triangle turned the same way so none cancels another)
    const inside: [number, number][][] = [];
    const pos = this.passage ? this.footprint : null;
    if (pos) {
      const v = new THREE.Vector3();
      const pt = (i: number): [number, number] => {
        v.fromBufferAttribute(pos, i).project(this.camera);
        return [(v.x * 0.5 + 0.5) * this.width, (-v.y * 0.5 + 0.5) * this.height];
      };
      for (let i = 0; i + 2 < pos.count; i += 3) {
        const a = pt(i);
        const b = pt(i + 1);
        const c = pt(i + 2);
        const area = (b[0] - a[0]) * (c[1] - a[1]) - (c[0] - a[0]) * (b[1] - a[1]);
        if (Math.abs(area) < 1e-3) continue;
        inside.push(area > 0 ? [a, b, c] : [a, c, b]);
      }
    }
    const reach = Math.min(Math.max(this.haloReachM * (this.height / (2 * this.visibleHalfHeight())), 14), 400);
    g.save();
    g.globalAlpha = strength;
    drawHalo(g, this.width, this.height, lines, { reach, fade: this.haloFade, tint: `#${this.theme.accent.getHexString()}`, ink: this.theme.css.muted, toWorld, toScreen, inside });
    g.restore();
  }

  setShowWalls(on: boolean) {
    this.showWalls = on;
    this.rebuild();
  }

  /** Asks for the over/under split of the lines as seen from the current camera (the engine does the work). */
  shadingFor: ((view: [number, number, number], perspective: boolean) => Scene['shading']) | null = null;
  private shadingTimer = 0;
  private shadedFrom = new THREE.Vector3(0, 0, 1);
  private shadedPersp = false;

  /** Re-works the over/under split if the camera has moved; true when it changed. */
  private reshade(): boolean {
    if (!this.data || !this.shadingFor) return false;
    // A perspective camera sees along diverging rays, so what covers what depends on where the eye is;
    // an orthographic one only on the direction it looks from.
    const persp = this.camera === this.persp;
    const offset = this.cameraOffset;
    const key = persp ? this.camera.position.clone() : offset.clone().normalize();
    const moved = persp ? key.distanceTo(this.shadedFrom) > 0.01 * offset.length() : key.angleTo(this.shadedFrom) < 0.02 ? false : true;
    if (persp === this.shadedPersp && !moved) return false;
    this.shadedFrom.copy(key);
    this.shadedPersp = persp;
    this.data.shading = this.shadingFor([key.x, key.y, key.z], persp);
    return true;
  }

  /**
   * Draws a grid of `spec` squares on the ground under the cave (at its lowest station), one heavy line every
   * `majorM`; `null` takes it away. It is fixed in the world. A cave too big for the fine lines to be drawn
   * (over `GRID_MAX_LINES` a side) gets only the heavy ones, and none if even those would be too many.
   */
  setGrid(spec: { minorM: number; majorM: number } | null, opacity = 0.3, origin: [number, number] | null = null) {
    this.gridSpec = spec;
    this.gridOpacity = opacity;
    this.gridOrigin = origin;
    this.rebuildGrid();
    this.requestRender();
  }

  /** Forgets the built grid so the next frame draws it afresh (the spec, strength or cave changed). */
  private rebuildGrid() {
    this.gridBuilt = null;
    this.clearGrid();
  }

  private clearGrid() {
    for (const o of [...this.gridGroup.children]) {
      this.gridGroup.remove(o);
      (o as THREE.LineSegments).geometry.dispose();
      ((o as THREE.LineSegments).material as THREE.Material).dispose();
    }
  }

  /** How far from the view's centre the ground can be seen, in metres (generous: a tilted view sees further). */
  private visibleRadius(): number {
    if (this.camera === this.ortho) return (Math.max(this.ortho.right - this.ortho.left, this.ortho.top - this.ortho.bottom) / 2 / this.ortho.zoom) * 1.6;
    const dist = this.persp.position.distanceTo(this.controls.target);
    return dist * Math.tan((FOV * Math.PI) / 360) * Math.max(1, this.width / this.height) * 2.2;
  }

  /**
   * Keeps the ground grid under whatever is in view, so it has no edge: it is drawn over a window several times the
   * visible area and drawn again only when the view moves near the window's edge or zooms a long way. The squares
   * stay the same size at every zoom; when even the heavy lines would be too many to read (zoomed far out) none show.
   */
  private ensureGrid() {
    const spec = this.gridSpec;
    if (!spec) return;
    const t = this.controls.target;
    const R = Math.max(5, this.visibleRadius());
    const g = this.gridBuilt;
    const MAX_LINES = 300;
    // the squares drawn for a window of half-width `h`: the fine ones while there are not too many, else only the heavy ones, else none
    const stepFor = (h: number) => ((2 * h) / spec.minorM <= MAX_LINES ? spec.minorM : (2 * h) / spec.majorM <= MAX_LINES ? spec.majorM : 0);
    // drawn again when the view nears the window's edge, outgrows it, zooms far in, or could now show finer lines than were drawn (zoomed back in)
    if (g && R <= g.half / 1.5 && R >= g.half / 12 && Math.max(Math.abs(t.x - g.cx), Math.abs(t.y - g.cy)) + R <= g.half && stepFor(g.half) === g.step && stepFor(R * 3) === g.step) return;
    this.clearGrid();
    const half = R * 3;
    const first = this.data?.stations[0]?.at;
    const [gx, gy] = this.gridOrigin ?? (first ? [first[0], first[1]] : [0, 0]);
    const cx = gx + Math.round((t.x - gx) / spec.majorM) * spec.majorM;
    const cy = gy + Math.round((t.y - gy) / spec.majorM) * spec.majorM;
    const step = stepFor(half);
    this.gridBuilt = { cx, cy, half, step };
    if (!step) return;
    const x0 = cx - half, x1 = cx + half, y0 = cy - half, y1 = cy + half;
    const z = this.data?.bounds?.[2] ?? 0;
    const fine: number[] = [];
    const heavy: number[] = [];
    const add = (at: number, horizontal: boolean) => {
      const k = (at - (horizontal ? gy : gx)) / spec.majorM;
      const out = Math.abs(k - Math.round(k)) < 1e-6 ? heavy : fine;
      if (horizontal) out.push(x0, at, z, x1, at, z);
      else out.push(at, y0, z, at, y1, z);
    };
    for (let i = Math.ceil((x0 - gx) / step); gx + i * step <= x1; i++) add(gx + i * step, false);
    for (let i = Math.ceil((y0 - gy) / step); gy + i * step <= y1; i++) add(gy + i * step, true);
    // thin dark lines on a light page read much weaker than light lines on a dark one: lift them in light mode
    const bg = this.theme.bg;
    const lift = 0.2126 * bg.r + 0.7152 * bg.g + 0.0722 * bg.b > 0.5 ? 1.8 : 1;
    for (const [pts, opacity] of [[fine, Math.min(1, this.gridOpacity * 0.35 * 1.4 * lift)], [heavy, Math.min(1, this.gridOpacity * 1.1 * lift)]] as [number[], number][]) {
      if (!pts.length) continue;
      const geo = new THREE.BufferGeometry();
      geo.setAttribute('position', new THREE.Float32BufferAttribute(pts, 3));
      const mat = new THREE.LineBasicMaterial({ color: this.theme.text, transparent: true, opacity, depthWrite: false });
      mat.userData.opacity = opacity; // the full strength, seen from straight above (fadeGrid scales it)
      const lines = new THREE.LineSegments(geo, mat);
      lines.renderOrder = -1;
      lines.frustumCulled = false;
      this.gridGroup.add(lines);
    }
  }

  /**
   * The grid is a plan grid: seen from straight above it reads as squares, tilted it swings round with the view and
   * only distracts. Full strength within `GRID_FADE_FROM` degrees of looking straight down, gone by `GRID_FADE_TO`.
   */
  private fadeGrid() {
    const dir = this.camera.getWorldDirection(new THREE.Vector3());
    const tilt = (Math.acos(Math.min(1, Math.abs(dir.z))) * 180) / Math.PI;
    const k = Math.max(0, Math.min(1, (GRID_FADE_TO - tilt) / (GRID_FADE_TO - GRID_FADE_FROM)));
    const f = k * k * (3 - 2 * k); // smoothstep: no sudden edge as the view tips
    this.gridGroup.visible = f > 0.01;
    for (const o of this.gridGroup.children) {
      const m = (o as THREE.LineSegments).material as THREE.LineBasicMaterial;
      m.opacity = (m.userData.opacity ?? m.opacity) * f;
    }
  }

  /** Stations and shots (ids) on a locked layer or trip: drawn, never picked. */
  private lockedIds = new Set<string>();

  setScene(scene: Scene | null, refit = true) {
    // A cave that starts with no survey keeps its survey framed while it is typed in, until the person moves
    // the view themself; otherwise a new cave grows off-screen.
    if (refit) this.autoFit = (scene?.stations.length ?? 0) < 2; // a cave opened: only an empty one is framed as it grows
    else if ((this.data?.stations.length ?? 0) < 2 && (scene?.stations.length ?? 0) < 2) this.autoFit = true;
    this.data = scene;
    this.lockedIds = new Set(scene?.locked ?? []);
    this.rebuildGrid();
    this.shadedFrom.set(0, 0, 1); // a fresh scene is shaded for the view from above
    this.shadedPersp = false;
    if (!refit || this.camera === this.persp) this.reshade();
    this.rebuild();
    if (refit) this.resetView();
    else if (this.autoFit && (scene?.stations.length ?? 0) >= 2) this.fit();
  }
  /** Keep framing the survey as it grows (a cave begun from nothing, until the view is moved by hand). */
  private autoFit = false;

  applyTheme() {
    this.theme = readTheme();
    this.renderer.setClearColor(this.theme.bg);
    this.rebuild();
    this.rebuildGrid(); // the grid takes the new text colour too (it kept the old one, invisible on the other theme)
  }

  private rebuild() {
    for (const child of [...this.content.children]) {
      this.content.remove(child);
      (child as THREE.Mesh).geometry?.dispose();
    }
    for (const m of this.materials) m.dispose();
    this.materials = [];
    const s = this.data;
    if (!s || s.stations.length === 0) return this.requestRender();

    const zmin = s.bounds?.[2] ?? 0;
    const zspan = Math.max(1e-6, (s.bounds?.[5] ?? 0) - zmin);
    const shade = (z: number) => elevationColor((z - zmin) / zspan);
    const t = this.theme;

    // Draws segments in the look the palette gives their type; "under" lines are dim and dashed.
    const lines = (segs: number[][], type: string, under = false) => {
      if (segs.length === 0) return;
      const st = this.palette.get(type);
      if (!st) return;
      // the built-in weight, opacity and pattern: a cave's Map Style is for sheets only, unless the Layer looks switch is on
      const lay = this.layerLooks ? viewKindLook(type) : undefined;
      const scr = lay ? { weight: lay.weight, opacity: lay.opacity, pattern: lay.pattern } : screenStyle(st);
      const opacity = under ? st.under_opacity : scr.opacity;
      const geo = new LineSegmentsGeometry();
      geo.setPositions(segs.flatMap((p) => p));
      const mat = new LineMaterial({ color: this.elevationColors ? 0xffffff : lay ? new THREE.Color(lay.color) : inkColor(t, st.ink), linewidth: scr.weight, dashed: under || scr.pattern.length > 0, transparent: opacity < 1, opacity, vertexColors: this.elevationColors, dashSize: 1, gapSize: 0.6 });
      mat.resolution.set(this.width, this.height);
      if (this.elevationColors) geo.setColors(segs.flatMap((p) => [...shade(p[2]).toArray(), ...shade(p[5]).toArray()]));
      const mesh = new LineSegments2(geo, mat);
      mesh.computeLineDistances();
      this.content.add(mesh);
      // the pattern on paper that this line follows: its type's, or the plain dashed one for a line running under another passage
      mat.userData.pattern = scr.pattern;
      mat.userData.under = under;
      this.materials.push(mat);
    };
    // A ledge lies inside the passage at station height, so it is drawn over the 3D walls (which would hide it) and in
    // a colour of its own: in the walls' colour it reads as another wall.
    const ledge = (segs: number[][], dashed: boolean) => {
      if (segs.length === 0) return;
      const geo = new LineSegmentsGeometry();
      geo.setPositions(segs.flat());
      const mat = new LineMaterial({ color: t.warn, linewidth: dashed ? 1.6 : 2.4, dashed, dashSize: 1, gapSize: 0.6, depthTest: false, depthWrite: false, transparent: true });
      mat.resolution.set(this.width, this.height);
      const mesh = new LineSegments2(geo, mat);
      mesh.computeLineDistances();
      mesh.renderOrder = 5;
      this.content.add(mesh);
      mat.userData.pattern = [];
      mat.userData.under = dashed;
      this.materials.push(mat);
    };
    const legs = (style: string) => s.legs.filter((l) => l.style === style).map((l) => [...l.from, ...l.to]);
    const walls = this.showWalls && s.walls.length > 0;
    // Walls are the drawing; once they are there the surveyed centreline steps back.
    // Lines under another passage are dim and dashed, so overlapping levels read apart.
    const sh = s.shading;
    const legType = walls ? 'centerline-behind' : 'centerline';
    lines(sh.splays_over, 'splay');
    lines(sh.splays_under, 'splay', true);
    lines(sh.sweeps_over ?? [], 'sweep');
    lines(sh.sweeps_under ?? [], 'sweep', true);
    // splays the surveyor marked on the X1 (Feature, Ridge, Generic): each mark its own type and colour
    for (const [type, [over, under]] of Object.entries(sh.marked ?? {})) {
      lines(over, type);
      lines(under, type, true);
    }
    lines(sh.legs_over, legType);
    lines(sh.legs_under, legType, true);
    if (walls && !this.inkWalls) {
      // (in Ink style the walls are drawn by hand in the overlay instead)
      // the walls built from the survey: their own type and colour, apart from walls drawn by hand
      lines(sh.walls_over, 'passage-wall');
      lines(sh.walls_under, 'passage-wall', true);
    }
    // each station's measured LRUD dimensions: light and dashed like the walls they are read from
    lines((s.lrud ?? []).map((t) => [...t.from, ...t.to]), 'lrud');
    // a side read twice (2.5/10): the ledge, dashed inside the wall, with a mark at each station that read it
    if (walls) ledge((s.ledges ?? []).flatMap((run) => run.slice(1).map((p, i) => [...run[i], ...p])), true);
    ledge((s.ledge_marks ?? []).map(([a, b]) => [...a, ...b]), false);
    lines(legs('tie'), 'tie');
    lines(legs('closure'), 'closure');

    this.updateDashes();
    this.requestRender();
  }

  /** The dashes of the survey's own lines are real ground lengths: the pattern on paper at the drawing's scale. */
  private updateDashes() {
    for (const m of this.materials) {
      const own = (m.userData.pattern as number[] | undefined) ?? [];
      const pattern = m.userData.under && !own.length ? (drawing.patterns.dashed ?? []) : own; // under another passage: plainly dashed
      const d = dashMetres(pattern, drawing.scale, 1, drawing.dotMm);
      m.dashSize = d?.dash ?? Math.max(this.extent / 120, 0.05);
      m.gapSize = d?.gap ?? m.dashSize * 0.6;
    }
  }

  /** The drawing's scale changed: dashes and fills are sized again. */
  refreshDrawing() {
    this.updateDashes();
    this.requestRender();
  }

  // ---- drawing -----------------------------------------------------------------------------

  requestRender() {
    if (!this.pending) this.pending = requestAnimationFrame(() => ((this.pending = 0), this.render()));
  }

  /** Draws the view right now, so its canvas holds the picture (for a screenshot). */
  renderNow() {
    if (this.pending) cancelAnimationFrame(this.pending);
    this.pending = 0;
    this.render();
  }

  /** A Profile's scans fade out seen from above, as its lines do: they are edge-on there. */
  private fadeStanding() {
    const seen = this.verticalDrawingVisibility;
    for (const { mesh } of this.scans.values()) {
      if (!mesh.userData.stands) continue;
      mesh.visible = seen > 0;
      (mesh.material as THREE.MeshBasicMaterial).opacity = (mesh.userData.opacity as number) * seen;
    }
  }

  private render() {
    this.ensureGrid();
    this.fadeGrid();
    this.fadeStanding();
    // A lamp on the camera lights whatever you are looking at, from any angle.
    this.headlamp.position.copy(this.camera.position);
    this.headlamp.target.position.copy(this.controls.target);
    this.headlamp.target.updateMatrixWorld();
    this.renderer.render(this.scene, this.camera);
    this.drawOverlay();
    this.onRender(this.camera, this.controls.target);
  }

  /** Where a place in the cave is on the canvas (px), or null when it is out of the view's depth. */
  project(p: number[]): [number, number] | null {
    const v = new THREE.Vector3(p[0], p[1], p[2]).project(this.camera);
    if (v.z > 1 || v.z < -1) return null;
    return [(v.x * 0.5 + 0.5) * this.width, (-v.y * 0.5 + 0.5) * this.height];
  }

  /**
   * Station labels that do not run into each other: placed nearest the camera first (a picked station before all),
   * each tried above-right, above-left, below-right and below-left of its marker, and left out where every spot is
   * taken. A label farther away is dimmer, so the near passage reads first in a 3D view.
   */
  private drawStationLabels(g: CanvasRenderingContext2D, s: Scene, colour: string, loopNotes: boolean) {
    const v = new THREE.Vector3();
    const lit = new Set([this.selected, ...this.pickedStations]);
    const items: { label: string; x: number; y: number; depth: number; first: boolean }[] = [];
    for (const st of s.stations) {
      if (!st.label) continue;
      v.set(st.at[0], st.at[1], st.at[2]).project(this.camera);
      if (v.z > 1 || v.z < -1) continue;
      const x = (v.x * 0.5 + 0.5) * this.width;
      const y = (-v.y * 0.5 + 0.5) * this.height;
      if (x < -20 || y < -20 || x > this.width + 20 || y > this.height + 20) continue;
      items.push({ label: st.label, x, y, depth: v.z, first: lit.has(st.id) });
    }
    if (!items.length) return;
    items.sort((a, b) => Number(b.first) - Number(a.first) || a.depth - b.depth);
    const near = Math.min(...items.map((i) => i.depth));
    const far = Math.max(...items.map((i) => i.depth));
    const span = far - near;
    const h = 11; // a label's height at the overlay's font
    const pad = 1;
    const taken: [number, number, number, number][] = [];
    const free = (x0: number, y0: number, x1: number, y1: number) => taken.every(([a, b, c, d]) => x1 + pad <= a || x0 - pad >= c || y1 + pad <= b || y0 - pad >= d);
    // every station's own marker counts as taken, so a label never sits on another station
    for (const it of items) taken.push([it.x - 4, it.y - 4, it.x + 4, it.y + 4]);
    // a loop's ring and its "loop 2.99% off" note (drawn later, in the same spot) are kept clear too
    for (const k of s.closures) {
      const p = this.project(k.at);
      if (!p) continue;
      taken.push([p[0] - 8, p[1] - 8, p[0] + 8, p[1] + 8]);
      if (loopNotes && k.percent !== null) taken.push([p[0] + 10, p[1] + 4 - h, p[0] + 10 + g.measureText(`loop ${k.percent.toFixed(2)}% off`).width, p[1] + 4]);
    }
    g.fillStyle = colour;
    for (const it of items) {
      const w = g.measureText(it.label).width;
      const spots: [number, number][] = [
        [it.x + 6, it.y - 5],
        [it.x - 6 - w, it.y - 5],
        [it.x + 6, it.y + 5 + h],
        [it.x - 6 - w, it.y + 5 + h],
      ];
      const at = spots.find(([x, y]) => free(x, y - h, x + w, y));
      if (!at) continue;
      taken.push([at[0], at[1] - h, at[0] + w, at[1]]);
      // perspective depth bunches up far away: dim by rank in the span, from full near to about half far
      g.globalAlpha = it.first || span < 1e-9 ? 1 : 1 - 0.5 * ((it.depth - near) / span);
      g.fillText(it.label, at[0], at[1]);
    }
    g.globalAlpha = 1;
  }

  /** Labels, loop-closure rings and the scale bar, drawn flat over the 3D picture. */
  private drawOverlay() {
    const g = this.overlay.getContext('2d')!;
    const dpr = window.devicePixelRatio || 1;
    g.setTransform(dpr, 0, 0, dpr, 0, 0);
    g.clearRect(0, 0, this.width, this.height);
    const s = this.data;
    if (!s) return;
    const css = this.theme.css;
    const pxPerM = this.height / (2 * this.visibleHalfHeight());
    g.font = '11px system-ui, sans-serif';
    g.textAlign = 'left';
    if (this.halo) this.drawHaloPlan(g, s.walls);
    if (this.depthShade) this.drawDepthShade(g);
    if (this.inkWalls && this.showWalls && s.walls.length) {
      // Ink style: the survey's walls inked by hand like every drawn line
      this.strokeLines(g, s.walls.map((w, i) => ({ id: `survey-wall-${i}`, closed: false, kind: 'passage-wall', run: '', widths: null, points: w })));
    }
    const circle = this.circlePick;
    if (circle) {
      // the circle being dragged for the entrance pick, in screen space
      const r = Math.hypot(circle.now[0] - circle.px[0], circle.now[1] - circle.px[1]);
      const hi = `#${this.theme.accent.getHexString()}`;
      g.strokeStyle = hi;
      g.fillStyle = hi;
      g.lineWidth = 2;
      g.globalAlpha = 0.15;
      g.beginPath();
      g.arc(circle.px[0], circle.px[1], r, 0, Math.PI * 2);
      g.fill();
      g.globalAlpha = 1;
      g.stroke();
      g.beginPath();
      g.arc(circle.px[0], circle.px[1], 2.5, 0, Math.PI * 2);
      g.fill();
    }
    if (this.contourLabels.length) {
      // the major contours' levels, under everything else the overlay draws
      g.fillStyle = '#8a5a2b';
      g.textAlign = 'center';
      for (const l of this.contourLabels) {
        const p = this.project(l.at);
        if (p && p[0] > -40 && p[1] > -20 && p[0] < this.width + 40 && p[1] < this.height + 20) g.fillText(l.text, p[0], p[1] - 3);
      }
      g.textAlign = 'left';
    }

    const zmin = s.bounds?.[2] ?? 0;
    const zspan = Math.max(1e-6, (s.bounds?.[5] ?? 0) - zmin);
    // stations: the survey point triangle (a dot in it when fixed), over the survey line
    g.lineWidth = 1.3;
    for (const st of s.station_marks === false ? [] : s.stations) {
      const p = this.project(st.at);
      if (!p || p[0] < -20 || p[1] < -20 || p[0] > this.width + 20 || p[1] > this.height + 20) continue;
      g.strokeStyle = st.benchmark ? `#${this.theme.accent.getHexString()}` : this.elevationColors ? `#${elevationColor((st.at[2] - zmin) / zspan).getHexString()}` : css.text;
      drawStationMarker(g, p[0], p[1], st.benchmark, 5);
    }
    // the selected station's photo and clip directions: line, cone and a clip's sweep, in orange (screen only)
    for (const d of this.photoDirs) {
      const st = s.stations.find((x) => x.id === d.station);
      const p = st ? this.project(st.at) : null;
      const a = st ? this.bearingAngle(st.at, d.bearing) : null;
      if (!st || !p || a === null) continue;
      const left = this.bearingAngle(st.at, d.bearing - d.half);
      const right = this.bearingAngle(st.at, d.bearing + d.half);
      const half = left !== null && right !== null ? Math.abs(Math.atan2(Math.sin(left - right), Math.cos(left - right))) / 2 : null;
      let wedge: [number, number] | null = null;
      if (d.wedge) {
        // bearings turn clockwise, screen angles counter-clockwise: the sweep runs from the highest bearing's angle on
        const aHi = this.bearingAngle(st.at, d.wedge[1]);
        if (aHi !== null) wedge = [aHi, aHi + ((d.wedge[1] - d.wedge[0]) * Math.PI) / 180];
      }
      drawViewDirection(g, p[0], p[1], { angle: a, len: PHOTO_AIM_PX, half, wedge, mark: null });
    }
    // camera marks beside stations that have photos (drawn even when the station markers are hidden)
    if (this.photoMarks.size) {
      g.save();
      g.lineWidth = 1.4;
      g.strokeStyle = `#${this.theme.accent.getHexString()}`;
      g.fillStyle = `#${this.theme.bg.getHexString()}`;
      for (const st of s.stations) {
        const n = this.photoMarks.get(st.id);
        if (!n) continue;
        const p = this.project(st.at);
        if (!p || p[0] < -20 || p[1] < -20 || p[0] > this.width + 20 || p[1] > this.height + 20) continue;
        drawCameraMark(g, p[0] + PHOTO_MARK_DX, p[1] + PHOTO_MARK_DY, n);
      }
      g.restore();
    }
    if (pxPerM > 3 && this.showLabels) this.drawStationLabels(g, s, css.muted, pxPerM > 1.2);
    // microphone marks beside stations that have voice notes (right of the camera mark where there is one)
    if (this.voiceMarks.size) {
      g.save();
      g.lineWidth = 1.4;
      g.strokeStyle = VOICE_COLOR;
      g.fillStyle = `#${this.theme.bg.getHexString()}`;
      for (const st of s.stations) {
        const n = this.voiceMarks.get(st.id);
        if (!n) continue;
        const p = this.project(st.at);
        if (!p || p[0] < -20 || p[1] < -20 || p[0] > this.width + 60 || p[1] > this.height + 20) continue;
        drawMicMark(g, p[0] + voiceMarkDx(this.hasCameraMark(st.id)), p[1] + VOICE_MARK_DY, n);
      }
      g.restore();
    }
    const seen = this.verticalDrawingVisibility;
    if (this.showProfileSketches && seen > 0) {
      g.save();
      g.globalAlpha = seen;
      this.strokeLines(g, this.profileSketches);
      g.restore();
    }
    this.strokeLines(g, this.displayMapLines());
    this.drawCopy(g);
    for (const r of this.remoteCursors) {
      const q = this.project([r.x, r.y, this.controls.target.z]);
      if (q) drawCursor(g, q[0], q[1], r.name, r.color, r.avatar);
    }
    const editing = this.displayMapLines().find((k) => k.id === this.selectedLine);
    if (editing) {
      const grips = this.gripsOfLine(editing);
      if (grips) drawGrips(g, grips, `#${this.theme.accent.getHexString()}`, `#${this.theme.bg.getHexString()}`, this.hotGrip);
      else drawHandles(g, this.screenPoints(editing).filter((p): p is [number, number] => !!p), `#${this.theme.accent.getHexString()}`, `#${this.theme.bg.getHexString()}`);
    }
    if (this.pickupAt && this.drawTool && !this.liveLine) {
      // the end of an open line the next stroke would carry on from
      g.strokeStyle = `#${this.theme.accent.getHexString()}`;
      g.lineWidth = 2;
      g.beginPath();
      g.arc(this.pickupAt[0], this.pickupAt[1], 9, 0, Math.PI * 2);
      g.stroke();
    }
    const live = this.liveLine;
    if (live && this.drawTool.startsWith('brush-')) {
      // the brush: a wide soft band where it has swept so far
      const px = this.pixelsPerMetreAt([live.pts[0][0], live.pts[0][1], live.z]) ?? 0;
      const pts = live.pts.map((p) => this.project([p[0], p[1], live.z])).filter((p): p is [number, number] => !!p);
      if (pts.length && px > 0) {
        g.save();
        g.strokeStyle = `#${this.theme.accent.getHexString()}`;
        g.fillStyle = g.strokeStyle;
        g.globalAlpha = 0.22;
        g.lineCap = 'round';
        g.lineJoin = 'round';
        g.lineWidth = this.brushRadius * 2 * px;
        g.beginPath();
        pts.forEach((q, i) => (i === 0 ? g.moveTo(q[0], q[1]) : g.lineTo(q[0], q[1])));
        if (pts.length === 1) g.lineTo(pts[0][0] + 0.01, pts[0][1]);
        g.stroke();
        g.globalAlpha = 0.8;
        g.lineWidth = 1.5;
        const last = pts[pts.length - 1];
        g.beginPath();
        g.arc(last[0], last[1], this.brushRadius * px, 0, Math.PI * 2);
        g.stroke();
        g.restore();
      }
    } else if (live && live.pts.length > 1) {
      this.strokeLines(g, [{ id: '', closed: false, kind: this.drawTool || 'sketch', run: '', text: isStampKind(this.drawTool) ? liveWords(this.drawTool, this.drawOptions.label) : undefined, points: live.pts.map((p) => [p[0], p[1], live.z] as [number, number, number]), widths: live.pressure ? live.widths : null }]);
    }
    if (this.eraser.active || this.eraserAt) {
      // the eraser: what it has swept this drag (on the plan it erases in), and its circle at the pointer
      const z = this.controls.target.z;
      const trail = this.eraser.path.map((p) => this.project([p[0], p[1], z])).filter((q): q is [number, number] => !!q);
      const px = this.pixelsPerMetreAt([this.controls.target.x, this.controls.target.y, z]) ?? pxPerM;
      paintEraser(g, trail, this.eraserAt, eraserRadiusPx(px), `#${this.theme.accent.getHexString()}`);
    }
    if (this.showSections) {
      for (const sec of this.sections) {
        const st = this.project(sec.at);
        const { at, px } = this.sectionAnchor(sec);
        if (!at || !px) continue;
        const to = (u: number, v: number): [number, number] => [at[0] + u * px, at[1] - v * px];
        const shell = leaderEnd(st ?? at, glyphCurves(sec.sketches, to));
        if (st) {
          // The leader ties the drawing to its station and stops at the drawing's outer shell.
          g.strokeStyle = css.muted;
          g.lineWidth = 1;
          g.setLineDash([4, 3]);
          g.beginPath();
          g.moveTo(st[0], st[1]);
          g.lineTo(shell.end[0], shell.end[1]);
          g.stroke();
          g.setLineDash([]);
        }
        drawStrokes(g, sec.sketches, to, looks(), 1, '', [[0, 0]]);
        g.fillStyle = css.muted;
        g.textAlign = 'center';
        g.fillText(sec.label, shell.below[0], shell.below[1]);
        g.textAlign = 'left';
      }
    }
    // the legs a just-drawn line hangs on: a soft glow in the highlight colour
    if (this.attachedLegs.length) {
      g.lineCap = 'round';
      g.strokeStyle = `#${this.theme.accent.getHexString()}`;
      g.globalAlpha = 0.25;
      g.lineWidth = 9;
      for (const [from, to] of this.attachedLegs) {
        const a = this.project(from);
        const b = this.project(to);
        if (!a || !b) continue;
        g.beginPath();
        g.moveTo(a[0], a[1]);
        g.lineTo(b[0], b[1]);
        g.stroke();
      }
      g.globalAlpha = 1;
    }
    // the picked leg or splay: a bright line in the theme's highlight colour along it
    for (const shotId of new Set([this.selectedShot, ...this.pickedShots])) {
      if (!shotId) continue;
      const leg = s.legs.find((l) => l.shot === shotId);
      const si = leg ? -1 : s.splay_shots.indexOf(shotId);
      const ends: [[number, number, number], [number, number, number]] | null = leg ? [leg.from, leg.to] : si >= 0 ? [[s.splays[si][0], s.splays[si][1], s.splays[si][2]], [s.splays[si][3], s.splays[si][4], s.splays[si][5]]] : null;
      const a = ends && this.project(ends[0]);
      const b = ends && this.project(ends[1]);
      if (a && b) {
        const hi = `#${this.theme.accent.getHexString()}`;
        g.lineCap = 'round';
        g.strokeStyle = hi;
        g.globalAlpha = 0.3;
        g.lineWidth = 11;
        g.beginPath();
        g.moveTo(a[0], a[1]);
        g.lineTo(b[0], b[1]);
        g.stroke();
        g.globalAlpha = 1;
        g.lineWidth = 3.5;
        g.stroke();
      }
    }
    // a picked station's LRUD dimensions glow with it: they are what its Station tab edits
    const litLrud = new Set([this.selected, ...this.pickedStations]);
    for (const t of s.lrud ?? []) {
      if (!litLrud.has(t.station)) continue;
      const a = this.project(t.from);
      const b = this.project(t.to);
      if (!a || !b) continue;
      g.lineCap = 'round';
      g.strokeStyle = `#${this.theme.accent.getHexString()}`;
      g.globalAlpha = 0.3;
      g.lineWidth = 7;
      g.beginPath();
      g.moveTo(a[0], a[1]);
      g.lineTo(b[0], b[1]);
      g.stroke();
      g.globalAlpha = 1;
      g.lineWidth = 2;
      g.stroke();
    }
    for (const stationId of new Set([this.selected, ...this.pickedStations])) {
      const chosen = stationId ? s.stations.find((st) => st.id === stationId) : undefined;
      const cp = chosen ? this.project(chosen.at) : null;
      if (!cp) continue;
      // the picked station: a filled halo and ring in the theme's highlight colour
      const hi = `#${this.theme.accent.getHexString()}`;
      g.fillStyle = hi;
      g.globalAlpha = 0.28;
      g.beginPath();
      g.arc(cp[0], cp[1], 13, 0, Math.PI * 2);
      g.fill();
      g.globalAlpha = 1;
      g.strokeStyle = hi;
      g.lineWidth = 3;
      g.beginPath();
      g.arc(cp[0], cp[1], 13, 0, Math.PI * 2);
      g.stroke();
      drawStationMarker(g, cp[0], cp[1], !!chosen?.benchmark, 7);
    }
    g.strokeStyle = css.danger;
    g.fillStyle = css.danger;
    g.lineWidth = 1.5;
    for (const k of s.closures) {
      const p = this.project(k.at);
      if (!p) continue;
      g.beginPath();
      g.arc(p[0], p[1], 7, 0, Math.PI * 2);
      g.stroke();
      if (k.percent !== null && pxPerM > 1.2) g.fillText(`loop ${k.percent.toFixed(2)}% off`, p[0] + 10, p[1] + 4); // says what the number is: how far the loop misses itself
    }
    if (this.projection === 'orthographic') {
      const per = metresPer(this.units); // metres in one display unit
      const length = niceNumber(110 / pxPerM / per);
      const metres = length * per;
      g.strokeStyle = css.text;
      g.fillStyle = css.text;
      g.lineWidth = 2;
      g.beginPath();
      const base = this.height - 18 - this.bottomInset;
      g.moveTo(16, base);
      g.lineTo(16 + metres * pxPerM, base);
      g.stroke();
      g.fillText(`${length} ${unitName(this.units)}`, 16, base - 6);
    }
    this.paintLeg(g);
    // Object snap: what a pick here would land on, the guides, the markers and the aperture.
    // A finger that has left the phone points at nothing: no marker or tip stays behind.
    if (this.cursorPx && this.wantsPoint() && snapping() && (!phone.on || this.fingers.size > 0)) {
      const at = drawSnap(g, snap.result, snap.session, { cursor: this.cursorPx, aperture: snap.settings.aperture, width: this.width, project: (p) => this.project(p), prefs: snap.prefs, overrideName: overrideName(), tab: snap.tab });
      drawAperture(g, at, snap.settings.aperture);
    }
  }

  dispose() {
    cancelAnimationFrame(this.pending);
    cancelAnimationFrame(this.anim);
    this.controls.dispose();
    this.renderer.dispose();
  }
}

/** Whether a point is inside a closed outline (even-odd). */
function insideOutline(poly: [number, number][], x: number, y: number): boolean {
  let inside = false;
  for (let i = 0, j = poly.length - 1; i < poly.length; j = i++) {
    const [xi, yi] = poly[i];
    const [xj, yj] = poly[j];
    if (yi > y !== yj > y && x < ((xj - xi) * (y - yi)) / (yj - yi) + xi) inside = !inside;
  }
  return inside;
}

/** Where a passage name's words are typed (spec W1): from the curve's left end, level, at its words' size on screen. */
function nameEditSpot(pts: [number, number][], size: number): { x: number; y: number; size: number; angle: number } | null {
  if (pts.length < 2) return null;
  const a = pts[0];
  const b = pts[pts.length - 1];
  const left = b[0] < a[0] ? b : a;
  return { x: left[0], y: left[1], size, angle: 0 };
}
