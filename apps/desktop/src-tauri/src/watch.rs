//! The Apple Watch remote's doors for the page (`apps/web/src/lib/watch-link.svelte.ts`). The work is in
//! `tauri-plugin-watch-link`; off iOS each call answers with its "not here" error.

use tauri::{AppHandle, Manager, State};
use tauri_plugin_watch_link::{LinkState, WatchLink};

/// The largest message the page may send (a status is well under 4 KB).
const MAX_JSON: usize = 16 * 1024;

fn link(app: &AppHandle) -> State<'_, WatchLink<tauri::Wry>> {
    app.state::<WatchLink<tauri::Wry>>()
}

async fn blocking<T: Send + 'static>(
    app: &AppHandle,
    f: impl FnOnce(&WatchLink<tauri::Wry>) -> Result<T, String> + Send + 'static,
) -> Result<T, String> {
    let handle = app.clone();
    tauri::async_runtime::spawn_blocking(move || f(&link(&handle)))
        .await
        .map_err(|e| e.to_string())?
}

/// Sends a status (`latest`) or an event to the watch. True when it went.
#[tauri::command]
pub async fn watch_send(app: AppHandle, json: String, latest: bool) -> Result<bool, String> {
    if json.len() > MAX_JSON {
        return Err("watch message too large".into());
    }
    blocking(&app, move |w| w.send(&json, latest)).await
}

/// Answers a watch command.
#[tauri::command]
pub async fn watch_reply(app: AppHandle, id: String, json: String) -> Result<(), String> {
    if json.len() > MAX_JSON {
        return Err("watch message too large".into());
    }
    blocking(&app, move |w| w.reply(&id, &json)).await
}

/// Keeps the phone awake (and dim) during a survey driven from the watch, or lets it lock again.
#[tauri::command]
pub async fn watch_awake(app: AppHandle, on: bool, dim: bool) -> Result<(), String> {
    blocking(&app, move |w| w.set_awake(on, dim)).await
}

/// The watch as the phone sees it.
#[tauri::command]
pub async fn watch_state(app: AppHandle) -> Result<LinkState, String> {
    blocking(&app, |w| w.state()).await
}
