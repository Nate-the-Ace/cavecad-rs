// Loads the Rust engine (WASM) once and re-exports the few calls the UI uses.
import type { FillDef as PatternFillDef, LineDef, Motif, PatternKind, PatternLibrary, PatternMarks, Prim } from './patterns';
import init, { start, log, console_events, console_clear, engine_version, open_demo, scene, profile_runs, profile_band, profile_band_view, add_profile_sketch, undo, redo, edit_state, passage_mesh, shading, palette, open_dxf, save_dxf, section_stations, section_at, add_section_sketch, map_sections, place_section, map_profile_sketches, add_map_line, paste_lines, last_added_id, map_lines, draw_tools, edit_line, edit_leader, delete_line, set_line_closed, set_line_kind, line_info, set_line_flip, set_line_straight, set_line_style, drawing_scale, set_drawing_scale, room_id, set_room_id, linetypes, pattern_library, motif_from_drawing, save_pattern, remove_pattern, check_pattern, line_pattern_marks, fill_pattern_marks, line_pattern_marks_named, fill_pattern_marks_named, set_line_text, edit_line_text, ornament, callout, sheet_options, sheet_plan, flipped_lines, revision, station_rows, set_station_mark, station_detail, shot_detail, shot_details, set_shot, set_station_walls, set_station_note, set_station_benchmark, symbols, fills, fill_marks, draw_tool_groups, sync_outbox, sync_apply, sync_snapshot, sync_load, notebook_trips, notebook_page, notebook_set_reading, notebook_set_walls, notebook_set_note, notebook_set_trip_field, notebook_set_declination, notebook_add_shot, notebook_remove_shot, notebook_rename_station, notebook_new_trip, notebook_remove_trip, notebook_trip_removal, trip_detail, trip_team, caver_list, trip_add_member, trip_add_caver, trip_remove_member, trip_set_role, caver_rename, caver_set_note, caver_merge, trip_set_prefix, trip_set_start, trip_prefix_clashes, trip_next_prefix, photo_by_list, photo_set_by, trip_photographer, note_by_list, note_set_by, note_set_by_name, scan_page_trips, scan_holder, scan_kept_pages, scan_placements, scan_profile_placements, scan_alignment, scan_add_anchor, scan_remove_anchor, scan_set_mode, scan_trim, scan_set_trim, scan_look, scan_set_look, sketch_list, sketch_try, sketch_view, sketch_add, sketch_remove, sketch_set_kind, sketch_set_pin, sketch_remove_pin, sketch_set_wall, sketch_set_fit, sketch_set_turn, sketch_set_done, sketch_keep, sketch_set_look, scan_view_stations, new_cave, scan_completed, scan_set_complete, scan_hidden, scan_set_hidden, scan_folders_off, scan_set_folders_off, shelf_summary, shelf_summarize, shelf_summarize_demo, shelf_summarize_native, folder_name, folder_plan, room_id_of_native, survey_sync_trip, survey_snapshot, survey_connect, survey_frame, survey_flush_link, survey_disconnect, survey_link_down, survey_sim_station, survey_settle_now, survey_accept, survey_discard, survey_memory_done, survey_add_stored, survey_discard_stored, survey_arm_feature, survey_cancel_feature, survey_undo_last, survey_set_mode, survey_set_backsights, survey_set_auto, survey_skip_backsight, survey_next_station, survey_set_names, survey_set_standing_wall, survey_start_sweep, survey_finish_sweep, survey_set_sweep_kind, survey_sim_sweep_shot, survey_set_standard, survey_previous_station, survey_sim_shot, survey_set_accuracy, survey_calibration_start, survey_calibration_stop, survey_calibration_reset_group, survey_sim_calibration_shot, instrument_catalog, instrument_identify, sketch_source, sketch_views, sketch_anchor, sketch_place, snap_pick, snap_commit, snap_session, snap_along, snap_catalog, survey_formats, import_survey, import_folder, import_topodroid, export_survey, geo_status, geo_set_location, surface_plan, surface_plan_for_record, surface_ground, surface_commit, set_contour_interval, surface_layers, surface_terrain, surface_pick, doc_serial, geo_entrance_xyz, geo_add_entrance, begin_edit_group, end_edit_group, restore_to_ops, preview_of_ops, map_line_level, reanchor_line, hopped_lines, fix_hopped_lines, hidden_drawings, delete_hidden_drawings, scan_keep_matches, erase_lines, brush_outlines, sheets_list, sheet_put, sheet_remove, sheet_new, sheet_render, sheet_title_values, sheet_gen_params, sheet_generate, sheet_generate_sections, sheet_set_values, read_pat, reattach_line, oplog_schema, oplog_format_version, oplog_pack, oplog_unpack, oplog_heal, set_identity, file_image, sync_load_image, oplog_image_ops, oplog_verify_image, merge_image, file_cave_id, check_issues, merge_image_report, bring_in_preview, bring_in, bring_in_again, fold_ids_of_image, holds_all_of_image, engine_panic, recover_image, damage_plan, set_cave_name, repair_section, repair_try_hash, repair_from_copy, repair_from_ops, repair_act, repair_clear, repair_plan, repair_put_back, repair_open, set_line_note, set_station_team_note, scan_note, scan_set_note, profile_axes, x1fw_inspect, x1fw_hello_frame, x1fw_hello_answer, x1fw_begin, x1fw_bytes, x1fw_timeout, x1fw_progress, photo_list, photo_add, photo_retake, photo_move, photo_set_caption, photo_remove, photo_view_directions, photo_new, photo_retake_path, note_list, note_add, note_rerecord, note_new, note_rerecord_path, depth_load, depth_frame, depth_frame_index, depth_warp, depth_measure, depth_drop, measure_add, measure_list, measure_set_label, measure_remove, clip_place, clip_cloud, clip_cloud_faint, clip_snap, clip_path, clip_pose_track, station_clip_walls, station_neighbours, passage_bearing_at, note_move, note_set_title, note_set_text, note_remove, photo_set_trip, photo_set_taken, photo_turn_heading, photo_set_heading_turn, photo_set_heading_given, photo_turn_tilt, photo_set_tilt_turn, photo_set_tilt_given, photo_set_trim, photo_set_poster, photo_set_mute, note_set_trip, note_set_recorded, note_set_language, rename_station, set_station_status, set_station_assigned, set_shot_class, move_shot_to_trip, set_line_trip, sheet_set_frame, sheet_set, sheet_set_title, sheet_grid_set_title, sheet_remove_frames, sheet_grid_set, sheet_remove_group, halo, set_halo, halo_adopt, map_style, map_style_parts, set_kind_look, clear_kind_look, set_paper, apply_preset, apply_own_preset, set_line_look_in, layer_looks } from '../wasm/cave_wasm.js';
import { sheet_unband } from '../wasm/cave_wasm.js';
import { sheet_passage } from '../wasm/cave_wasm.js';
import { sheet_set_piece } from '../wasm/cave_wasm.js';
import { sheet_look, set_sheet_look } from '../wasm/cave_wasm.js';
import { page_look, set_page_look, sheet_add_profile, sheet_add_inset, sheet_legend } from '../wasm/cave_wasm.js';
import { sheet_hide_except, sheet_remove_overrides, sheet_set_frame_in, sheet_noplot, sheet_frame_families, sheet_survey_without, sheet_passage_without, sheet_band_without } from '../wasm/cave_wasm.js';
import type { FrameLayer, NoPlot } from './frame-layers';
import { copy_item_look } from '../wasm/cave_wasm.js';
import { layers_list, layer_set, layer_new_from, layer_move, layer_delete, layer_groups, layer_group_new, layer_group_rename, layer_group_delete, layer_file, layer_states, layer_state_save, layer_state_apply, layer_state_delete, layer_state_rename, layer_state_export, layer_state_import, layers_trips, layer_move_targets, layer_isolate, layer_unisolate, trip_layers, trip_switch, trip_layer_switch, layers_of, layer_things, item_look_to_layer } from '../wasm/cave_wasm.js';
import { trip_set_draws, notebook_revise_shot, survey_typed_shot } from '../wasm/cave_wasm.js';
import { wireCaveDb } from './cavedb-browser';
import { NOT_THIS_CAVE, type CaveIssue, type Touched } from './handoff';

// the cave file: SQLite in the browser, rows made by the engine
wireCaveDb({ schema: () => oplog_schema(), formatVersion: () => oplog_format_version(), pack: (b) => oplog_pack(b), unpack: (b) => oplog_unpack(b), heal: (b) => oplog_heal(b) });

/** An X1 update file, checked (or why not). */
export type X1FwImage = { version?: string; built?: number; bytes?: number; packets?: number; warnings?: string[]; error?: string };
/** One step of an X1 flash: bytes to send and how long to wait, done, or failed. */
export type X1FwStep = { send?: number[]; wait_ms?: number; done?: boolean; failed?: string; app_untouched?: boolean };

import { setInkPalette, setLayerLooks } from './ink';
import { matchLayer } from './layer-props';
import { setOrnamentSource } from './section-glyph';
import { setPatternSource } from './pattern-draw';
import { setCalloutSource, setSymbolCatalogue, type SymbolDef } from './symbols';
import type { Warp } from './scan-warp';
import { setFillSource, type FillDef, type Marks } from './fills';
import { guardEngine } from './readonly';
import type { EraseResult } from './erase';
import type { StationRow } from './station-table';
import type { Lrud, NotebookPage, TripChoice, TripDetail } from './notebook';
import type { Catalog, Identified, Step } from './survey-types';
import type { InkRole } from './ink-colors';
export type { InkRole } from './ink-colors';
import type { Anchored, Mark, SketchSource, SketchViews } from './sketch-types';
import type { SnapAcquired, SnapCatalog, SnapGuide, SnapMode, SnapOutcome, SnapResult, SnapScene, SnapSession, SnapSettings, V3 } from './snap-types';

// Surface Data and the entrance location (cave-wasm/src/geo.rs). Coordinates stay on this screen: never log them.
export interface GeoLocation { station: string; lat: number; lon: number; ground_m?: number; source: string }
export interface SurfaceRecord { zone: number; bounds: { xmin: number; ymin: number; xmax: number; ymax: number }; photo?: [number, number]; elevation?: [number, number]; for_at: { lat: number; lon: number }; fetched: string }
export interface GeoStatus {
  location: GeoLocation | null;
  surface: SurfaceRecord | null;
  candidate: { kind: 'stored' } | { kind: 'imported'; station: string; lat: number; lon: number } | { kind: 'ask'; station: string | null };
  interval_m: number | null;
  stations: { id: string; label: string }[];
}
export interface SurfacePlan { zone: number; bounds: SurfaceRecord['bounds']; for_at: { lat: number; lon: number }; photo?: { w: number; h: number; url: string }; elevation?: { w: number; h: number; url: string } }
export interface SurfaceContour { level: number; major: boolean; closed: boolean; xyz: number[] }
export interface SurfaceLayers { photo_matrix: number[] | null; photo_size: [number, number] | null; contours: SurfaceContour[]; stale: boolean }

/** A panel's undo history. `cave` is the bring-in's: no panel undoes it. */
export type Scope = 'profile' | 'section' | 'map' | 'stations' | 'notebook' | 'scans' | 'settings' | 'sheets' | 'photos' | 'notes' | 'cavers' | 'layers' | 'cave';
/** A resolved look as the engine sends it (the palette's parts: crates/cave-wasm `style::look_parts`). */
export type LayerLookParts = { color: string; mm: number; weight: number; opacity: number; linetype: string; pattern: number[]; mask: boolean; maskScale: number; font: string; italic: boolean; case: string; spacing: number; sizePt: number; taperMm: number };
/** One row of the layer list (crates/cave-wasm `layers_list`): a layer with something on it, or a drawing the survey makes (`count` 0); `kinds`: the kinds of the things on it. */
/** A listed layer: `name` is what it reads inside its view's group (`Wall`), `full` everywhere else (`Profile wall`);
 *  `plane` the view its things are drawn in (null: a survey or media layer, shared by every view). */
export type LayerRow = { id: string; name: string; full: string; plane: LayerPlane | null; kind: string | null; own: boolean; count: number; show: boolean; lock: boolean; plot: boolean; note: string; groups: string[]; isolated: boolean; look: LayerLookParts | null; kinds: string[] };
/** One layer group (`layer_groups`); `parent` null at the top, `default` for the catalogue's groups. */
/** The view a drawn thing (and its layers) belongs to. */
export type LayerPlane = 'plan' | 'profile' | 'section';
/** A layer group; `plane` is set on the Plan, Profile and Sections groups and their default groups. */
export type LayerGroupRow = { id: string; name: string; parent: string | null; default: boolean; plane?: LayerPlane | null };
/** One saved layer state (`layer_states`): `layers` is how many layers it records. */
export type LayerStateRow = { id: string; name: string; layers: number };
/** A trip on one layer (`trip_layers`): how many of the trip's things are on it, and its switches. */
export type TripLayerRow = { layer: string; name: string; count: number; show: boolean; lock: boolean; plot: boolean };
/** A trip's switches and its layers (`trip_layers`). */
export type TripLayers = { show: boolean; lock: boolean; plot: boolean; layers: TripLayerRow[] };
/** What a layer edit can set: a switch, the name or note, or a look part. */
export type LayerPart = 'show' | 'lock' | 'plot' | 'name' | 'note' | 'color' | 'weight' | 'linetype' | 'opacity' | 'mask' | 'maskscale' | 'font' | 'italic' | 'case' | 'spacing' | 'size' | 'taper';
/** A switch of a trip or a trip on a layer. */
export type TripSwitch = 'show' | 'lock' | 'plot';
/** One tie of a bring-in (crates/cave-fold `Tie`): their station is the same place as yours (ids as text). */
export type BringInTie = { theirs: string; yours: string };
/** What the person chose in the bring-in window (crates/cave-fold `Choices`); `prefix` '' keeps both names. */
export type BringInChoices = { cave_id: string; cave_name: string; from_device: string; ties: BringInTie[]; prefix: string };
/** One thing the two caves disagree on (crates/cave-fold `Clash`). */
export type BringInClash =
  | { clash: 'name-clash'; labels: string[]; left: string[] }
  | { clash: 'setting-differs'; key: string; yours: string; theirs: string }
  | { clash: 'pattern-differs'; kind: string; name: string }
  | { clash: 'label-only'; entity: string; label: string; station: string | null }
  | { clash: 'same-caver'; name: string };
/** What a bring-in would do (crates/cave-fold `Preview`); lengths in metres. */
export type BringInPreview = {
  counts: { stations: number; legs: number; splays: number; trips: number; cavers: number; photos: number; clips: number; voice_notes: number; features: number; symbols: number };
  suggested: BringInTie[];
  clashes: BringInClash[];
  needs_tie: boolean;
  loops: { misfit: number; length: number }[];
  next_prefix: string;
  positions: { id: string; x: number; y: number; theirs: boolean; label: string }[];
  /** The two caves share ids that must not be shared (both imported from files): it cannot come in. */
  needs_new_ids: boolean;
  /** Why, in a sentence, when `needs_new_ids`. */
  new_ids_note: string;
};
/** One person on a trip (crates/cave-team `Member`); `written` is a name only written on the trip so far (no caver yet). */
export interface TeamMember {
  id: string;
  caver: string;
  name: string;
  role: string;
  /** The views they draw on the trip's phones in cave mode (`plan,profile,section`, comma-separated), or ''. */
  draws: string;
  written: boolean;
}
/** One person in the Cavers list (crates/cave-team `Contributor`): a caver of this cave, or (`id` null) someone who only edited it. */
export interface CaverRow {
  id: string | null;
  name: string;
  note: string;
  trips: number;
  first: string;
  last: string;
  /** The roles they had on trips (instruments, book, sketch, point, or typed). */
  roles: string[];
  edited: boolean;
  /** A caver whose name looks like a slip of this one's (crates/cave-team `looks_alike`): offer "like …? · Merge". */
  like: string | null;
  like_name: string;
}
/** Which way a photo looks in the three views (crates/cave-photo `ViewDirection`). */
export interface ViewDirection { map: number | null; profile: number | null; profile_len: number; section: [number, number] | null; along: number | null }
/** One station photo (crates/cave-photo `PhotoInfo`). */
export interface PhotoInfo {
  id: string;
  /** Where the picture is in the package: `images/<id>.<ext>`. */
  path: string;
  /** The station it is at, or null while it waits for one (or its station is gone). */
  station: string | null;
  /** That station's label, or the label it waits for. */
  station_label: string;
  waiting: boolean;
  caption: string;
  /** Degrees magnetic as measured, or null. */
  heading: number | null;
  /** The heading shown: with the declination at its station. */
  shown_heading: number | null;
  /** The declination added for the heading shown, or null when none is known. */
  declination: number | null;
  /** The trip it was taken on, or null. */
  trip: string | null;
  /** Who took it (a caver id; crates/cave-team `photo_by`), or null. */
  by: string | null;
  /** Their name, or ''. */
  by_name: string;
  /** A clip's length in seconds; null for a still. */
  seconds: number | null;
  tilt: number | null;
  taken_at: string;
  sha: string;
  size: number;
  /** A person's correction of the measured heading, degrees (0: none). */
  heading_turn: number;
  /** A heading typed for a photo with no reading, degrees magnetic, or null. */
  heading_given: number | null;
  /** A person's correction of the measured tilt, degrees (0: none). */
  tilt_turn: number;
  /** A tilt typed for a photo with no reading, or null. */
  tilt_given: number | null;
  /** The tilt shown: the reading with its correction, or the one typed. */
  shown_tilt: number | null;
  /** A clip's trim start and end as set (null: the clip's own), and its poster frame as set (null: the middle). */
  trim_in: number | null;
  trim_out: number | null;
  poster: number | null;
  /** The part of a clip that plays, [in, out] seconds; null for a still. */
  span: [number, number] | null;
  /** The poster frame shown; null for a still. */
  poster_at: number | null;
  /** The clip plays without sound (playback only). */
  mute: boolean;
}
/** What adding a photo needs (`station`: a station id, or '' to use `label`, the station stood at; `trip`: the session's trip, or '' for the trip that reached the station). */
export interface NewPhoto { id?: string; ext: string; sha: string; size: number; station: string; label: string; trip: string; caption: string; heading: number | null; tilt: number | null; taken_at: string; seconds: number | null }
/** One voice note (crates/cave-voice `NoteInfo`). */
export interface VoiceNoteInfo {
  id: string;
  /** Where the recording is in the package: `audio/<id>.<ext>`. */
  path: string;
  /** The station it is at, or null while it waits for one (or its station is gone). */
  station: string | null;
  /** That station's label, or the label it waits for. */
  station_label: string;
  waiting: boolean;
  /** The title ('' when none: shown as "Voice note"). */
  title: string;
  /** What was said, as text: the on-device transcript or a person's correction ('' when none). */
  text: string;
  /** Its length in seconds, or null. */
  seconds: number | null;
  /** The trip it was recorded on, or null. */
  trip: string | null;
  /** Who recorded it (a caver id; crates/cave-team `note_by`), or null. */
  by: string | null;
  /** Their name, or ''. */
  by_name: string;
  recorded_at: string;
  sha: string;
  size: number;
  /** The language its transcript is made in (BCP-47), or '' for the device's own. */
  language: string;
}
/** What adding a voice note needs (`station`: a station id, or '' to use `label`, the station stood at; `trip`: the session's trip, or '' for the trip that reached the station). */
export interface DepthInfo { source: 'lidar' | 'estimated'; frames: number; width: number; height: number; video_width: number; video_height: number; rotation: number }
/** A saved measurement (crates/cave-photo `MeasureInfo`). */
export interface MeasureInfo { id: string; photo: string; at: number; a: [number, number]; b: [number, number] | null; label: string; /** inside the clip's trim span (one outside is kept but not shown) */ in_span: boolean }
export interface NewVoiceNote { id?: string; ext: string; sha: string; size: number; station: string; label: string; trip: string; title: string; text: string; seconds: number | null; recorded_at: string }

export type Level = 'debug' | 'detail' | 'info' | 'warn' | 'error';
export interface ConsoleEvent {
  seq: number;
  level: Level;
  source: string;
  message: string;
}
export type Pt = [number, number, number];
export interface Scene {
  stations: { id: string; label: string; at: Pt; anchor: boolean; benchmark: boolean }[];
  /** Whether the station markers are drawn (the Show menu's Station). The stations are listed either way. */
  station_marks: boolean;
  /** Palette types with something in this cave, and its trips: what the filter can list. */
  types: string[];
  trips: { id: string; name: string }[];
  legs: { shot: string; from: Pt; to: Pt; style: 'new' | 'closure' | 'tie' }[];
  /** [x1, y1, z1, x2, y2, z2] */
  splays: [number, number, number, number, number, number][];
  /** The shot (id) of each splay, in the same order. */
  splay_shots: string[];
  /** Passage wall lines (both sides); each is a run of 3D points. */
  walls: Pt[][];
  /** Ledge lines: near readings (`2.5/10`) joined from station to station; absent from older engines. */
  ledges?: Pt[][];
  /** A short mark across each near reading. */
  ledge_marks?: [Pt, Pt][];
  /** Each station's measured LRUD dimensions as segments from the station (type `lrud`); absent from older engines. */
  lrud?: { station: string; side: 'left' | 'right' | 'up' | 'down'; from: Pt; to: Pt }[];
  shading: {
    splays_over: number[][];
    splays_under: number[][];
    /** Sweep shots (an instrument's scan mode), split the same way. */
    sweeps_over: number[][];
    /** Splays marked on the X1, by type (`splay-feature`, `splay-ridge`, `splay-generic`): [in the open, under another passage]. */
    marked?: Record<string, [number[][], number[][]]>;
    sweeps_under: number[][];
    walls_over: number[][];
    walls_under: number[][];
    legs_over: number[][];
    legs_under: number[][];
  };
  closures: { at: Pt; horizontal: number; vertical: number; percent: number | null }[];
  /** [minX, minY, minZ, maxX, maxY, maxZ] */
  bounds: [number, number, number, number, number, number] | null;
  adjusted: boolean;
  skipped: number;
  /** Whether station labels are drawn: the Labels layer's Show. */
  labels?: boolean;
  /** Stations and shots (ids) locked by their layer or trip: drawn, never picked. */
  locked?: string[];
}
/** Passage dimensions at a station, metres (null: not measured). */
export interface StationWalls {
  left: number | null;
  right: number | null;
  up: number | null;
  down: number | null;
  left_open: boolean;
  right_open: boolean;
  up_open: boolean;
  down_open: boolean;
  /** The near reading of a side read twice (`2.5/10`); the side itself holds the far one. */
  left_near?: number | null;
  right_near?: number | null;
  up_near?: number | null;
  down_near?: number | null;
}
/** What a person can change about a shot. */
export interface ShotEdit {
  distance: number | null;
  azimuth: number | null;
  inclination: number | null;
  back_azimuth: number | null;
  back_inclination: number | null;
  exclude_from_plot: boolean;
  exclude_from_all: boolean;
  no_adjust: boolean;
  /** Left out of length totals; left out of the edit: stays as it is. */
  exclude_from_length?: boolean;
  /** The notes record no bearing (a pitch); left out of the edit: stays as it is. */
  azimuth_omitted?: boolean;
}
/** Where a splay taken in a sweep sits in it. */
export interface SweepInfo {
  first: string;
  /** 1 first, in survey order. */
  index: number;
  count: number;
  /** The station it was taken at. */
  at: string;
}
/** What the shot tab shows (a leg or a splay). */
export interface ShotDetail extends ShotEdit {
  id: string;
  splay: boolean;
  from: string;
  to: string;
  trip: number;
  trip_name: string;
  note: string;
  problem: string;
  /** Its trip's id ('' for none). */
  trip_id: string;
  exclude_from_length: boolean;
  azimuth_omitted: boolean;
  /** `feature`, `ridge`, `generic`, `backsight` or ''. */
  class: string;
  /** Its own declination, or null for the trip's. */
  declination: number | null;
  /** The declination its bearing was reduced with (own, else the trip's), or null for none. */
  applied_declination: number | null;
  sweep: SweepInfo | null;
}
/** What the station tab shows. */
export interface StationDetail {
  id: string;
  label: string;
  kinds: string[];
  degree: number;
  trips: number[];
  z: number | null;
  flags: string[];
  benchmark: boolean;
  walls: (StationWalls & { on: string }) | null;
  notes: { source: string; on: string; text: string }[];
  /** The team's own note, for a station no survey note is written on. */
  team_note: string;
  /** The team's mark (`open`, `assigned`, ...; '' none). */
  status: string;
  /** Who has the lead. */
  assigned: string;
  /** Where a fixed station is fixed: east, north, elevation in metres; null for any other station. */
  fixed: [number, number, number] | null;
}
/** Papers (inches) and plot scales a sheet offers. */
/** The rock halo as the cave keeps it (spec 2026-12-14-sheets-frames-registry decision 25). */
export interface HaloSettings {
  show: boolean;
  /** Metres. */
  reach: number;
  /** 0 holds then drops, 1 quick with a long tail. */
  fade: number;
}

export interface SheetOptions {
  papers: { name: string; w: number; h: number }[];
  scales: { label: string; feet_per_inch: number; metric: boolean }[];
}
/** What a person chose for a sheet. */
export interface SheetSetup {
  /** Index into the papers. */
  paper: number;
  /** 0 landscape, 1 portrait, 2 whichever fits the cave better. */
  turned: 0 | 1 | 2;
  /** Feet of cave per inch of paper; 0 for the most detailed scale that fits. */
  feetPerInch: number;
  name: string;
  lines: string[];
  title: boolean;
  bar: boolean;
  north: boolean;
  /** The key to the passage fill. */
  key: boolean;
  /** The legend's entry count (0 or absent: no legend; `sheetLegend('')` gives the entries). */
  legend?: number;
}
/** A shape of the sheet's furniture, in inches from the paper's lower left corner. */
export type SheetShape =
  | { t: 'line'; a: [number, number]; b: [number, number] }
  | { t: 'rect'; a: [number, number]; b: [number, number] }
  | { t: 'fill'; pts: [number, number][] }
  | { t: 'back'; a: [number, number]; b: [number, number] }
  | { t: 'dash'; a: [number, number]; b: [number, number] }
  | { t: 'turned'; at: [number, number]; h: number; s: string; deg: number }
  | { t: 'text'; at: [number, number]; h: number; s: string }
  /** The key's box [x1, y1, x2, y2]; the web draws its ramp (sheet-key.ts). */
  | { t: 'keyramp'; rect: [number, number, number, number]; caption: string }
  | SheetPageShape;
/** Furniture shapes the engine also sends for the page look and the legend (`styled` text in a serif face and/or the
 *  paper's colour, as on a banner's dark strip; the `legend` box [x1, y1, x2, y2], where the web draws the caption
 *  along its top and `sheetLegend` entries in `cols` columns of `rows` rows; sheet-draw.ts draws both). */
export type SheetPageShape =
  | { t: 'styled'; at: [number, number]; h: number; s: string; serif: boolean; paper: boolean }
  | { t: 'legend'; rect: [number, number, number, number]; caption: string; cols: number; rows: number };
/** How a sheet draws its title block, north arrow and scale bar (the preset's, with the cave's settings on top). */
export interface PageLook {
  title: 'boxed' | 'banner' | 'minimal';
  north: 'arrow' | 'rose' | 'minimal';
  bar: 'blocks' | 'line' | 'dual';
}
/** One line of a sheet's legend: one layer (`layer`, its id), the palette key its sample is drawn as (`wall`,
 *  `symfam-formations`, `centerline`, ...), its words (the layer's name), how many of it the sheet shows, and for a
 *  symbol family its most used symbol. */
export interface LegendEntry {
  kind: string;
  label: string;
  count: number;
  sample?: string;
  /** The layer it lists (absent from an older engine: the kind's default layer). */
  layer?: string;
}
/** A window onto the map: what shows in a box on the paper, at what scale and turn. */
export interface Viewframe {
  id: string;
  /** The box on the paper [x1, y1, x2, y2], inches. */
  rect: [number, number, number, number];
  /** The map point at the box's middle, metres. */
  center: [number, number];
  feet_per_inch: number;
  /** Degrees counter-clockwise. */
  twist: number;
  locked: boolean;
  /** A section cell's own switches (`lrud`, `mark`, `label`, `border`); an older frame's kinds are read as `layers`. */
  hidden: string[];
  clip: [number, number][];
  label: string;
  /** What the frame shows: '' for the map, `section:<station id>` for that station's cross section. */
  shows: string;
  /** The frame's layer overrides by layer id (VP Show, VP colour, weight, linetype, opacity). */
  layers?: Record<string, FrameLayer>;
  /** Trip overrides: a trip id or `<trip>|<layer>` to `false` (hidden in this frame). */
  trips?: Record<string, boolean>;
}
/** A piece of furniture on a sheet. */
export interface PieceDef {
  kind: 'title' | 'bar' | 'key' | 'north' | 'legend';
  frame: string;
  /** Lower left corner in inches when a person moved it. */
  at: [number, number] | null;
}
/** A title block field's stored state. */
export interface TitleValue {
  text: string;
  link: 'auto' | 'manual';
}
/** Where a generated sheet came from. */
export interface SheetAuto {
  group: string;
  tile: string;
  edited: boolean;
  overlap_in: number;
  matches: { edge: string; to: string }[];
}
/** One stored sheet. */
export interface SheetDef {
  id: string;
  name: string;
  paper: string;
  turned: boolean;
  frames: Viewframe[];
  pieces: PieceDef[];
  values: Record<string, TitleValue>;
  band: boolean;
  auto: SheetAuto | null;
}
/** A viewframe placed on the paper: draw the map through it. */
export interface PlacedFrame {
  id: string;
  rect: [number, number, number, number];
  clip: [number, number][];
  center: [number, number];
  /** Inches of paper per metre of cave. */
  k: number;
  twist: number;
  /** A section cell's own switches (`lrud`, `mark`, `label`, `border`). */
  hidden: string[];
  label: string;
  /** What the frame shows: '' for the map, `section:<station id>` for that station's cross section. */
  shows: string;
  /** The frame's layer overrides by layer id (an older frame's hidden kinds read as VP Show off). */
  layers?: Record<string, FrameLayer>;
  /** Things (ids) the frame's trip overrides hide. */
  hide?: string[];
}
/** A sheet drawn: the paper, its viewframes and the furniture. */
export interface RenderedSheet {
  w: number;
  h: number;
  frames: PlacedFrame[];
  shapes: SheetShape[];
  warnings: string[];
}
/** How a grid of sheets is made (kept in the cave). */
export interface GenParams {
  group: string;
  paper: string;
  /** 0 landscape, 1 portrait, 2 whichever needs fewer sheets. */
  turned: 0 | 1 | 2;
  /** Feet of cave per inch; 0 for the most detailed scale that fits one sheet. */
  feet_per_inch: number;
  shift: [number, number];
  title: boolean;
  bar: boolean;
  north: boolean;
  /** A key to the passage fill on every sheet (none when left out). */
  key?: boolean;
  footer: number;
  values: Record<string, TitleValue>;
  bounds?: [number, number, number, number];
  occupied?: [number, number, number, number][];
}
/** What generating sheets did. */
export interface GenResult {
  sheets: number;
  description: string;
  too_many: boolean;
  kept: string[];
  scale: number;
  turned: boolean;
}
/** How a grid of cross sections is made (kept in the cave under the group). */
export interface SectionGridParams {
  kind?: 'sections';
  group: string;
  paper: string;
  turned: boolean;
  /** Feet of cave per inch; 0 for the best fit. */
  feet_per_inch: number;
  /** Best fit picks among metric scales. */
  metric: boolean;
  mode: 'all' | 'trip' | 'pick';
  /** The trip's id for mode `trip`. */
  trip: string;
  /** Station ids for mode `pick`. */
  stations: string[];
  /** Cell extras switched off: 'label' | 'mark' | 'lrud' | 'border'. */
  hidden: string[];
  title: boolean;
  values: Record<string, TitleValue>;
}
/** What laying out a section grid did. */
export interface SectionGridResult {
  sheets: number;
  sections: number;
  scale: number;
  kept: string[];
  too_big: boolean;
}
/** One change to a viewframe: only what is given changes (spec 2026-12-14-sheets-frames-registry). */
export interface FrameEdit {
  feet_per_inch?: number;
  /** Degrees counter-clockwise (the engine wraps it to −180…180). */
  twist?: number;
  locked?: boolean;
  label?: string;
  /** Where the label sits against the border (`LABEL_AT` in sheet-props; empty: inside top left). */
  label_at?: string;
  /** A section cell's own switches not shown (`lrud`, `mark`). */
  hidden?: string[];
  /** The run a profile frame shows (refused on any other frame). */
  run?: string;
  /** VP overrides to merge by layer id: a part `null` clears it, a layer `null` or `{}` clears its override. */
  layers?: Record<string, { [K in keyof FrameLayer]?: FrameLayer[K] | null } | null>;
  /** Trip overrides to merge (`<trip>` or `<trip>|<layer>`): `false` hides, `true` or `null` clears. */
  trips?: Record<string, boolean | null>;
}
/** One change to a stored sheet. */
export interface SheetEdit {
  name?: string;
  paper?: string;
  turned?: boolean;
  band?: boolean;
}
/** A partial change to a section grid's kept settings (laid out again in the same step). */
export type GridPatch = Partial<Pick<SectionGridParams, 'mode' | 'trip' | 'stations' | 'feet_per_inch' | 'paper' | 'turned' | 'hidden' | 'title'>>;
/** A sheet laid out: paper size (inches), the box the map may use, the scale and the furniture. */
export interface SheetPlan {
  w: number;
  h: number;
  map: [number, number, number, number];
  feet_per_inch: number;
  shapes: SheetShape[];
  turned: boolean;
  fits: boolean;
}
export interface RunInfo {
  key: string;
  stations: number;
  length: number;
  tie: string | null;
}
export interface ProfileScene {
  key: string;
  tie: string | null;
  stations: { label: string; s: number; z: number; up: number | null; down: number | null }[];
  /** [s1, z1, s2, z2] */
  legs: [number, number, number, number][];
  ceiling: [number, number][][];
  floor: [number, number][][];
  /** Ledge lines: near up and down readings (`2.5/10`) joined; absent from older engines. */
  ledges?: [number, number][][];
  /** Every near up or down reading, as [s, z]. */
  ledge_marks?: [number, number][];
  /** Near-level splays as [s, z] ticks. */
  flat: [number, number][];
  sketches: { id: string; kind: string; points: [number, number][]; widths: number[] | null; closed: boolean; text?: string; style?: string; look?: string; layer?: string; straight?: string; locked?: boolean }[];
  /** Cross-section sketches of the stations on this band. */
  sections: BandSection[];
  /** Sketches that cannot be placed because a station they hang on is not on this band. */
  unplaced: number;
  omitted: number;
  note: string | null;
  /** [minS, minZ, maxS, maxZ] */
  bounds: [number, number, number, number] | null;
}
/** Flat triangle buffers for the passage surface (vertices are drawn in order). */
/** How the 3D passage is coloured. */
export type VoidColour = 'surface' | 'source' | 'trip' | 'depth';
/** A void build's numbers. */
export interface VoidStats {
  finished: boolean;
  void_m3: number;
  /** Void volume by source: clips, clips placed by compass, section, LRUD, filled in. */
  shares: [number, number, number, number, number];
  cut_back_m3: number;
}
/** A stretch of survey wall on a sheet, metres east and north; `under` when another passage lies over it seen from above. */
export interface SheetWallPiece {
  pts: [number, number][];
  under: boolean;
}
/** The passage as a sheet draws it, in plan (metres east and north, to the millimetre). */
export interface SheetPassage {
  /** Floor triangles. */
  tris: [[number, number], [number, number], [number, number]][];
  /** Floor height of each triangle, metres. */
  tri_z: number[];
  /** Whether each triangle lies under another passage (draw these first, the open ones over them). */
  tri_under: boolean[];
  /** Whether each triangle lies over another passage's floor: the upper side of a crossing (casts the shadow, and
   * Covers paints paper under it). */
  tri_covers: boolean[];
  /** Lowest and highest floor height, metres ([0, 0] with no floor). */
  z_range: [number, number];
  /** The survey walls in pieces, over or under another passage. */
  walls: SheetWallPiece[];
}
export interface PassageBuffers {
  positions: Float32Array;
  normals: Float32Array;
  colors: Float32Array;
  /** Unmeasured stations given an inferred (paler) section. */
  filled: number;
  /** Things to check about the drawn section walls that shape the passage. */
  notes: string[];
}
/** How one kind looks in the open cave's Map Style: real colour, paper-mm weight, opacity and linetype. */
export interface TypeStyle {
  key: string;
  label: string;
  ink: InkRole;
  /** Ink colour, `#rrggbb`. */
  color: string;
  /** Line weight, paper millimetres. */
  mm: number;
  /** The same weight in the old screen pixels (`mm * 6`). */
  weight: number;
  /** `solid`, `dashed`, `longdash`, `sparse`, `dashdot`, or a caver's own pattern as `pat:Name`. */
  linetype: string;
  /** The pattern on paper in millimetres (a dash positive, a gap negative, a dot zero). */
  pattern: number[];
  opacity: number;
  /** A paper-coloured mask behind it (symbols and words). */
  mask: boolean;
  /** How big the mask is against the thing's own extent (1.0 its border, 1.1 ten percent larger). */
  maskScale: number;
  /** Words kinds (`words`): type family. Every entry carries the words parts and the taper, with defaults where they do not apply. */
  font: 'sans' | 'serif' | 'mono' | 'cond';
  /** Words kinds: italic. */
  italic: boolean;
  /** Words kinds: as typed, all capitals, small capitals. */
  case: 'as' | 'upper' | 'small';
  /** Words kinds: letter spacing, em (0–1). */
  spacing: number;
  /** Words kinds: type size, points on paper (4–40). */
  sizePt: number;
  /** Line kinds (`line`): open ends thin to a point over this many paper mm (0–10; 0 none). */
  taperMm: number;
  /** A words kind (label, text, callout, name): the words parts apply. */
  words: boolean;
  /** A line kind: the taper applies. */
  line: boolean;
  under_opacity: number;
  layer: string;
  /** The kind's built-in look, which no Map Style changes: screen weight (pixels), opacity and paper pattern (mm). The
   *  working views draw with it; only sheets use the resolved values above. */
  base?: { weight: number; opacity: number; pattern: number[] };
}
/** How a sheet draws the passage: fill, paper texture and overlaps (the preset's, with the cave's settings on top). */
export interface SheetLook {
  fillMode: 'none' | 'flat' | 'depth' | 'height';
  fillColor: string;
  fillOpacity: number;
  edge: number;
  texture: 'none' | 'grain' | 'wash' | 'parchment' | 'linen' | 'grid' | 'rock';
  overlap: { gap: boolean; dashed: boolean; shadow: boolean; covers: boolean; light: number; soft: number };
  /** Hand ink on sheets: on, and how strongly lines wobble, swell and taper (0–1, 0.5 the usual look). */
  ink: { on: boolean; wobble: number; swell: number; taper: number };
}
/** A sheet-look setting `setSheetLook` takes. */
export type SheetLookPart = 'fill.mode' | 'fill.color' | 'fill.opacity' | 'fill.edge' | 'texture' | 'overlap.gap' | 'overlap.dashed' | 'overlap.shadow' | 'overlap.covers' | 'overlap.light' | 'overlap.soft' | 'ink.on' | 'ink.wobble' | 'ink.swell' | 'ink.taper';
/** The cave's Map Style as the panel shows it. */
export interface MapStyle {
  preset: string;
  changed: boolean;
  paper: string;
  changedKinds: Record<string, true>;
  presets: string[];
}
/** A station's cross-section sketches as the map shows them, next to the station. */
export interface MapSection {
  id: string;
  label: string;
  /** The station in the map's metres. */
  at: Pt;
  sketches: { id: string; kind: string; points: [number, number][]; widths: number[] | null; closed: boolean; text?: string; style?: string; look?: string; layer?: string; straight?: string; locked?: boolean }[];
  /** Offset from the station placed by hand (east, north, up), or null until placed. */
  placement: Pt | null;
}
/** A profile sketch placed along its run in the cave: points are [east, north, up] metres. */
export interface ProfileSketch3d {
  /** Words that go with it (a symbol's label, or the text of a text stroke). */
  text?: string;
  style?: string;
  /** This line's own look, `#rrggbb;mm;opacity;mask;maskscale` (each empty: By Kind). */
  look?: string;
  /** The layer of its own it is on (its id); absent while it is on its kind's default layer. */
  layer?: string;
  /** Which stretches are straight instead of curved: one 0 or 1 per point (1: the stretch leaving that point), or none. */
  straight?: string;
  /** Its layer or trip is locked: drawn at half strength, never picked. */
  locked?: boolean;
  id: string;
  closed: boolean;
  kind: string;
  run: string;
  points: [number, number, number][];
  widths: number[] | null;
}
/** The same on a profile band. */
export interface BandSection {
  id: string;
  label: string;
  s: number;
  z: number;
  sketches: { id: string; kind: string; points: [number, number][]; widths: number[] | null; closed: boolean; text?: string; style?: string; look?: string; layer?: string; straight?: string; locked?: boolean }[];
  /** Offset (along the band, elevation) placed by hand, or null until placed. */
  placement: [number, number] | null;
}
/** A station a cross section can be cut at. */
export interface SectionStation {
  id: string;
  label: string;
  /** Enough wall measurements for an outline. */
  outlined: boolean;
  /** Sketches already on its section. */
  sketches: number;
}
/** A stroke sketched on a cross section: [across, up] metres from the station. */
export interface SectionSketch {
  id: string;
  closed: boolean;
  /** What it is (`wall`, `ledge`, ...): the palette type that styles it. */
  kind: string;
  points: [number, number][];
  widths: number[] | null;
  text?: string;
  style?: string;
  /** This line's own look, `#rrggbb;mm;opacity;mask;maskscale` (each empty: By Kind). */
  look?: string;
  /** The layer of its own it is on (its id); absent while it is on its kind's default layer. */
  layer?: string;
  /** Which stretches are straight instead of curved: one 0 or 1 per point, or none. */
  straight?: string;
  /** Its layer or trip is locked: drawn at half strength, never picked. */
  locked?: boolean;
}
/** The cross section at one station. Points are [across, up] in metres from the station. */
export interface StationSection {
  id: string;
  label: string;
  outline: [number, number][];
  /** The outline with each left or right ledge (`2.5/10`) cut in as a step; absent when there is none. */
  stepped?: [number, number][];
  /** Ledge strokes: a step's top, or a short bar across a near reading that makes no step. */
  ledges?: [[number, number], [number, number]][];
  measured: [number, number][];
  inferred: boolean;
  /** What "up the page" means: 'up', or 'north' in a shaft. */
  up_means: 'up' | 'north';
  /** Why there is no outline. */
  note: string | null;
  sketches: SectionSketch[];
  /** The plane's across direction (east, north, up): what the first coordinate measures. */
  right: [number, number, number];
  /** The plane's up direction (east, north, up): what the second coordinate measures. */
  up: [number, number, number];
}
/** A band station with its band position and the ground direction `[east, north]` in which `s` grows there. */
/** A wall guide: vertices in the view's own coordinates; `closed` joins the last back to the first. */
export interface GuideLine {
  points: [number, number][];
  closed: boolean;
}

/** A view wall guides can be cut for. */
export type ClipWallView = 'plan' | 'profile' | 'section';

/** Wall guides from the clips at one station (`station_clip_walls`), derived, never stored. */
export interface ClipWalls {
  /** Survey metres [x east, y north], absolute. */
  plan: GuideLine[];
  /** The Profile band's own [s, z] for `profile_run` (the first run holding the station). */
  profile: GuideLine[];
  profile_run: string | null;
  /** [run key, guides in that run's band [s, z]] for every run holding the station: draw the one the panel shows. */
  profile_by_run: [string, GuideLine[]][];
  /** The Section panel's own [across, up] metres from the station (as `section_at`), or null. */
  section: GuideLine | null;
  /** Clips merged, and how many of them are placed by the compass alone (faint). */
  clips: number;
  faint: number;
}

export interface BandAxis {
  id: string;
  label: string;
  s: number;
  z: number;
  along: [number, number];
  /** Where the station is in the cave: east, north, up. */
  at: [number, number, number];
}
/** The scans placed in one run's Profile, and the run's way through the cave to stand them up along. */
export interface ProfileScans {
  run: string;
  axes: BandAxis[];
  scans: ScanPlacement[];
}
/** A scan placed under the map: `matrix` takes a pixel (from the top left, y down) to the map in metres. */
export interface ScanPlacement {
  /** Which sketch on the page (1 for the first): a page can hold several, each placed on its own. */
  piece?: number;
  trip: string;
  path: string;
  /** The sketch it is (Trim & Place), for one made there. */
  sketch?: string;
  matrix: [number, number, number, number, number, number];
  used: number;
  rms: number;
  mode: 'rigid' | 'warp' | 'rubber';
  /** The rubber-sheet warp when the scan is fitted that way (it replaces the matrix for drawing). */
  warp?: Warp | null;
  /** The stations its matches are (ids), so a view can lay the scan at their height. */
  stations?: string[];
  /** The outline it is trimmed to (scan pixels), or null for the whole scan. */
  trim: [number, number][] | null;
  /** How it is drawn in this view, kept in the cave (absent from an older engine: the defaults then). */
  look?: ScanLook;
}
/** What a sketch on a scan page is a drawing of. */
export type SketchKind = 'plan' | 'profile' | 'section';
export type SketchSide = 'left' | 'right' | 'up' | 'down';
/** How a sketch stands (`cave_scans::State`): `waiting` lists stations not surveyed yet, `needs` what is still to be said. */
export type SketchState = { state: 'placed' } | { state: 'estimated' } | { state: 'waiting'; of: string[] } | { state: 'needs'; of: 'kind' | 'stations' | 'wall' | 'size' };
/** Where a sketch goes: scan pixel to the view's metres, and the bend that replaces the matrix. */
export interface SketchSpot {
  view: string;
  matrix: [number, number, number, number, number, number];
  bend: Warp | null;
  rms: number;
  stations: string[];
}
/** One sketch looped on a scan page, with how it stands (Trim & Place). */
export interface ScanSketch {
  id: string;
  page: string;
  /** Scan pixels; empty for the whole page. */
  outline: [number, number][];
  kind: SketchKind | null;
  names: { x: number; y: number; label: string; station: string; known: boolean }[];
  wall: { x: number; y: number; side: SketchSide } | null;
  fit: 'rigid' | 'warp' | 'rubber';
  turn: number;
  done: boolean;
  /** The person who made it (an id), or ''. */
  by: string;
  look: ScanLook;
  /** Set for a scan placed before sketches. */
  older: { trip: string; view: string; path: string } | null;
  state: SketchState;
  ready: boolean;
  spot: SketchSpot | null;
  /** Another sketch of the same drawing. */
  twin: string | null;
  /** The view it is in, or is to be in once placed; '' while that is not known. */
  view: string;
  /** The name of who made it, or ''. */
  by_name: string;
  /** How far (metres) the survey has bent under it since its stations were put on it or it was last kept; null while not known (fewer than three stations). */
  moved: number | null;
}
/** A sketch with a change tried on it. */
export interface SketchTry {
  standing: { state: SketchState; ready: boolean; spot: SketchSpot | null; twin: string | null };
  /** Stations likely on it and not named yet: id, name and scan pixels. */
  predicted: [string, string, number, number][];
}
/** The survey of one view, for the panel's small drawing of it. */
export interface SketchView {
  stations: { id: string; label: string; x: number; y: number }[];
  legs: [number, number][];
  walls: [number | null, number | null, number | null, number | null] | null;
}
/** How a placed scan is drawn in one view: Clean paper (and how strongly), and how strongly the scan shows. */
export interface ScanLook {
  clean: boolean;
  /** 0 keeps the faintest pencil, 1 takes out the most. */
  strength: number;
  /** 0.05 to 1. */
  opacity: number;
}
/** The look a scan has until someone sets one. */
export const SCAN_LOOK_DEFAULT: ScanLook = { clean: false, strength: 0.5, opacity: 0.5 };
/** The spots on a scan matched to stations. */
export interface ScanAlignment {
  mode: 'rigid' | 'warp' | 'rubber';
  anchors: { px: number; py: number; station: string; label: string; x: number | null; y: number | null }[];
  /** How far (metres) the survey has bent under the scan since its matches were made or kept; null when not known (fewer than three station matches, or matches made before this was kept). */
  drift: number | null;
}
/** One trip's line in the Cave Shelf. */
export interface ShelfTrip {
  id: string;
  index: number;
  name: string;
  date: string;
  team: string;
  declination: number | null;
  unit: 'ft' | 'm';
  shots: number;
  length_m: number;
  start: string;
  end: string;
  ends: string[];
  /** Its shots for the shelf's pictures: `[x1, y1, z1, x2, y2, z2]`, whole decimetres from the cave's lowest corner (absent in summaries kept before 2027). */
  lines?: number[][];
}
/** What the Cave Shelf shows about a cave. */
/** What a cave's project folder holds and what a save there does (from `cave-folder`). */
export interface FolderPlan {
  /** What is under the cave's folder name: nothing, a folder with a cave in it, or a folder without one. */
  place: { kind: 'empty' } | { kind: 'hasCave'; file: string } | { kind: 'notACave' };
  /** Standard subfolders (and the hidden cache) to make. */
  missing: string[];
  /** The folder exports go to. */
  exports: string;
  /** The scans folder's name as it is on disk. */
  scans: string;
  /** The backup folder's name as it is on disk. */
  backupFolder: string;
  /** This save takes a backup first. */
  backupDue: boolean;
  /** The backup's file name. */
  backupName: string | null;
  /** Old backups to delete. */
  prune: string[];
}

/** A cave version drawn in plan (see `previewOfOps`). */
export interface CavePicture {
  legs: [number, number, number, number][];
  walls: number[][];
  lines: { kind: string; pts: number[]; closed: boolean }[];
  stations: [number, number][];
  /** `[minx, miny, maxx, maxy]`, or null when there is nothing. */
  bounds: [number, number, number, number] | null;
}

export interface CaveSummary {
  name: string;
  unit: 'ft' | 'm';
  length_m: number;
  depth_m: number | null;
  stations: number;
  shots: number;
  trips: ShelfTrip[];
  ends: { station: string; trip: number; at?: [number, number, number] | null }[];
  loops: number;
  worst_percent: number | null;
  empty: boolean;
}
export interface BuildInfo {
  builtAt: string | null;
  git: string;
  dirty: boolean;
  error: string | null;
}

let ready: Promise<void> | null = null;
let loaded = false;

/** Whether the engine has loaded: before then any call into it throws (the wasm is not there yet). */
export const engineLoaded = (): boolean => loaded;

export function loadEngine(): Promise<void> {
  ready ??= init().then(() => {
    start();
    loaded = true;
    setInkPalette(JSON.parse(palette()), JSON.parse(map_style()).paper);
    setLayerLooks(JSON.parse(layer_looks()));
    setSymbolCatalogue(JSON.parse(symbols()));
    setCalloutSource((tips, at, chars, shape, height) => JSON.parse(callout(JSON.stringify(tips), at[0], at[1], chars, shape, height)));
    setFillSource(engine);
  });
  return ready;
}

const paletteListeners = new Set<() => void>();

/** Calls `cb` whenever the palette has been resolved again (a style edit, or a cave opened, synced or undone); returns the unsubscribe. */
export function onPalette(cb: () => void): () => void {
  paletteListeners.add(cb);
  return () => paletteListeners.delete(cb);
}

/** Resolves the open cave's palette again so every view draws in its current Map Style. */
function refreshPalette(): void {
  if (!loaded) return;
  setInkPalette(JSON.parse(palette()), JSON.parse(map_style()).paper);
  setLayerLooks(JSON.parse(layer_looks()));
  for (const cb of paletteListeners) cb();
}

/** After a style edit: the palette is resolved again so every view redraws in the new look. */
function afterStyle(result: string): string {
  if (result === 'ok') refreshPalette();
  return result;
}

/** How deep `editGroup` calls are nested, and whether a layer edit inside them still owes a palette refresh. */
let groupDepth = 0;
let refreshOwed = false;

/**
 * After a layer edit (`ok`, or a new id): the palette and layer looks are resolved again so every view redraws. Inside
 * an `editGroup` (Show all, Hide all, Thaw all, Freeze: one step over many layers) it is done once, when the group ends.
 */
function afterLayer(result: string): string {
  if (result.startsWith('error:')) return result;
  if (groupDepth > 0) refreshOwed = true;
  else refreshPalette();
  return result;
}

/** `value`, after resolving the palette again: the cave (and so its Map Style) may have changed under it. */
function restyled<T>(value: T): T {
  refreshPalette();
  return value;
}

/** `value`, after resolving the palette again only when `changed` says the cave changed (a no-op call costs nothing). */
function restyledIf<T>(value: T, changed: (v: T) => boolean): T {
  if (changed(value)) refreshPalette();
  return value;
}
const okCount = (r: string): boolean => r.startsWith('ok:') && r !== 'ok:0';
const notError = (r: string): boolean => !r.startsWith('error:');

const countOrWhy = (r: string): number | string => (r.startsWith('ok:') ? Number(r.slice(3)) : r.replace(/^error: /, ''));

/** How a repair got onto the bench (`cave_oplog::bench::How`). */
export type RepairHow = 'copy' | 'hash' | 'accepted' | 'retyped' | 'left-out';

/** One change of a step of the damaged section. */
export interface RepairChange {
  /** The handle every bench action takes. */
  key: string;
  state: 'sound' | 'damaged' | 'staged';
  /** What had happened to it in the damaged file ('' for a sound change). */
  lost: 'damaged' | 'missing' | '';
  how: RepairHow | null;
  /** Where a staged repair came from. */
  source: string;
  kind: string;
  /** The setting changed, in plain words. */
  field: string;
  /** The object's id. */
  target: string;
  /** The object in plain words. */
  what: string;
  /** The value as it reads now (what is left of a damaged one). */
  value: string;
  /** The value staged to go back. */
  proposed: string | null;
  /** A damaged change that still reads as a change (it can be accepted as it reads). */
  reads: boolean;
  /** Whether its value can be typed again, and as what. */
  retype: 'text' | 'number' | null;
}

/** One step (one edit) of the damaged section. */
export interface RepairStep {
  actor: string;
  txn: string;
  /** The clock of its last change: the cave "at this step" is everything up to it. */
  until: string;
  label: string;
  scope: string;
  who: string;
  when: number | null;
  state: 'sound' | 'damaged' | 'staged';
  changes: RepairChange[];
  /** Sound changes not listed. */
  more: number;
}

/** The damaged stretch of a recovered cave's log (`cave_oplog::bench::Section`). */
export interface RepairSection {
  /** Sound steps before the section: the cave builds cleanly from them. */
  before: number;
  after: number;
  /** Damaged changes with nothing staged. */
  open: number;
  staged: number;
  /** Changes the damaged file had lost altogether when the cave was recovered. */
  missing: number;
  steps: RepairStep[];
}

/** Parts of a cave marked on a damage plan, in plan metres (east, north). */
export interface DamageMarks {
  segs: number[][];
  dots: number[][];
  lines: number[][][];
  /** Things with no place on a plan. */
  unplaced: number;
}

/** The plan of a damaged cave (`cave_scene::DamagePlan`, plus the counts the door adds). */
export interface DamagePlanData {
  bounds: number[] | null;
  legs: number[][];
  drawn: number[][][];
  damaged: DamageMarks;
  /** What sound changes made after the damage belonged to. */
  after: DamageMarks;
  damagedCount: number;
  afterCount: number;
  /** Changes that still check out and can be recovered. */
  readable?: number;
  /** Changes the file no longer has at all. */
  missingCount?: number;
  /** The file could not be read as a database: its changes were read off its pages (set by `damagePlanOf`). */
  pieced?: boolean;
  /** Changes are gone from the file altogether. */
  missing: boolean;
}

/** A survey data format (see `cave-formats`). */
export interface SurveyFormat {
  id: string;
  label: string;
  extensions: string[];
}

let drawLayerOf: () => string = () => '';
let drawLayerSay: (words: string) => void = () => {};

/** Where a shortcut's Layer comes from (lib/run-function.ts): the layer (a name or id) the tool now drawing puts its
 *  things on, or '' for their usual layer; and where a layer that cannot be used is said, in words, to the person. */
export function setDrawLayerSource(source: () => string, say: (words: string) => void): void {
  drawLayerOf = source;
  drawLayerSay = say;
}

/**
 * Adds a drawn thing with `add` and, while a shortcut's Layer is in force, moves it onto that layer in the same undo
 * step in `scope` (spec 2026-12-23-layers-design: "Line with Type = Wall, Layer = Upper walls"). A layer the cave does
 * not have (or one that does not take this kind) leaves it on its usual layer, said beside the cursor and in the console.
 */
function onDrawLayer(scope: Scope, add: () => string): string {
  const want = drawLayerOf().trim();
  if (!want) return add();
  return engine.editGroup(() => {
    const r = add();
    if (r !== 'ok') return r;
    const id = last_added_id();
    const ids = JSON.stringify([id]);
    const layer = matchLayer(want, JSON.parse(layer_move_targets(ids)));
    const tell = (words: string) => {
      log('warn', 'layers', words);
      drawLayerSay(words);
    };
    if (!layer) tell(`No layer called “${want}” takes this here: drawn on its usual layer.`);
    else if (JSON.parse(layers_of(ids))[0] !== layer) {
      // a move resolves the looks again (once, when the group ends)
      const m = afterLayer(layer_move(ids, layer, scope));
      if (m.startsWith('error')) tell(m.replace(/^error:\s*/, ''));
    }
    return r;
  });
}

const rawEngine = {
  version: () => engine_version(),
  log: (level: Level, source: string, message: string) => log(level, source, message),
  events: (since: number): ConsoleEvent[] => JSON.parse(console_events(BigInt(since))),
  clear: () => console_clear(),
  openDemo: (json: string): string => restyled(open_demo(json)),
  /** Every kind of area fill, with what it means. */
  fills: (): FillDef[] => JSON.parse(fills()),
  /** The marks that fill an outline (metres), seeded by the stroke's id. */
  fillMarks: (kind: string, curve: [number, number][], id: string, amount = 1, length = 1, angle = 0): Marks => JSON.parse(fill_marks(kind, JSON.stringify(curve), id, amount, length, angle)),
  /** The drawing's scale, the N of 1:N. */
  drawingScale: (): number => drawing_scale(),
  setDrawingScale: (n: number): string => set_drawing_scale(n),
  /** The cave's rock halo (the defaults when it has none). */
  halo: (): HaloSettings => JSON.parse(halo()),
  /** Sets one halo setting (`show` 0 or 1, `reach` metres, `fade` 0–1): one undo step in Settings. */
  setHalo: (field: 'show' | 'reach' | 'fade', value: number): string => set_halo(field, value),
  /** The cave's Map Style (preset, paper, which kinds differ). */
  mapStyle: (): MapStyle => JSON.parse(map_style()),
  /** The cave's own Map Style changes by kind: only the parts it set (to save as the caver's own preset). */
  mapStyleParts: (): Record<string, { color?: string; mm?: number; opacity?: number; linetype?: string; mask?: boolean; maskScale?: number; font?: string; italic?: boolean; case?: string; spacing?: number; sizePt?: number; taperMm?: number }> => JSON.parse(map_style_parts()),
  /** Sets one part of a kind's look (`color`, `weight` mm, `opacity`, `linetype`, `mask`, `maskscale`, `font`, `italic`, `case`, `spacing` em, `size` pt, `taper` mm): one undo step in Settings. */
  setKindLook: (kind: string, part: string, value: string): string => afterStyle(set_kind_look(kind, part, value)),
  /** The cave's sheet look (fill, texture, overlaps), resolved and in range. */
  sheetLook: (): SheetLook => JSON.parse(sheet_look()),
  /** Sets one part of the sheet look (switches `1`/`0`, `overlap.light` degrees, `overlap.soft` 1–12): one undo step in Settings. */
  setSheetLook: (part: SheetLookPart, value: string): string => afterStyle(set_sheet_look(part, value)),
  /** The cave's page look (title block, north arrow, scale bar styles), resolved. */
  pageLook: (): PageLook => JSON.parse(page_look()),
  /** Sets one part of the page look (`title`, `north`, `bar`): one undo step in Settings. */
  setPageLook: (part: keyof PageLook, value: string): string => afterStyle(set_page_look(part, value)),
  /** Puts a kind back to its preset's look: one undo step in Settings. */
  clearKindLook: (kind: string): string => afterStyle(clear_kind_look(kind)),
  /** Sets the paper colour (`#rrggbb`): one undo step in Settings. */
  setPaper: (color: string): string => afterStyle(set_paper(color)),
  /** Starts the style afresh from a built-in preset: one undo step in Settings. */
  applyPreset: (name: string): string => afterStyle(apply_preset(name)),
  /** Applies a caver's own preset: one undo step in Settings. */
  applyOwnPreset: (p: { base: string; paper?: string; parts: [string, string, string][] }): string => afterStyle(apply_own_preset(JSON.stringify(p))),
  /** Sets (or with '' clears to By Kind) one part of a drawn line's own look, as one undo step in the Sheet panel's `sheets` history (the only scope the engine takes). */
  setLineLookIn: (scope: Scope, id: string, part: 'color' | 'weight' | 'opacity' | 'mask' | 'maskscale' | 'font' | 'italic', value: string): string => set_line_look_in(scope, id, part, value),
  /** Copy look: gives each of `to` the own look of `from` (By Kind parts copied as By Kind): one undo step in `sheets`. */
  copyItemLook: (from: string, to: string[]): string => copy_item_look(from, JSON.stringify(to)),
  /** Use for layer: the item's own look becomes its layer's and the item follows its layer again: one undo step in Layers. */
  itemLookToLayer: (id: string): string => afterLayer(item_look_to_layer(id)),
  /** Copies this device's halo into a cave that has none, on no undo history. */
  haloAdopt: (h: HaloSettings): string => halo_adopt(JSON.stringify(h)),
  /** The cave's location, downloaded surface and candidate entrance (`{ error }` with no cave open). */
  geoStatus: (): GeoStatus | { error: string } => { const t = geo_status(); return t.startsWith('error') ? { error: t.slice(7) } : JSON.parse(t); },
  /** Changes whenever the open cave is replaced (open, sync, new): compare readings to tell a job its cave went. */
  docSerial: (): number => doc_serial(),
  /** The open cave's id as its file records it: '' until it has been written to a file once. Two files are copies of one cave only when their ids are equal. */
  caveId: (): string => file_cave_id(),
  /** What the engine said when it stopped (a panic), or '' while it is running (see `fault` in readonly.ts). */
  enginePanic: (): string => engine_panic(),
  /** The entrance station's solved position `[x, y, z]` (cave metres), or empty when unknown. */
  geoEntranceXyz: (adjusted: boolean): number[] => Array.from(geo_entrance_xyz(adjusted)),
  /** Stores the cave's location (one undoable edit on `scope`'s history); `ok` or `error: ...`. */
  /** Runs `fn` so that everything it edits in one panel is a single undo step there (one change to several things). */
  editGroup: <T>(fn: () => T): T => {
    // only the outermost group begins and ends one in the engine: an inner one (a draw on a shortcut's Layer inside a
    // larger change) joins it, never splitting it in two
    if (groupDepth === 0) begin_edit_group();
    groupDepth++;
    try {
      return fn();
    } finally {
      groupDepth--;
      if (groupDepth === 0) {
        end_edit_group();
        if (refreshOwed) {
          refreshOwed = false;
          refreshPalette();
        }
      }
    }
  },
  geoSetLocation: (l: GeoLocation, scope: Scope = 'settings'): string => geo_set_location(JSON.stringify(l), scope),
  /** In a cave with no stations: makes the entrance station (`A1`) and stores the location on it, as one edit. */
  geoAddEntrance: (l: { label: string; lat: number; lon: number; source: string }, scope: Scope = 'map'): string => geo_add_entrance(JSON.stringify(l), scope),
  /** What to download for the open cave. */
  surfacePlan: (photo: boolean, elevation: boolean, adjusted: boolean): SurfacePlan | { error: string } => { const t = surface_plan(photo, elevation, adjusted); return t.startsWith('error') ? { error: t.slice(7) } : JSON.parse(t); },
  /** The plan that downloads again exactly what the stored surface record lists (no new window). */
  surfacePlanForRecord: (adjusted: boolean): SurfacePlan | { error: string } => { const t = surface_plan_for_record(adjusted); return t.startsWith('error') ? { error: t.slice(7) } : JSON.parse(t); },
  /** Ground (m NAVD88) at the stored location from an elevation TIFF, or NaN. */
  surfaceGround: (plan: SurfacePlan, tiff: Uint8Array): number => surface_ground(JSON.stringify(plan), tiff),
  /** Records a finished download (one edit on `scope`'s history); a NaN ground leaves the stored ground alone. */
  surfaceCommit: (plan: SurfacePlan, groundM: number, today: string, scope: Scope = 'settings'): string => surface_commit(JSON.stringify(plan), groundM, today, scope),
  /** Sets the contour spacing in metres (one edit). */
  setContourInterval: (m: number): string => set_contour_interval(m),
  /** The photo matrix and contours in the cave frame (`{ error }` when there is no surface). */
  surfaceLayers: (tiff: Uint8Array, interval: number, feet: boolean, adjusted: boolean): SurfaceLayers | { error: string } => { const t = surface_layers(tiff, interval, feet, adjusted); return t.startsWith('error') ? { error: t.slice(7) } : JSON.parse(t); },
  /** The ground mesh in the cave frame as numbers (xyz is x,y,z per vertex row by row, NaN z = hole); null when there is no surface or datum. */
  surfaceTerrain: (tiff: Uint8Array, adjusted: boolean): { w: number; h: number; xyz: Float32Array } | null => { const a = surface_terrain(tiff, adjusted); return a.length < 2 ? null : { w: a[0], h: a[1], xyz: a.subarray(2) }; },
  /** The entrance pick: lowest ground inside a circle (cave metres). */
  surfacePick: (tiff: Uint8Array, cx: number, cy: number, r: number, adjusted: boolean): { x: number; y: number; lat: number; lon: number; ground_m: number } | { error: string } => { const t = surface_pick(tiff, cx, cy, r, adjusted); return t.startsWith('error') ? { error: t.slice(7) } : JSON.parse(t); },
  /** The open cave's room id on the server ('' when it has none). */
  roomId: (): string => room_id(),
  /** Sets the open cave's room id; `ok` or `error: ...`. */
  setRoomId: (id: string): string => set_room_id(id),
  /** The line patterns a line can be given, on paper in millimetres. */
  linetypes: (): { dot_mm: number; types: { key: string; pattern: number[] }[] } => JSON.parse(linetypes()),
  /** The motifs, linetypes and fills the cave can pick from: the built-in ones and its own (`own`). */
  patternLibrary: (): PatternLibrary => JSON.parse(pattern_library()),
  /** A drawing (any size and place) as a motif called `name`; a string starting `error:` says why not. Nothing is saved. */
  motifFromDrawing: (name: string, prims: Prim[]): Motif | string => {
    const r = motif_from_drawing(name, JSON.stringify(prims));
    return r.startsWith('error:') ? r : JSON.parse(r);
  },
  /** Saves a pattern of `kind` as one undoable edit: `ok` or `error: ...`. */
  savePattern: (kind: PatternKind, def: Motif | LineDef | PatternFillDef): string => save_pattern(kind, JSON.stringify(def)),
  /** Removes one of the cave's own patterns: `ok` or `error: ...`. */
  removePattern: (kind: PatternKind, name: string): string => remove_pattern(kind, name),
  /** Checks a definition without saving it: `ok` or `error: ...` in plain words. */
  /** Reads an AutoCAD .pat file into fills (not saved), or a sentence saying why it could not. */
  readPat: (text: string, scale: number): PatternFillDef[] | string => {
    const r = read_pat(text, scale);
    return r.startsWith('error: ') ? r.slice(7) : (JSON.parse(r).fills as PatternFillDef[]);
  },
  checkPattern: (kind: 'line' | 'fill', def: LineDef | PatternFillDef): string => check_pattern(kind, JSON.stringify(def)),
  /** The marks of a linetype laid along a path (metres) at a drawing scale. */
  linePatternMarks: (def: LineDef, path: [number, number][], scale: number): PatternMarks => JSON.parse(line_pattern_marks(JSON.stringify(def), JSON.stringify(path), scale)),
  /** The marks of the library's linetype called `name` along a path at a drawing scale (empty for an unknown name). */
  linePatternMarksNamed: (name: string, path: [number, number][], scale: number): PatternMarks => JSON.parse(line_pattern_marks_named(name, JSON.stringify(path), scale)),
  /** The marks of the library's fill called `name` inside an outline, seeded by `id`, at a drawing scale (empty for an unknown name). */
  fillPatternMarksNamed: (name: string, outline: [number, number][], id: string, amount: number, scale: number, angle = 0): PatternMarks => JSON.parse(fill_pattern_marks_named(name, JSON.stringify(outline), id, amount, scale, angle)),
  /** The marks of a fill inside an outline (metres), seeded by `id`, at a drawing scale. */
  fillPatternMarks: (def: PatternFillDef, outline: [number, number][], id: string, amount: number, scale: number): PatternMarks => JSON.parse(fill_pattern_marks(JSON.stringify(def), JSON.stringify(outline), id, amount, scale)),
  /** Every point symbol the palette offers, with its drawing. */
  symbols: (): SymbolDef[] => JSON.parse(symbols()),
  /** One row per station: what kind of place it is, its notes, elevation and the team's mark. */
  stationRows: (adjusted: boolean, keyword = ''): StationRow[] => JSON.parse(station_rows(adjusted, keyword)),
  /** Puts the team's mark on a station (one undoable edit in the Stations panel's history). */
  /** Everything the station tab shows about one station, or null. */
  stationDetail: (id: string, adjusted: boolean): StationDetail | null => JSON.parse(station_detail(id, adjusted)),
  /** Everything the shot tab shows about one leg or splay, or null. */
  shotDetail: (id: string): ShotDetail | null => JSON.parse(shot_detail(id)),
  /** The same for several shots at once, in the order asked (null where there is no such shot); sweeps are read once. */
  shotDetails: (ids: string[]): (ShotDetail | null)[] => JSON.parse(shot_details(JSON.stringify(ids))),
  /** Changes what is measured on a shot (metres, degrees); only what changed is written. */
  setShot: (id: string, e: ShotEdit): string => set_shot(id, JSON.stringify(e)),
  /** Writes a station's passage dimensions (metres) to the survey; only what changed. */
  setStationWalls: (id: string, w: StationWalls): string => set_station_walls(id, JSON.stringify(w)),
  /** Changes a note written at a station (`source` comes from the detail). */
  setStationNote: (source: string, text: string): string => set_station_note(source, text),
  /** Marks a station as an agreed benchmark, or not. */
  setStationBenchmark: (id: string, on: boolean): string => set_station_benchmark(id, on),
  setStationMark: (id: string, status: string, team: string, who: string): string => set_station_mark(id, status, team, who),
  /** Renames a station (one undoable edit in the Stations history; the Notebook keeps its own); a taken or empty name is refused in words. */
  renameStation: (id: string, name: string): string => rename_station(id, name),
  /** A station's status ('' for none): only the status is written. One undoable edit in Stations. */
  setStationStatus: (id: string, status: string): string => set_station_status(id, status),
  /** Who has a station's lead ('' for nobody): only that is written. One undoable edit in Stations. */
  setStationAssigned: (id: string, who: string): string => set_station_assigned(id, who),
  /** A shot's instrument class (`feature`, `ridge`, `generic`, `backsight`; '' clears it). One undoable edit in Stations. */
  setShotClass: (id: string, cls: string): string => set_shot_class(id, cls),
  /** Moves a shot to another trip without moving the cave (unit converted, declination kept). One undoable edit in Stations. */
  moveShotToTrip: (id: string, trip: string): string => move_shot_to_trip(id, trip),
  /** Which trip a drawn thing goes with. One undoable edit in its view's history. */
  setLineTrip: (id: string, trip: string): string => set_line_trip(id, trip),
  /** The trips, for the notebook's page chooser. */
  notebookTrips: (): TripChoice[] => JSON.parse(notebook_trips()),
  /** One trip laid out as a notes page, or null. */
  notebookPage: (trip: string): NotebookPage | null => JSON.parse(notebook_page(trip)),
  /** Writes one reading of a shot (tape in metres; compass cells are magnetic degrees); blank clears it. */
  notebookSetReading: (shot: string, which: 'distance' | 'az_fs' | 'az_bs' | 'inc_fs' | 'inc_bs', value: number | null): string => notebook_set_reading(shot, which, value === null ? '' : String(value)),
  /** Writes the dimensions beside a station line (`target` is the arriving shot, or the station). */
  notebookSetWalls: (target: string, w: Lrud): string => notebook_set_walls(target, JSON.stringify(w)),
  /** Writes the note on a notebook line (`source` from the page). */
  notebookSetNote: (source: string, text: string): string => notebook_set_note(source, text),
  notebookSetTripField: (trip: string, field: 'name' | 'date' | 'team' | 'instruments', text: string): string => notebook_set_trip_field(trip, field, text),
  /** Changes a trip's declination: every bearing in the trip turns by the difference. */
  notebookSetDeclination: (trip: string, degrees: number): string => notebook_set_declination(trip, degrees),
  /** Adds a shot at the end of a page (`to` empty for a splay). */
  notebookAddShot: (trip: string, from: string, to: string, splay: boolean): string => notebook_add_shot(trip, from, to, splay),
  notebookRemoveShot: (shot: string): string => notebook_remove_shot(shot),
  notebookRenameStation: (station: string, name: string): string => notebook_rename_station(station, name),
  /** Revises which stations a shot joins, and leg or splay (an empty `to`): the phone's Previous shot. One step in `notebook`. */
  notebookReviseShot: (shot: string, from: string, to: string): string => notebook_revise_shot(shot, from, to),
  /** Starts a new trip; returns its id, or `error: ...`. */
  notebookNewTrip: (name: string): string => notebook_new_trip(name),
  /** Deletes a trip and everything it owns (one undo step). `ok`, or `error: ...`. */
  notebookRemoveTrip: (trip: string): string => notebook_remove_trip(trip),
  /** What deleting a trip would take, for the confirm. Null when it cannot be deleted. */
  notebookTripRemoval: (trip: string): { shots: number; stations: number; drawn: number } | null => {
    const r = notebook_trip_removal(trip);
    return r.startsWith('error') ? null : JSON.parse(r);
  },
  /** One trip's settings and totals (a picked trip's registry settings read them), or null. */
  tripDetail: (trip: string): TripDetail | null => JSON.parse(trip_detail(trip)),
  // ---- layers (crates/cave-layers): every edit is one undo step in `layers` (a move: in the panel of the pick); each
  // resolves the palette and layer looks again so scenes and sheets redraw ----
  /** Every layer with something on it, in list order (the survey's drawings too, with a count of 0). */
  layersList: (): LayerRow[] => JSON.parse(layers_list()),
  /** Sets a layer's switch (`1`/`0`), name, note or look part (empty clears an own layer's part). `ok` or `error: …`. */
  layerSet: (id: string, part: LayerPart, value: string): string => afterLayer(layer_set(id, part, value)),
  /** New layer from picked: a layer of your own called `name` with the picked drawn things on it. The new id, or `error: …`. */
  layerNewFrom: (ids: string[], name: string): string => afterLayer(layer_new_from(JSON.stringify(ids), name)),
  /** Moves the picked drawn things onto `layer`, as one undo step in `scope` (the panel they were picked in). */
  layerMove: (ids: string[], layer: string, scope: Scope): string => afterLayer(layer_move(JSON.stringify(ids), layer, scope)),
  /** Deletes a layer of your own; its things go back to their kinds' layers. */
  layerDelete: (id: string): string => afterLayer(layer_delete(id)),
  /** Every layer group, top-level groups before their children. */
  layerGroups: (): LayerGroupRow[] => JSON.parse(layer_groups()),
  /** Makes a group, inside top-level group `parent` ('' at the top). The new id, or `error: …`. */
  layerGroupNew: (name: string, parent = ''): string => afterLayer(layer_group_new(name, parent)),
  /** Renames a group. */
  layerGroupRename: (id: string, name: string): string => afterLayer(layer_group_rename(id, name)),
  /** Deletes a group: its child groups move up, its layers stay. */
  layerGroupDelete: (id: string): string => afterLayer(layer_group_delete(id)),
  /** Files a layer in a group (`on`) or takes it out. */
  layerFile: (layer: string, group: string, on: boolean): string => afterLayer(layer_file(layer, group, on)),
  /** Every saved layer state, by name. */
  layerStates: (): LayerStateRow[] => JSON.parse(layer_states()),
  /** Saves every listed layer's switches and look as a state. The new id, or `error: …`. */
  layerStateSave: (name: string): string => afterLayer(layer_state_save(name)),
  /** Puts back what a saved state records. */
  layerStateApply: (id: string): string => afterLayer(layer_state_apply(id)),
  /** Deletes a saved state. */
  layerStateDelete: (id: string): string => afterLayer(layer_state_delete(id)),
  /** Renames a saved state. */
  layerStateRename: (id: string, name: string): string => afterLayer(layer_state_rename(id, name)),
  /** Saved state `id` as the text of a `.cavelayers` file, or `error: …`. */
  layerStateExport: (id: string): string => layer_state_export(id),
  /** A new saved state from a `.cavelayers` file's text (a taken name gets " (2)"): its id, or `error: …`. */
  layerStateImport: (text: string): string => afterLayer(layer_state_import(text)),
  /** Shows only these layers and hides the rest, keeping how each was. */
  layerIsolate: (ids: string[]): string => afterLayer(layer_isolate(JSON.stringify(ids))),
  /** Ends an isolate: every layer back as it was. */
  layerUnisolate: (): string => afterLayer(layer_unisolate()),
  /** Every trip in survey order with its switches and the layers it has things on, in one read. */
  layersTrips: (): (TripLayers & { id: string; name: string; date: string })[] => JSON.parse(layers_trips()),
  /** The layers the things `ids` may all be moved onto: your own, then their kind's default when they share one. */
  layerMoveTargets: (ids: string[]): { id: string; name: string; full: string }[] => JSON.parse(layer_move_targets(JSON.stringify(ids))),
  /** A trip's switches and the layers it has things on (`null` for no such trip). */
  tripLayers: (trip: string): TripLayers | null => {
    const r = trip_layers(trip);
    return r.startsWith('error:') ? null : JSON.parse(r);
  },
  /** Switches a trip's Show, Lock or Plot. */
  tripSwitch: (trip: string, part: TripSwitch, on: boolean): string => afterLayer(trip_switch(trip, part, on)),
  /** Switches Show, Lock or Plot for a trip's things on one layer. */
  tripLayerSwitch: (trip: string, layer: string, part: TripSwitch, on: boolean): string => afterLayer(trip_layer_switch(trip, layer, part, on)),
  /** The layer each thing is on, in the same order (`null` for an id that is on no layer). */
  layersOf: (ids: string[]): (string | null)[] => JSON.parse(layers_of(JSON.stringify(ids))),
  /** Every live thing on a layer (ids): Select objects on layer. */
  layerThings: (layer: string): string[] => JSON.parse(layer_things(layer)),
  // ---- trips' teams and the cave's cavers (crates/cave-team) ----
  /** A trip's team as its chips show it. */
  tripTeam: (trip: string): TeamMember[] => JSON.parse(trip_team(trip)),
  /** Everyone who worked on the cave: its cavers (trip count, first and last trip) and whoever edited it. */
  caverList: (): CaverRow[] => JSON.parse(caver_list()),
  /** Puts the caver called `name` on the trip (making the caver when the cave has none of that name). */
  tripAddMember: (trip: string, name: string, scope: Scope = 'notebook'): string => trip_add_member(trip, name, scope),
  /** Puts one of this cave's cavers on the trip by id (a pick from this cave's list; no name is matched). */
  tripAddCaver: (trip: string, caver: string, scope: Scope = 'notebook'): string => trip_add_caver(trip, caver, scope),
  /** Takes a caver off a trip (the caver stays in the cave). */
  tripRemoveMember: (trip: string, caver: string, scope: Scope = 'notebook'): string => trip_remove_member(trip, caver, scope),
  /** What a caver did on a trip (`instruments`, `book`, `sketch`, `point`, or free text). */
  tripSetRole: (trip: string, caver: string, role: string, scope: Scope = 'notebook'): string => trip_set_role(trip, caver, role, scope),
  /** What a caver draws on the trip's phones in cave mode: `plan`, `profile`, `section`, comma-separated ('' for none). */
  tripSetDraws: (trip: string, caver: string, draws: string, scope: Scope = 'notebook'): string => trip_set_draws(trip, caver, draws, scope),
  /** Renames a caver; the id stays. */
  caverRename: (caver: string, name: string, scope: Scope = 'cavers'): string => caver_rename(caver, name, scope),
  /** The note kept about a caver (a caver's Note in the property registry). */
  setCaverNote: (caver: string, note: string, scope: Scope = 'cavers'): string => caver_set_note(caver, note, scope),
  /** Folds caver `from` into `into`: every trip moves, `from` is kept as a record that it is `into` now. */
  caverMerge: (from: string, into: string, scope: Scope = 'cavers'): string => caver_merge(from, into, scope),
  /** A trip's station prefix (empty clears it). */
  tripSetPrefix: (trip: string, prefix: string, scope: Scope = 'notebook'): string => trip_set_prefix(trip, prefix, scope),
  /** The station a trip starts from (id; empty clears it). */
  tripSetStart: (trip: string, station: string, scope: Scope = 'notebook'): string => trip_set_start(trip, station, scope),
  /** The names of the other trips already using `prefix`. */
  tripPrefixClashes: (trip: string, prefix: string): string[] => JSON.parse(trip_prefix_clashes(trip, prefix)),
  /** The prefix to suggest for a trip: the first letter no other trip or station name uses ('' when none is left). */
  tripNextPrefix: (trip: string): string => trip_next_prefix(trip),
  /** Who took each photo (photos with no credit left out). */
  photoByList: (): { photo: string; caver: string; name: string }[] => JSON.parse(photo_by_list()),
  /** Credits photos to a caver ('' for not known). */
  photoSetBy: (ids: string[], caver: string, scope: Scope = 'photos'): string => photo_set_by(JSON.stringify(ids), caver, scope),
  /** Who a photo taken now on `trip` is credited to (caver id or ''): its photographer, or of several the `remembered` one. */
  tripPhotographer: (trip: string, remembered = ''): string => trip_photographer(trip, remembered),
  /** Who recorded each voice note (notes with no one recorded left out). */
  noteByList: (): { note: string; caver: string; name: string }[] => JSON.parse(note_by_list()),
  /** Says voice notes were recorded by a caver ('' for not known). */
  noteSetBy: (ids: string[], caver: string, scope: Scope = 'notes'): string => note_set_by(JSON.stringify(ids), caver, scope),
  /** Says voice notes were recorded by the caver called `name` (the person using the phone; made when the cave has none). */
  noteSetByName: (ids: string[], name: string, scope: Scope = 'notes'): string => note_set_by_name(JSON.stringify(ids), name, scope),
  // ---- the in-cave Survey (cave-session, cave-instrument): every call answers with one step ----
  /** Makes the Survey session ready for a trip. */
  surveySyncTrip: (trip: string): Step => JSON.parse(survey_sync_trip(trip)),
  surveySnapshot: (): Step => JSON.parse(survey_snapshot()),
  /** Brings a link up: `x1`, `sap6`, `sap5`, `bric`, `capture` or `sim` (with `{device, quirk}`). */
  surveyConnect: (kind: string, options: object = {}): Step => JSON.parse(survey_connect(kind, JSON.stringify(options))),
  /** A frame from the instrument (`frame`, or a BRIC's `primary`, `meta`, `errors`). */
  surveyFrame: (kind: string, bytes: Uint8Array): Step => JSON.parse(survey_frame(kind, bytes)),
  surveyFlushLink: (): Step => JSON.parse(survey_flush_link()),
  surveyDisconnect: (): Step => JSON.parse(survey_disconnect()),
  surveyLinkDown: (): Step => JSON.parse(survey_link_down()),
  /** The simulator shoots a whole station. */
  surveySimStation: (walls: boolean): Step => JSON.parse(survey_sim_station(walls)),
  surveySettleNow: (): Step => JSON.parse(survey_settle_now()),
  surveyAccept: (): Step => JSON.parse(survey_accept()),
  surveyDiscard: (): Step => JSON.parse(survey_discard()),
  surveyMemoryDone: (): Step => JSON.parse(survey_memory_done()),
  surveyArmFeature: (symbol: string, label: string): Step => JSON.parse(survey_arm_feature(symbol, label)),
  surveyCancelFeature: (): Step => JSON.parse(survey_cancel_feature()),
  surveyAddStored: (): Step => JSON.parse(survey_add_stored()),
  surveyDiscardStored: (): Step => JSON.parse(survey_discard_stored()),
  surveyUndoLast: (): Step => JSON.parse(survey_undo_last()),
  surveySetMode: (mode: string): Step => JSON.parse(survey_set_mode(mode)),
  surveySetBacksights: (on: boolean): Step => JSON.parse(survey_set_backsights(on)),
  surveySetAuto: (auto: boolean): Step => JSON.parse(survey_set_auto(auto)),
  surveySkipBacksight: (): Step => JSON.parse(survey_skip_backsight()),
  surveyNextStation: (): Step => JSON.parse(survey_next_station()),
  /** Steps back to the station before the standing one. */
  surveyPreviousStation: (): Step => JSON.parse(survey_previous_station()),
  surveySetNames: (from: string, to: string): Step => JSON.parse(survey_set_names(from, to)),
  /** A shot read on a manual instrument and typed in (metres, degrees; `to` empty or `-` is a splay; backsights null when not read). */
  surveyTypedShot: (from: string, to: string, distance: number, azimuth: number, inclination: number, backAzimuth: number | null, backInclination: number | null): Step =>
    JSON.parse(survey_typed_shot(from, to, distance, azimuth, inclination, backAzimuth === null ? '' : String(backAzimuth), backInclination === null ? '' : String(backInclination))),
  surveySetStandingWall: (side: string, value: number | null): Step => JSON.parse(survey_set_standing_wall(side, value === null ? '' : String(value))),
  /** Starts a sweep from the screen (`lrud` or `room`): every shot until Finish is a sweep shot at the standing station. */
  surveyStartSweep: (kind: string): Step => JSON.parse(survey_start_sweep(kind)),
  surveyFinishSweep: (): Step => JSON.parse(survey_finish_sweep()),
  /** What a sweep the instrument starts on its own is checked as. */
  surveySetSweepKind: (kind: string): Step => JSON.parse(survey_set_sweep_kind(kind)),
  /** How much a sweep is asked for: `manual` or `digital`. */
  surveySetStandard: (standard: string): Step => JSON.parse(survey_set_standard(standard)),
  /** How touchy to be about the X1's accuracy complaints: strict, normal or relaxed. */
  surveySetAccuracy: (level: string): Step => JSON.parse(survey_set_accuracy(level)),
  /** Opens (fresh) or closes the calibration guide; tells it the X1 reset its group; a simulated calibration shot. */
  surveyCalibrationStart: (): Step => JSON.parse(survey_calibration_start()),
  surveyCalibrationStop: (): Step => JSON.parse(survey_calibration_stop()),
  surveyCalibrationResetGroup: (): Step => JSON.parse(survey_calibration_reset_group()),
  surveySimCalibrationShot: (): Step => JSON.parse(survey_sim_calibration_shot()),
  /** The simulator fires one shot of its script. */
  surveySimShot: (): Step => JSON.parse(survey_sim_shot()),
  /** One simulated sweep shot of this kind. */
  surveySimSweepShot: (kind: string, aim = -1): Step => JSON.parse(survey_sim_sweep_shot(kind, aim)),
  /** The instruments' Bluetooth ids and names, and the simulator's devices and quirks. */
  instrumentCatalog: (): Catalog => JSON.parse(instrument_catalog()),
  /** X1 firmware flashing (cave_instrument::cavway_flash): what a file is, the boot-mode check, the flash's steps. */
  x1fwInspect: (b: Uint8Array): X1FwImage => JSON.parse(x1fw_inspect(b)),
  x1fwHelloFrame: (): Uint8Array => x1fw_hello_frame(),
  x1fwHelloAnswer: (b: Uint8Array): number => x1fw_hello_answer(b),
  x1fwBegin: (b: Uint8Array): X1FwStep => JSON.parse(x1fw_begin(b)),
  x1fwBytes: (b: Uint8Array): X1FwStep | null => JSON.parse(x1fw_bytes(b)),
  x1fwTimeout: (): X1FwStep => JSON.parse(x1fw_timeout()),
  x1fwProgress: (): { done: number; total: number; phase: string; resends: number } | null => JSON.parse(x1fw_progress()),
  instrumentIdentify: (name: string, services: string[]): { identified: Identified | null; nordicUart: boolean } => JSON.parse(instrument_identify(name, JSON.stringify(services))),
  // ---- object snap (cave-snap): what a point pick can land on ----
  /** The modes the settings list and the override menu offer, and the default settings. */
  snapCatalog: (): SnapCatalog => JSON.parse(snap_catalog()),
  /** What the cursor (pixels) can snap to in a scene. */
  snapPick: (scene: SnapScene, x: number, y: number, settings: SnapSettings, session: SnapSession): SnapResult => JSON.parse(snap_pick(JSON.stringify(scene), x, y, JSON.stringify(settings), JSON.stringify(session))),
  /** A pick landed on a world point: the point to use (null when the pick only set something up) and the session after it. */
  snapCommit: (session: SnapSession, p: V3): SnapOutcome => JSON.parse(snap_commit(JSON.stringify(session), p[0], p[1], p[2])),
  snapAcquire: (session: SnapSession, a: SnapAcquired): SnapSession => JSON.parse(snap_session('acquire', JSON.stringify(session), JSON.stringify(a))),
  /** The next pick searches only this mode (or sets the reference up); `null` returns to the running modes. */
  snapOnePick: (session: SnapSession, mode: SnapMode | null): SnapSession => JSON.parse(snap_session('one_pick', JSON.stringify(session), JSON.stringify(mode))),
  snapCancel: (session: SnapSession): SnapSession => JSON.parse(snap_session('cancel', JSON.stringify(session), 'null')),
  snapLastPoint: (session: SnapSession, p: V3 | null): SnapSession => JSON.parse(snap_session('last', JSON.stringify(session), JSON.stringify(p))),
  /** The point `distance` along a straight guide. */
  snapAlong: (guide: SnapGuide, distance: number): V3 | null => JSON.parse(snap_along(JSON.stringify(guide), distance)),
  // ---- the sketchpad's geometry (cave-sketch) ----
  /** A trip's page as the shots and passage dimensions the sketchpad draws. */
  sketchSource: (trip: string): SketchSource | null => JSON.parse(sketch_source(trip)),
  sketchViews: (source: SketchSource, station: string | null): SketchViews | null => JSON.parse(sketch_views(JSON.stringify(source), station ?? '')),
  sketchAnchor: (stations: Mark[], pts: [number, number][], kind: string, widths: number[] | null): Anchored | null => JSON.parse(sketch_anchor(JSON.stringify(stations), JSON.stringify(pts), kind, JSON.stringify(widths))),
  sketchPlace: (stations: Mark[], stroke: Anchored): [number, number][] | null => JSON.parse(sketch_place(JSON.stringify(stations), JSON.stringify(stroke))),
  /** Every page with matches and the trips it goes with (the trips of the stations it is matched to, worked out, never stored). */
  scanPageTrips: (): { path: string; trips: string[]; home: string | null }[] => JSON.parse(scan_page_trips()),
  /** The trip a page's matches, outlines and looks are kept on (or go to: the first trip of `station`, else the first trip); '' with no trips. Where they are kept, not the page's trips. */
  scanHolder: (path: string, station = ''): string => scan_holder(path, station),
  /** Every page the cave keeps something for (matches, an outline, a look, an old link): the pages that go inside the cave file. */
  scanKeptPages: (): string[] => JSON.parse(scan_kept_pages()),
  /** Where each scan placed in a view sits now (`map`, `profile:<run>` or `section:<station>`). */
  /** Every scan placed in a Profile, by run, for the Map to stand up. */
  scanProfilePlacements: (adjusted: boolean): ProfileScans[] => JSON.parse(scan_profile_placements(adjusted)),
  scanPlacements: (view: string, adjusted: boolean): ScanPlacement[] => JSON.parse(scan_placements(view, adjusted)),
  /** The stations a view shows: what a spot on a scan can be matched to there. */
  scanViewStations: (view: string, adjusted: boolean): { id: string; label: string }[] => JSON.parse(scan_view_stations(view, adjusted)),
  scanAlignment: (trip: string, view: string, path: string): ScanAlignment | null => JSON.parse(scan_alignment(trip, view, path)),
  /** Matches a spot on a scan (pixels from its top left) with a station (its id) or a point in the view (`x:y`, metres). */
  scanAddAnchor: (trip: string, view: string, path: string, px: number, py: number, target: string): string => scan_add_anchor(trip, view, path, px, py, target),
  scanRemoveAnchor: (trip: string, view: string, path: string, index: number): string => scan_remove_anchor(trip, view, path, index),
  /** Keeps a scan's matches as right against the survey as it is now (its drift starts again from zero). */
  scanKeepMatches: (trip: string, view: string, path: string): string => scan_keep_matches(trip, view, path),
  scanSetMode: (trip: string, view: string, path: string, mode: 'rigid' | 'warp' | 'rubber'): string => scan_set_mode(trip, view, path, mode),
  /** The outline a scan is trimmed to in a view (scan pixels), or null. */
  scanTrim: (trip: string, view: string, path: string): [number, number][] | null => JSON.parse(scan_trim(trip, view, path)),
  /** Trims a scan to a traced outline (thinned to within `tolerance` pixels); an empty outline takes the trim off. */
  scanSetTrim: (trip: string, view: string, path: string, outline: [number, number][], tolerance = 1.5): string => scan_set_trim(trip, view, path, JSON.stringify(outline), tolerance),
  /** How a scan (`path`, with its piece mark for a second sketch) is drawn on a trip in a view. */
  scanLook: (trip: string, view: string, path: string): ScanLook => JSON.parse(scan_look(trip, view, path)),
  /** Sets how a scan is drawn on a trip in a view (kept in the cave; undone in the scans' history). */
  scanSetLook: (trip: string, view: string, path: string, look: ScanLook): string => scan_set_look(trip, view, path, look.clean, look.strength, look.opacity),
  /** Every sketch looped on a scan page, with how it stands (Trim & Place; its edits undo in `place`). */
  sketchList: (adjusted: boolean): ScanSketch[] => JSON.parse(sketch_list(adjusted)),
  /** A sketch with a pin (by its place in the list), wall or turn tried on it; nothing is written. */
  sketchTry: (id: string, trial: { pin?: [number, number, number]; wall?: [number, number]; turn?: number }, adjusted: boolean): SketchTry | null => JSON.parse(sketch_try(id, JSON.stringify(trial), adjusted)),
  /** The survey of one view (`map`, `profile:<run>`, `section:<station>`). */
  sketchView: (view: string, adjusted: boolean): SketchView => JSON.parse(sketch_view(view, adjusted)),
  /** Loops a new sketch: `ok:<id>` or `error: ...`. */
  sketchAdd: (page: string, outline: [number, number][], tolerance: number, kind: SketchKind | '', by: string): string => sketch_add(page, JSON.stringify(outline), tolerance, kind, by),
  sketchRemove: (id: string): string => sketch_remove(id),
  sketchSetKind: (id: string, kind: SketchKind): string => sketch_set_kind(id, kind),
  /** Names a spot, or moves the one that station has; the station may not be surveyed yet. */
  sketchSetPin: (id: string, name: string, x: number, y: number): string => sketch_set_pin(id, name, x, y),
  sketchRemovePin: (id: string, name: string): string => sketch_remove_pin(id, name),
  sketchSetWall: (id: string, side: SketchSide | '', x = 0, y = 0): string => sketch_set_wall(id, side, x, y),
  sketchSetFit: (id: string, fit: 'rigid' | 'warp' | 'rubber'): string => sketch_set_fit(id, fit),
  sketchSetTurn: (id: string, turn: number): string => sketch_set_turn(id, turn),
  sketchSetDone: (id: string, done: boolean): string => sketch_set_done(id, done),
  /** Says the sketch still fits the survey as it is now; it stays complete. */
  sketchKeep: (id: string): string => sketch_keep(id),
  sketchSetLook: (id: string, look: ScanLook): string => sketch_set_look(id, look.clean, look.strength, look.opacity),
  /** Every scanned page marked complete (paths). */
  scanCompleted: (): string[] => JSON.parse(scan_completed()),
  /** Marks pages complete or incomplete (one undoable edit in the Scans history). */
  scanSetComplete: (paths: string[], complete: boolean): string => scan_set_complete(JSON.stringify(paths), complete),
  /** Every page hidden in CaveCAD (paths). Hidden is only out of sight: the page and everything about it is kept. */
  scanHidden: (): string[] => JSON.parse(scan_hidden()),
  /** Hides pages in CaveCAD or shows them again (one undoable edit in the Scans history); nothing is deleted. */
  scanSetHidden: (paths: string[], hidden: boolean): string => scan_set_hidden(JSON.stringify(paths), hidden),
  /** Every folder taken out of Scans (paths). Its pages, and any that turn up in it later, are out of sight; nothing is deleted. */
  scanFoldersOff: (): string[] => JSON.parse(scan_folders_off()),
  /** Takes folders out of Scans or puts them back (one undoable edit in the Scans history); no file is touched. */
  scanSetFoldersOff: (paths: string[], off: boolean): string => scan_set_folders_off(JSON.stringify(paths), off),
  /** What the shelf shows about the open cave, or null when none is open. */
  shelfSummary: (): CaveSummary | null => JSON.parse(shelf_summary()),
  /** The same for a cave kept as DXF text, without opening it (null when it is not a cave). */
  shelfSummarize: (dxf: string): CaveSummary | null => JSON.parse(shelf_summarize(dxf)),
  /** The same for a sample cave given as shot-list JSON. */
  shelfSummarizeDemo: (json: string): CaveSummary | null => JSON.parse(shelf_summarize_demo(json)),
  /** Starts a brand new cave with one empty trip (`ft` or `m`); returns `ok` or `error: ...`. */
  newCave: (name: string, trip: string, unit: 'ft' | 'm'): string => restyled(new_cave(name, trip, unit)),
  /** The folder a cave's name becomes. */
  folderName: (name: string): string => folder_name(name),
  /** The project folder's rules for what is in it (see `folder_plan` in cave-wasm). */
  folderPlan: (inside: string[] | null, backups: string[], stem: string, now: string): FolderPlan => JSON.parse(folder_plan(JSON.stringify(inside), JSON.stringify(backups), stem, now)),
  /** Goes up whenever the open cave really changes; compared with the value at the last save. */
  revision: (): number => revision(),
  /** Local edits since the last call (JSON ops, as a string; `[]` when none). */
  syncOutbox: (): string => sync_outbox(),
  /** Applies ops made on another device; returns how many applied. */
  syncApply: (ops: string): number => restyledIf(sync_apply(ops), (n) => n > 0),
  /** The whole cave as JSON ops. */
  syncSnapshot: (): string => sync_snapshot(),
  /** Who is editing, for the cave file's history (identity.ts). */
  setIdentity: (i: { userId: string; kind: 'member' | 'guest'; name: string; guestName: string; memberId: string; device: string; guestId: string }): void => set_identity(i.userId, i.kind, i.name, i.guestName, i.memberId, i.device, i.guestId),
  /** Writes what was done since last time into the open cave's log and returns the cave file's tables as JSON; `error: ...` on failure. */
  fileImage: (caveId: string, name: string, generator: string): string => file_image(caveId, name, generator, Date.now()),
  /** Opens a cave from the tables of a cave file. */
  syncLoadImage: (image: string): { ok: true; readOnly: string | null; warnings: string[] } | { ok: false; error: string } => {
    const r = restyled(sync_load_image(image));
    return r.startsWith('error:') ? { ok: false, error: r.replace(/^error: /, '') } : { ok: true, ...JSON.parse(r) };
  },
  /** The ops a cave file's image holds, as `syncSnapshot` gives them (for summaries); null when unreadable. */
  imageOps: (image: string): string | null => {
    const r = oplog_image_ops(image);
    return r.startsWith('error:') ? null : r;
  },
  /** Merges another copy of the same cave (a stored file's tables) into the open one; returns how many ops were new, or null when it could not (a copy of a different cave is refused). */
  mergeImage: (image: string): number | null => {
    const r = restyledIf(merge_image(image), okCount);
    return r.startsWith('ok:') ? Number(r.slice(3)) : null;
  },
  /** Merges the cave of a sync file from another device into the open one: how many changes were new, or why not (`otherCave`: it is another cave's, and nothing changed). */
  mergeCopy: (image: string): { ok: true; added: number; touched: Touched[] } | { ok: false; error: string; otherCave: boolean } => {
    const r = restyledIf(merge_image_report(image), (x) => notError(x) && (JSON.parse(x) as { added: number }).added > 0);
    if (!r.startsWith('error:')) {
      const j = JSON.parse(r) as { added: number; touched: Touched[] };
      return { ok: true, added: j.added, touched: j.touched }; // what the applied ops touched: the sync's Details
    }
    const error = r.replace(/^error: /, '');
    return { ok: false, error, otherCave: error === NOT_THIS_CAVE };
  },
  /** What bringing the cave in `image` in would do (crates/cave-fold `Preview`), with these ties and prefix (omitted: the offered one; '' keeps both names). Changes nothing. */
  bringInPreview: (image: string, ties: BringInTie[], prefix?: string): BringInPreview | { error: string } => {
    const r = bring_in_preview(image, JSON.stringify(ties), prefix === undefined ? '' : JSON.stringify(prefix));
    return r.startsWith('error:') ? { error: r.replace(/^error: /, '') } : (JSON.parse(r) as BringInPreview);
  },
  /** Brings the cave in `image` into the open cave: all its changes, then one step "Bring in <name>" that no panel undoes. `problem`: their changes came in but that step could not be recorded. */
  bringIn: (image: string, choices: BringInChoices): { ok: true; added: number; touched: Touched[]; problem?: string } | { ok: false; error: string } => {
    const r = restyledIf(bring_in(image, JSON.stringify(choices)), notError);
    return r.startsWith('error:') ? { ok: false, error: r.replace(/^error: /, '') } : { ok: true, ...(JSON.parse(r) as { added: number; touched: Touched[]; problem?: string }) };
  },
  /** Brings a later file of a cave already brought in: its new changes, then the renames and ties they call for. `problem` as `bringIn`. */
  bringInAgain: (image: string): { ok: true; added: number; touched: Touched[]; problem?: string } | { ok: false; error: string } => {
    const r = restyledIf(bring_in_again(image), notError);
    return r.startsWith('error:') ? { ok: false, error: r.replace(/^error: /, '') } : { ok: true, ...(JSON.parse(r) as { added: number; touched: Touched[]; problem?: string }) };
  },
  /** The ids of the caves the cave in `image` holds (its bring-in records), without opening it. */
  foldIdsOf: (image: string): string[] => JSON.parse(fold_ids_of_image(image)),
  /** Whether the open cave holds every change of the cave in `image`. */
  holdsAllOf: (image: string): boolean => holds_all_of_image(image),
  /** What the open cave holds that a person should look at after a sync (`cave_doc::validate`): shared station names, references to deleted things, empty required fields. */
  checkIssues: (): CaveIssue[] => JSON.parse(check_issues()),
  /**
   * Rebuilds a cave file's tables from damaged ones, as a new cave (nothing is opened or changed). `keep`: `readable` for every
   * change that still checks out, `last-good` for the cave as it was just before the first damaged or missing change.
   */
  recoverImage: (image: string, keep: 'readable' | 'last-good'): { image: string; kept: number; damaged: number; missing: number; after: number; upTo: number | null; vouched: boolean; snapshotLost: boolean } | { error: string } => {
    const r = recover_image(image, keep, Date.now());
    return r.startsWith('error:') ? { error: r.replace(/^error: /, '') } : JSON.parse(r);
  },
  // ---- the repair bench of a recovered cave (cave_oplog::bench; lib/repair.svelte.ts drives it) ----
  /** The damaged stretch of the open cave's log, step by step, with what is staged; null when it cannot be read. */
  repairSection: (): RepairSection | null => {
    const r = repair_section();
    return r.startsWith('error:') ? null : JSON.parse(r);
  },
  /** How many damaged changes the open cave still has set aside (0 for an ordinary cave). */
  repairOpen: (): number => repair_open(),
  /** Searches for the open damaged changes by their hashes and stages what it finds; how many, or a sentence. */
  repairTryHash: (): number | string => countOrWhy(repair_try_hash(0)),
  /** Stages what another copy of this cave (a file's tables) can give back; how many, or a sentence. */
  repairFromCopy: (image: string, source: string): number | string => countOrWhy(repair_from_copy(image, source)),
  /** Stages what the server's history of this cave (JSON ops) can give back; how many, or a sentence. */
  repairFromOps: (ops: string, source: string): number | string => countOrWhy(repair_from_ops(ops, source)),
  /** One bench action on a damaged change; '' or a sentence saying why not. */
  repairAct: (action: 'accept' | 'retype' | 'leave-out' | 'unstage', key: string, text = ''): string => {
    const r = repair_act(action, key, text);
    return r === 'ok' ? '' : r.replace(/^error: /, '');
  },
  /** Takes everything off the repair bench. */
  repairClear: (): void => repair_clear(),
  /** A plan of the cave as it was at a step (every change up to `until`), with the given objects marked; null when it cannot be made. */
  repairPlan: (until: string, marked: string[], also: string[]): DamagePlanData | null => {
    const r = repair_plan(until, JSON.stringify(marked), JSON.stringify(also));
    return r.startsWith('error:') ? null : { damagedCount: 0, afterCount: 0, missing: false, ...JSON.parse(r) };
  },
  /** Puts everything staged back into the open cave; what was done, or a sentence. */
  repairPutBack: (): { restored: number; accepted: number; retyped: number; left_out: number } | string => {
    const r = restyledIf(repair_put_back(Date.now()), notError);
    return r.startsWith('error:') ? r.replace(/^error: /, '') : JSON.parse(r);
  },
  /** Renames the open cave; `ok` or `error: ...`. */
  setCaveName: (name: string): string => set_cave_name(name),
  /** A plan of a damaged cave (from its file's tables) with the damaged parts marked, for the Cave Shelf; null when it cannot be made. */
  damagePlan: (image: string): DamagePlanData | null => {
    const r = damage_plan(image);
    return r.startsWith('error:') ? null : JSON.parse(r);
  },
  /** Checks a cave file's tables against their hashes. */
  verifyImage: (image: string): { rows: number; bad: [number, string][]; badCheckpoints: number[] } | null => {
    const r = oplog_verify_image(image);
    return r.startsWith('error:') ? null : JSON.parse(r);
  },
  /** Replaces the open cave with one rebuilt from ops; `ok` or `error: ...`. */
  syncLoad: (ops: string): string => restyled(sync_load(ops)),
  scene: (adjusted: boolean, filter = '{}'): Scene => JSON.parse(scene(adjusted, filter)),
  /** Which drawn lines run under another passage, for a camera looking from `dir` toward the cave (for perspective, `dir` is the eye's position). */
  shading: (adjusted: boolean, dir: [number, number, number], perspective: boolean, filter = '{}'): Scene['shading'] => JSON.parse(shading(adjusted, dir[0], dir[1], dir[2], perspective, filter)),
  /** Opens a cave from DXF text; nothing changes unless it opens completely. */
  openDxf: (text: string): { ok: boolean; message: string; warnings: string[] } => JSON.parse(restyled(open_dxf(text))),
  /** The open cave as DXF text (the whole cave is inside the file). */
  saveDxf: (adjusted: boolean): string => save_dxf(adjusted),
  /** The survey data formats that can be imported and exported (Compass, Walls, Survex, Therion, CSV). */
  surveyFormats: (): SurveyFormat[] => JSON.parse(survey_formats()),
  /** Opens a survey data file as the cave. `others` are the other files picked with it, which a Therion file's `input` lines are found among. */
  importSurvey: (name: string, text: string, others: Record<string, string> = {}): { ok: boolean; message: string; warnings: string[] } => JSON.parse(restyled(import_survey(name, text, JSON.stringify(others)))),
  /** Opens a TopoDroid archive (its files, unzipped) as the cave: its survey and its plan sketches. */
  importTopodroid: (name: string, files: { name: string; data: Uint8Array }[]): { ok: boolean; message: string; warnings: string[] } => {
    const total = files.reduce((n, f) => n + f.data.length, 0);
    const data = new Uint8Array(total);
    const index: [string, number, number][] = [];
    let at = 0;
    for (const f of files) {
      data.set(f.data, at);
      index.push([f.name, at, f.data.length]);
      at += f.data.length;
    }
    return JSON.parse(restyled(import_topodroid(name, JSON.stringify(index), data)));
  },
  /** Opens a whole folder (path to text) as the cave: through its project file when it has one, else every survey file in it. */
  importFolder: (files: Record<string, string>): { ok: boolean; message: string; warnings: string[] } => JSON.parse(restyled(import_folder(JSON.stringify(files)))),
  /** The open cave as a survey data file in the format with this id. */
  exportSurvey: (format: string): { ok: boolean; text: string; extension: string; message: string } => JSON.parse(export_survey(format)),
  /** The whole cave in CaveCAD's own format: every op, as JSON text. */
  saveNative: (): string => sync_snapshot(),
  /** Opens a cave from its own format (JSON ops). Returns `ok` or `error: ...`. */
  openNative: (ops: string): string => restyled(sync_load(ops)),
  shelfSummarizeNative: (ops: string): CaveSummary | null => JSON.parse(shelf_summarize_native(ops)),
  /** A plan picture of a cave version (its ops as JSON) without opening it: legs, walls, drawn lines and stations in metres. */
  previewOfOps: (ops: string): CavePicture | null => JSON.parse(preview_of_ops(ops)),
  /** Puts the open cave back to an earlier version of itself (its ops as JSON) as ONE new, undoable edit: nothing is forgotten. `ok:<changes>` or `error: ...`. */
  restoreToOps: (target: string, current: string, scope: Scope = 'map'): string => restyledIf(restore_to_ops(target, current, scope), okCount),
  /** The room id of a cave kept in its own format, without opening it ('' when none). */
  roomIdOfNative: (ops: string): string => room_id_of_native(ops),
  /** The stations a cross section can be cut at. */
  sectionStations: (adjusted: boolean, fillGaps: boolean, filter = '{}'): SectionStation[] => JSON.parse(section_stations(adjusted, fillGaps, filter)),
  /** The cross section at a station, with its sketches. */
  sectionAt: (adjusted: boolean, station: string, fillGaps: boolean, filter = '{}'): StationSection | null => JSON.parse(section_at(adjusted, station, fillGaps, filter)),
  /** Adds a stroke drawn on a station's cross section; every edit goes through the document's one edit path. */
  addSectionSketch: (station: string, kind: string, points: [number, number][], widths: number[] | null, closed: boolean, adjusted: boolean, text = '', style = ''): string => onDrawLayer('section', () => add_section_sketch(station, kind, JSON.stringify(points), widths ? JSON.stringify(widths) : '', closed, adjusted, text, style)),
  /** The cross-section sketches to show on the map. */
  mapSections: (adjusted: boolean, filter = '{}'): MapSection[] => JSON.parse(map_sections(adjusted, filter)),
  /** The profile sketches placed along their runs in 3D, for the map. */
  mapProfileSketches: (adjusted: boolean, filter = '{}'): ProfileSketch3d[] => JSON.parse(map_profile_sketches(adjusted, filter)),
  /** Places a station's section sketches by hand in a view (an undoable edit). */
  placeSection: (station: string, view: 'map' | 'profile', offset: [number, number, number]): string => place_section(station, view, offset[0], offset[1], offset[2]),
  /** Adds a line of `kind` drawn in plan on the map (anchored to the survey, undoable). */
  /** Outlines of the ground a round brush swept along a plan stroke, stopped at the walls (largest first). */
  brushOutlines: (stroke: [number, number][], radius: number, walls: [number, number][][]): [number, number][][] => JSON.parse(brush_outlines(JSON.stringify(stroke), radius, JSON.stringify(walls))),
  addMapLine: (kind: string, points: [number, number][], widths: number[] | null, closed: boolean, adjusted: boolean, text = '', style = ''): string => onDrawLayer('map', () => add_map_line(kind, JSON.stringify(points), widths ? JSON.stringify(widths) : '', closed, adjusted, text, style)),
  /** The id of the line most recently added (map, profile or section). */
  lastAddedId: (): string => last_added_id(),
  /** Pastes lines into a view as one undoable edit (`target` is the run or station, empty on the map): the new ids, or an error text. */
  pasteLines: (view: 'map' | 'profile' | 'section', target: string, adjusted: boolean, lines: { kind: string; points: number[][]; widths: number[] | null; closed: boolean; text: string; style: string; straight?: string; layer?: string }[]): { ids: string[] } | string => {
    const r = paste_lines(view, target, adjusted, JSON.stringify(lines));
    return r.startsWith('error:') ? r : (JSON.parse(r) as { ids: string[] });
  },
  /** Moves the fit points of a line already drawn (in the space it was drawn in); re-anchors it to the survey. */
  editLeader: (id: string, points: number[][], style: string, adjusted: boolean): string => edit_leader(id, JSON.stringify(points), style, adjusted),
  editLine: (id: string, points: [number, number][], widths: number[] | null, adjusted: boolean): string => edit_line(id, JSON.stringify(points), widths ? JSON.stringify(widths) : '', adjusted),
  /** The legs a map line hangs on (to glow) and the other level it could be on, or null. */
  mapLineLevel: (id: string, adjusted: boolean): { legs: [[number, number, number], [number, number, number]][]; other: [string, string] | null } | null => JSON.parse(map_line_level(id, adjusted)),
  /** Moves a map line onto the level of the leg between stations `a` and `b`. */
  reanchorLine: (id: string, a: string, b: string, adjusted: boolean): string => reanchor_line(id, a, b, adjusted),
  /** Hangs a map line that hops levels part way along back on the passage it starts on (one undo step in its view). */
  reattachLine: (id: string, adjusted: boolean): string => reattach_line(id, adjusted),
  /** Map lines that hop between passages on different levels. */
  hoppedLines: (adjusted: boolean): string[] => JSON.parse(hopped_lines(adjusted)),
  /** Re-attaches every hopped map line to its level; `ok <n>`. */
  fixHoppedLines: (adjusted: boolean): string => fix_hopped_lines(adjusted),
  /** Drawings nothing can show because a station they hang on is gone (a shot deleted). */
  hiddenDrawings: (adjusted: boolean): string[] => JSON.parse(hidden_drawings(adjusted)),
  /** Deletes those drawings: one undoable edit per view they were drawn in. `ok <n>` or `error: ...`. */
  deleteHiddenDrawings: (adjusted: boolean): string => delete_hidden_drawings(adjusted),
  /** Closes or opens a line already drawn. */
  setLineClosed: (id: string, closed: boolean): string => set_line_closed(id, closed),
  /** Changes what a line already drawn is (wall, ledge, ...). */
  setLineKind: (id: string, kind: string): string => set_line_kind(id, kind),
  /** What a drawn line is, or null when the id is not a drawn line. */
  setLineText: (id: string, text: string): string => set_line_text(id, text),
  /** The caver's note on a drawn line or area (not the words drawn on the map). */
  setLineNote: (id: string, text: string): string => set_line_note(id, text),
  /** The team's own note on a station that has no survey note written on it. */
  setStationTeamNote: (id: string, text: string): string => set_station_team_note(id, text),
  /** The team's note on a scanned page (path relative to the scans folder). */
  scanNote: (path: string): string => scan_note(path),
  setScanNote: (path: string, text: string): string => scan_set_note(path, text),
  /** The cave's photos, each with its station (or the label it waits for), caption, heading and tilt. */
  photoList: (): PhotoInfo[] => JSON.parse(photo_list()),
  /** Adds a photo as one undoable edit in `scope` (the panel it was taken or added in): its id and where its picture goes, or `error: ...`. */
  photoAdd: (p: NewPhoto, scope: Scope): { id: string; path: string } | string => {
    const r = photo_add(JSON.stringify(p), scope);
    return r.startsWith('error') ? r : (JSON.parse(r) as { id: string; path: string });
  },
  /** A fresh photo id and where its picture goes: the picture is kept there first, then added with `photoAdd({ id, ... })`. */
  photoNew: (ext: string): { id: string; path: string } => JSON.parse(photo_new(ext)),
  /** Where a retake of photo `id` with this picture goes (what `photoRetake` sets), or `error: ...`: kept there first. */
  photoRetakePath: (id: string, sha: string, ext: string): string => photo_retake_path(id, sha, ext),
  /** Replaces a photo's picture (Retake), one undoable edit in `scope`: where the new picture goes, or `error: ...`. */
  photoRetake: (id: string, p: Omit<NewPhoto, 'station' | 'label' | 'trip' | 'caption'>, scope: Scope): { path: string } | string => {
    const r = photo_retake(id, JSON.stringify(p), scope);
    return r.startsWith('error') ? r : (JSON.parse(r) as { path: string });
  },
  /** Moves photos to a station (and out of waiting for a label). */
  photoMove: (ids: string[], station: string, scope: Scope = 'photos'): string => photo_move(JSON.stringify(ids), station, scope),
  /** A photo's caption (its Note in the property registry). */
  setPhotoCaption: (id: string, text: string, scope: Scope = 'photos'): string => photo_set_caption(id, text, scope),
  /** Takes photos out of the cave; their pictures stay in the package, so Undo brings them back whole. */
  photoRemove: (ids: string[], scope: Scope = 'photos'): string => photo_remove(JSON.stringify(ids), scope),
  /** Moves photos to a trip ('' for none). */
  photoSetTrip: (ids: string[], trip: string, scope: Scope = 'photos'): string => photo_set_trip(JSON.stringify(ids), trip, scope),
  /** When a photo was taken: ISO 8601 with its offset ('' clears it). */
  photoSetTaken: (id: string, iso: string, scope: Scope = 'photos'): string => photo_set_taken(id, iso, scope),
  /** Turns photos by `delta` degrees (Turn all by): the correction of a reading, or a given heading; none stays none. */
  photoTurnHeading: (ids: string[], delta: number, scope: Scope = 'photos'): string => photo_turn_heading(JSON.stringify(ids), delta, scope),
  /** The correction of a photo's measured heading (null removes it). */
  photoSetHeadingTurn: (id: string, turn: number | null, scope: Scope = 'photos'): string => photo_set_heading_turn(id, turn ?? NaN, scope),
  /** The heading of a photo with no reading, degrees magnetic (null clears it). */
  photoSetHeadingGiven: (id: string, magnetic: number | null, scope: Scope = 'photos'): string => photo_set_heading_given(id, magnetic ?? NaN, scope),
  /** Tilts photos by `delta` degrees (Tilt all by). */
  photoTurnTilt: (ids: string[], delta: number, scope: Scope = 'photos'): string => photo_turn_tilt(JSON.stringify(ids), delta, scope),
  /** The correction of a photo's measured tilt (null removes it). */
  photoSetTiltTurn: (id: string, turn: number | null, scope: Scope = 'photos'): string => photo_set_tilt_turn(id, turn ?? NaN, scope),
  /** The tilt of a photo with no reading (null clears it). */
  photoSetTiltGiven: (id: string, tilt: number | null, scope: Scope = 'photos'): string => photo_set_tilt_given(id, tilt ?? NaN, scope),
  /** Trims a clip to [start, end] seconds (null: that end of the clip); the file is never cut. */
  photoSetTrim: (id: string, start: number | null, end: number | null, scope: Scope = 'photos'): string => photo_set_trim(id, start ?? NaN, end ?? NaN, scope),
  /** A clip's poster frame, seconds (null: the middle of its span). */
  photoSetPoster: (id: string, at: number | null, scope: Scope = 'photos'): string => photo_set_poster(id, at ?? NaN, scope),
  /** Clips play without sound, or with it again (playback only). */
  photoSetMute: (ids: string[], on: boolean, scope: Scope = 'photos'): string => photo_set_mute(JSON.stringify(ids), on, scope),
  /** Which way each aim ([true heading, tilt]) looks in the Map, Profile and Cross Section at a station. `along`: the
   *  Profile band's plan direction there (`BandAxis.along`), so "forward" is the way the band runs; null: the first leg. */
  photoViewDirections: (station: string, aims: [number | null, number | null][], along: [number, number] | null = null): ViewDirection[] =>
    JSON.parse(photo_view_directions(station, JSON.stringify(aims), along ? JSON.stringify(along) : '')),
  depthLoad: (id: string, bytes: Uint8Array, clipSha: string): DepthInfo | string => {
    const r = depth_load(id, bytes, clipSha);
    return r.startsWith('error') ? r : (JSON.parse(r) as DepthInfo);
  },
  /** The millimetres of the depth frame nearest `t` seconds (empty: none). */
  depthFrame: (id: string, t: number): Uint16Array => depth_frame(id, t),
  /** The depth frame nearest `t` seconds (-1: none): the tint is redrawn only when it changes. */
  depthFrameIndex: (id: string, t: number): number => depth_frame_index(id, t),
  /** Where depth frame `i` sits on the picture at `t` seconds: a canvas transform in depth pixels (camera turn between). */
  depthWarp: (id: string, i: number, t: number): number[] => Array.from(depth_warp(id, i, t)),
  /** A measurement at `t` seconds from one or two picks (clip pixels), or null where nothing was read. */
  depthMeasure: (id: string, t: number, a: [number, number], b: [number, number] | null): import('./depth-view').DepthMeasure | null => JSON.parse(depth_measure(id, t, a[0], a[1], b ? b[0] : NaN, b ? b[1] : NaN)),
  /** Forgets a loaded depth file. */
  depthDrop: (id: string): void => depth_drop(id),
  /** Saves a measurement on a clip; its id, or `error: ...`. */
  measureAdd: (m: { photo: string; at: number; a: [number, number]; b: [number, number] | null; label: string }, scope: Scope = 'photos'): { id: string } | string => {
    const r = measure_add(JSON.stringify(m), scope);
    return r.startsWith('error') ? r : (JSON.parse(r) as { id: string });
  },
  /** A clip's saved measurements, by time. */
  measureList: (photo: string): MeasureInfo[] => JSON.parse(measure_list(photo)),
  /** A measurement's words (its Note in the property registry). */
  setMeasureLabel: (id: string, label: string, scope: Scope = 'photos'): string => measure_set_label(id, label, scope),
  /** Takes measurements out of the cave. */
  measureRemove: (ids: string[], scope: Scope = 'photos'): string => measure_remove(JSON.stringify(ids), scope),
  clipPlace: (id: string): import('./depth-view').ClipPlace | null => JSON.parse(clip_place(id)),
  /** A clip's depth points up to `upto` seconds, relative to its station, x y z d per point (d: from the camera); `keep` thins (1: in full). */
  clipCloud: (id: string, upto: number, keep: number, every = 2, stride = 4): Float32Array => clip_cloud(id, upto, every, stride, keep),
  /** True when the clip's points are only placed by the compass (faint). */
  clipCloudFaint: (id: string): boolean => clip_cloud_faint(id),
  /** Wall guides from every loaded clip placed at a station, merged (see `ClipWalls` for each view's coordinates). */
  stationClipWalls: (stationId: string, height: number, thickness: number, views: ClipWallView[]): ClipWalls | null => {
    const out = station_clip_walls(stationId, height, thickness, JSON.stringify(views));
    return out.startsWith('error') ? null : JSON.parse(out);
  },
  /** The compass-to-cards change for the 3D snap, or null. */
  clipSnap: (id: string): { yaw: number; shift: [number, number, number] } | null => JSON.parse(clip_snap(id)),
  /** The phone's path up to `upto` seconds, relative to its station, x y z per point. */
  clipPath: (id: string, upto: number): Float32Array => clip_path(id, upto),
  /** The clip's direction from its tracked pose (true heading), when placed by cards. */
  clipPoseTrack: (id: string): [number, number | null, number][] => JSON.parse(clip_pose_track(id)),
  /** The FORWARD and REAR cards' stations next to the station labelled `label` (the first leg leaving, the first arriving; '' when none). */
  /** The passage's true bearing at a station (null: a pitch, or none). */
  passageBearing: (station: string): number | null => {
    const b = passage_bearing_at(station);
    return Number.isFinite(b) ? b : null;
  },
  stationNeighbours: (label: string): { forward: string; rear: string } => JSON.parse(station_neighbours(label)),
  /** The cave's voice notes, each with its station (or the label it waits for), title, text and length. */
  noteList: (): VoiceNoteInfo[] => JSON.parse(note_list()),
  /** Adds a voice note as one undoable edit in `scope` (the panel it was recorded or added in): its id and where its recording goes, or `error: ...`. */
  noteAdd: (n: NewVoiceNote, scope: Scope): { id: string; path: string } | string => {
    const r = note_add(JSON.stringify(n), scope);
    return r.startsWith('error') ? r : (JSON.parse(r) as { id: string; path: string });
  },
  /** A fresh note id and where its recording goes: the recording is kept there first, then added with `noteAdd({ id, ... })`. */
  noteNew: (ext: string): { id: string; path: string } => JSON.parse(note_new(ext)),
  /** Where a Re-record of note `id` with this recording goes (what `noteRerecord` sets), or `error: ...`: kept there first. */
  noteRerecordPath: (id: string, sha: string, ext: string): string => note_rerecord_path(id, sha, ext),
  /** Replaces a note's sound (Re-record), one undoable edit in `scope`: where the new recording goes, or `error: ...`. */
  noteRerecord: (id: string, n: Pick<NewVoiceNote, 'ext' | 'sha' | 'size' | 'text' | 'seconds' | 'recorded_at'>, scope: Scope): { path: string } | string => {
    const r = note_rerecord(id, JSON.stringify(n), scope);
    return r.startsWith('error') ? r : (JSON.parse(r) as { path: string });
  },
  /** Moves voice notes to a station (and out of waiting for a label). */
  noteMove: (ids: string[], station: string, scope: Scope = 'notes'): string => note_move(JSON.stringify(ids), station, scope),
  /** A voice note's title (its Note in the property registry). */
  setNoteTitle: (id: string, text: string, scope: Scope = 'notes'): string => note_set_title(id, text, scope),
  /** What a voice note says as text (the on-device transcript, or a person's correction). */
  setNoteText: (id: string, text: string, scope: Scope = 'notes'): string => note_set_text(id, text, scope),
  /** Takes voice notes out of the cave; their recordings stay in the package, so Undo brings them back whole. */
  noteRemove: (ids: string[], scope: Scope = 'notes'): string => note_remove(JSON.stringify(ids), scope),
  /** Moves voice notes to a trip ('' for none). */
  noteSetTrip: (ids: string[], trip: string, scope: Scope = 'notes'): string => note_set_trip(JSON.stringify(ids), trip, scope),
  /** When a note was recorded: ISO 8601 with its offset ('' clears it). */
  noteSetRecorded: (id: string, iso: string, scope: Scope = 'notes'): string => note_set_recorded(id, iso, scope),
  /** The language a note's transcript is made in (BCP-47; '' for the device's own). */
  setNoteLanguage: (id: string, lang: string, scope: Scope = 'notes'): string => note_set_language(id, lang, scope),
  /** Moves a line's points and sets its words, one undoable edit. */
  editLineText: (id: string, points: number[][], text: string, adjusted: boolean): string => edit_line_text(id, JSON.stringify(points), text, adjusted),
  setLineStyle: (id: string, style: string): string => set_line_style(id, style),
  setLineFlip: (id: string, flip: boolean): string => set_line_flip(id, flip),
  /** The papers and plot scales a sheet offers. */
  sheetOptions: (): SheetOptions => JSON.parse(sheet_options()),
  /** Every stored sheet. */
  sheetsList: (): SheetDef[] => JSON.parse(sheets_list()),
  /** Stores a sheet (one undoable edit). */
  sheetPut: (d: SheetDef): string => sheet_put(JSON.stringify(d)),
  /** Deletes a sheet. */
  sheetRemove: (id: string): string => sheet_remove(id),
  /** A new blank sheet centred on a map point; its id, or `error: ...`. */
  sheetNew: (name: string, paper: string, turned: boolean, cx: number, cy: number, feetPerInch: number): string => sheet_new(name, paper, turned, cx, cy, feetPerInch),
  /** A stored sheet drawn (the title block follows the notebook), or null. */
  /** A stored sheet drawn. `legendEntries`: how many entries its legend lists, as `sheetLegend` gave them (so the
   * engine need not read the whole map again); -1 to have it worked out. Use `storedRender` (sheet-export.ts). */
  sheetRender: (id: string, legendEntries = -1): RenderedSheet | null => JSON.parse(sheet_render(id, legendEntries)),
  /** What each title block field shows on a sheet now. */
  sheetTitleValues: (id: string): Record<string, string> | null => JSON.parse(sheet_title_values(id)),
  /** What a group of sheets was last generated with, or null. */
  sheetGenParams: (group: string): GenParams | null => JSON.parse(sheet_gen_params(group)),
  /** Lays the cave over sheets and stores them; sheets changed by hand are kept. */
  sheetGenerate: (p: GenParams): GenResult | string => {
    const r = sheet_generate(JSON.stringify(p));
    return r.startsWith('error') ? r : JSON.parse(r);
  },
  /** Lays cross sections in a grid at one scale and stores the sheets; sheets changed by hand are kept. */
  sheetGenerateSections: (p: SectionGridParams): SectionGridResult | string => {
    const r = sheet_generate_sections(JSON.stringify(p));
    return r.startsWith('error') ? r : (JSON.parse(r) as SectionGridResult);
  },
  /** Sets the title block's words on every sheet of a group. */
  sheetSetValues: (group: string, v: Record<string, TitleValue>): string => sheet_set_values(group, JSON.stringify(v)),
  /** Changes one viewframe (one undo step in Sheets); `ok` or `error: ...` in words. */
  sheetSetFrame: (sheet: string, frame: string, e: FrameEdit): string => sheet_set_frame(sheet, frame, JSON.stringify(e)),
  /** `sheetSetFrame` as one step in `scope`, the panel it was changed from (`layers`: a VP override from the Layers panel). */
  sheetSetFrameIn: (sheet: string, frame: string, e: FrameEdit, scope: 'sheets' | 'layers'): string => sheet_set_frame_in(sheet, frame, JSON.stringify(e), scope),
  /** Changes a sheet's name, paper, way up or band (a taken name is refused). */
  sheetSet: (sheet: string, e: SheetEdit): string => sheet_set(sheet, JSON.stringify(e)),
  /** Puts a piece of furniture (`title`, `bar`, `key`, `legend`, `north`) on a stored sheet or takes it off: one
   * undo step in Sheets, nothing when it is already so. `ok` or `error: ...`. */
  sheetSetPiece: (sheet: string, kind: 'title' | 'bar' | 'key' | 'legend' | 'north', on: boolean): string => sheet_set_piece(sheet, kind, on),
  /** Brings a sheet an older version kept a furniture band on to the overlay layout, once (on no undo history). */
  sheetUnband: (sheet: string): string => sheet_unband(sheet),
  /** Types one title block field of a sheet ('' follows the notebook again). */
  sheetSetTitle: (sheet: string, field: string, text: string): string => sheet_set_title(sheet, field, text),
  /** Types one title block field on every sheet of a grid and in its kept settings. */
  sheetGridSetTitle: (group: string, field: string, text: string): string => sheet_grid_set_title(group, field, text),
  /** Adds a frame showing a run's extended profile ('' the longest run) in the page's largest free room, one undo step
   *  in Sheets; the new frame's id or `error: ...`. Draw it from `profileBand(run, true)` (its centre is [along, up]). */
  sheetAddProfile: (sheet: string, run: string): string => sheet_add_profile(sheet, run),
  /** Adds a small frame showing the whole cave in a free top corner, one undo step in Sheets; its id or `error: ...`. */
  sheetAddInset: (sheet: string): string => sheet_add_inset(sheet),
  /** A sheet's legend ('' the whole map, for the quick sheet): kinds and symbol families it shows, most used first, at
   *  most 12. */
  sheetLegend: (sheet: string): LegendEntry[] => JSON.parse(sheet_legend(sheet)),
  /** "Hide in all viewframes except current": VP Show off for `layers` in every frame of the sheet but `frame`, one
   *  undo step in Sheets. `ok` or `error: ...`. */
  sheetHideExcept: (sheet: string, frame: string, layers: string[], scope: 'sheets' | 'layers' = 'sheets'): string => sheet_hide_except(sheet, frame, JSON.stringify(layers), scope),
  /** "Remove viewport overrides" of `layers` ([] every layer) in `frame`, or in every frame when `frame` is '' (one
   *  undo step in Sheets). `ok` or `error: ...`. */
  sheetRemoveOverrides: (sheet: string, frame: string, layers: string[], scope: 'sheets' | 'layers' = 'sheets'): string => sheet_remove_overrides(sheet, frame, JSON.stringify(layers), scope),
  /** What print and PDF leave out: layers with Plot off and things that do not plot (the preview draws them). */
  sheetNoPlot: (): NoPlot => JSON.parse(sheet_noplot()) as NoPlot,
  /** The survey walls in plan built without `trips` (a frame's trip overrides or Plot off leave them out). */
  sheetSurveyWithout: (adjusted: boolean, trips: string[]): Pt[][] => JSON.parse(sheet_survey_without(adjusted, JSON.stringify(trips))),
  /** The sheet passage (`sheetPassage`) built without `trips`. */
  sheetPassageWithout: (adjusted: boolean, trips: string[]): SheetPassage => JSON.parse(sheet_passage_without(adjusted, JSON.stringify(trips))),
  /** A run's profile band (`profileBand`) built without `trips`, or null. */
  sheetBandWithout: (run: string, adjusted: boolean, trips: string[]): ProfileScene | null => JSON.parse(sheet_band_without(run, adjusted, JSON.stringify(trips))),
  /** The default layers each of a viewframe's Shows buttons switches VP Show on, by family key. */
  /** The Shows families of a frame whose `shows` is `shows` (plan, profile or section layers by its view). */
  sheetFrameFamilies: (shows = ''): { key: string; layers: string[] }[] => JSON.parse(sheet_frame_families(shows)),
  /** Takes viewframes off a sheet, never its last one. */
  sheetRemoveFrames: (sheet: string, ids: string[]): string => sheet_remove_frames(sheet, JSON.stringify(ids)),
  /** Changes a section grid's settings and lays it out again, one undo step. */
  sheetGridSet: (group: string, patch: GridPatch): SectionGridResult | string => {
    const r = sheet_grid_set(group, JSON.stringify(patch));
    return r.startsWith('error') ? r : (JSON.parse(r) as SectionGridResult);
  },
  /** Deletes a section grid: its sheets and its kept settings, one undo step. */
  sheetRemoveGroup: (group: string): string => sheet_remove_group(group),
  /** A sheet laid out for a cave this many metres wide and tall (see `sheet_plan` in the engine). */
  sheetPlan: (width: number, height: number, p: SheetSetup): SheetPlan => JSON.parse(sheet_plan(width, height, p.paper, p.turned, p.feetPerInch, p.name, JSON.stringify(p.lines), p.title, p.bar, p.north, p.key, p.legend ?? 0)),
  ornament: (kind: string, curve: [number, number][], closed: boolean, flip: boolean, id: string, survey: [number, number][]): { spine: boolean; lines: [number, number][][] } => JSON.parse(ornament(kind, JSON.stringify(curve), closed, flip, id, JSON.stringify(survey))),
  flippedLines: (): string[] => JSON.parse(flipped_lines()),
  lineInfo: (id: string): { kind: string; view: 'profile' | 'section' | 'map'; closed: boolean; flip: boolean; text: string; note: string; style: string; look?: string; straight: string; trip: string; points: number; layer?: string } | null => JSON.parse(line_info(id)),
  /** Says which stretches of a line are straight instead of curved: one 0 or 1 per fit point (1: the stretch leaving that point), '' for none. One undoable edit. */
  setLineStraight: (id: string, flags: string): string => set_line_straight(id, flags),
  /**
   * Saves a line's fit points and, when `straight` is given, which of its stretches are straight, as ONE undo step
   * (what a grip's menu does: adding or taking out a vertex moves the flags with the points).
   */
  commitLine: (id: string, points: [number, number][], widths: number[] | null, adjusted: boolean, straight?: string): string => {
    if (straight === undefined) return engine.editLine(id, points, widths, adjusted);
    return engine.editGroup(() => {
      const r = engine.editLine(id, points, widths, adjusted);
      return r === 'ok' ? engine.setLineStraight(id, straight) : r;
    });
  },
  /** Deletes a line drawn in a view. */
  deleteLine: (id: string): string => delete_line(id),
  /**
   * Applies one eraser drag (what `eraseLines` in lib/erase.ts worked out, in the view's own metres) as ONE undoable edit in
   * that view: `target` is the run (profile) or station id (section) a new piece falls back on, '' on the map.
   */
  eraseLines: (view: 'map' | 'profile' | 'section', target: string, adjusted: boolean, plan: EraseResult): { ok: true; removed: number; cut: number } | { ok: false; message: string } => {
    const r = erase_lines(view, target, adjusted, JSON.stringify(plan));
    return r.startsWith('error') ? { ok: false, message: r.replace(/^error:\s*/, '') } : JSON.parse(r);
  },
  /** The linework drawn in plan on the map, lifted to the passage's elevation. */
  /** The map's lines; `filter` is a working view's (`wireFilter()`: the survey timeline's transient trip hides). */
  mapLines: (adjusted: boolean, filter = '{}'): ProfileSketch3d[] => JSON.parse(map_lines(adjusted, filter)),
  /** The drawing tools the Draw tab offers. */
  drawTools: (): TypeStyle[] => JSON.parse(draw_tools()),
  /** The drawing tools as the Draw tab groups them. */
  drawToolGroups: (): { name: string; tools: TypeStyle[] }[] => JSON.parse(draw_tool_groups()),
  /** The type palette. */
  palette: (): TypeStyle[] => JSON.parse(palette()),
  profileRuns: (adjusted: boolean): RunInfo[] => JSON.parse(profile_runs(adjusted)),
  /** One run's band; with a working view's `filter` (`wireFilter()`), what it holds back for now is left out (sheets pass none). */
  profileBand: (run: string, adjusted: boolean, filter = ''): ProfileScene | null => JSON.parse(filter ? profile_band_view(run, adjusted, filter) : profile_band(run, adjusted)),
  /** Every station of a run's band with its band position and ground direction (where LiDAR profile walls land). */
  profileAxes: (run: string, adjusted: boolean): BandAxis[] | null => JSON.parse(profile_axes(run, adjusted)),
  /** Adds a stroke drawn on a run's band; every edit goes through the document's one edit path. */
  addSketch: (run: string, kind: string, points: [number, number][], widths: number[] | null, closed: boolean, adjusted: boolean, text = '', style = ''): string => onDrawLayer('profile', () => add_profile_sketch(run, kind, JSON.stringify(points), widths ? JSON.stringify(widths) : '', closed, adjusted, text, style)),
  /** The passage for a sheet: floor triangles with their heights and the survey walls split over and under, seen from above. */
  sheetPassage: (adjusted: boolean, filter = '{}'): SheetPassage => JSON.parse(sheet_passage(adjusted, filter)),
  passageMesh: (adjusted: boolean, mode: 'trip' | 'depth', fillGaps: boolean, filter = '{}', measured = false): PassageBuffers => {
    const m = passage_mesh(adjusted, mode, fillGaps, filter, measured);
    const out = { positions: m.positions, normals: m.normals, colors: m.colors, filled: m.filled, notes: JSON.parse(m.notes) as string[] };
    m.free();
    return out;
  },
  /** Undo and redo belong to a panel: each only touches what was done in that panel. */
  undo: (scope: Scope): boolean => restyledIf(undo(scope), (done) => done),
  redo: (scope: Scope): boolean => restyledIf(redo(scope), (done) => done),
  editState: (scope: Scope): { undo: boolean; redo: boolean } => JSON.parse(edit_state(scope)) as { undo: boolean; redo: boolean },
};

/** The engine, which refuses every write while this person is only watching a class (see `readonly.ts`). */

export const engine = guardEngine(rawEngine);

/** What build is this page running? Always fetched fresh. */
export async function loadBuildInfo(): Promise<BuildInfo | null> {
  try {
    const r = await fetch('/build-info.json', { cache: 'no-store' });
    return r.ok ? await r.json() : null;
  } catch {
    return null;
  }
}

setOrnamentSource(engine); // shaped-line marks are drawn by the 2D canvases from the engine
setPatternSource(engine); // so are the marks of a custom linetype or fill

// Dev-only handle for tests and debugging in the browser console.
if (import.meta.env.DEV) (window as unknown as { __engine: typeof engine }).__engine = engine;
