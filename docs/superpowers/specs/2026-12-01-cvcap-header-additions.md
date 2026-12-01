# `.cvcap` header additions (format stays 1; additive only)

Date: 2026-12-01. Owner: "we can also refine CaveCAD Capture's format to better suit our needs". The reason is the v2 cave file
(`docs/superpowers/specs/2026-12-01-oplog-format-v2-design.md`, section 3a on the `cave-lidar` branch): a shot is attached to a station
as an entry that references the file, like an image attachment, so the header must say plainly what CaveCAD needs. Read from a real shot
(2026-11-22, station label `A2`) and from `apps/capture-ios/CAVECAD-CONTRACT.md`.

**Rule for every change here:** additive. A new field has a default that means what files without it always meant, so an old file
reads exactly as before and an old reader ignores new fields. Names are permanent (never renamed or removed). The format number stays 1.
A reader keeps header fields it does not know and writes them back unchanged (`extra`), so a file passed through an older Capture
build loses nothing.

## The fields

| Field | Type, default | Why |
|---|---|---|
| `station_state` | `"waiting"` or `"placed"`; absent = infer from `station_id` as today | A shot's state was only implied by an empty `station_id`. Say it. |
| `placed_by` | `"capture"` or `"person"`; absent = unknown | Who chose the station. A person's choice must win over a re-derived one. |
| `forward_station_id`, `rear_station_id` | station id text; absent = `""` | The stations the surveyor picked as forward and rear. Chaining today guesses neighbours from labels one apart, which fails on names like `A2a` or `ENTRANCE-DIG-1`. Cards stay the physical evidence; these name the stations. |
| `revision` | integer; absent = 0 | Capture re-uploads a shot with a new file when it is placed. `revision` orders them. Wall-clock time must not (`captured_at_ms` is display only). A higher revision replaces a lower; never the reverse. |
| `captured_by` | the capturing person's backend UUID; absent = `""` | The cave file keeps who made each change by backend UUID (guest or member). A shot says who took it in the same terms. |
| `frame` | `{up, north, units, app_version}`; absent = ARKit gravity alignment, metres | `up` is `"y"`; `north` is `"true"`, `"magnetic"` or `"none"` (what the heading alignment means: today it is implied by `compass`); `units` is `"m"`; `app_version` is the Capture build. The frame was implied by ARKit behaviour, which changes with iOS versions. |
| `body` | `{bytes, sha256}`; absent = not recorded | Size and SHA-256 of everything after the header (mesh, indices, photos). CaveCAD records the file's identity from the small header alone and can check integrity without hashing 17 MB again. Checked on a full decode. |
| `derived` | `{rules, yaw_deg, shift, source}`; absent = none | Optional: the placement Capture worked out (`source` = `compass`, `tap` or `chain`, `rules` = the version of the placing rules). **A cache, never the source of truth**: CaveCAD derives its own and may compare (the contract says both must agree). |

## What CaveCAD does with them (`cave-lidar`)
- `LidarRevision`, `LidarCapturedBy` are stored on the entry; a shot with a lower `revision` than the entry holds does not replace it.
- A `placed_by: person` header, or `station_state: placed`, resolves by `station_id` only (as before); `forward_station_id` and
  `rear_station_id` feed chaining when present (labels remain the fallback).
- `body.sha256` is the file's identity (`LidarSha`), so attaching needs only the header.

## Not in this change
The iOS app (`ShotRecorder.swift`, around the header it writes) does not write these fields yet: it needs the Xcode build to test, and
the station picker must supply the forward and rear ids. Until it does they are absent and everything reads as before. A shot's
mesh, photos, passes and keyframes are untouched.
