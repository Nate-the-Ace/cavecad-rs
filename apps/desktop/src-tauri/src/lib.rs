//! The CaveCAD desktop app: the web app in a native window, plus what a browser is not allowed to
//! do. A browser never says where a picked folder lives and cannot open Finder or Explorer; here the
//! folder dialog gives the real path, pages are read straight from it, and Reveal opens the file
//! manager on the real file.

mod ble;
#[cfg(target_os = "android")]
mod ble_android;
mod bridge;
mod capture;
mod cavefolder;
mod clips;
mod files;
mod speech;
// The app updating itself is desktop only: on the iPad, Xcode (or later the App Store) installs updates.
#[cfg(desktop)]
mod update;
#[cfg(mobile)]
#[path = "update_mobile.rs"]
mod update;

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
        .plugin(tauri_plugin_capture_link::init())
        .plugin(tauri_plugin_clip_camera::init())
        .plugin(tauri_plugin_speech_local::init())
        .manage(capture::Shared::default())
        .manage(capture::Linked::default())
        .manage(update::Pending::default())
        .manage(ble::Ble::default())
        .manage(bridge::Waiting::default())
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
            open_url,
            take_links,
            documents_folder,
            pick_cave_place,
            look_cave_place,
            make_cave_folder,
            folder_exists,
            write_cave,
            read_cave,
            write_export,
            close_now,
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
            capture::capture_link_available,
            speech::speech_available,
            speech::speech_progress,
            speech::speech_transcribe,
            capture::capture_share_stations,
            capture::capture_forget_stations,
            capture::capture_link_state,
            capture::capture_link,
            capture::capture_shots,
            capture::capture_shot_points,
            capture::capture_plan_walls,
            capture::capture_profile_walls,
            capture::capture_section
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
