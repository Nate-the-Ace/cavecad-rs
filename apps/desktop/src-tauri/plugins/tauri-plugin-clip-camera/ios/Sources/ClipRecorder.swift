// CaveCAD on iPhones without LiDAR: the clip recorder (AVCaptureSession with AVCaptureMovieFileOutput). It replaces
// UIImagePickerController so the direction track lines up with the clip: the picker only says when it handed the clip
// over, after its own "Use Video" review, so a track anchored there was shifted by however long the person looked at
// it. Here the movie output's didStartRecording callback says when recording began, on the clock CMDeviceMotion uses
// (ProcessInfo.systemUptime), and the clip's end on that clock is that start plus the recorded length.
//
// 1280x720 (or the camera's best below it) H.264 with AAC sound, as a QuickTime movie; stops itself at 30 s or 100 MB.

import AVFoundation
import UIKit

/// What the recorder hands back: the clip and when it started on the system-uptime clock, or nothing (cancelled, or the
/// camera could not be opened: then `error` says why).
struct RecordedClip {
  var url: URL?
  var started: TimeInterval
  var seconds: Double
  var error: String?
}

final class ClipRecorderController: UIViewController, AVCaptureFileOutputRecordingDelegate {
  private let session = AVCaptureSession()
  private let output = AVCaptureMovieFileOutput()
  private let queue = DispatchQueue(label: "cavecad.clip-recorder")
  private var preview: AVCaptureVideoPreviewLayer?
  private let button = UIButton(type: .system)
  private let cancel = UIButton(type: .system)
  private let timer = UILabel()
  private var ticker: Timer?
  private var started: TimeInterval = .nan
  private var finished = false
  private let onDone: (RecordedClip) -> Void

  init(onDone: @escaping (RecordedClip) -> Void) {
    self.onDone = onDone
    super.init(nibName: nil, bundle: nil)
    modalPresentationStyle = .fullScreen
  }

  required init?(coder: NSCoder) { fatalError("not from a storyboard") }

  /// True when the back camera can be opened for video.
  static var available: Bool {
    AVCaptureDevice.default(.builtInWideAngleCamera, for: .video, position: .back) != nil
  }

  override func viewDidLoad() {
    super.viewDidLoad()
    view.backgroundColor = .black
    let layer = AVCaptureVideoPreviewLayer(session: session)
    layer.videoGravity = .resizeAspect
    view.layer.addSublayer(layer)
    preview = layer

    timer.text = "0:00 / 0:30"
    timer.textColor = .white
    timer.font = .monospacedDigitSystemFont(ofSize: 18, weight: .medium)
    button.setTitle("Record", for: .normal)
    button.titleLabel?.font = .systemFont(ofSize: 20, weight: .semibold)
    button.tintColor = .white
    button.backgroundColor = UIColor.systemRed.withAlphaComponent(0.85)
    button.layer.cornerRadius = 32
    button.isEnabled = false
    button.addTarget(self, action: #selector(toggle), for: .touchUpInside)
    cancel.setTitle("Cancel", for: .normal)
    cancel.tintColor = .white
    cancel.titleLabel?.font = .systemFont(ofSize: 18)
    cancel.addTarget(self, action: #selector(cancelled), for: .touchUpInside)
    for v in [timer, button, cancel] as [UIView] {
      v.translatesAutoresizingMaskIntoConstraints = false
      view.addSubview(v)
    }
    let g = view.safeAreaLayoutGuide
    NSLayoutConstraint.activate([
      timer.topAnchor.constraint(equalTo: g.topAnchor, constant: 16),
      timer.centerXAnchor.constraint(equalTo: g.centerXAnchor),
      button.bottomAnchor.constraint(equalTo: g.bottomAnchor, constant: -24),
      button.centerXAnchor.constraint(equalTo: g.centerXAnchor),
      button.widthAnchor.constraint(equalToConstant: 140),
      button.heightAnchor.constraint(equalToConstant: 64),
      cancel.centerYAnchor.constraint(equalTo: button.centerYAnchor),
      cancel.leadingAnchor.constraint(equalTo: g.leadingAnchor, constant: 20),
    ])
    queue.async { self.configure() }
  }

  override func viewDidLayoutSubviews() {
    super.viewDidLayoutSubviews()
    preview?.frame = view.bounds
    if let c = preview?.connection, c.isVideoOrientationSupported { c.videoOrientation = orientation() }
  }

  /// The picture's orientation from the screen's (the recorder turns with the phone).
  private func orientation() -> AVCaptureVideoOrientation {
    switch view.window?.windowScene?.interfaceOrientation {
    case .landscapeLeft: return .landscapeLeft
    case .landscapeRight: return .landscapeRight
    case .portraitUpsideDown: return .portraitUpsideDown
    default: return .portrait
    }
  }

  private func configure() {
    session.beginConfiguration()
    session.sessionPreset = session.canSetSessionPreset(.hd1280x720) ? .hd1280x720 : .high
    guard let cam = AVCaptureDevice.default(.builtInWideAngleCamera, for: .video, position: .back),
      let input = try? AVCaptureDeviceInput(device: cam), session.canAddInput(input), session.canAddOutput(output)
    else {
      session.commitConfiguration()
      DispatchQueue.main.async { self.finish(RecordedClip(url: nil, started: .nan, seconds: 0, error: "the camera cannot be opened")) }
      return
    }
    session.addInput(input)
    if let mic = AVCaptureDevice.default(for: .audio), let a = try? AVCaptureDeviceInput(device: mic), session.canAddInput(a) {
      session.addInput(a)  // no microphone permission: a silent clip rather than none
    }
    session.addOutput(output)
    output.maxRecordedDuration = CMTime(seconds: 30, preferredTimescale: 600)
    output.maxRecordedFileSize = 100 * 1024 * 1024
    if let c = output.connection(with: .video), output.availableVideoCodecTypes.contains(.h264) {
      output.setOutputSettings([AVVideoCodecKey: AVVideoCodecType.h264], for: c)  // plays in every browser
    }
    session.commitConfiguration()
    session.startRunning()
    DispatchQueue.main.async { self.button.isEnabled = true }
  }

  @objc private func toggle() {
    if output.isRecording {
      button.isEnabled = false
      queue.async { self.output.stopRecording() }
      return
    }
    button.isEnabled = false
    cancel.isEnabled = false
    let o = orientation()
    let url = FileManager.default.temporaryDirectory.appendingPathComponent("cavecad-clip-\(UUID().uuidString).mov")
    queue.async {
      if let c = self.output.connection(with: .video), c.isVideoOrientationSupported { c.videoOrientation = o }
      self.output.startRecording(to: url, recordingDelegate: self)
    }
  }

  @objc private func cancelled() {
    finish(RecordedClip(url: nil, started: .nan, seconds: 0, error: nil))
  }

  // Recording really began: the time the direction track is lined up on.
  func fileOutput(_ output: AVCaptureFileOutput, didStartRecordingTo fileURL: URL, from connections: [AVCaptureConnection]) {
    let at = ProcessInfo.processInfo.systemUptime
    DispatchQueue.main.async { [weak self] in
      guard let self else { return }
      self.started = at
      self.button.setTitle("Stop", for: .normal)
      self.button.isEnabled = true
      self.ticker = Timer.scheduledTimer(withTimeInterval: 0.25, repeats: true) { [weak self] _ in
        guard let self else { return }
        let s = Int(CMTimeGetSeconds(self.output.recordedDuration))
        self.timer.text = String(format: "0:%02d / 0:30", min(s, 30))
      }
    }
  }

  func fileOutput(_ output: AVCaptureFileOutput, didFinishRecordingTo outputFileURL: URL, from connections: [AVCaptureConnection], error: Error?) {
    // reaching 30 s or 100 MB ends the recording with an "error" that still finished the file
    let ok = error == nil || ((error as NSError?)?.userInfo[AVErrorRecordingSuccessfullyFinishedKey] as? Bool ?? false)
    let seconds = CMTimeGetSeconds(AVURLAsset(url: outputFileURL).duration)
    DispatchQueue.main.async {
      if ok, !self.started.isNaN, seconds.isFinite, seconds > 0 {
        self.finish(RecordedClip(url: outputFileURL, started: self.started, seconds: seconds, error: nil))
      } else {
        try? FileManager.default.removeItem(at: outputFileURL)
        self.finish(RecordedClip(url: nil, started: .nan, seconds: 0, error: error?.localizedDescription ?? "recording failed"))
      }
    }
  }

  private func finish(_ r: RecordedClip) {
    guard !finished else { return }
    finished = true
    ticker?.invalidate()
    queue.async { self.session.stopRunning() }
    dismiss(animated: true) { self.onDone(r) }
  }
}
