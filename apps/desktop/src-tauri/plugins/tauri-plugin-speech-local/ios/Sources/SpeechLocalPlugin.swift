// On-device speech to text for CaveCAD's voice notes (iPhone and iPad). The app writes a note's sound as a 16-bit mono
// WAV in its cache and asks for its text; the Speech framework reads it with on-device recognition REQUIRED, so the sound
// never leaves the device. Where the device cannot recognise on the device, or the person refused speech recognition,
// `available` is false and the app shows nothing about a transcript.

import Foundation
import Speech
import Tauri

struct TranscribeArgs: Decodable {
  let path: String
  let rate: Double
  let raw: Bool
  /// BCP-47 (`fr-FR`); empty or missing for the device's own language.
  let lang: String?
}

/// The longest a transcript may take: a note is at most five minutes, so ten is a recognizer that hung (as on the Mac).
/// Past it the task is cancelled and the text so far is given back, so the app's one-at-a-time lock is always released.
private let transcribeTimeout: TimeInterval = 600

class SpeechLocalPlugin: Plugin {
  private let lock = NSLock()
  private var partial = ""
  private var task: SFSpeechRecognitionTask?
  /// Counts transcripts: a late result from a cancelled one never writes over the text of the one being made now.
  private var generation = 0

  private func said(_ text: String) {
    lock.lock()
    partial = text
    lock.unlock()
  }

  private func said(_ text: String, ifCurrent gen: Int) {
    lock.lock()
    if gen == generation { partial = text }
    lock.unlock()
  }

  private func currentGeneration() -> Int {
    lock.lock()
    defer { lock.unlock() }
    return generation
  }

  private func nextGeneration() -> Int {
    lock.lock()
    defer { lock.unlock() }
    generation += 1
    return generation
  }

  private func soFar() -> String {
    lock.lock()
    defer { lock.unlock() }
    return partial
  }

  /// The recogniser for `lang` (empty: the device's language), only when it can work on the device itself.
  private func recognizer(_ lang: String = "") -> SFSpeechRecognizer? {
    let made = lang.isEmpty ? (SFSpeechRecognizer(locale: Locale.current) ?? SFSpeechRecognizer()) : SFSpeechRecognizer(locale: Locale(identifier: lang))
    guard let r = made, r.supportsOnDeviceRecognition, r.isAvailable else { return nil }
    return r
  }

  @objc public func languages(_ invoke: Invoke) {
    let ids = SFSpeechRecognizer.supportedLocales()
      .filter { SFSpeechRecognizer(locale: $0)?.supportsOnDeviceRecognition == true }
      .map { $0.identifier.replacingOccurrences(of: "_", with: "-") }
    invoke.resolve(["languages": Array(Set(ids)).sorted()])
  }

  @objc public func available(_ invoke: Invoke) {
    let status = SFSpeechRecognizer.authorizationStatus()
    invoke.resolve(["available": recognizer() != nil && status != .denied && status != .restricted])
  }

  @objc public func progress(_ invoke: Invoke) {
    invoke.resolve(["text": soFar()])
  }

  @objc public func transcribe(_ invoke: Invoke) throws {
    let a = try invoke.parseArgs(TranscribeArgs.self)
    said("")
    SFSpeechRecognizer.requestAuthorization { status in
      DispatchQueue.main.async {
        guard status == .authorized, !a.raw, let r = self.recognizer(a.lang ?? "") else {
          invoke.resolve([:])
          return
        }
        let req = SFSpeechURLRecognitionRequest(url: URL(fileURLWithPath: a.path))
        req.requiresOnDeviceRecognition = true  // never sent to a server
        req.shouldReportPartialResults = true
        if #available(iOS 16, *) { req.addsPunctuation = true }
        var finished = false
        self.task?.cancel()
        let gen = self.nextGeneration()
        // always answers once: the final result, an error, or the timeout (on the main queue, as the results are)
        var text = ""  // this transcript's own text (the shared `partial` is only the newest one's)
        let finish = {
          if finished { return }
          finished = true
          invoke.resolve(text.isEmpty ? [:] : ["text": text])
        }
        let task = r.recognitionTask(with: req) { result, error in
          if finished { return }
          if let result = result {
            text = result.bestTranscription.formattedString
            self.said(text, ifCurrent: gen)
            if !result.isFinal { return }
          } else if error == nil {
            return
          }
          if gen == self.currentGeneration() { self.task = nil }
          finish()
        }
        self.task = task
        DispatchQueue.main.asyncAfter(deadline: .now() + transcribeTimeout) {
          if finished { return }
          task.cancel()
          if self.task === task { self.task = nil }
          finish()
        }
      }
    }
  }
}

@_cdecl("init_plugin_speech_local")
func initPlugin() -> Plugin {
  return SpeechLocalPlugin()
}
