//! On-device speech to text for voice notes and clips. The page sends the sound as 16-bit samples; they are written to a
//! file in the app's cache (a WAV on iPhone, iPad and Mac, the bare samples on Android), the device's own recognizer
//! reads it with on-device recognition required, and the file is deleted. Nothing is sent anywhere. Phones go through
//! `tauri-plugin-speech-local`; the Mac calls Apple's Speech framework directly (`mod mac`, objc2), since the plugin
//! system has no Swift bridge on macOS. On Windows and Linux, and on a device that cannot do it on the device,
//! `speech_available` is false and the page shows nothing about a transcript.

use std::fs;
use std::sync::atomic::{AtomicBool, Ordering};
use tauri::ipc::{InvokeBody, Request};
use tauri::{AppHandle, Manager};
#[cfg(not(target_os = "macos"))]
use tauri_plugin_speech_local::SpeechLocal;

/// The most sound taken: a little over five minutes at 16 kHz (a note stops at five).
pub const MAX_PCM_BYTES: usize = 16_000 * 2 * 310;
/// One transcript at a time.
static BUSY: AtomicBool = AtomicBool::new(false);

/// Checks samples sent for a transcript: whole 16-bit samples, some sound, a rate recognizers take, not too long.
pub fn check_pcm(pcm: &[u8], rate: u32) -> Result<(), String> {
    if pcm.is_empty() || !pcm.len().is_multiple_of(2) {
        return Err("expected whole 16-bit samples".into());
    }
    if !(8_000..=48_000).contains(&rate) {
        return Err(format!("{rate} Hz is not a rate a recognizer takes"));
    }
    if pcm.len() > MAX_PCM_BYTES {
        return Err("longer than a voice note".into());
    }
    Ok(())
}

/// Checks a language asked for: a BCP-47 tag (`fr-FR`; `_` as Apple writes some) or empty for the device's own.
pub fn check_lang(lang: &str) -> Result<(), String> {
    if lang.len() <= 35
        && lang
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
    {
        Ok(())
    } else {
        Err(format!("{lang:?} is not a language"))
    }
}

/// A WAV file (16-bit mono PCM) holding `pcm` at `rate` Hz.
pub fn wav(pcm: &[u8], rate: u32) -> Vec<u8> {
    let data = pcm.len() as u32;
    let mut out = Vec::with_capacity(44 + pcm.len());
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&(36 + data).to_le_bytes());
    out.extend_from_slice(b"WAVEfmt ");
    out.extend_from_slice(&16u32.to_le_bytes()); // the fmt chunk's size
    out.extend_from_slice(&1u16.to_le_bytes()); // PCM
    out.extend_from_slice(&1u16.to_le_bytes()); // mono
    out.extend_from_slice(&rate.to_le_bytes());
    out.extend_from_slice(&(rate * 2).to_le_bytes()); // bytes a second
    out.extend_from_slice(&2u16.to_le_bytes()); // bytes a sample
    out.extend_from_slice(&16u16.to_le_bytes()); // bits a sample
    out.extend_from_slice(b"data");
    out.extend_from_slice(&data.to_le_bytes());
    out.extend_from_slice(pcm);
    out
}

/// True when this device can make a transcript on the device itself.
fn available_here(app: &AppHandle) -> bool {
    #[cfg(target_os = "macos")]
    {
        let _ = app;
        mac::available()
    }
    #[cfg(not(target_os = "macos"))]
    {
        app.state::<SpeechLocal<tauri::Wry>>().available()
    }
}

/// The text so far of the transcript being made.
fn progress_here(app: &AppHandle) -> String {
    #[cfg(target_os = "macos")]
    {
        let _ = app;
        mac::progress()
    }
    #[cfg(not(target_os = "macos"))]
    {
        app.state::<SpeechLocal<tauri::Wry>>().progress()
    }
}

/// The text of the sound in `file` (a WAV, or with `raw` the bare samples) at `rate` Hz in `lang` ('' for the device's
/// own), made on the device.
fn transcribe_here(
    app: &AppHandle,
    file: &str,
    rate: u32,
    raw: bool,
    lang: &str,
) -> Result<Option<String>, String> {
    #[cfg(target_os = "macos")]
    {
        let _ = (app, rate, raw);
        mac::transcribe(file, lang)
    }
    #[cfg(not(target_os = "macos"))]
    {
        app.state::<SpeechLocal<tauri::Wry>>()
            .transcribe(file, rate, raw, lang)
    }
}

/// The languages this device makes transcripts in on the device itself (BCP-47, sorted).
fn languages_here(app: &AppHandle) -> Vec<String> {
    #[cfg(target_os = "macos")]
    {
        let _ = app;
        mac::languages()
    }
    #[cfg(not(target_os = "macos"))]
    {
        app.state::<SpeechLocal<tauri::Wry>>().languages()
    }
}

/// The languages this device makes transcripts in on the device itself (BCP-47, sorted); empty where it cannot.
#[tauri::command]
pub async fn speech_languages(app: AppHandle) -> Vec<String> {
    tauri::async_runtime::spawn_blocking(move || languages_here(&app))
        .await
        .unwrap_or_default()
}

/// True when this device can make a transcript on the device itself.
#[tauri::command]
pub async fn speech_available(app: AppHandle) -> bool {
    tauri::async_runtime::spawn_blocking(move || available_here(&app))
        .await
        .unwrap_or(false)
}

/// The text so far of the transcript being made ('' when none).
#[tauri::command]
pub async fn speech_progress(app: AppHandle) -> String {
    tauri::async_runtime::spawn_blocking(move || progress_here(&app))
        .await
        .unwrap_or_default()
}

/// The text of a note's sound (16-bit little-endian mono samples in the body; `x-rate`, Hz, and `x-lang`, a BCP-47 tag
/// or empty for the device's own language, in headers), made on the device; `None` when nothing was recognised.
#[tauri::command]
pub async fn speech_transcribe(
    app: AppHandle,
    request: Request<'_>,
) -> Result<Option<String>, String> {
    let rate: u32 = request
        .headers()
        .get("x-rate")
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.parse().ok())
        .ok_or("missing x-rate")?;
    let pcm = match request.body() {
        InvokeBody::Raw(b) => b.clone(),
        InvokeBody::Json(_) => return Err("expected the samples".into()),
    };
    let lang = request
        .headers()
        .get("x-lang")
        .and_then(|v| v.to_str().ok())
        .unwrap_or("")
        .to_string();
    check_lang(&lang)?;
    check_pcm(&pcm, rate)?;
    if BUSY.swap(true, Ordering::SeqCst) {
        return Err("a transcript is already being made".into());
    }
    let done = tauri::async_runtime::spawn_blocking(move || -> Result<Option<String>, String> {
        let dir = app
            .path()
            .app_cache_dir()
            .map_err(|e| e.to_string())?
            .join("speech");
        fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
        let raw = cfg!(target_os = "android");
        let file = dir.join(if raw { "note.pcm" } else { "note.wav" });
        fs::write(&file, if raw { pcm } else { wav(&pcm, rate) }).map_err(|e| e.to_string())?;
        let text = transcribe_here(&app, &file.to_string_lossy(), rate, raw, &lang);
        let _ = fs::remove_file(&file); // the sound is not kept here: the note's own recording is in the cave's audio/
        text
    })
    .await
    .map_err(|e| e.to_string());
    BUSY.store(false, Ordering::SeqCst);
    done?
}

/// The Mac: Apple's on-device speech recognizer, called straight from Rust (objc2-speech), since Tauri's plugin system
/// has no Swift bridge on macOS. Recognition is REQUIRED to happen on the Mac (`setRequiresOnDeviceRecognition(true)`),
/// so the sound never leaves it; where the Mac cannot recognise on the device, `available` is false.
#[cfg(target_os = "macos")]
mod mac {
    use block2::RcBlock;
    use objc2::AllocAnyThread;
    use objc2::rc::Retained;
    use objc2_foundation::{NSError, NSLocale, NSOperationQueue, NSString, NSURL};
    use objc2_speech::{
        SFSpeechRecognitionResult, SFSpeechRecognizer,
        SFSpeechRecognizerAuthorizationStatus as Status, SFSpeechURLRecognitionRequest,
    };
    use std::sync::Mutex;
    use std::sync::atomic::{AtomicU64, Ordering};
    use std::sync::mpsc;
    use std::time::Duration;

    /// The text so far of the transcript being made.
    static PARTIAL: Mutex<String> = Mutex::new(String::new());
    /// Counts transcripts: a late result from one that was cancelled (it hung) never writes over a newer one's text.
    static GENERATION: AtomicU64 = AtomicU64::new(0);

    /// The recognizer for `lang` (BCP-47; '' for the person's own language), only when it can work on the Mac itself.
    fn recognizer(lang: &str) -> Option<Retained<SFSpeechRecognizer>> {
        // SAFETY: Speech framework calls on objects this thread made and owns.
        unsafe {
            let r = if lang.is_empty() {
                SFSpeechRecognizer::init(SFSpeechRecognizer::alloc())?
            } else {
                let locale = NSLocale::localeWithLocaleIdentifier(&NSString::from_str(lang));
                SFSpeechRecognizer::initWithLocale(SFSpeechRecognizer::alloc(), &locale)?
            };
            (r.supportsOnDeviceRecognition() && r.isAvailable()).then_some(r)
        }
    }

    /// The languages the Mac recognises on the Mac itself (BCP-47, sorted).
    pub fn languages() -> Vec<String> {
        // SAFETY: a class method with no arguments.
        let all = unsafe { SFSpeechRecognizer::supportedLocales() };
        let mut out: Vec<String> = all
            .allObjects()
            .iter()
            .map(|l| l.localeIdentifier().to_string().replace('_', "-"))
            .filter(|id| recognizer(id).is_some())
            .collect();
        out.sort();
        out.dedup();
        out
    }

    /// Whether the person allows speech recognition, asking once with the system's own prompt when not asked yet.
    fn authorized() -> bool {
        // SAFETY: a class method with no arguments.
        let now = unsafe { SFSpeechRecognizer::authorizationStatus() };
        if now != Status::NotDetermined {
            return now == Status::Authorized;
        }
        let (tx, rx) = mpsc::channel();
        let tx = Mutex::new(Some(tx));
        let block = RcBlock::new(move |s: Status| {
            if let Some(t) = tx.lock().unwrap().take() {
                let _ = t.send(s);
            }
        });
        // SAFETY: the block lives until the answer has come (we wait for it below) and only sends on a channel.
        unsafe { SFSpeechRecognizer::requestAuthorization(&block) };
        rx.recv_timeout(Duration::from_secs(120))
            .is_ok_and(|s| s == Status::Authorized)
    }

    /// True when the Mac can make a transcript on the device and the person has not refused speech recognition.
    pub fn available() -> bool {
        // SAFETY: a class method with no arguments.
        let s = unsafe { SFSpeechRecognizer::authorizationStatus() };
        s != Status::Denied && s != Status::Restricted && recognizer("").is_some()
    }

    /// The text so far of the transcript being made.
    pub fn progress() -> String {
        PARTIAL.lock().unwrap().clone()
    }

    /// The text of the WAV at `path`, made on the Mac; `None` when not allowed, not possible or nothing was recognised.
    pub fn transcribe(path: &str, lang: &str) -> Result<Option<String>, String> {
        PARTIAL.lock().unwrap().clear();
        if !authorized() {
            return Ok(None);
        }
        let Some(r) = recognizer(lang) else {
            return Ok(None);
        };
        let (tx, rx) = mpsc::channel::<()>();
        let tx = Mutex::new(Some(tx));
        let mine = GENERATION.fetch_add(1, Ordering::SeqCst) + 1;
        // SAFETY: every object here is made and kept on this thread until the task has ended (or is cancelled); the
        // result handler runs on its own operation queue and only reads the result it is given and sends on a channel.
        unsafe {
            let queue = NSOperationQueue::new();
            r.setQueue(&queue); // results arrive on this queue, never the window's main thread
            let url = NSURL::fileURLWithPath(&NSString::from_str(path));
            let req = SFSpeechURLRecognitionRequest::initWithURL(
                SFSpeechURLRecognitionRequest::alloc(),
                &url,
            );
            req.setRequiresOnDeviceRecognition(true); // never sent to a server
            req.setShouldReportPartialResults(true);
            if objc2::available!(macos = 13.0) {
                req.setAddsPunctuation(true);
            }
            let block = RcBlock::new(
                move |result: *mut SFSpeechRecognitionResult, error: *mut NSError| {
                    if GENERATION.load(Ordering::SeqCst) != mine {
                        return; // a task that was cancelled: its late results are not this transcript's
                    }
                    let done = match result.as_ref() {
                        Some(res) => {
                            *PARTIAL.lock().unwrap() =
                                res.bestTranscription().formattedString().to_string();
                            res.isFinal()
                        }
                        None => !error.is_null(),
                    };
                    if done && let Some(t) = tx.lock().unwrap().take() {
                        let _ = t.send(());
                    }
                },
            );
            let task = r.recognitionTaskWithRequest_resultHandler(&req, &block);
            if rx.recv_timeout(Duration::from_secs(600)).is_err() {
                GENERATION.fetch_add(1, Ordering::SeqCst); // from now on its callbacks are ignored
                task.cancel(); // a note is at most five minutes: ten is a recognizer that hung
            }
        }
        let text = std::mem::take(&mut *PARTIAL.lock().unwrap());
        Ok(Some(text).filter(|t| !t.trim().is_empty()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_wav_holds_the_samples_behind_a_44_byte_header() {
        let pcm = [1u8, 0, 255, 127];
        let w = wav(&pcm, 16_000);
        let n = |at: usize| u32::from_le_bytes(w[at..at + 4].try_into().unwrap());
        let h = |at: usize| u16::from_le_bytes(w[at..at + 2].try_into().unwrap());
        assert_eq!(w.len(), 48);
        assert_eq!(
            (&w[0..4], n(4), &w[8..16]),
            (&b"RIFF"[..], 40, &b"WAVEfmt "[..])
        );
        assert_eq!(
            (n(16), h(20), h(22), n(24), n(28), h(32), h(34)),
            (16, 1, 1, 16_000, 32_000, 2, 16)
        );
        assert_eq!((&w[36..40], n(40)), (&b"data"[..], 4));
        assert_eq!(&w[44..], &pcm);
    }

    #[test]
    fn samples_are_checked_before_anything_is_written() {
        assert!(check_pcm(&[0; 32_000], 16_000).is_ok());
        assert!(check_pcm(&[0; 3], 16_000).is_err(), "half a sample");
        assert!(check_pcm(&[], 16_000).is_err(), "nothing said");
        assert!(
            check_pcm(&[0; 4], 4_000).is_err(),
            "a rate no recognizer takes"
        );
        assert!(
            check_pcm(&vec![0; MAX_PCM_BYTES + 2], 16_000).is_err(),
            "longer than a note"
        );
    }

    #[test]
    fn a_language_is_a_tag_or_nothing() {
        assert!(check_lang("").is_ok());
        assert!(
            check_lang("fr-FR").is_ok()
                && check_lang("zh-Hant-TW").is_ok()
                && check_lang("en_US").is_ok()
        );
        assert!(check_lang("fr FR").is_err(), "no spaces");
        assert!(check_lang("../x").is_err(), "nothing that could be a path");
        assert!(check_lang(&"a".repeat(36)).is_err(), "not too long");
    }
}
