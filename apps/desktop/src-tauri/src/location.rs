//! Where this Mac is, for "Use Current Location" in the entrance picker, and only when that is pressed. The Mac's web view has no location of its own (the
//! page's `navigator.geolocation` never answers there and macOS is never asked), so the app asks Core Location itself,
//! which shows the system's own prompt the first time. Everywhere else the web view does it: `device_location` says
//! `unsupported` and the page asks the web view. A position is handed to the page and nowhere else: never logged.

use serde::Serialize;
use tauri::AppHandle;

/// One position: degrees, and how far off it may be (metres).
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct Fix {
    /// Latitude, degrees north.
    pub lat: f64,
    /// Longitude, degrees east.
    pub lon: f64,
    /// How far off it may be, metres.
    pub accuracy: f64,
}

/// A position that can be used: on the globe, with an accuracy the system vouches for (it gives a negative one when not).
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
pub fn usable(lat: f64, lon: f64, accuracy: f64) -> Option<Fix> {
    (lat.abs() <= 90.0 && lon.abs() <= 180.0 && accuracy.is_finite() && accuracy >= 0.0)
        .then_some(Fix { lat, lon, accuracy })
}

/// Where this device is. The error is one word the page puts in its own words: `unsupported` (ask the web view),
/// `denied` (the person, or this Mac's settings, said no) or `nofix` (no position in time).
#[tauri::command]
pub async fn device_location(app: AppHandle) -> Result<Fix, String> {
    #[cfg(target_os = "macos")]
    {
        mac::locate(&app).await
    }
    #[cfg(not(target_os = "macos"))]
    {
        let _ = app;
        Err("unsupported".into())
    }
}

/// Opens this Mac's Location Services settings. Nothing on other systems.
#[tauri::command]
pub fn open_location_settings(app: AppHandle) -> Result<(), String> {
    #[cfg(target_os = "macos")]
    {
        use tauri_plugin_opener::OpenerExt;
        app.opener()
            .open_url(
                "x-apple.systempreferences:com.apple.preference.security?Privacy_LocationServices",
                None::<&str>,
            )
            .map_err(|e| e.to_string())
    }
    #[cfg(not(target_os = "macos"))]
    {
        let _ = app;
        Ok(())
    }
}

#[cfg(target_os = "macos")]
mod mac {
    use super::{Fix, usable};
    use objc2::rc::Retained;
    use objc2::runtime::ProtocolObject;
    use objc2::{DefinedClass, MainThreadMarker, MainThreadOnly, define_class, msg_send};
    use objc2_core_location::{
        CLAuthorizationStatus as Status, CLError, CLLocation, CLLocationManager,
        CLLocationManagerDelegate,
    };
    use objc2_foundation::{NSArray, NSError, NSObject, NSObjectProtocol};
    use std::cell::RefCell;
    use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
    use std::time::Duration;
    use tauri::AppHandle;

    /// How long the system's prompt may stay unanswered.
    const ANSWER: Duration = Duration::from_secs(120);
    /// How long a position may take once it is allowed.
    const FIX: Duration = Duration::from_secs(30);

    /// What the system says while it is being asked.
    enum Said {
        Allowed,
        At(Fix),
        Denied,
    }

    define_class!(
        // SAFETY: NSObject has no subclassing requirements, and this type has no Drop.
        #[unsafe(super(NSObject))]
        #[thread_kind = MainThreadOnly]
        #[ivars = Sender<Said>]
        struct Listener;

        // SAFETY: NSObjectProtocol has no requirements.
        unsafe impl NSObjectProtocol for Listener {}

        // SAFETY: the methods have the protocol's signatures.
        unsafe impl CLLocationManagerDelegate for Listener {
            #[unsafe(method(locationManagerDidChangeAuthorization:))]
            fn authorization(&self, manager: &CLLocationManager) {
                // SAFETY: called by the system on the main thread with the manager made there.
                let status = unsafe { manager.authorizationStatus() };
                if status == Status::Denied || status == Status::Restricted {
                    self.say(Said::Denied);
                } else if status != Status::NotDetermined {
                    self.say(Said::Allowed);
                    // SAFETY: as above.
                    unsafe { manager.startUpdatingLocation() };
                }
            }

            #[unsafe(method(locationManager:didUpdateLocations:))]
            fn located(&self, _manager: &CLLocationManager, all: &NSArray<CLLocation>) {
                if let Some(l) = all.lastObject() {
                    // SAFETY: plain reads of an immutable object.
                    let (at, off) = unsafe { (l.coordinate(), l.horizontalAccuracy()) };
                    if let Some(fix) = usable(at.latitude, at.longitude, off) {
                        self.say(Said::At(fix));
                    }
                }
            }

            #[unsafe(method(locationManager:didFailWithError:))]
            fn failed(&self, _manager: &CLLocationManager, error: &NSError) {
                // anything else (no position yet) goes on being tried until the time is up
                if error.code() == CLError::Denied.0 {
                    self.say(Said::Denied);
                }
            }
        }
    );

    impl Listener {
        fn new(tx: Sender<Said>, mtm: MainThreadMarker) -> Retained<Self> {
            let this = Self::alloc(mtm).set_ivars(tx);
            // SAFETY: NSObject's init.
            unsafe { msg_send![super(this), init] }
        }

        fn say(&self, what: Said) {
            let _ = self.ivars().send(what); // nobody waiting any more is fine
        }
    }

    thread_local! {
        /// The question being asked (main thread): the manager holds its delegate weakly, so both are kept here.
        static ASKING: RefCell<Option<(Retained<CLLocationManager>, Retained<Listener>)>> = const { RefCell::new(None) };
    }

    fn stop() {
        if let Some((manager, _listener)) = ASKING.take() {
            // SAFETY: on the main thread, where the manager was made.
            unsafe {
                manager.stopUpdatingLocation();
                manager.setDelegate(None);
            }
        }
    }

    fn start(tx: Sender<Said>) {
        let Some(mtm) = MainThreadMarker::new() else {
            return;
        };
        stop(); // a question still open is dropped for the new one
        let listener = Listener::new(tx, mtm);
        // SAFETY: made and used on the main thread, whose run loop calls the delegate.
        let manager = unsafe { CLLocationManager::new() };
        ASKING.set(Some((manager.clone(), listener.clone())));
        // Setting the delegate makes the system say what is allowed now, which starts the search when it already is.
        // SAFETY: as above.
        unsafe {
            manager.setDelegate(Some(ProtocolObject::from_ref(&*listener)));
            manager.requestWhenInUseAuthorization();
        }
    }

    /// Waits for a position: first for the person's answer, then for the fix.
    fn wait(rx: &Receiver<Said>, answer: Duration, fix: Duration) -> Result<Fix, String> {
        let mut left = answer;
        loop {
            match rx.recv_timeout(left) {
                Ok(Said::Allowed) => left = fix,
                Ok(Said::At(f)) => return Ok(f),
                Ok(Said::Denied) => return Err("denied".into()),
                Err(RecvTimeoutError::Timeout | RecvTimeoutError::Disconnected) => {
                    return Err("nofix".into());
                }
            }
        }
    }

    pub async fn locate(app: &AppHandle) -> Result<Fix, String> {
        let (tx, rx) = channel();
        app.run_on_main_thread(move || start(tx))
            .map_err(|e| e.to_string())?;
        let got = tauri::async_runtime::spawn_blocking(move || wait(&rx, ANSWER, FIX))
            .await
            .map_err(|e| e.to_string())?;
        let _ = app.run_on_main_thread(stop);
        got
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        const SOON: Duration = Duration::from_millis(20);

        #[test]
        fn waits_for_the_answer_then_the_fix() {
            let at = usable(1.0, 2.0, 30.0).unwrap();
            let (tx, rx) = channel();
            tx.send(Said::Allowed).unwrap();
            tx.send(Said::At(at)).unwrap();
            assert_eq!(wait(&rx, SOON, SOON), Ok(at));
            tx.send(Said::Denied).unwrap();
            assert_eq!(wait(&rx, SOON, SOON), Err("denied".into()));
            tx.send(Said::Allowed).unwrap();
            assert_eq!(wait(&rx, SOON, SOON), Err("nofix".into()));
            drop(tx);
            assert_eq!(wait(&rx, SOON, SOON), Err("nofix".into()));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::usable;

    #[test]
    fn only_a_position_the_system_vouches_for() {
        assert_eq!(usable(37.0, -86.0, 35.0).unwrap().accuracy, 35.0);
        assert!(usable(37.0, -86.0, -1.0).is_none());
        assert!(usable(91.0, 0.0, 5.0).is_none());
        assert!(usable(0.0, f64::NAN, 5.0).is_none());
    }
}
