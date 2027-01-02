//! The CaveCAD desktop app: the web app in a native window, plus what a browser is not allowed to
//! do. A browser never says where a picked folder lives and cannot open Finder or Explorer; here the
//! folder dialog gives the real path, pages are read straight from it, and Reveal opens the file
//! manager on the real file.

mod ble;
#[cfg(target_os = "android")]
mod ble_android;
mod bridge;
mod cavefolder;
mod clips;
mod scanned;
mod files;
mod location;
mod peer;
mod speech;
// The app updating itself is desktop only: on the iPad, Xcode (or later the App Store) installs updates.
#[cfg(desktop)]
mod update;
#[cfg(mobile)]
#[path = "update_mobile.rs"]
mod update;
mod voidbuild;

use std::path::PathBuf;
use std::sync::Mutex;
use tauri::ipc::{InvokeBody, Request, Response};
use tauri::{AppHandle, Manager, State};
use tauri_plugin_deep_link::DeepLinkExt;
use tauri_plugin_dialog::DialogExt;

/// Join links (`cavecad://join?...`) that arrived and have not been picked up by the page yet (the app can be
/// started by a link before its page is ready to hear about it).
#[derive(Default)]
struct Links(Mutex<Vec<String>>);

/// The links waiting for the page, handed over once.
#[tauri::command]
fn take_links(links: State<Links>) -> Vec<String> {
    std::mem::take(&mut *links.0.lock().unwrap())
}

/// A join link arrived (the app was opened by it, or was already running): the window comes to the front and the page
/// is told. Only our own scheme is accepted, and the page decides what the link means.
fn hand_over(app: &AppHandle, urls: impl IntoIterator<Item = String>) {
    let urls: Vec<String> = urls
        .into_iter()
        .filter(|u| u.starts_with("cavecad://"))
        .collect();
    if urls.is_empty() {
        return;
    }
    app.state::<Links>()
        .0
        .lock()
        .unwrap()
        .extend(urls.iter().cloned());
    if let Some(window) = app.get_webview_window("main") {
        #[cfg(desktop)]
        let _ = window.unminimize();
        let _ = window.set_focus();
        for url in &urls {
            let quoted = serde_json::to_string(url).unwrap_or_default();
            let _ = window.eval(format!(
                "window.__cavecadLink && window.__cavecadLink({quoted})"
            ));
        }
    }
}

/// Asks which folder to use, and gives back its real path (`None` if the person cancelled).
#[tauri::command]
async fn pick_folder(app: tauri::AppHandle) -> Option<String> {
    folder_from(
        app.dialog()
            .file()
            .set_title("Choose the folder your scans are in"),
    )
}

/// Shows a folder dialog and gives back the real path. The iPad has no folder dialog (each app keeps its own
/// files): there it is always "cancelled" and the page uses the app's own documents folder instead.
#[cfg(desktop)]
fn folder_from<R: tauri::Runtime>(
    dialog: tauri_plugin_dialog::FileDialogBuilder<R>,
) -> Option<String> {
    dialog
        .blocking_pick_folder()
        .and_then(|p| p.into_path().ok())
        .map(|p| p.to_string_lossy().into_owned())
}

#[cfg(mobile)]
fn folder_from<R: tauri::Runtime>(
    _dialog: tauri_plugin_dialog::FileDialogBuilder<R>,
) -> Option<String> {
    None
}

/// The pictures and PDFs under a folder, with sizes.
#[tauri::command]
async fn list_scans(root: String) -> Result<Vec<files::Entry>, String> {
    files::list(&PathBuf::from(root)).map_err(|e| e.to_string())
}

/// One page's bytes, straight from the folder (never from outside it).
#[tauri::command]
async fn read_scan(root: String, rel: String) -> Result<Response, String> {
    files::read(&PathBuf::from(root), &rel)
        .map(Response::new)
        .map_err(|e| e.to_string())
}

/// Writes a page into a scans folder (bytes in the body; `x-root`, the folder, and `x-rel`, the page's path in it, in
/// headers). Never replaces anything: the same bytes already there are left (nothing written), a different file at
/// that name sends the page to `name (2).ext`, `(3)`, …. Gives back the path from the folder it is at.
#[tauri::command]
fn write_scan(request: Request) -> Result<String, String> {
    let root = header(&request, "x-root")?;
    let rel = header(&request, "x-rel")?;
    files::write(&PathBuf::from(root), &rel, body(&request)?).map_err(|e| e.to_string())
}

/// Writes a photo into a cave's `images/` folder (bytes in the body; `x-root`, the folder, and `x-rel`, the photo's
/// name in it, in headers). Never replaces anything, as `write_scan`. Gives back the name it is at.
#[tauri::command]
fn write_photo(request: Request) -> Result<String, String> {
    let root = header(&request, "x-root")?;
    let rel = header(&request, "x-rel")?;
    files::write_photo(&PathBuf::from(root), &rel, body(&request)?).map_err(|e| e.to_string())
}

/// One photo's bytes, straight from a cave's `images/` folder (never from outside it).
#[tauri::command]
async fn read_photo(root: String, rel: String) -> Result<Response, String> {
    files::read_photo(&PathBuf::from(root), &rel)
        .map(Response::new)
        .map_err(|e| e.to_string())
}

/// Writes a voice note's recording into a cave's `audio/` folder (bytes in the body; `x-root`, the folder, and
/// `x-rel`, the recording's name in it, in headers). Never replaces anything. Gives back the name it is at.
#[tauri::command]
fn write_audio(request: Request) -> Result<String, String> {
    let root = header(&request, "x-root")?;
    let rel = header(&request, "x-rel")?;
    files::write_audio(&PathBuf::from(root), &rel, body(&request)?).map_err(|e| e.to_string())
}

/// One voice note's recording, straight from a cave's `audio/` folder (never from outside it).
#[tauri::command]
async fn read_audio(root: String, rel: String) -> Result<Response, String> {
    files::read_audio(&PathBuf::from(root), &rel)
        .map(Response::new)
        .map_err(|e| e.to_string())
}

/// Opens Finder or Explorer on the real file, selected (an empty `rel` is the folder itself).
#[tauri::command]
fn reveal(root: String, rel: String) -> Result<(), String> {
    let path = files::safe_join(&PathBuf::from(root), &rel)
        .ok_or("that path is outside the scans folder")?;
    if !path.exists() {
        return Err("that file is not there any more".into());
    }
    tauri_plugin_opener::reveal_item_in_dir(path).map_err(|e| e.to_string())
}

/// Moves a page of the cave's scans folder to the system Trash (a phone or tablet deletes it). False: it was not there.
#[tauri::command]
async fn trash_scan(root: String, rel: String) -> Result<bool, String> {
    files::trash_scan(&PathBuf::from(root), &rel).map_err(|e| e.to_string())
}

/// The person's Documents folder, where the New cave dialog starts.
#[tauri::command]
fn documents_folder(app: AppHandle) -> Option<String> {
    app.path()
        .document_dir()
        .ok()
        .map(|p| p.to_string_lossy().into_owned())
}

/// Asks where a new cave's folder goes, starting at `start` (the last place chosen, or Documents).
#[tauri::command]
async fn pick_cave_place(app: AppHandle, start: Option<String>) -> Option<String> {
    let start = start
        .map(PathBuf::from)
        .filter(|p| p.is_dir())
        .or_else(|| app.path().document_dir().ok());
    let mut dialog = app
        .dialog()
        .file()
        .set_title("Choose where the cave's folder goes");
    if let Some(dir) = start {
        dialog = dialog.set_directory(dir);
    }
    // the iPad: no folder dialog, so a new cave goes in the app's own documents folder
    if cfg!(mobile) {
        return app
            .path()
            .document_dir()
            .ok()
            .map(|p| p.to_string_lossy().into_owned());
    }
    folder_from(dialog)
}

/// What the folder for a cave named `name` under `parent` would be, and what is there already.
#[tauri::command]
fn look_cave_place(parent: String, name: String) -> Result<cavefolder::Looked, String> {
    cavefolder::look(&PathBuf::from(parent), &name).map_err(|e| e.to_string())
}

/// Makes (or completes) a cave's folder with its standard subfolders. Gives back its path.
#[tauri::command]
fn make_cave_folder(parent: String, name: String) -> Result<String, String> {
    cavefolder::make(&PathBuf::from(parent), &name)
        .map(|(folder, _)| folder.to_string_lossy().into_owned())
        .map_err(|e| e.to_string())
}

/// Where the Caves folder is proposed the first time: `<Documents>/CaveCAD`.
#[tauri::command]
fn default_caves_folder(app: AppHandle) -> Option<String> {
    app.path()
        .document_dir()
        .ok()
        .map(|p| p.join("CaveCAD").to_string_lossy().into_owned())
}

/// Makes a folder (and any missing parents). Gives back its path.
#[tauri::command]
fn make_folder(path: String) -> Result<String, String> {
    let p = PathBuf::from(&path);
    if p.exists() && !p.is_dir() {
        return Err("that is a file, not a folder".into());
    }
    std::fs::create_dir_all(&p).map_err(|e| e.to_string())?;
    Ok(path)
}

/// Asks for a Caves folder, starting at `start` (or Documents).
#[tauri::command]
async fn pick_caves_folder(app: AppHandle, start: Option<String>) -> Option<String> {
    let start = start
        .map(PathBuf::from)
        .filter(|p| p.is_dir())
        .or_else(|| app.path().document_dir().ok());
    let mut dialog = app.dialog().file().set_title("Choose the Caves folder");
    if let Some(dir) = start {
        dialog = dialog.set_directory(dir);
    }
    folder_from(dialog)
}

/// The cave folders directly inside the Caves folder.
#[tauri::command]
fn list_caves(root: String) -> Result<Vec<cavefolder::FoundCave>, String> {
    cavefolder::list_caves(&PathBuf::from(root)).map_err(|e| e.to_string())
}

/// Moves every cave folder in `from` into `to`; a name already taken there stays where it is.
#[tauri::command]
async fn move_caves(from: String, to: String) -> Result<cavefolder::Moved, String> {
    tauri::async_runtime::spawn_blocking(move || {
        cavefolder::move_caves(&PathBuf::from(from), &PathBuf::from(to))
    })
    .await
    .map_err(|e| e.to_string())?
    .map_err(|e| e.to_string())
}

/// True when a cave's folder is still where it was.
#[tauri::command]
fn folder_exists(folder: String) -> bool {
    PathBuf::from(folder).is_dir()
}

/// A header the page sent with raw bytes, `%`-escaped.
fn header(request: &Request<'_>, name: &str) -> Result<String, String> {
    request
        .headers()
        .get(name)
        .and_then(|v| v.to_str().ok())
        .and_then(cavefolder::unescape)
        .ok_or_else(|| format!("missing {name}"))
}

fn body<'a>(request: &'a Request<'a>) -> Result<&'a [u8], String> {
    match request.body() {
        InvokeBody::Raw(bytes) => Ok(bytes),
        InvokeBody::Json(_) => Err("expected the file's bytes".into()),
    }
}

/// Writes the cave file into its folder (bytes in the body; `x-folder`, `x-file` and `x-stamp`,
/// the person's local time as `yyyy-mm-dd hhmm`, in headers), backing up the last copy first.
#[tauri::command]
fn write_cave(request: Request) -> Result<(), String> {
    let folder = header(&request, "x-folder")?;
    let file = header(&request, "x-file")?;
    let now = cave_folder::Stamp::parse(&header(&request, "x-stamp")?).ok_or("bad time")?;
    cavefolder::write(&PathBuf::from(folder), &file, body(&request)?, now)
        .map_err(|e| e.to_string())
}

/// The cave file's bytes, read from its folder.
#[tauri::command]
fn read_cave(folder: String, file: String) -> Result<Response, String> {
    cavefolder::read(&PathBuf::from(folder), &file)
        .map(Response::new)
        .map_err(|e| e.to_string())
}

/// Writes an export into the cave folder's `exports/` (bytes in the body; `x-folder` and `x-file`
/// in headers). Gives back where it went.
#[tauri::command]
fn write_export(request: Request) -> Result<String, String> {
    let folder = header(&request, "x-folder")?;
    let file = header(&request, "x-file")?;
    cavefolder::write_export(&PathBuf::from(folder), &file, body(&request)?)
        .map(|p| p.to_string_lossy().into_owned())
        .map_err(|e| e.to_string())
}

/// Where the last Save dialog said a sync file goes (`pick_save_target` sets it, `write_saved` writes there once). The
/// page never names a path itself.
#[derive(Default)]
struct SaveTarget(Mutex<Option<PathBuf>>);

/// The sync file the person last picked in the app's own open dialog (`pick_sync_file`): the only file
/// `read_sync_file` reads and `offer_delete_sync_file` may delete.
#[derive(Default)]
struct SyncFile(Mutex<Option<PathBuf>>);

/// Shows the system's Save dialog for a sync file named `name` (a zip). True when a place was chosen; the bytes follow
/// with `write_saved`. The iPad has no Save dialog (the page uses the share sheet there): always false.
#[tauri::command]
async fn pick_save_target(
    app: AppHandle,
    target: State<'_, SaveTarget>,
    name: String,
) -> Result<bool, String> {
    let picked = save_from(
        app.dialog()
            .file()
            .set_title("Sync to phone")
            .set_file_name(name)
            .add_filter("CaveCAD sync file", &["zip"]),
    );
    let chosen = picked.is_some();
    *target.0.lock().unwrap() = picked;
    Ok(chosen)
}

#[cfg(desktop)]
fn save_from<R: tauri::Runtime>(
    dialog: tauri_plugin_dialog::FileDialogBuilder<R>,
) -> Option<PathBuf> {
    dialog.blocking_save_file().and_then(|p| p.into_path().ok())
}

#[cfg(mobile)]
fn save_from<R: tauri::Runtime>(
    _dialog: tauri_plugin_dialog::FileDialogBuilder<R>,
) -> Option<PathBuf> {
    None
}

/// Writes `bytes` where the last Save dialog chose, once. Gives back that path.
fn write_saved_to(target: &SaveTarget, bytes: &[u8]) -> Result<String, String> {
    let path = target
        .0
        .lock()
        .unwrap()
        .take()
        .ok_or("no place was chosen")?;
    std::fs::write(&path, bytes).map_err(|e| e.to_string())?;
    Ok(path.to_string_lossy().into_owned())
}

/// Writes the sync file's bytes (the body) where the last Save dialog chose. Gives back where it went.
#[tauri::command]
fn write_saved(target: State<SaveTarget>, request: Request) -> Result<String, String> {
    write_saved_to(&target, body(&request)?)
}

/// Shows the system's open dialog for a sync file (`.zip` or `.cavecad`) and remembers the pick. Its real path, or
/// `None` when cancelled (always on the iPad, where the page uses its own file picker).
#[tauri::command]
async fn pick_sync_file(
    app: AppHandle,
    picked: State<'_, SyncFile>,
) -> Result<Option<String>, String> {
    let path = open_from(
        app.dialog()
            .file()
            .set_title("Sync from phone")
            .add_filter("CaveCAD sync file", &["zip", "cavecad"]),
    );
    *picked.0.lock().unwrap() = path.clone();
    Ok(path.map(|p| p.to_string_lossy().into_owned()))
}

#[cfg(desktop)]
fn open_from<R: tauri::Runtime>(
    dialog: tauri_plugin_dialog::FileDialogBuilder<R>,
) -> Option<PathBuf> {
    dialog.blocking_pick_file().and_then(|p| p.into_path().ok())
}

#[cfg(mobile)]
fn open_from<R: tauri::Runtime>(
    _dialog: tauri_plugin_dialog::FileDialogBuilder<R>,
) -> Option<PathBuf> {
    None
}

/// The bytes of the sync file `pick_sync_file` remembered.
#[tauri::command]
async fn read_sync_file(picked: State<'_, SyncFile>) -> Result<Response, String> {
    let path = picked
        .0
        .lock()
        .unwrap()
        .clone()
        .ok_or("no sync file was chosen")?;
    std::fs::read(path)
        .map(Response::new)
        .map_err(|e| e.to_string())
}

/// After a sync from the picked file kept everything: asks once "Delete the sync file?" (Delete / Keep) and deletes it on
/// Delete ([`files::delete_sync_file`]). Never asked for a file that is not a sync zip, nor one of `protected` (the shelf
/// caves' home files and folders) or inside any cave folder. Only that one file, and only once: the pick is forgotten either way. True when
/// it was deleted.
#[tauri::command]
async fn offer_delete_sync_file(
    app: AppHandle,
    picked: State<'_, SyncFile>,
    protected: Vec<String>,
) -> Result<bool, String> {
    let Some(path) = picked.0.lock().unwrap().take() else {
        return Ok(false);
    };
    let protected: Vec<PathBuf> = protected
        .into_iter()
        .filter(|p| !p.is_empty())
        .map(PathBuf::from)
        .collect();
    if files::sync_file_deletable(&path, &protected).is_err() {
        return Ok(false); // not a sync file, or one of a cave's own files: never offered
    }
    let name = path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    if !ask_delete(&app, &name) {
        return Ok(false);
    }
    files::delete_sync_file(&path, &protected).map_err(|e| e.to_string())?;
    Ok(true)
}

#[cfg(desktop)]
fn ask_delete(app: &AppHandle, name: &str) -> bool {
    use tauri_plugin_dialog::MessageDialogButtons;
    app.dialog()
        .message(format!(
            "{name} has been synced into CaveCAD. You do not need it any more."
        ))
        .title("Delete the sync file?")
        .buttons(MessageDialogButtons::OkCancelCustom(
            "Delete".into(),
            "Keep".into(),
        ))
        .blocking_show()
}

#[cfg(mobile)]
fn ask_delete(_app: &AppHandle, _name: &str) -> bool {
    false
}

/// Writes a file of the cave's package into its folder (bytes in the body; `x-folder`, `x-sub` (`scans`, `images`,
/// `lidar` or `audio`) and `x-rel` in headers), never replacing anything. Gives back its path from that subfolder.
#[tauri::command]
fn write_package(request: Request) -> Result<String, String> {
    let folder = header(&request, "x-folder")?;
    let sub = header(&request, "x-sub")?;
    let rel = header(&request, "x-rel")?;
    cavefolder::write_package(&PathBuf::from(folder), &sub, &rel, body(&request)?)
        .map_err(|e| e.to_string())
}

/// Opens an address in the system browser (the desktop sign-in). Only https addresses.
#[tauri::command]
fn open_url(app: AppHandle, url: String) -> Result<(), String> {
    if !url.starts_with("https://") {
        return Err("only https addresses open".into());
    }
    // through the plugin's handle: the free function is desktop only, this also opens Safari on the iPad
    use tauri_plugin_opener::OpenerExt;
    app.opener()
        .open_url(url, None::<&str>)
        .map_err(|e| e.to_string())
}

/// Set once the page has been asked to save before the app goes away, so the request that follows is let through.
#[derive(Default)]
struct Closing(std::sync::atomic::AtomicBool);

/// How long the page gets to save the open cave when the window is closed or the app is quit. The cave is saved a
/// moment after every edit anyway; this covers the last second before.
#[cfg(desktop)]
const SAVE_BEFORE_CLOSE: std::time::Duration = std::time::Duration::from_secs(3);

/// The window is closing or the app is quitting. The first time, the page is asked to save the open cave and to answer
/// with `close_now`; the app goes away when it answers, or after `SAVE_BEFORE_CLOSE` whatever happened to the page.
/// Returns true when the close must wait.
#[cfg(desktop)]
fn save_before_closing(app: &AppHandle) -> bool {
    use std::sync::atomic::Ordering;
    if app.state::<Closing>().0.swap(true, Ordering::SeqCst) {
        return false; // already asked: this is the answer, or the time is up
    }
    let asked = app.webview_windows().values().any(|w| {
        w.eval("window.__cavecadBeforeClose ? window.__cavecadBeforeClose() : window.__TAURI_INTERNALS__.invoke('close_now')")
            .is_ok()
    });
    if !asked {
        return false; // no page to ask
    }
    let app = app.clone();
    std::thread::spawn(move || {
        std::thread::sleep(SAVE_BEFORE_CLOSE);
        app.exit(0);
    });
    true
}

/// The page has saved what it had (or has nothing to save): the app may go.
#[tauri::command]
fn close_now(app: AppHandle) {
    app.state::<Closing>()
        .0
        .store(true, std::sync::atomic::Ordering::SeqCst);
    app.exit(0);
}

/// Starts the app (the desktop app's `main`, or the iPad app's entry point).
#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let builder = tauri::Builder::default();
    // A second launch (a link clicked while the app is open) hands its link to the app already running and goes away.
    #[cfg(any(target_os = "macos", windows, target_os = "linux"))]
    let builder = builder.plugin(tauri_plugin_single_instance::init(|app, args, _cwd| {
        hand_over(app, args)
    }));
    #[cfg(desktop)]
    let builder = builder.plugin(tauri_plugin_updater::Builder::new().build());
    // Closing the window must not lose the last edit: the page saves first (see `save_before_closing`).
    #[cfg(desktop)]
    let builder = builder.on_window_event(|window, event| {
        if let tauri::WindowEvent::CloseRequested { api, .. } = event
            && save_before_closing(window.app_handle())
        {
            api.prevent_close();
        }
    });
    builder
        .manage(Links::default())
        .manage(SaveTarget::default())
        .manage(SyncFile::default())
        .manage(Closing::default())
        .plugin(tauri_plugin_deep_link::init())
        .setup(|app| {
            #[cfg(any(windows, target_os = "linux"))]
            let _ = app.deep_link().register_all(); // lets a copy that was not installed (a portable run) take links too
            let handle = app.handle().clone();
            app.deep_link().on_open_url(move |event| {
                hand_over(&handle, event.urls().into_iter().map(|u| u.to_string()))
            });
            #[cfg(feature = "debug-bridge")]
            bridge::start(app.handle());
            if let Ok(Some(urls)) = app.deep_link().get_current() {
                app.state::<Links>().0.lock().unwrap().extend(
                    urls.into_iter()
                        .map(|u| u.to_string())
                        .filter(|u| u.starts_with("cavecad://")),
                );
            }
            Ok(())
        })
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_clip_camera::init())
        .plugin(tauri_plugin_speech_local::init())
        .plugin(tauri_plugin_peer_link::init())
        .manage(update::Pending::default())
        .manage(ble::Ble::default())
        .manage(bridge::Waiting::default())
        .manage(voidbuild::Engine::default())
        .invoke_handler(tauri::generate_handler![
            pick_folder,
            list_scans,
            read_scan,
            write_scan,
            write_photo,
            read_photo,
            write_audio,
            read_audio,
            reveal,
            trash_scan,
            open_url,
            take_links,
            documents_folder,
            pick_cave_place,
            look_cave_place,
            make_cave_folder,
            folder_exists,
            default_caves_folder,
            make_folder,
            pick_caves_folder,
            list_caves,
            move_caves,
            write_cave,
            read_cave,
            write_export,
            close_now,
            pick_save_target,
            write_saved,
            pick_sync_file,
            read_sync_file,
            offer_delete_sync_file,
            write_package,
            update::update_prepare,
            update::update_install,
            bridge::bridge_result,
            ble::ble_scan,
            ble::debug_log,
            ble::ble_connect,
            ble::ble_disconnect,
            ble::ble_read,
            ble::ble_write,
            ble::ble_subscribe,
            clips::clip_recorder_available,
            clips::record_clip,
            clips::take_clip,
            scanned::page_scanner_available,
            scanned::scan_pages,
            scanned::read_page,
            scanned::drop_page,
            location::device_location,
            location::open_location_settings,
            speech::speech_available,
            speech::speech_progress,
            speech::speech_transcribe,
            speech::speech_languages,
            peer::peer,
            voidbuild::void_depth,
            voidbuild::void_begin,
            voidbuild::void_next,
            voidbuild::void_stop
        ])
        .build(tauri::generate_context!())
        .expect("the CaveCAD desktop app could not start")
        .run(|_app, _event| {
            // Quit (Cmd+Q, the menu, the dock) does not go through a window's close: the same save comes first.
            #[cfg(desktop)]
            if let tauri::RunEvent::ExitRequested { api, code, .. } = &_event
                && code.is_none()
                && save_before_closing(_app)
            {
                api.prevent_exit();
            }
        });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_save_target_is_written_once() {
        let dir = std::env::temp_dir().join(format!("cavecad-save-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let target = SaveTarget::default();
        *target.0.lock().unwrap() = Some(dir.join("Pit sync (from Phone).zip"));
        let wrote = write_saved_to(&target, b"zip").unwrap();
        assert!(wrote.ends_with("Pit sync (from Phone).zip"));
        assert_eq!(
            std::fs::read(dir.join("Pit sync (from Phone).zip")).unwrap(),
            b"zip"
        );
        assert_eq!(
            write_saved_to(&target, b"again").unwrap_err(),
            "no place was chosen"
        );
        let _ = std::fs::remove_dir_all(dir);
    }
}
