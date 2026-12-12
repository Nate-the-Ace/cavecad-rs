//! Station clips from the phone apps' own recorder (`tauri-plugin-clip-camera`): record, then hand the clip's bytes to
//! the page and remove the temporary file. Off the phones nothing is available and the page uses its file input.

use tauri::ipc::Response;
use tauri::{AppHandle, Manager};
use tauri_plugin_clip_camera::{ClipCamera, Recorded};

/// Whether this build has the clip recorder (the phone apps).
#[tauri::command]
pub fn clip_recorder_available(app: AppHandle) -> bool {
    app.state::<ClipCamera<tauri::Wry>>().available()
}

/// Records a clip with the phone's camera (waits for the person). `current`, `forward` and `rear` are the stations the
/// cards stand on, for the depth recorder's outlines and hints ('' when unknown).
#[tauri::command]
pub async fn record_clip(
    app: AppHandle,
    current: String,
    forward: String,
    rear: String,
) -> Result<Recorded, String> {
    tauri::async_runtime::spawn_blocking(move || {
        app.state::<ClipCamera<tauri::Wry>>()
            .record(&current, &forward, &rear)
    })
    .await
    .map_err(|e| e.to_string())?
}

/// True for a file the recorder made (`cavecad-clip-*`): the only files `take_clip` reads.
fn is_recorded(path: &std::path::Path) -> bool {
    path.file_name()
        .and_then(|n| n.to_str())
        .is_some_and(|n| n.starts_with("cavecad-clip-") && !n.contains(['/', '\\']))
}

/// A recorded clip's bytes; the temporary file is deleted after.
#[tauri::command]
pub fn take_clip(path: String) -> Result<Response, String> {
    let p = std::path::PathBuf::from(path);
    if !is_recorded(&p) {
        return Err("not a recorded clip".into());
    }
    let bytes = std::fs::read(&p).map_err(|e| e.to_string())?;
    let _ = std::fs::remove_file(&p);
    Ok(Response::new(bytes))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_recorders_own_files_are_taken() {
        let dir = std::env::temp_dir();
        let f = dir.join(format!("cavecad-clip-test-{}.mov", std::process::id()));
        std::fs::write(&f, b"clip").unwrap();
        assert!(is_recorded(&f));
        assert!(!is_recorded(&dir.join("notes.mov")));
        assert!(take_clip(dir.join("notes.mov").to_string_lossy().into_owned()).is_err());
        assert!(take_clip(f.to_string_lossy().into_owned()).is_ok());
        assert!(!f.exists(), "taken once, then gone");
    }
}
