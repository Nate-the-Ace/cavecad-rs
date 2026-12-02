//! CaveCAD on iPhone and the Apple Watch remote (docs/WATCH-LINK.md):
//! - the Swift side owns the `WCSession`; what the watch sends is put into the page as
//!   `window.__cavecadWatch(<message>)` (re-serialized JSON only), as `ble.rs` does for Bluetooth;
//! - the page sends status (latest only) and events, replies to commands, and keeps the phone awake and dim
//!   during a survey.
//!
//! The Swift side is `ios/Sources/WatchLinkPlugin.swift`. The app's commands (`src/watch.rs`) call
//! [`WatchLink`]. Off iOS every call fails with [`NOT_HERE`].

use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use tauri::plugin::{Builder, TauriPlugin};
use tauri::{Manager, Runtime};

#[cfg(target_os = "ios")]
tauri::ios_plugin_binding!(init_plugin_watch_link);

/// The error every call gives off iOS.
pub const NOT_HERE: &str = "only in CaveCAD on iPhone";

/// The watch as the phone sees it.
#[derive(Clone, Debug, Default, Deserialize, Serialize)]
pub struct LinkState {
    /// This device can talk to a watch at all.
    pub supported: bool,
    /// A watch is paired.
    pub paired: bool,
    /// CaveCAD is installed on it.
    pub installed: bool,
    /// It can be messaged right now.
    pub reachable: bool,
}

#[derive(Deserialize)]
struct Sent {
    sent: bool,
}

/// The plugin's handle, kept in the app's state.
pub struct WatchLink<R: Runtime>(#[allow(dead_code)] Option<tauri::plugin::PluginHandle<R>>);

impl<R: Runtime> WatchLink<R> {
    /// Sends one message to the watch: `latest` as the application context (status), else a live
    /// message (events; dropped when the watch is not reachable). True when it went.
    pub fn send(&self, json: &str, latest: bool) -> Result<bool, String> {
        self.call::<Sent>(
            "send",
            serde_json::json!({ "json": json, "latest": latest }),
        )
        .map(|s| s.sent)
    }

    /// Answers the watch command `id` with `json` (a reply message).
    pub fn reply(&self, id: &str, json: &str) -> Result<(), String> {
        self.call::<serde_json::Value>("reply", serde_json::json!({ "id": id, "json": json }))
            .map(|_| ())
    }

    /// Keeps the phone from locking (`on`), and dims it while on (`dim`).
    pub fn set_awake(&self, on: bool, dim: bool) -> Result<(), String> {
        self.call::<serde_json::Value>("setAwake", serde_json::json!({ "on": on, "dim": dim }))
            .map(|_| ())
    }

    /// The watch as the phone sees it now.
    pub fn state(&self) -> Result<LinkState, String> {
        self.call("state", serde_json::json!({}))
    }

    fn call<T: DeserializeOwned>(&self, cmd: &str, args: serde_json::Value) -> Result<T, String> {
        match &self.0 {
            #[cfg(target_os = "ios")]
            Some(h) => h.run_mobile_plugin(cmd, args).map_err(|e| e.to_string()),
            #[cfg(not(target_os = "ios"))]
            Some(_) => {
                let _ = (cmd, args);
                Err(NOT_HERE.into())
            }
            None => {
                let _ = (cmd, args);
                Err(NOT_HERE.into())
            }
        }
    }
}

/// The plugin: registers the Swift side on iOS and puts a [`WatchLink`] in the app's state.
pub fn init<R: Runtime>() -> TauriPlugin<R> {
    Builder::new("watch-link")
        .setup(|app, _api| {
            #[cfg(target_os = "ios")]
            let h = Some(_api.register_ios_plugin(init_plugin_watch_link)?);
            #[cfg(not(target_os = "ios"))]
            let h = None;
            app.manage(WatchLink::<R>(h));
            Ok(())
        })
        .build()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn off_ios_every_call_says_not_here() {
        let w: WatchLink<tauri::Wry> = WatchLink(None);
        assert_eq!(w.send("{}", true).unwrap_err(), NOT_HERE);
        assert_eq!(w.reply("c1", "{}").unwrap_err(), NOT_HERE);
        assert_eq!(w.set_awake(true, true).unwrap_err(), NOT_HERE);
        assert_eq!(w.state().unwrap_err(), NOT_HERE);
    }
}
