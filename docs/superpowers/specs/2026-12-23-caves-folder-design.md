# Caves folder (desktop app)

Mockup: `docs/prototypes/caves-folder-mockup.html`. Decisions: Nathan, 2026-12-23.

## Why

On the desktop app every New cave asked for a parent folder (starting at the last one picked, else
Documents), and the Cave Shelf lists caves from IndexedDB, not from disk. Caves ended up scattered and
people could not tell where they were. One folder on disk now holds every cave.

The web app is unchanged: a browser never learns a folder's real path, Safari and Firefox have no folder
picker, and a Chromium folder handle loses write access when the browser restarts. Web caves stay on the
shelf (IndexedDB).

## Scope

Desktop computer only (`isDesktop() && !isIOS()`). The iPad build keeps putting caves in the app's own
documents folder, as today.

## Decisions

1. **Always ask until one is set.** There is no silent default. While no Caves folder is set, New cave
   first asks for one, proposing `Documents/CaveCAD` (Use this / Choose…). The folder is made when chosen.
2. **New cave defaults to the folder.** The Folder row shows `<Caves folder>/<Name>` as the name is typed,
   with no picker. **Elsewhere…** picks a place for this one cave only (the round arrow goes back to the
   Caves folder). Settings has **Ask where each new cave goes**, which brings back the old picker-every-time.
   A name already taken in the folder shows the existing clash box before Start is pressed.
3. **Caves in the folder show on the shelf by themselves.** Every time the shelf loads (it reloads
   each time it is opened), every subfolder of the Caves folder holding a `.cavecad` that no shelf record points at
   (`home.path`, compared without trailing separators and case-insensitively on macOS/Windows) is read and
   kept on the shelf with that folder as its home. There is no separate "found" list. A cave removed from
   the shelf (`forgetCave`) is remembered as skipped (`cavecad.cavesFolder.skip`, its folder paths) so it
   does not come straight back; trashed caves keep their record, so they are matched and not re-added.
   A folder that cannot be read is skipped quietly (logged), never a dialog.
4. **Changing the folder offers to move, never forces.** After Change… picks a new folder, if the old
   folder holds caves: "Move N caves" or "Leave them there". Move renames each cave folder into the new
   place (a copy, a check that the `.cavecad` bytes match, then removal of the old folder when the two
   are on different disks); a cave folder whose name is already taken in the new place is left where it
   is and named in the result. Shelf records of moved caves get their new `home.path`. A cave open at the
   time is moved too and its open home updated. Leave them: they stay on the shelf, showing their place.
5. **Settings > Files tab** (dock layout, desktop computer only): the Caves folder path, Change…,
   Reveal in Finder (Explorer on Windows), and the Ask-each-time box. A Caves folder that is not there
   (drive unplugged) shows a warning with Make it again / Change…; New cave then asks as in 1.
6. **Outside the folder.** A shelf card whose home is not inside the Caves folder shows its place under
   its name (the shelf's existing folder line), so nothing is hidden.

## Storage

Device settings in localStorage, like the other `cavecad.*` keys (not synced to the account: paths differ
per computer): `cavecad.cavesFolder` (path, absent = not set), `cavecad.cavesFolder.ask` (`1` = ask each
time), `cavecad.cavesFolder.skip` (JSON list of folder paths). The old `cavecad.newcave.place` stays as
the start of the Elsewhere… picker.

## Desktop commands (Rust, `apps/desktop/src-tauri`)

- `pick_caves_folder(start) -> Option<String>`: the folder dialog for the Caves folder itself.
- `list_caves(root) -> Vec<FoundCave { folder, file, name }>`: subfolders of `root` (one level, hidden
  ones skipped) whose `cave_folder::place` is `HasCave`. `name` is the folder name.
- `make_folder(path) -> String`: creates the Caves folder (and parents); refuses a path that exists as a file.
- `move_caves(from, to) -> Moved { moved: Vec<(old, new)>, left: Vec<(folder, why)> }`.
- `default_caves_folder() -> String`: `<Documents>/CaveCAD`.
All disk logic in `cavefolder.rs` with tests (temp folders): listing finds only cave folders; moving keeps
every byte, leaves a clash in place, and never deletes the source before the copy checks out.

## Plan

1. Rust: `cavefolder.rs` gains `list_caves`, `move_caves`; `lib.rs` gains the four commands. Tests.
2. Web: `lib/caves-folder.svelte.ts` (state, get/set, ask flag, skip list, `ensureCavesFolder()` for the
   first-time ask, `syncCavesFolder()` adding folder caves to the shelf, `moveCaves()`); bindings in
   `lib/desktop.ts`.
3. Web: `components/DockSettingsFiles.svelte`, registered in `settings-default.ts` for the desktop computer.
4. Web: `NewCave.svelte`: Folder row follows the Caves folder; Elsewhere… and back; first-time ask
   (`components/CavesFolderAsk.svelte`).
5. Web: shelf: `onShelfLoaded` hook runs `syncCavesFolder()`; `onForget` adds to the skip list; the move offer
   after Change… (in `DockSettingsFiles.svelte`).
6. Checks: `cargo test` + clippy in `apps/desktop/src-tauri`, `npx svelte-check`, desktop debug build,
   try it in the app.
