//! On-device speech to text for CaveCAD's voice notes: on iPhone and iPad through the Speech framework with on-device
//! recognition REQUIRED, on Android 13 and later through the on-device recognizer fed from a file. The sound is read from
//! a file the app wrote in its own cache; nothing is sent off the device.
//!
//! The Swift side is `ios/Sources/SpeechLocalPlugin.swift`, the Kotlin side `android/src/main/java/SpeechLocalPlugin.kt`.
//! There are no JS commands: the app's own commands (`src/speech.rs`) call [`SpeechLocal`] (from `app.state()`).
//! Everywhere else `available` is false and every other call fails with [`NOT_HERE`], so the desktop builds and the page
//! show nothing about a transcript.

use serde::Deserialize;
use serde::de::DeserializeOwned;
use serde_json::json;
use tauri::plugin::{Builder, TauriPlugin};
use tauri::{Manager, Runtime};

#[cfg(target_os = "ios")]
tauri::ios_plugin_binding!(init_plugin_speech_local);

/// The error every call gives where on-device recognition is not built in.
pub const NOT_HERE: &str = "on-device speech recognition is not available here";

#[derive(Deserialize)]
struct Available {
    available: bool,
}

#[derive(Deserialize)]
struct Text {
    #[serde(default)]
    text: Option<String>,
}

#[derive(Deserialize)]
struct Languages {
    #[serde(default)]
    languages: Vec<String>,
}

/// The plugin's handle, kept in the app's state.
pub struct SpeechLocal<R: Runtime>(#[allow(dead_code)] Option<tauri::plugin::PluginHandle<R>>);

impl<R: Runtime> SpeechLocal<R> {
    /// True when this device can turn speech into text on the device itself (and the person has not refused it).
    /// Blocks: never call it on the main thread.
    pub fn available(&self) -> bool {
        self.call::<Available>("available", json!({}))
            .map(|a| a.available)
            .unwrap_or(false)
    }

    /// The text of the sound in the file at `path` (a 16-bit mono WAV, or with `raw` the bare samples), at `rate` Hz, in
    /// `lang` (BCP-47; empty for the device's own); `None` when nothing was recognised. Blocks until the recognizer is
    /// done: never call it on the main thread.
    pub fn transcribe(
        &self,
        path: &str,
        rate: u32,
        raw: bool,
        lang: &str,
    ) -> Result<Option<String>, String> {
        self.call::<Text>(
            "transcribe",
            json!({ "path": path, "rate": rate, "raw": raw, "lang": lang }),
        )
        .map(|t| t.text.filter(|s| !s.trim().is_empty()))
    }

    /// The languages this device recognises on the device itself (BCP-47, sorted); empty where it cannot. Blocks.
    pub fn languages(&self) -> Vec<String> {
        self.call::<Languages>("languages", json!({}))
            .map(|l| l.languages)
            .unwrap_or_default()
    }

    /// The text so far of the transcript being made ('' when none).
    pub fn progress(&self) -> String {
        self.call::<Text>("progress", json!({}))
            .ok()
            .and_then(|t| t.text)
            .unwrap_or_default()
    }

    fn call<T: DeserializeOwned>(&self, cmd: &str, args: serde_json::Value) -> Result<T, String> {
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

/// The plugin: registers the Swift side on iOS and the Kotlin side on Android, and puts a [`SpeechLocal`] in the app's
/// state.
pub fn init<R: Runtime>() -> TauriPlugin<R> {
    Builder::new("speech-local")
        .setup(|app, _api| {
            #[cfg(target_os = "ios")]
            let h = Some(_api.register_ios_plugin(init_plugin_speech_local)?);
            #[cfg(target_os = "android")]
            let h = Some(_api.register_android_plugin("app.cavecad.speech", "SpeechLocalPlugin")?);
            #[cfg(not(any(target_os = "ios", target_os = "android")))]
            let h = None;
            app.manage(SpeechLocal::<R>(h));
            Ok(())
        })
        .build()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn off_the_phones_nothing_is_offered() {
        let s: SpeechLocal<tauri::Wry> = SpeechLocal(None);
        assert!(!s.available());
        assert_eq!(
            s.transcribe("/tmp/x.wav", 16_000, false, "fr-FR")
                .unwrap_err(),
            NOT_HERE
        );
        assert!(s.languages().is_empty());
        assert_eq!(s.progress(), "");
    }
}
