//! Paper notes scanned with the device's camera (`tauri-plugin-clip-camera`, iPhone and iPad). A scanned page has no other
//! original, so its file stays in the app's own folder until the page says the cave has it ([`drop_page`]).

use std::path::{Path, PathBuf};
use tauri::ipc::Response;
use tauri::{AppHandle, Manager};
use tauri_plugin_clip_camera::{ClipCamera, Scanned};

/// The app's folder scanned pages wait in.
fn folder(app: &AppHandle) -> Result<PathBuf, String> {
    let dir = app.path().app_data_dir().map_err(|e| e.to_string())?;
    Ok(dir.join("scanned-pages"))
}

/// A scanned page's file in `dir`, for a name the scanner gave and nothing else.
fn page_in(dir: &Path, name: &str) -> Result<PathBuf, String> {
    let id = name
        .strip_prefix("cavecad-page-")
        .and_then(|n| n.strip_suffix(".jpg"));
    match id {
        Some(id) if !id.is_empty() && id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-') => {
            Ok(dir.join(name))
        }
        _ => Err("not a scanned page".into()),
    }
}

/// Whether this device has the page scanner.
#[tauri::command]
pub async fn page_scanner_available(app: AppHandle) -> bool {
    tauri::async_runtime::spawn_blocking(move || app.state::<ClipCamera<tauri::Wry>>().can_scan())
        .await
        .unwrap_or(false)
}

/// Opens the page scanner and waits for the person. The pages wait in the app's folder.
#[tauri::command]
pub async fn scan_pages(app: AppHandle) -> Result<Scanned, String> {
    let dir = folder(&app)?;
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    tauri::async_runtime::spawn_blocking(move || app.state::<ClipCamera<tauri::Wry>>().scan(&dir))
        .await
        .map_err(|e| e.to_string())?
}

/// A scanned page's bytes. The file stays.
#[tauri::command]
pub fn read_page(app: AppHandle, name: String) -> Result<Response, String> {
    let bytes = std::fs::read(page_in(&folder(&app)?, &name)?).map_err(|e| e.to_string())?;
    Ok(Response::new(bytes))
}

/// Deletes a scanned page's file: the cave has the page now, or the person deleted it. One already gone is fine.
#[tauri::command]
pub fn drop_page(app: AppHandle, name: String) -> Result<(), String> {
    match std::fs::remove_file(page_in(&folder(&app)?, &name)?) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e.to_string()),
        _ => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_scanners_own_files_are_reached() {
        let dir = Path::new("/app/scanned-pages");
        assert_eq!(
            page_in(dir, "cavecad-page-0A1B-22.jpg").unwrap(),
            dir.join("cavecad-page-0A1B-22.jpg")
        );
        for bad in [
            "notes.jpg",
            "cavecad-page-.jpg",
            "cavecad-page-../../x.jpg",
            "cavecad-page-a/b.jpg",
            "../cavecad-page-1.jpg",
            "cavecad-page-1.jpg.png",
        ] {
            assert!(page_in(dir, bad).is_err(), "{bad}");
        }
    }
}
