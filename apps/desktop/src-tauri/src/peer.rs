//! SPIKE (2026-12-23): the page's door to the phone-to-phone link (`tauri-plugin-peer-link`), for the peer link test
//! screen (`apps/web/src/lib/peer-spike/`, built only with `VITE_PEER_SPIKE=1`). One command: `peer` with an action,
//! run off the main thread because the plugin blocks until the phone answers. Off the phones every action fails.

use serde_json::Value;
use tauri::{AppHandle, Manager};
use tauri_plugin_peer_link::PeerLink;

/// The actions the page may ask for.
pub const ACTIONS: [&str; 6] = ["startHub", "join", "stop", "send", "readRssi", "poll"];

/// Runs one peer link action: `startHub` (`name`, `saver`), `join` (`saver`), `stop`, `send` (`link`, `text`), `readRssi`, `poll`.
#[tauri::command]
pub async fn peer(app: AppHandle, action: String, args: Option<Value>) -> Result<Value, String> {
    if !ACTIONS.contains(&action.as_str()) {
        return Err(format!("{action:?} is not a peer link action"));
    }
    tauri::async_runtime::spawn_blocking(move || {
        let p = app.state::<PeerLink<tauri::Wry>>();
        let args = args.unwrap_or(Value::Null);
        let s = |k: &str| {
            args.get(k)
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_string()
        };
        let saver = args.get("saver").and_then(Value::as_bool).unwrap_or(false);
        match action.as_str() {
            "startHub" => p.start_hub(&s("name"), saver),
            "join" => p.join(saver),
            "stop" => p.stop(),
            "send" => p.send(&s("link"), &s("text")),
            "readRssi" => p.read_rssi(),
            _ => p.poll(),
        }
    })
    .await
    .map_err(|e| e.to_string())?
}
