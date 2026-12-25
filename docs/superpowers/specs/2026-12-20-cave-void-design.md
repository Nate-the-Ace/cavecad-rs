# The cave void: survey passage joined with what the clips saw — design

Date: 2026-12-20. Status: approved design (talked through in chat with Nathan), not built.
Mockup: `docs/prototypes/cave-void-mockup.html` (animated; its open questions are answered below).
Follows `2026-12-12-clip-lidar-design.md` (which left "clip depth for the 3D passage" out) and
`2026-12-03-sketch-informed-passage-design.md` (the Smooth loft this builds on).

## Goal

One closed void for the whole cave, built from both sources of evidence:

- the **survey passage**: the Smooth loft (drawn section walls where a station has one, LRUD ticks and
  splay tips elsewhere, gaps filled in where nothing was measured);
- the **station clips' LiDAR**: the space each depth clip actually saw, placed by the station cards (or,
  at lower weight, by compass).

The void replaces the passage tube in the 3D view, its surface is labelled (floor, wall, ceiling), and its
volume is read for the whole cave and for the part shown.

## Decisions (Nathan, 2026-12-20)

1. The point clouds **inform the void volume**: they join with the passage built from LRUDs and section
   drawings into one void.
2. Where the two disagree, **measured rock wins**: where a clip saw the wall, its surface replaces the survey's;
   the survey fills only what no clip saw. Clips also add void the survey missed.
3. **One sparse volume grid** for the whole cave (not mesh booleans, not patches). Revised the same day after
   measuring (5 cm everywhere took minutes per open in the browser): **fine cells only near clips** (5 cm on the
   desktop and the web, 10 cm on the phone) — the chunks holding clip data plus a one-chunk margin — and **20 cm
   cells elsewhere**, where only the survey shapes the passage. The grids are aligned; where they meet, fine samples
   take the coarse field's straight-line value through the coarse tetrahedra and the coarse vertices there are never
   simplified, so the surface has no gap (the fine side has extra vertices along the seam). The phone's volume may
   differ from the desktop's by a little; that is accepted.
4. **Labels: floor, wall, ceiling** in this version, from which way each face points. Labelling is a
   **registry of classifiers**, so formations, water, breakdown and other objects plug in later without
   touching the mesher.
5. The **void replaces the tube** in the 3D view by default; the plain survey tube stays as a switch for checking.
6. **Compass-placed clips count, at a fixed weight of about a third** of a card-placed clip.
7. **Volume**: whole cave and the part shown (after trip filters and hidden runs), in the 3D info panel and the
   Cave Shelf summary. Metric m³, imperial **ft³**.
8. **Built on open**, in the background; the tube shows until each part of the void is ready, then is replaced
   part by part, with progress in the Map header.
9. Controls on the **View tab**: a **Passage** group (Void / Survey tube) and a **3D colour** group (Surface /
   Source / Trip / Depth). On the phone, the same choices in the 3D view's settings sheet.
10. Where clips cut back an oversized survey passage, the survey's outline is drawn faintly, **only in the Source
    colour mode**.

## Revised with a real clip (2026-12-20)

Tried on Nathan's Pitfall Cave clip (station A8) in the dev app. Changes, all in `cave-void`:

- **Two kinds of clip evidence, never mixed.** Surface evidence (points within the band of a reading) carries real
  distances and is smoothed over 3×3×3 neighbours (LiDAR noise is close to the cell size). Space votes (void in front of
  a reading, rock behind it) decide inside or outside only: enough rock votes turn survey void to rock, enough void
  votes turn survey rock to void, otherwise the survey's smooth distance stands. Votes are smoothed over 3×3×3
  neighbours too and read as the neighbourhood's mean: far from the camera the rays thin out, and lone votes had
  pockmarked the survey walls well away from the clip. Blending the votes into distances, as
  first built, made the wall jitter: near the clip the measured surface came to 220 m² in 220k triangles; now 94 m² in
  72k.
- Rock behind a reading reaches the survey wall (bounded at 8 m), so no sealed pocket of survey void is counted.
- Readings nearer than 0.5 m (the caver's hand, the station card) are skipped.
- Fine cells only where readings landed on a wall (plus a one-chunk margin); coarse cells hold the votes elsewhere.
- Simplification: about the LiDAR's noise on clip-measured surface, 8 cm on survey-shaped surface; collapses stay
  within the clip group or the survey group; sealed clip-only specks under 200 triangles are dropped.

## Tube plus LiDAR patches (Nathan, 2026-12-20)

On Safari the whole-cave void lagged the page. Decided: **draw the passage tube as before, and replace it only in
patches where clips changed the passage.** Only those chunks (fine chunks where readings landed, coarse chunks holding
clip votes) get a surface built and drawn; the tube is hidden only inside them (`is_done_at`). Every other chunk is
sampled for the volume alone (no surface built). Patches build first; the Map redraws only when a patch has finished
(at most every 5 s, and at the end). The work is cut into short steps so the page keeps responding: fusion a batch of
readings per step, smoothing a chunk per step, a chunk per step after that. A seam may show where a patch meets the
tube. With Nathan's Pitfall clip: the cave draws about 306k triangles (was 460k) and builds in about 18 s in the test
pane, with the page blocked about 6 s in all (was 19 s); the longest single step is about 150 ms (one chunk).

Then (Nathan, same day): **the build runs in a worker** with its own engine (`lib/void.worker.ts`). The page sends the
open cave's ops (`sync_snapshot`, which only reads) and each loaded clip's depth file; the worker rebuilds the cave
(`sync_load`), builds the void, and sends back progress, the numbers and the passage to draw (the tube at once, then
again as patches finish). With the Pitfall clip the page is blocked under half a second in all during the build, the
longest block about 66 ms (drawing), where it was about 6 s with blocks up to 150 ms.

## Architecture

### New crate: `crates/cave-void`

Core crate, wasm32-safe (no files, threads, clock or OS entropy), one job: the cave's void. It depends on
`cave-mesh` (the Smooth runs), `cave-depth` (depth frames, poses, placements, `sigma`) and `cave-survey`
(`Vec3`). It must be added to the wasm32 build line in `CLAUDE.md` and to `docs/CODE-INDEX.md`.

Sign convention everywhere: a signed distance **below zero is void**, above zero is rock.

| Module | Job |
|---|---|
| `grid` | Sparse world-aligned grid: `cell` (0.05 or 0.10 m), chunks of 32³ cells keyed by integer chunk coordinates. A chunk is `Band` (cells stored), `Void` (wholly inside, nothing stored) or absent (rock or unknown). Each band cell: signed distance (f32, truncated to ±3 cells), clip weight (f32), survey distance (f32), source (u8). |
| `survey` | Signed distance from the survey passage: for each Smooth run, the nearest point along the run's centreline, the ring there (the same resampled rings and Catmull-Rom the loft uses), and the 2D signed distance to that ring in its frame plane. Runs are combined by minimum (union), so junctions need no special case. Each ring point carries its source: `Section` (drawn), `Lrud` (measured ticks and splays) or `Filled` (fill gaps). |
| `fuse` | Clip depth into the grid (a truncated signed distance fusion). For each posed frame of each clip at a station (thinned as `clip_cloud` thins), each reading is placed in survey coordinates; along its ray, cells within the band around the reading get the distance to it, cells between the camera and the band are marked void, and cells **behind** the reading are marked rock out to the survey surface along that ray (at most 2 m) — this is what lets measured rock cut back an oversized LRUD. Weight per reading: `1/σ(d)²` normalised (`cave_depth::sigma`), times 1 for a card-placed clip and 1/3 for a compass-placed one. Frames are taken in time order, clips in id order. |
| `join` | Per cell: clip weight `W` at or above `W_FULL` (the weight of three readings at 2 m from a card-placed clip, so one compass-placed clip alone never fully overrides the survey) takes the clip distance; between 0 and `W_FULL` a straight blend of survey and clip distance by `W / W_FULL`; no clip weight takes the survey distance. The cell's source is `Lidar` (or `LidarCompass`) where the clip share is over half, else the survey ring's source. |
| `extract` | Marching cubes per chunk on its 33³ samples (the shared border read from the neighbour), a fixed case table, vertices keyed by their grid edge so neighbouring chunks share them: the whole cave is one closed surface. |
| `simplify` | Per-chunk edge-collapse simplification (quadric error, at most 1 cm at 5 cm cells, 2 cm at 10 cm), never moving a chunk's border vertices, never collapsing across a change of source or label. Keeps the 5 cm surface drawable. Deterministic: candidates ordered by (error, edge key). |
| `classify` | `Classifier` trait and registry: `id` (permanent), `name`, `classify(&FaceContext) -> Option<Label>`; run in registry order, first answer wins. Built-ins: `floor` (normal within 35° of up), `ceiling` (within 35° of down), `wall` (the rest, always answers, last). `FaceContext` gives the face's normal, centroid, source and its chunk, so later classifiers (formations, water, breakdown) can look at neighbourhoods. |
| `volume` | Void volume: each band cell's void share (`clamp(0.5 − d/cell, 0, 1)` × cell³) plus every `Void` chunk's full volume. |
| `build` | The driver: which chunks the cave touches (the runs' bounding tubes and the clips' frusta, padded by the band), a deterministic chunk order (by key), and a step function that builds up to N chunks per call, so the app can show progress and stay responsive. Per-chunk input hash (the runs and clips that reach it, the cell size) for reuse after an edit. |

`cave-mesh` gains one public door: the Smooth runs (`smooth_runs(&MeshInput) -> Vec<Run>`; a `Run` is its knots
with frame, ring and per-point source), the same data `LoftMode::Smooth` lofts. Nothing else in `cave-mesh` changes.

### Source vs derived

The void is derived and never stored: rebuilt from the survey, sketches and clip depth files. In memory, finished
chunks are kept by their input hash, so an edit (a shot, an LRUD, a section sketch, a clip's placement or trim)
rebuilds only the chunks whose inputs changed. The same input gives the same surface and volume on every device
of the same cell size.

### Rules carried

- A pitch has no bearing and nothing invents one: the grid is world-aligned and shafts keep the tube's fixed frame.
- Clips only count inside their trim span (`span_of`), as everywhere else.
- A clip with estimated (not measured) depth counts at its `sigma`, which is larger, so measured clips and the
  survey outweigh it.
- Hidden trips: the shown void is built from the shown runs and clips only.

## In the app

- `cave-wasm`: `void_begin(scope, cell)`, `void_step(max_chunks) -> progress`, `void_chunks_since(version)` (new and
  changed chunk meshes: positions, normals, per-face source and label), `void_volume(scope)`. Scope is `all` or
  `shown`. Steps run time-sliced from the web app (a frame budget of about 8 ms), so the page stays responsive; a
  worker is a later step if big caves need it.
- `Viewport3D`: draws void chunks as they arrive; the survey tube shows where no chunk is ready yet. Colour modes:
  Surface (floor, wall, ceiling), Source (clips, clips placed by compass, section, LRUD, filled in), Trip (a face
  takes the trip of the survey leg nearest it, as the tube's Trip colour does), Depth (by elevation, as now).
  In Source mode, where clips cut the passage back, the survey tube's outline is drawn dashed.
- View tab: **Passage** (Void / Survey tube) and **3D colour** groups, inside `--ribbon-body`. Settings are device
  settings, like the other 3D view switches.
- 3D info panel: Void — whole cave, shown; Sources — share measured by clips, drawn sections, LRUD and splays,
  filled in; a status line where clips cut back the survey ("At A4 the clips cut back 12 m³ the LRUDs had in").
- Cave Shelf summary: "… · void 1,940 m³ · …" (`formatVolume`, new beside `formatLength`, m³ or ft³ by the unit
  setting).
- Phone: the Map tab's 3D view shows the void at 10 cm; its settings sheet has Passage, Colour and the volume.
- No interface text beyond labels, status and the volume (interface rules, 2026-12-14); line icons only.

## Testing

- `cave-void` unit tests: grid addressing and chunk borders; survey distance against an analytic tube; fusion of
  synthetic posed frames (an elliptic tube and a vertical shaft, as `cave-cloudwalls` tests use); the join
  (measured rock cuts back an oversized ring; clips add void outside it; compass weight loses to card weight).
- Closedness: every extracted surface is a closed 2-manifold (each edge shared by exactly two faces), including
  across chunk borders and after simplification.
- Volume: an analytic cylinder and box within 1% at 5 cm; the same cave gives the same volume twice.
- Order independence: chunks built in a different order give byte-identical meshes.
- Test caves: Pitfall Cave (default), Plumbline Pit and Stairstep (vertical guard), each with and without a
  synthetic clip; a build from nothing (empty cave) gives no void and no error.
- Web: `tests/void.check.ts` for `formatVolume` and the colour-mode legend; the live check after deploy (the clip
  at Pitfall's A8 shapes the void there).

## Not in this version

Formations, water and breakdown labels (they plug into the classifier registry); STL/OBJ export; volume between
picked stations; a worker thread; the phone sketchpad using the void.

## Built by the desktop app itself (2026-12-25)

Nathan: the desktop app is meant to be native for speed, and its engine was still the WebAssembly one. The void is the first part moved, because it is the heaviest work and already ran apart from the page.

- **Core:** `VoidBuild::step_with(max, crew)`. A `Crew` runs independent jobs; the core never starts a thread. Jobs are a batch of readings' rays, one chunk smoothed, one chunk built. Answers are put together in order, so the build is the same to the last bit on any number of cores (`tests/crew.rs`; also compared with the code before the change on Pitfall, Plumbline Pit and a cave with clips).
- **App:** `voidbuild.rs` keeps one thread that owns an engine (its state is thread-local) and shares jobs out among all cores but two. Commands `void_depth`, `void_begin`, `void_next`, `void_stop`. The page asks for the next news and is answered when there is some: numbers at most every 100 ms; what there is to draw at most every 400 ms, less often when the page is slow to take it in. A message of 180 MB stopped the page for 2 s, so drawing goes in 4 MB pieces, and only what clips changed: the plain tube once, then a byte per tube triangle that is hidden and the patches (`cave_wasm::native::{tube, patches}`; joined, they are exactly `void_mesh`). A cave whose clips change nothing is sent nothing, in the app or from the worker: the page's own tube stays.
- **Page:** `lib/void-native.ts` turns the app's answers into what the worker says. In a browser, on a phone or tablet, or when the app cannot, the worker builds it as before.
- **Measured** (Mac with 10 cores; Pitfall copied 20 times, 1,420 stations, no clips): 29.7 s as WebAssembly in Node before; native 17.5 s on one core before, 13.9 s after no longer clearing a scratch buffer for points that do not need it, 3.2 s on 8 cores. In the desktop app itself, busy with other work: 30.1 s in the worker, 3.7 s built by the app, the page never held up for more than 32 ms.
- **Still WebAssembly in the desktop app:** everything else in the engine.
