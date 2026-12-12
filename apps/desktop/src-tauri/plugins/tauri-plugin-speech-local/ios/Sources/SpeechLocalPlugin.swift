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
}

class SpeechLocalPlugin: Plugin {
  private let lock = NSLock()
  private var partial = ""
  private var task: SFSpeechRecognitionTask?

  private func said(_ text: String) {
    lock.lock()
    partial = text
    lock.unlock()
  }

  private func soFar() -> String {
    lock.lock()
    defer { lock.unlock() }
    return partial
  }

  /// The recogniser for the device's language, only when it can work on the device itself.
  private func recognizer() -> SFSpeechRecognizer? {
    guard let r = SFSpeechRecognizer(locale: Locale.current) ?? SFSpeechRecognizer(),
      r.supportsOnDeviceRecognition, r.isAvailable
    else { return nil }
    return r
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
        guard status == .authorized, !a.raw, let r = self.recognizer() else {
          invoke.resolve([:])
          return
        }
        let req = SFSpeechURLRecognitionRequest(url: URL(fileURLWithPath: a.path))
        req.requiresOnDeviceRecognition = true  // never sent to a server
        req.shouldReportPartialResults = true
        if #available(iOS 16, *) { req.addsPunctuation = true }
        var finished = false
        self.task?.cancel()
        self.task = r.recognitionTask(with: req) { result, error in
          if finished { return }
          if let result = result {
            self.said(result.bestTranscription.formattedString)
            if !result.isFinal { return }
          } else if error == nil {
            return
          }
          finished = true
          self.task = nil
          let t = self.soFar()
          invoke.resolve(t.isEmpty ? [:] : ["text": t])
        }
      }
    }
  }
}

@_cdecl("init_plugin_speech_local")
func initPlugin() -> Plugin {
  return SpeechLocalPlugin()
}
