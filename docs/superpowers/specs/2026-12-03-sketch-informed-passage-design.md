# Sketch-informed passage — design

Date: 2026-12-03. Status: approved design (talked through in chat), not built.

## Goal

The 3D passage (the void the survey describes) should take its shape from the drawn cross
sections where a station has one, and ease smoothly from station to station along the passage.
Today the tube at each station is only the LRUD ticks and splay tips, joined by straight strips.
Pitfall Cave now opens with generated section sketches at every outlined station
(`2026-12-03-section-grid-sheet-design.md`), so it is the test cave.

Decisions made with Nathan:

- At a sketched station, the drawn wall **replaces** the measured ring. Measured points stay
  visible as a check (a note when the drawing misses them).
- Between stations the surface is **smooth** (a spline), not straight strips. A station with no
  sketch uses its LRUD/splay ring; the surface blends into it.
- This is a new loft mode, **`LoftMode::Smooth`, on by default** in the 3D panel. A "Measured
  tube" switch shows today's `Full` tube for checking.
- Approach: equal-count resampled rings, Catmull-Rom along runs (not an implicit surface, not
  subdivision of the current tube).

This mode deliberately relaxes `cave-mesh`'s "nothing between measured points, no smoothing" rule
for its own output. `Full` and `Nearest` keep that rule unchanged.

## Architecture and data flow

### Where

- `crates/cave-mesh`: `LoftMode::Smooth` added beside `Nearest` and `Full`. New module
  `src/smooth.rs` holds ring resampling, run building and the spline loft. `build.rs` changes only
  to dispatch to it and to pass the shared helpers (`branches`, `natural_dir`, `raw_ring`,
  `infer`, `color_at`) it already has.
- `cave-mesh` must not depend on `cave-scene` (cycle). `MeshInput` gets one new field:

  ```rust
  /// Drawn section walls that shape the passage in `LoftMode::Smooth`.
  pub section_walls: &'a HashMap<Id, SectionWall>,

  pub struct SectionWall {
      /// World direction of the sketch's first coordinate (`across`).
      pub across: Vec3,
      /// World direction of its second coordinate (`up`, or north in a shaft).
      pub up: Vec3,
      /// The wall, densely sampled from its fit spline, `[across, up]` metres from the station.
      pub points: Vec<[f64; 2]>,
  }
  ```

  The frame travels with the sketch, so the mesh never guesses the frame it was drawn in.
- `cave-scene::passage_mesh` fills `section_walls` and takes the loft mode as a parameter. For
  each station it takes the closed `wall`-kind section sketches, samples each along the same fit
  spline the sheet draws (at most 5 cm between samples), and applies the trip filter the same way
  as for shots (a sketch whose trip is hidden is not used).

### Which wall counts at a station

- Only a **closed** stroke of kind `wall` with at least 3 distinct points. Open strokes, ledges,
  water, breakdown, symbols and text are ignored for the shell.
- Several closed walls on one station (two trips sketched it): the newest by the document's
  operation order wins, and a note is added.
- A wall with fewer than 3 distinct points, zero area, or a non-finite point is not used; the
  measured ring is used instead, with a note.

### Check against measurements

Each LRUD tick and splay tip at a sketched station is compared with the drawn wall (distance from
the point to the closed polyline, in the ring's plane). If one lies more than
`max(0.5 m, 25 % of its distance from the station)` off the wall, a note is added, for example
`A12: the drawn wall misses a measured wall point by 1.4 m`. The sketch is still used. Junction
stations are not checked: their rings stand along each leg, so the measured points are not in the
plane the wall was drawn in. An inferred ring (fill gaps) is not a measurement and is not checked.

### Output

`Mesh` keeps its buffers, colour modes and bounds, and gains `notes: Vec<String>` (empty for
`Full` and `Nearest`). The web 3D panel shows the notes in its existing message area.

The wasm `passage_mesh` export takes the loft mode. The 3D panel uses `Smooth` by default and has a
"Measured tube" switch that rebuilds with `Full`.

## Geometry

### 1. Station ring

Every ring is `N = 64` points in the station's local frame (`right`, `up` of `frame_at`), as
`(across, up)` offsets from the station.

- **Sketched station:** the drawn wall's points. If the sketch's `across`/`up` differ from the
  mesh frame at that station (the Cross Section panel may use another frame, e.g. in a shaft),
  each point goes to world (`station + a·across + u·up`) and is projected back into the mesh frame.
- **Plain station:** today's measured ring (`raw_ring`: LRUD ticks and splay tips in angle order),
  as a closed polyline.
- **Resample** the closed polyline to 64 points evenly spaced by arc length.
- **Winding** is forced counter-clockwise (signed area > 0).
- **Point 0** is where the ray from the station straight along `up` first meets the ring. If the
  ray meets nothing (the station sits outside a drawn wall), it is the ring point nearest that ray.
  Arc-length order (not angle order) means ledges and overhangs that fold back still match point
  for point from ring to ring.

### 2. Runs

- A run is a chain of stations joined by ordinary legs (not closures or ties), with no junction
  inside it. Junction test: the existing `branches` rule.
- A run ends at a junction, a dead end, or a station that has no ring (fewer than 3 measured
  points and no sketch; with `fill_gaps` on, the inferred ring from `infer` is used instead and
  the run goes on).
- At a junction each leg gets its own ring along its own direction, as today. A junction's sketch
  is used only for a leg whose direction is within 30° of the sketch frame's normal
  (`across × up`); the other legs there use the measured ring.

### 3. Smooth loft along a run

- **Centreline:** centripetal Catmull-Rom (alpha 0.5) through the run's station positions. The
  end segments use a mirrored ghost point, so the tangent at an end follows the end leg. Its
  height (z) is instead the monotone cubic used for ring offsets, on the same knots, so a flat
  leg between a drop and a climb (Pitfall D3-D4) never sags below either end station.
- **Frames:** each station has one frame for every leg that uses it, facing along its passage
  direction. Its roll is carried from station to station over the ordinary legs by
  rotation-minimising (double reflection) transport, stations and neighbours taken in id order,
  each connected group starting from `frame_at` at its first station. (Plain `frame_at` frames
  spin half a turn between two near-plumb stations leaning opposite ways, which twisted a rift
  through 90° mid-pitch.) A leg uses each knot's frame mirrored left to right (forward and right
  reversed, up kept) where it faces against the leg's travel: the same ring points, numbered the
  other way. A neighbour knot is faced by its own leg to the station, in this leg's sense of
  travel, so both legs at a station use identical knots. A junction's ring on a leg stands across
  that leg, its roll carried over from the station at the leg's other end. Between stations the
  frame's facing eases from the station's own direction to the curve's tangent and back to the
  next station's (each station's difference from the tangent faded out with a smoothstep, flat at
  the station), never switching in one step: at a run end the curve leaves along the leg while
  the station faces the mean of its legs (Plumbline Pit's A5, at the foot of a pitch with no ring,
  faces 44° off its leg), and turning a 10 m ring that far in the first 0.5 m step folded the
  passage back on itself. The roll is carried along these facings by the same transport, and the
  twist left over to the next station's frame is spread linearly over the leg. Ordinary legs form
  a tree, so the leftover comes from station frames having been carried in one step along the
  straight chord while the rings follow the curve: small (median 0°, worst about 8° on the golden
  caves, apart from one 0.4 m Pitfall leg whose station faces 90° off it).
- **Ring offsets:** each of the 64 points' `(across, up)` offset is a monotone cubic Hermite on
  the centreline's knots, the slope at each station the three-point slope limited
  Fritsch-Carlson style (0 where the value turns, at most 3× the gentler secant). It depends only
  on the station and its two neighbours, so the surface passes exactly through every station
  ring and never overshoots (a crawl between two chambers stays between its end rings). A leg of
  no length (an equate) ends a run.
- **Smoothness at a station:** the centreline and the ring offsets are C1 at stations; the surface
  bends smoothly but its frame's turn rate can change at a station (the curve's curvature and each
  leg's leftover twist differ from leg to leg).
- **Sampling:** intermediate rings every 0.5 m of leg length, at least 2 and at most 40 per leg.

### 4. Triangles and colour

Quads between consecutive rings (point `i` to `i+1` on both), two triangles each, flat normals as
`Mesh::quad` does today. Colour of an intermediate ring comes from the nearer station, the same as
`Full`. `bounds` grows with every ring point.

## Tests

### `cave-mesh` (`src/smooth.rs`)

- Resample: a 2 × 2 m square ring gives 64 points, point 0 straight up, counter-clockwise,
  perimeter within 1 %.
- A folded ring (ledge overhang) keeps stroke order after resampling (no reorder by angle).
- Exact at stations: in a run, the ring the surface produces at each station equals the resampled
  input ring within 1 mm.
- Smooth through a station: on a straight 3-station run with different rings, the cross-section
  area along the run has no slope jump at the middle station (central differences either side
  agree within 5 %).
- No fold at a run end: a run starting on a ring tilted 45° to its leg (a shaft's foot) moves no
  ring point backwards along the leg, and no point jumps further in a step than the leg's step,
  size change and turn spread evenly allow (`build.rs`); Plumbline Pit and Stairstep with sample
  sections stay within 0.3 m of their station rings' heights (`cave-samples/tests/passage.rs`).
- Degenerate input: zero-length leg, NaN position, ring with fewer than 3 points → no panic, no
  NaN in any buffer, the run breaks there.
- Shaft: on a vertical run point 0 stays on the north side from station to station (no spin).
- Junction: a sketch at a junction shapes only the leg within 30° of its normal.
- `Full` and `Nearest` output is unchanged (existing tests stay green, `notes` empty).

### `cave-scene`

- Pitfall with sample sections: the `Smooth` mesh builds; every outlined station's ring matches
  its drawn wall within 1 mm; triangle count within a sanity band; no miss notes (sample walls pass
  through the LRUD).
- A wall drawn 2 m outside the measured right tick gives exactly one miss note naming the station.
- Two closed walls on one station: the newest is used, with a note.
- Hiding the sketching trip with the view filter means its wall is not used.
- Plumbline Pit and Stairstep (vertical caves): build without NaN, bounds finite.

### Performance

A release-mode test asserts the Pitfall `Smooth` build takes under 50 ms (the mesh is rebuilt on
each edit in wasm).

### Manual

Open Pitfall in the web app, compare Smooth and Measured tube in the 3D panel, screenshot both.

## Out of scope

- Merged junction surfaces (an implicit-surface approach).
- Smooth vertex normals.
- Profile/elevation sketches shaping the tube.
- Open wall strokes (a wall drawn on one side only).
