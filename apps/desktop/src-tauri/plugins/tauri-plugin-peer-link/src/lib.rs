//! SPIKE (2026-12-23), not shipped UI: phone to phone over Bluetooth LE with no network, to learn on real phones in a
//! cave what range and reliability the in-cave link can have (spec `docs/superpowers/specs/2026-12-23-phone-cave-mode-design.md`,
//! "The phone-to-phone link"). How to run the field tests: `README.md` beside this file.
//!
//! One phone is the hub: a GATT server (Swift `CBPeripheralManager`, Kotlin `BluetoothGattServer`) advertising one
//! service with a write characteristic (client to hub) and a notify characteristic (hub to client). The others join:
//! they scan for the service, connect, subscribe and keep reconnecting when the link drops. Messages are UTF-8 text cut
//! into chunks that fit the link's MTU (first byte: 1 on the last chunk of a message, 0 before it); clients write
//! without response, paced by the stack's flow control. What the text says
//! is the page's business (`apps/web/src/lib/peer-spike/`): this plugin only carries it.
//!
//! The native sides never touch the instruments' Bluetooth (`btleplug` in `src/ble.rs`, `src/ble_android.rs`): they keep
//! their own managers, so an X1 and a peer link can run at once. Events (link up and down, messages, RSSI, a log line)
//! queue on the native side and the page takes them with [`PeerLink::poll`]. Everywhere but iPhone, iPad and Android
//! every call fails with [`NOT_HERE`].

use serde_json::{Value, json};
use tauri::plugin::{Builder, TauriPlugin};
use tauri::{Manager, Runtime};

#[cfg(target_os = "ios")]
tauri::ios_plugin_binding!(init_plugin_peer_link);

/// The error every call gives off the phones.
pub const NOT_HERE: &str = "the peer link works only on iPhone, iPad and Android";

/// The service the hub advertises (one of our own: random, version 4).
pub const SERVICE_UUID: &str = "7a1c0001-5e3b-4c8e-9f2a-ca7e00c0ffee";
/// Client to hub: written with response, one chunk at a time.
pub const WRITE_UUID: &str = "7a1c0002-5e3b-4c8e-9f2a-ca7e00c0ffee";
/// Hub to client: notified, one chunk at a time.
pub const NOTIFY_UUID: &str = "7a1c0003-5e3b-4c8e-9f2a-ca7e00c0ffee";

/// The plugin's handle, kept in the app's state. Every call blocks until the native side answers: never call one on
/// the main thread.
pub struct PeerLink<R: Runtime>(#[allow(dead_code)] Option<tauri::plugin::PluginHandle<R>>);

impl<R: Runtime> PeerLink<R> {
    /// Become the hub: open the GATT server and advertise as `name` (iPhone shows it; Android advertises the service
    /// only, as a name would not fit beside a 128-bit UUID). `saver`: advertise slowly (Android's low-power mode) to
    /// spare the battery while phones are apart; found later when they meet.
    pub fn start_hub(&self, name: &str, saver: bool) -> Result<Value, String> {
        self.call("startHub", json!({ "name": name, "saver": saver }))
    }

    /// Join a hub: scan for the service, connect to the first found, and keep reconnecting until [`PeerLink::stop`].
    /// `saver`: scan in Android's low-power mode (iOS sets its own duty cycle).
    pub fn join(&self, saver: bool) -> Result<Value, String> {
        self.call("join", json!({ "saver": saver }))
    }

    /// Stop being a hub or a client: every link is closed.
    pub fn stop(&self) -> Result<Value, String> {
        self.call("stop", json!({}))
    }

    /// Sends `text` on `link` (an id from a `up` event), or to every link when `link` is empty.
    pub fn send(&self, link: &str, text: &str) -> Result<Value, String> {
        self.call("send", json!({ "link": link, "text": text }))
    }

    /// Asks for the signal strength of each link a client holds (arrives as `rssi` events; a hub cannot read it).
    pub fn read_rssi(&self) -> Result<Value, String> {
        self.call("readRssi", json!({}))
    }

    /// The events since the last call, oldest first, and the link's state.
    pub fn poll(&self) -> Result<Value, String> {
        self.call("poll", json!({}))
    }

    fn call(&self, cmd: &str, args: Value) -> Result<Value, String> {
        match &self.0 {
            #[cfg(any(target_os = "ios", target_os = "android"))]
            Some(h) => h.run_mobile_plugin(cmd, args).map_err(|e| e.to_string()),
            #[cfg(not(any(target_os = "ios", target_os = "android")))]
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

/// The plugin: registers the Swift side on iOS and the Kotlin side on Android, and puts a [`PeerLink`] in the app's state.
pub fn init<R: Runtime>() -> TauriPlugin<R> {
    Builder::new("peer-link")
        .setup(|app, _api| {
            #[cfg(target_os = "ios")]
            let h = Some(_api.register_ios_plugin(init_plugin_peer_link)?);
            #[cfg(target_os = "android")]
            let h = Some(_api.register_android_plugin("app.cavecad.peerlink", "PeerLinkPlugin")?);
            #[cfg(not(any(target_os = "ios", target_os = "android")))]
            let h = None;
            app.manage(PeerLink::<R>(h));
            Ok(())
        })
        .build()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn off_the_phones_nothing_is_offered() {
        let p: PeerLink<tauri::Wry> = PeerLink(None);
        assert_eq!(p.join(false).unwrap_err(), NOT_HERE);
        assert_eq!(p.poll().unwrap_err(), NOT_HERE);
    }

    #[test]
    fn uuids_are_one_family() {
        for u in [SERVICE_UUID, WRITE_UUID, NOTIFY_UUID] {
            assert_eq!(u.len(), 36);
            assert!(u.chars().all(|c| c.is_ascii_hexdigit() || c == '-'));
        }
    }
}
