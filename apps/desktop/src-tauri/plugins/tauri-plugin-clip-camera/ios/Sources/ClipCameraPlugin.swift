// CaveCAD on iPhone and iPad: a station clip from the phone's camera. ClipRecorderController (AVCaptureSession and a
// movie file output: 1280x720 H.264 with sound, stopping itself at 30 s) records it. While the recorder is up,
// CoreMotion samples the device's attitude 10 times a second against magnetic north. The camera's heading (clockwise
// from magnetic north) and tilt (above level) come from the back camera's axis: device -Z. The recorder says when
// recording really started on the clock CMDeviceMotion uses (system uptime), so the clip's end on that clock is that
// start plus its length, and the track lines up with the clip. (The system camera picker used before only said when
// it handed the clip back, after its review screen, which shifted the track.)

import AVFoundation
import CoreMotion
import Tauri
import UIKit

class ClipCameraPlugin: Plugin {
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
      guard ClipRecorderController.available, let vc = self.manager.viewController else {
        invoke.reject("no camera here")
        return
      }
      self.pending?.resolve(["path": NSNull()])
      self.pending = invoke
      self.startMotion()
      let rec = ClipRecorderController { [weak self] r in self?.recorded(r) }
      vc.present(rec, animated: true)
    }
  }

  private func recorded(_ r: RecordedClip) {
    motion.stopDeviceMotionUpdates()
    guard let invoke = pending else { return }
    pending = nil
    guard let url = r.url else {
      if let e = r.error { invoke.reject(e) } else { invoke.resolve(["path": NSNull()]) }
      return
    }
    var hfov: Any = NSNull()  // the back camera's horizontal field of view, for the direction cones
    if let f = AVCaptureDevice.default(.builtInWideAngleCamera, for: .video, position: .back)?.activeFormat.videoFieldOfView {
      hfov = Double(f)
    }
    // the track's samples from before recording started are dropped by the page (it keeps those on the clip)
    invoke.resolve(["path": url.path, "seconds": r.seconds, "samples": samples, "ended": r.started + r.seconds, "hfov": hfov])
  }
}

@_cdecl("init_plugin_clip_camera")
func initPlugin() -> Plugin {
  return ClipCameraPlugin()
}
