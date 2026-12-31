// Read-only mode for the engine: while the account is locked (an offline pass over 30 days old), every call
// that would change the cave (or replace it) is refused here, whatever part of the interface tried it. This is
// the guarantee: nothing done while locked reaches the cave.
//
// Every method of `engine` is listed below as one that reads or one that writes. A test
// (`tests/readonly.check.ts`) fails when a method of `engine` is in neither list, so a new engine call
// has to be classified when it is added.

/** Engine calls that change or replace the open cave. */
export const WRITES: readonly string[] = [
  'setRoomId',
  'repairPutBack', // puts staged repairs into the cave
  'setCaveName',
  'openDemo',
  'setShot',
  'setStationWalls',
  'setStationNote',
  'setStationBenchmark',
  'setStationMark',
  'notebookSetReading',
  'notebookSetWalls',
  'notebookSetNote',
  'notebookSetTripField',
  'notebookSetDeclination',
  'notebookAddShot',
  'notebookRemoveShot',
  'notebookRenameStation',
  'renameStation',
  'setStationStatus',
  'setStationAssigned',
  'setShotClass',
  'moveShotToTrip',
  'setLineTrip',
  'notebookNewTrip',
  'savePattern',
  'removePattern',
  'pasteLines',
  'editLeader',
  // The in-cave survey: every call that can put a shot (or a wall, or an undo) into the cave.
  'surveyConnect',
  'surveyFrame',
  'surveyFlushLink',
  'surveyDisconnect',
  'surveySimStation',
  'surveySettleNow',
  'surveyAccept',
  'surveyAddStored',
  'surveyUndoLast',
  'surveySetStandingWall',
  'surveyStartSweep',
  'surveySimSweepShot',
  'surveySimShot',
  'scanAddAnchor',
  'scanRemoveAnchor',
  'scanSetMode',
  'scanSetTrim',
  'scanSetLook',
  'sketchAdd',
  'sketchRemove',
  'sketchSetKind',
  'sketchSetPin',
  'sketchRemovePin',
  'sketchSetWall',
  'sketchSetFit',
  'sketchSetTurn',
  'sketchSetDone',
  'sketchKeep',
  'sketchSetLook',
  'scanSetComplete',
  'scanSetHidden',
  'scanSetFoldersOff',
  'newCave',
  'openDxf',
  'importSurvey',
  'importFolder',
  'importTopodroid',
  'openNative',
  'addSectionSketch',
  'placeSection',
  'addMapLine',
  'editLine',
  'setLineClosed',
  'setLineKind',
  'setLineText',
  'setLineNote',
  'setStationTeamNote',
  'setScanNote',
  'editLineText',
  'setLineFlip',
  'setLineStraight',
  'commitLine',
  'setLineStyle',
  'setDrawingScale',
  'sheetPut',
  'sheetRemove',
  'sheetNew',
  'sheetGenerate',
  'sheetGenerateSections',
  'sheetSetValues',
  'sheetSetFrame',
  'sheetSetFrameIn',
  'sheetHideExcept',
  'sheetRemoveOverrides',
  'sheetSetPiece',
  'sheetSet',
  'sheetUnband', // grows an old sheet's banded main frame once, on no history
  'sheetSetTitle',
  'sheetGridSetTitle',
  'sheetRemoveFrames',
  'sheetGridSet',
  'sheetRemoveGroup',
  'sheetAddProfile',
  'sheetAddInset',
  'setHalo',
  'haloAdopt',
  // the Map Style (sheets): kinds' looks, the paper, presets, and a line's own look
  'setKindLook',
  'clearKindLook',
  'setPaper',
  'applyPreset',
  'applyOwnPreset',
  'setLineLookIn',
  'copyItemLook',
  'itemLookToLayer',
  'setSheetLook',
  'setPageLook',
  'geoSetLocation',
  'geoAddEntrance',
  'restoreToOps',
  'notebookRemoveTrip',
  'surfaceCommit',
  'setContourInterval',
  'deleteLine',
  'eraseLines',
  'addSketch',
  'undo',
  'redo',
  'fixHoppedLines',
  'reanchorLine',
  'reattachLine',
  'deleteHiddenDrawings',
  'scanKeepMatches',
  'photoAdd',
  'photoRetake',
  'photoMove',
  'setPhotoCaption',
  'photoRemove',
  'noteAdd',
  'measureAdd',
  'setMeasureLabel',
  'measureRemove',
  'noteRerecord',
  'noteMove',
  'setNoteTitle',
  'setNoteText',
  'noteRemove',
  'tripAddMember',
  'tripAddCaver',
  'bringIn', // brings another cave in and records the person's own step (ties, renames)
  'bringInAgain', // a later file of a cave brought in: its changes and, when needed, a step of renames
  'tripRemoveMember',
  'tripSetRole',
  'tripSetDraws',
  'notebookReviseShot',
  'caverRename',
  'setCaverNote',
  'caverMerge',
  'tripSetPrefix',
  'tripSetStart',
  'photoSetBy',
  'noteSetBy',
  'noteSetByName',
  // a photo's, clip's or voice note's settings (spec 2026-12-14-media-registry)
  'photoSetTrip',
  'photoSetTaken',
  'photoTurnHeading',
  'photoSetHeadingTurn',
  'photoSetHeadingGiven',
  'photoTurnTilt',
  'photoSetTiltTurn',
  'photoSetTiltGiven',
  'photoSetTrim',
  'photoSetPoster',
  'photoSetMute',
  'noteSetTrip',
  'noteSetRecorded',
  'setNoteLanguage',
  // layers: switches, names, looks, moves, groups, states, isolate and trips' switches
  'layerSet',
  'layerNewFrom',
  'layerMove',
  'layerDelete',
  'layerGroupNew',
  'layerGroupRename',
  'layerGroupDelete',
  'layerFile',
  'layerStateSave',
  'layerStateApply',
  'layerStateDelete',
  'layerStateRename',
  'layerStateImport',
  'layerIsolate',
  'layerUnisolate',
  'tripSwitch',
  'tripLayerSwitch',
];

/** Engine calls that only look. (`syncLoad` and `syncApply` are here on purpose: they are how a cave's edits
 *  arrive from the server, and nothing a person does can call them.) */
export const READS: readonly string[] = [
  'version',
  'geoStatus',
  'docSerial',
  'caveId',
  'recoverImage',
  // the repair bench only stages: nothing reaches the cave until repairPutBack
  'repairSection',
  'repairOpen',
  'repairTryHash',
  'repairFromCopy',
  'repairFromOps',
  'repairAct',
  'repairClear',
  'repairPlan',
  'damagePlan',
  'enginePanic',
  'geoEntranceXyz',
  'notebookTripRemoval', // what removing a trip would take (a plan; nothing is changed)
  'previewOfOps', // a picture of an earlier version, built apart from the open cave
  'editGroup', // only runs what it is given: the changes inside are refused one by one
  'surfacePlan',
  'surfacePlanForRecord',
  'surfaceGround',
  'surfaceLayers',
  'surfaceTerrain',
  'surfacePick',
  'log',
  'events',
  'clear',
  'fills',
  'fillMarks',
  'drawingScale',
  'halo',
  'mapStyle',
  'mapStyleParts',
  'sheetLook',
  'pageLook',
  'sheetLegend',
  'sheetNoPlot',
  'sheetSurveyWithout',
  'sheetPassageWithout',
  'sheetBandWithout',
  'sheetFrameFamilies',
  'sheetsList',
  'sheetRender',
  'sheetTitleValues',
  'sheetGenParams',
  'roomId',
  'linetypes',
  'symbols',
  'stationRows',
  'stationDetail',
  'shotDetail',
  'shotDetails',
  'notebookTrips',
  'notebookPage',
  'tripDetail',
  'patternLibrary',
  'motifFromDrawing',
  'checkPattern',
  'linePatternMarks',
  'linePatternMarksNamed',
  'fillPatternMarks',
  'fillPatternMarksNamed',
  'lastAddedId',
  // Object snap only chooses a point: it never changes the cave.
  'snapCatalog',
  'snapPick',
  'snapCommit',
  'snapAcquire',
  'snapOnePick',
  'snapCancel',
  'snapLastPoint',
  'snapAlong',
  // The in-cave survey's view state (where the surveyor stands, held readings), the instrument catalog and the sketchpad geometry change nothing in the cave.
  'surveySyncTrip',
  'surveySnapshot',
  'surveyLinkDown',
  'surveySetMode',
  'surveySetBacksights',
  'surveySetAuto',
  'surveySkipBacksight',
  'surveyNextStation',
  'surveyPreviousStation',
  'surveySetNames',
  'surveyTypedShot',
  'surveyDiscard',
  'surveyDiscardStored',
  'surveyMemoryDone',
  'surveyArmFeature',
  'surveyCancelFeature',
  'surveyFinishSweep',
  'surveySetSweepKind',
  'surveySetStandard',
  'surveySetAccuracy',
  'surveyCalibrationStart',
  'surveyCalibrationStop',
  'surveyCalibrationResetGroup',
  'surveySimCalibrationShot',
  'readPat',
  'brushOutlines',
  'instrumentCatalog',
  'instrumentIdentify',
  'sketchSource',
  'sketchViews',
  'sketchAnchor',
  'sketchPlace',
  'scanPageTrips',
  'scanHolder',
  'scanKeptPages',
  'scanPlacements', 'scanProfilePlacements',
  'sketchList', 'sketchTry', 'sketchView',
  'scanLook',
  'scanViewStations',
  'scanAlignment',
  'scanTrim',
  'scanCompleted',
  'scanNote',
  'scanHidden',
  'scanFoldersOff',
  'shelfSummary',
  'shelfSummarize',
  'shelfSummarizeDemo',
  'shelfSummarizeNative',
  'folderName',
  'folderPlan',
  'roomIdOfNative',
  'revision',
  'syncOutbox',
  'syncApply',
  'syncSnapshot',
  'syncLoad',
  'mergeImage', // brings another copy's edits into the open cave
  'mergeCopy', // brings a sync file's changes into the open cave, as mergeImage
  'checkIssues',
  'bringInPreview', // works out what a bring-in would do; changes nothing
  'foldIdsOf',
  'holdsAllOf',
  'syncLoadImage', // opening a cave file replaces the cave; the offline-lock check is on the open path, as for syncLoad
  'setIdentity',
  'fileImage',
  'imageOps',
  'verifyImage',
  'scene',
  'shading',
  'saveDxf',
  'surveyFormats',
  'exportSurvey',
  'saveNative',
  'sectionStations',
  'sectionAt',
  'mapSections',
  'mapProfileSketches',
  'sheetOptions',
  'sheetPlan',
  'ornament',
  'flippedLines',
  'lineInfo',
  'mapLines',
  'drawTools',
  'drawToolGroups',
  'palette',
  'profileRuns',
  'profileBand',
  'profileAxes',
  'passageMesh',
  'sheetPassage',
  'editState',
  'hoppedLines',
  'mapLineLevel',
  'hiddenDrawings',
  'photoList',
  'photoViewDirections',
  'photoNew', // a fresh id only: nothing is written
  'photoRetakePath',
  'noteList',
  'noteNew', // a fresh id only: nothing is written
  'noteRerecordPath',
  'depthLoad', // loading a file into the engine changes no cave
  'depthFrame',
  'depthMeasure',
  'depthDrop',
  'measureList',
  'clipPlace',
  'depthFrameIndex',
  'depthWarp',
  'clipCloud',
  'clipCloudFaint',
  'stationClipWalls',
  'clipSnap',
  'clipPath',
  'clipPoseTrack',
  'stationNeighbours',
  'passageBearing',
  // a trip's team, the Cavers list and the prefix check only read the cave
  'tripTeam',
  'caverList',
  'tripPrefixClashes',
  'tripNextPrefix',
  'photoByList',
  'tripPhotographer',
  'noteByList',
  'layersList',
  'layerGroups',
  'layerStates',
  'layerStateExport',
  'layersTrips',
  'layerMoveTargets',
  'tripLayers',
  'layersOf',
  'layerThings',
];

/** Whether the engine refuses writes, and what it says. The account locks it (`setAccountLock`) while the
 *  offline pass is too old to keep editing. `on` is what the engine checks. */
export const readOnly = {
  on: false,
  why: '',
};

/** The account's lock: on while the offline pass is too old to keep editing. */
export function setAccountLock(on: boolean, why = ''): void {
  readOnly.on = on;
  readOnly.why = why;
}

/** The watcher's lock: on while the open cave is one this member only watches (a guest's Watcher seat). It refuses
 *  every change to that cave, but not opening or making another (those replace the cave and end the watching). */
export const watchLock = {
  on: false,
  why: "You're watching this cave: you can look but not change it.",
};

/** The writes a watcher may still make: each replaces the open cave with another one. */
export const REPLACES: readonly string[] = ['setRoomId', 'openDemo', 'newCave', 'openDxf', 'importSurvey', 'importFolder', 'importTopodroid', 'openNative'];

/** Turns the watcher's lock on or off. */
export function setWatchLock(on: boolean): void {
  watchLock.on = on;
}

/**
 * The file's lock: the open cave came from a file that a newer CaveCAD saved and that this version may read but not
 * change (its `min_writer` is above this version). It holds for that cave only, named by the engine's `docSerial` at the
 * moment it was opened, so opening or starting another cave ends it by itself.
 */
export const fileLock = { serial: -1, why: '' };

/** Locks the cave open now (`serial` is the engine's `docSerial`), or with an empty `why` takes the lock off. */
export function setFileLock(serial: number, why: string): void {
  fileLock.serial = why ? serial : -1;
  fileLock.why = why;
}

/** Why the cave with this `docSerial` may not be changed or saved here, or '' when it may. */
export function fileLockedWhy(serial: number): string {
  return fileLock.why && fileLock.serial === serial ? `This cave is read-only here: ${fileLock.why}.` : '';
}

/**
 * The engine stopped: a call into it ended in a trap (a Rust panic). After that the open cave cannot be relied on (an edit
 * may be half made, and the engine may refuse every later call), so nothing more is written into it or saved from it; what
 * was saved before stays as it is. `message` is what the engine said, '' while it is running.
 */
export const fault = { message: '' };
let faultHeard: (message: string) => void = () => {};

/** Where the app hears that the engine stopped (once, with what it said), so it can tell the person. */
export function onEngineFault(hear: (message: string) => void): void {
  faultHeard = hear;
  if (fault.message) hear(fault.message);
}

/** What a write is told once the engine has stopped. */
export const FAULT_WHY = 'CaveCAD has stopped working on this cave. Reload the page: everything up to the last save is kept.';

const isTrap = (e: unknown): boolean => typeof WebAssembly !== 'undefined' && e instanceof WebAssembly.RuntimeError;

function noteFault(target: object, e: unknown): void {
  if (fault.message) return;
  let said = '';
  try {
    const words = (target as { enginePanic?: () => string }).enginePanic;
    said = typeof words === 'function' ? words() : '';
  } catch {
    /* the engine cannot even say */
  }
  fault.message = said || (e instanceof Error ? e.message : String(e)) || 'unknown';
  faultHeard(fault.message);
}

const writes = new Set(WRITES);
const replaces = new Set(REPLACES);
/** What a cave locked by its file still allows: replacing it with another cave (not giving this one a room). */
const fileReplaces = new Set(REPLACES.filter((n) => n !== 'setRoomId'));

/** What a refused call gives back, in the shape its caller expects. */
function refusal(name: string, why: string): unknown {
  if (name === 'undo' || name === 'redo') return false;
  if (name === 'openDxf' || name === 'importSurvey' || name === 'importFolder' || name === 'importTopodroid') return { ok: false, message: why, warnings: [] as string[] };
  return `error: ${why}`;
}

/** Why a write is refused now, or '' when it may go ahead. `serial` is the open cave's `docSerial`. */
function refusedWhy(name: string, serial: number): string {
  if (fault.message) return FAULT_WHY;
  if (readOnly.on) return readOnly.why || 'This cave is read-only.';
  if (watchLock.on && !replaces.has(name)) return watchLock.why;
  if (!fileReplaces.has(name)) return fileLockedWhy(serial);
  return '';
}

/**
 * Wraps the engine so that, while `readOnly.on` (or the watcher's lock, or the file's), writes are refused. Reads pass
 * through. Every call is also watched for a trap: the first one is reported (`onEngineFault`) and from then on writes are
 * refused; the error itself still reaches the caller.
 */
export function guardEngine<T extends object>(raw: T): T {
  const wrapped = new Map<string, unknown>();
  const serialOf = (target: T): number => {
    const f = (target as { docSerial?: () => number }).docSerial;
    return typeof f === 'function' ? f() : -2;
  };
  return new Proxy(raw, {
    get(target, prop, receiver) {
      const value = Reflect.get(target, prop, receiver);
      if (typeof prop !== 'string' || typeof value !== 'function') return value;
      let fn = wrapped.get(prop);
      if (!fn) {
        const call = value as (...a: unknown[]) => unknown;
        const isWrite = writes.has(prop);
        fn = (...args: unknown[]) => {
          try {
            if (isWrite) {
              const why = refusedWhy(prop, fault.message ? -2 : serialOf(target));
              if (why) return refusal(prop, why);
            }
            return call(...args);
          } catch (e) {
            if (isTrap(e)) noteFault(target, e);
            throw e;
          }
        };
        wrapped.set(prop, fn);
      }
      return fn;
    },
  });
}
