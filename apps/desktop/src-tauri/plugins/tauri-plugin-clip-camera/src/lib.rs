//! CaveCAD on iPhone, iPad and Android: records a station clip with the phone's own camera (720p on iOS, sound, stops by
//! itself at 30 seconds) and samples heading (magnetic) and tilt about 10 times a second while it records. The Swift side
//! is `ios/Sources/ClipCameraPlugin.swift`, the Kotlin side `android/src/main/java/ClipCameraPlugin.kt`. The app's own
//! commands (`src/clips.rs`) call [`ClipCamera`]; off the phones every call fails with [`NOT_HERE`].

use serde::{Deserialize, Serialize};
use tauri::plugin::{Builder, TauriPlugin};
use tauri::{Manager, Runtime};

#[cfg(target_os = "ios")]
tauri::ios_plugin_binding!(init_plugin_clip_camera);

/// The error every call gives off the phones.
pub const NOT_HERE: &str = "only in CaveCAD's phone apps";

/// A recorded clip. `path` is `None` when the person cancelled. `samples` are `[at, heading, tilt]` on the recorder's
/// own clock (seconds), and `ended` is when the clip ended on that clock, so the page can place them on the clip.
#[derive(Clone, Debug, Default, Deserialize, Serialize)]
pub struct Recorded {
    /// The clip file, in the app's temporary folder (named `cavecad-clip-*`).
    pub path: Option<String>,
    /// Its length in seconds.
    #[serde(default)]
    pub seconds: Option<f64>,
    /// Heading (degrees magnetic) and tilt (degrees) samples while it recorded.
    #[serde(default)]
    pub samples: Vec<(f64, Option<f64>, Option<f64>)>,
    /// When the clip ended, on the samples' clock.
    #[serde(default)]
    pub ended: Option<f64>,
    /// The back camera's full horizontal field of view in degrees, when the platform says.
    #[serde(default)]
    pub hfov: Option<f64>,
    /// The clip's depth file (`cavecad-clip-*.depth`, `crates/cave-depth` format), when the phone recorded depth.
    #[serde(default)]
    pub depth_path: Option<String>,
}

/// Pages scanned in one go. No `pages` and none `missed`: the person cancelled.
#[derive(Clone, Debug, Default, Deserialize, Serialize)]
pub struct Scanned {
    /// The names of the JPEG files written (`cavecad-page-*.jpg`), in the order they were scanned.
    #[serde(default)]
    pub pages: Vec<String>,
    /// Pages that could not be written.
    #[serde(default)]
    pub missed: u32,
}

/// The plugin's handle, kept in the app's state.
pub struct ClipCamera<R: Runtime>(#[allow(dead_code)] Option<tauri::plugin::PluginHandle<R>>);

impl<R: Runtime> ClipCamera<R> {
    /// True where the recorder exists (the phone apps).
    pub fn available(&self) -> bool {
        self.0.is_some()
    }

    /// Opens the camera in video mode and waits for the clip. `current`, `forward` and `rear` are the labels of the
    /// stations the CURRENT, FORWARD and REAR cards stand on ('' when unknown), for the depth recorder's card outlines
    /// and hints. Blocks: never call it on the main thread.
    pub fn record(&self, current: &str, forward: &str, rear: &str) -> Result<Recorded, String> {
        #[cfg(not(mobile))]
        let _ = (current, forward, rear);
        match &self.0 {
            #[cfg(mobile)]
            Some(h) => h
                .run_mobile_plugin(
                    "record",
                    serde_json::json!({ "current": current, "forward": forward, "rear": rear }),
                )
                .map_err(|e| e.to_string()),
            #[cfg(not(mobile))]
            Some(_) => Err(NOT_HERE.into()),
            None => Err(NOT_HERE.into()),
        }
    }

    /// True where the device has a page scanner (iPhone and iPad; not the simulator or Android). Blocks.
    pub fn can_scan(&self) -> bool {
        #[derive(Deserialize)]
        struct Can {
            value: bool,
        }
        self.call::<Can>("canScan", serde_json::json!({}))
            .is_ok_and(|c| c.value)
    }

    /// Opens the page scanner and waits for the pages, written into `dir`. Blocks: never call it on the main thread.
    pub fn scan(&self, dir: &std::path::Path) -> Result<Scanned, String> {
        self.call("scan", serde_json::json!({ "dir": dir }))
    }

    fn call<T: serde::de::DeserializeOwned>(
        &self,
        name: &str,
        args: serde_json::Value,
    ) -> Result<T, String> {
        #[cfg(not(mobile))]
        let _ = (name, args);
        match &self.0 {
            #[cfg(mobile)]
            Some(h) => h.run_mobile_plugin(name, args).map_err(|e| e.to_string()),
            #[cfg(not(mobile))]
            Some(_) => Err(NOT_HERE.into()),
            None => Err(NOT_HERE.into()),
        }
    }
}

/// The plugin: registers the Swift or Kotlin side and puts a [`ClipCamera`] in the app's state.
pub fn init<R: Runtime>() -> TauriPlugin<R> {
    Builder::new("clip-camera")
        .setup(|app, _api| {
            #[cfg(target_os = "ios")]
            let h = Some(_api.register_ios_plugin(init_plugin_clip_camera)?);
            #[cfg(target_os = "android")]
            let h =
                Some(_api.register_android_plugin("app.cavecad.clipcamera", "ClipCameraPlugin")?);
            #[cfg(not(mobile))]
            let h = None;
            app.manage(ClipCamera::<R>(h));
            Ok(())
        })
        .build()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn off_the_phones_there_is_no_recorder() {
        let c: ClipCamera<tauri::Wry> = ClipCamera(None);
        assert!(!c.available() && !c.can_scan());
        assert_eq!(c.scan(std::path::Path::new("/tmp")).unwrap_err(), NOT_HERE);
        assert_eq!(c.record("A4", "A5", "A3").unwrap_err(), NOT_HERE);
        let r: Recorded = serde_json::from_str(r#"{"path":null}"#).unwrap();
        assert!(r.path.is_none() && r.samples.is_empty(), "a cancel");
        let r: Recorded = serde_json::from_str(r#"{"path":"/tmp/cavecad-clip-1.mov","seconds":24.0,"samples":[[1.0,212.0,5.0],[1.1,null,4.0]],"ended":25.0}"#).unwrap();
        assert_eq!(
            (r.seconds, r.samples.len(), r.samples[1].1),
            (Some(24.0), 2, None)
        );
        assert!(r.depth_path.is_none(), "no depth from a phone without it");
        let r: Recorded = serde_json::from_str(
            r#"{"path":"/tmp/cavecad-clip-2.mp4","depth_path":"/tmp/cavecad-clip-2.depth"}"#,
        )
        .unwrap();
        assert_eq!(r.depth_path.as_deref(), Some("/tmp/cavecad-clip-2.depth"));
    }
}
