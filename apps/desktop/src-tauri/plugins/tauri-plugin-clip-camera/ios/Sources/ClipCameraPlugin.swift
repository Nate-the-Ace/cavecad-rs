// CaveCAD on iPhone and iPad: a station clip from the phone's camera. UIImagePickerController in video mode (the
// picker has no plain 720p setting: .typeHigh, then the clip is exported at 1280x720 with AVAssetExportSession), with
// sound, stopping itself at 30 s. While the picker is up, CoreMotion samples the device's attitude 10 times a
// second against magnetic north. The camera's heading (clockwise from magnetic north) and tilt (above level) come from
// the back camera's axis: device -Z. The clip's end on the same clock is when the picker hands it over.

import AVFoundation
import CoreMotion
import Tauri
import UIKit
import UniformTypeIdentifiers

class ClipCameraPlugin: Plugin, UIImagePickerControllerDelegate, UINavigationControllerDelegate {
  private var pending: Invoke?
  private let motion = CMMotionManager()
  private var samples: [[Any]] = []

  private func startMotion() {
    samples = []
    guard motion.isDeviceMotionAvailable else { return }
    motion.deviceMotionUpdateInterval = 0.1
    motion.startDeviceMotionUpdates(using: .xMagneticNorthZVertical, to: .main) { [weak self] m, _ in
      guard let self, let m else { return }
      // r maps the reference frame (x magnetic north, y west, z up) into the device frame; the device's -Z in the
      // reference frame is minus the third row of r.
      let r = m.attitude.rotationMatrix
      let north = -r.m31, west = -r.m32, up = -r.m33
      let tilt = asin(max(-1, min(1, up))) * 180 / .pi
      let heading: Any = abs(tilt) > 80 ? NSNull() : (atan2(-west, north) * 180 / .pi + 360).truncatingRemainder(dividingBy: 360)
      self.samples.append([m.timestamp, heading, tilt])
    }
  }

  @objc public func record(_ invoke: Invoke) {
    DispatchQueue.main.async {
      guard UIImagePickerController.isSourceTypeAvailable(.camera), let vc = self.manager.viewController else {
        invoke.reject("no camera here")
        return
      }
      self.pending?.resolve(["path": NSNull()])
      self.pending = invoke
      let p = UIImagePickerController()
      p.sourceType = .camera
      p.mediaTypes = [UTType.movie.identifier]
      p.cameraCaptureMode = .video
      p.videoQuality = .typeHigh  // exported at 1280x720 after (toHD)
      p.videoMaximumDuration = 30
      p.delegate = self
      self.startMotion()
      vc.present(p, animated: true)
    }
  }

  func imagePickerController(_ picker: UIImagePickerController, didFinishPickingMediaWithInfo info: [UIImagePickerController.InfoKey: Any]) {
    let ended = ProcessInfo.processInfo.systemUptime  // the clock CMDeviceMotion.timestamp uses
    motion.stopDeviceMotionUpdates()
    picker.dismiss(animated: true)
    guard let invoke = pending else { return }
    pending = nil
    guard let url = info[.mediaURL] as? URL else {
      invoke.reject("no clip")
      return
    }
    let dest = FileManager.default.temporaryDirectory
      .appendingPathComponent("cavecad-clip-\(UUID().uuidString).\(url.pathExtension.lowercased())")
    do {
      try FileManager.default.moveItem(at: url, to: dest)  // out of the picker's folder, which iOS may clear
    } catch {
      invoke.reject(error.localizedDescription)
      return
    }
    let taken = samples
    toHD(dest) { clip in
      let seconds = CMTimeGetSeconds(AVURLAsset(url: clip).duration)
      var hfov: Any = NSNull()  // the back camera's horizontal field of view, for the direction cones
      if let f = AVCaptureDevice.default(.builtInWideAngleCamera, for: .video, position: .back)?.activeFormat.videoFieldOfView {
        hfov = Double(f)
      }
      invoke.resolve(["path": clip.path, "seconds": seconds, "samples": taken, "ended": ended, "hfov": hfov])
    }
  }

  /// The clip at 1280x720 (H.264 with its sound, MP4), named `cavecad-clip-*`; the recorded file when it cannot be made
  /// (then that file is handed over as recorded).
  private func toHD(_ src: URL, done: @escaping (URL) -> Void) {
    let out = FileManager.default.temporaryDirectory.appendingPathComponent("cavecad-clip-\(UUID().uuidString).mp4")
    guard let export = AVAssetExportSession(asset: AVURLAsset(url: src), presetName: AVAssetExportPreset1280x720) else {
      done(src)
      return
    }
    export.outputURL = out
    export.outputFileType = .mp4
    export.shouldOptimizeForNetworkUse = true
    export.exportAsynchronously {
      if export.status == .completed {
        try? FileManager.default.removeItem(at: src)
        done(out)
      } else {
        done(src)
      }
    }
  }

  func imagePickerControllerDidCancel(_ picker: UIImagePickerController) {
    motion.stopDeviceMotionUpdates()
    picker.dismiss(animated: true)
    pending?.resolve(["path": NSNull()])
    pending = nil
  }
}

@_cdecl("init_plugin_clip_camera")
func initPlugin() -> Plugin {
  return ClipCameraPlugin()
}
