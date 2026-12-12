// CaveCAD on a LiDAR iPhone or iPad: records a station clip with its depth, placed by Capture's station cards.
// An ARSession (scene depth, a north-aligned frame) gives each camera frame, its depth (256x192), its pose and its
// intrinsics, and ARKit's own microphone audio. Frames go to an AVAssetWriter as H.264 960x720 with AAC, stopping at
// 30 s. About 10 depth frames a second are kept as millimetres (raw DEFLATE) with the camera's pose. Every 0.2 s the
// shared StationCards detector looks for the CURRENT, FORWARD and REAR cards; each found card is outlined with its
// station, yellow while steadying and green with a tick once CardSteady accepts it, and a line names the cards still
// missing. When recording stops, a `.depth` file (crates/cave-depth format 1) is written beside the clip with the lens
// (scaled to the depth size), the clip's SHA-256, the cards in cave_capture's CardSeen form and when each was accepted.
// CoreMotion samples heading and tilt for the direction track on the same uptime clock ARKit's timestamps use; the
// clip starts at its first frame's ARKit timestamp, so the track lines up with it exactly.
//
// ARKit's camera image is the sensor's own way up (landscape, home side right). The clip keeps those pixels and is
// marked to be shown turned (the video track's transform) by how the phone was held when recording began; the depth
// file says the same turn (`video_rotation`), so picks on the clip as shown find their depth (crates/cave-depth).

import ARKit
import AVFoundation
import CoreMotion
import CryptoKit
import StationCards
import UIKit

final class DepthRecorder: UIViewController, ARSessionDelegate {
    var onDone: (([String: Any]?) -> Void)?
    var onFail: ((String) -> Void)?
    /// The stations the cards stand on, for the outlines and hints ("CURRENT · A4", "REAR: turn toward A3").
    var labels: [StationCard: String] = [:]

    static var available: Bool { ARWorldTrackingConfiguration.supportsFrameSemantics(.sceneDepth) }

    private let arView = ARSCNView()
    private let outlines = CAShapeLayer()
    private let tags = UIView()
    private let hint = UILabel()
    private let timer = UILabel()
    private let button = UIButton(type: .system)
    private let cancel = UIButton(type: .system)
    private let detector = CardDetector()
    private var tracker = CardTracker()
    private var goodTimes: [StationCard: [Double]] = [:]
    private var acceptedAt: [StationCard: Double] = [:]
    private var detecting = false
    private var lastDetect = 0.0
    private var writer: AVAssetWriter?
    private var adaptor: AVAssetWriterInputPixelBufferAdaptor?
    private var audioIn: AVAssetWriterInput?
    private var start: TimeInterval?
    private var recording = false
    private var lastDepth = -1.0
    private var frames: [(Double, [Float], Data)] = []
    private var lens: [String: Double]?
    private var depthSize = (w: 0, h: 0)
    private var startCamera: [Double] = [0, 0, 0]
    private let motion = CMMotionManager()
    private var samples: [[Any]] = []
    private var clipURL: URL!
    private var tick: Timer?
    /// How the clip is turned for showing, clockwise degrees (see the top of this file).
    private var rotation = 0

    override func viewDidLoad() {
        super.viewDidLoad()
        view.backgroundColor = .black
        arView.frame = view.bounds
        arView.autoresizingMask = [.flexibleWidth, .flexibleHeight]
        arView.session.delegate = self
        view.addSubview(arView)
        outlines.fillColor = UIColor.clear.cgColor
        outlines.lineWidth = 3
        view.layer.addSublayer(outlines)
        tags.frame = view.bounds
        tags.isUserInteractionEnabled = false
        view.addSubview(tags)
        for l in [timer, hint] {
            l.textColor = .white
            l.numberOfLines = 0
            l.textAlignment = .center
            l.translatesAutoresizingMaskIntoConstraints = false
            l.backgroundColor = UIColor.black.withAlphaComponent(0.45)
            view.addSubview(l)
        }
        timer.font = .monospacedDigitSystemFont(ofSize: 18, weight: .semibold)
        timer.text = "0:00 / 0:30"
        hint.font = .systemFont(ofSize: 14)
        button.setTitle("Record", for: .normal)
        button.titleLabel?.font = .systemFont(ofSize: 20, weight: .bold)
        button.addTarget(self, action: #selector(toggle), for: .touchUpInside)
        button.translatesAutoresizingMaskIntoConstraints = false
        view.addSubview(button)
        cancel.setTitle("Cancel", for: .normal)
        cancel.addTarget(self, action: #selector(cancelled), for: .touchUpInside)
        cancel.translatesAutoresizingMaskIntoConstraints = false
        view.addSubview(cancel)
        NSLayoutConstraint.activate([
            timer.topAnchor.constraint(equalTo: view.safeAreaLayoutGuide.topAnchor, constant: 12),
            timer.centerXAnchor.constraint(equalTo: view.centerXAnchor),
            hint.bottomAnchor.constraint(equalTo: button.topAnchor, constant: -16),
            hint.leadingAnchor.constraint(equalTo: view.leadingAnchor, constant: 16),
            hint.trailingAnchor.constraint(equalTo: view.trailingAnchor, constant: -16),
            button.bottomAnchor.constraint(equalTo: view.safeAreaLayoutGuide.bottomAnchor, constant: -24),
            button.centerXAnchor.constraint(equalTo: view.centerXAnchor),
            cancel.bottomAnchor.constraint(equalTo: view.safeAreaLayoutGuide.bottomAnchor, constant: -24),
            cancel.leadingAnchor.constraint(equalTo: view.leadingAnchor, constant: 24),
        ])
        showHint()
    }

    override func viewWillAppear(_ animated: Bool) {
        super.viewWillAppear(animated)
        // no microphone permission: a silent clip rather than none (as ClipRecorder does); not yet asked: ask first
        switch AVCaptureDevice.authorizationStatus(for: .audio) {
        case .authorized: run(withSound: true)
        case .notDetermined:
            AVCaptureDevice.requestAccess(for: .audio) { ok in DispatchQueue.main.async { self.run(withSound: ok) } }
        default: run(withSound: false)
        }
    }

    private func run(withSound sound: Bool) {
        let c = ARWorldTrackingConfiguration()
        c.frameSemantics = [.sceneDepth]
        c.worldAlignment = .gravityAndHeading // x east, y up, z south: the clip is north-aligned
        c.providesAudioData = sound
        withSound = sound
        arView.session.run(c)
    }

    /// The clip records sound only when the microphone may be used.
    private var withSound = false

    func session(_ session: ARSession, didFailWithError error: Error) {
        recording = false
        tick?.invalidate()
        motion.stopDeviceMotionUpdates()
        writer?.cancelWriting()
        dismiss(animated: true) { self.onFail?(error.localizedDescription) }
    }

    /// The clockwise turn that shows ARKit's sensor-way-up picture the way the phone is held.
    private func turn() -> (degrees: Int, transform: CGAffineTransform) {
        switch view.window?.windowScene?.interfaceOrientation ?? .portrait {
        case .landscapeRight: return (0, .identity)
        case .landscapeLeft: return (180, CGAffineTransform(rotationAngle: .pi))
        case .portraitUpsideDown: return (270, CGAffineTransform(rotationAngle: -.pi / 2))
        default: return (90, CGAffineTransform(rotationAngle: .pi / 2))
        }
    }

    @objc private func cancelled() {
        recording = false
        tick?.invalidate()
        motion.stopDeviceMotionUpdates()
        writer?.cancelWriting()
        arView.session.pause()
        dismiss(animated: true) { self.onDone?(nil) }
    }

    @objc private func toggle() { if recording { stop() } else { begin() } }

    private func begin() {
        clipURL = FileManager.default.temporaryDirectory.appendingPathComponent("cavecad-clip-\(UUID().uuidString).mp4")
        guard let w = try? AVAssetWriter(outputURL: clipURL, fileType: .mp4) else { return }
        let v = AVAssetWriterInput(mediaType: .video, outputSettings: [
            AVVideoCodecKey: AVVideoCodecType.h264, AVVideoWidthKey: 960, AVVideoHeightKey: 720,
            AVVideoScalingModeKey: AVVideoScalingModeResizeAspect,
        ])
        v.expectsMediaDataInRealTime = true
        let t = turn()
        v.transform = t.transform
        rotation = t.degrees
        if w.canAdd(v) { w.add(v) }
        var a: AVAssetWriterInput?
        if withSound {
            let input = AVAssetWriterInput(mediaType: .audio, outputSettings: [AVFormatIDKey: kAudioFormatMPEG4AAC, AVNumberOfChannelsKey: 1, AVSampleRateKey: 44100])
            input.expectsMediaDataInRealTime = true
            if w.canAdd(input) { w.add(input); a = input }
        }
        adaptor = AVAssetWriterInputPixelBufferAdaptor(assetWriterInput: v, sourcePixelBufferAttributes: nil)
        w.startWriting()
        writer = w
        audioIn = a
        start = nil
        frames = []
        lastDepth = -1
        tracker = CardTracker()
        goodTimes = [:]
        acceptedAt = [:]
        samples = []
        recording = true
        if motion.isDeviceMotionAvailable {
            motion.deviceMotionUpdateInterval = 0.1
            motion.startDeviceMotionUpdates(using: .xMagneticNorthZVertical, to: .main) { [weak self] m, _ in
                guard let self, let m else { return }
                let r = m.attitude.rotationMatrix
                let north = -r.m31, west = -r.m32, up = -r.m33
                let tilt = asin(max(-1, min(1, up))) * 180 / .pi
                let heading: Any = abs(tilt) > 80 ? NSNull() : (atan2(-west, north) * 180 / .pi + 360).truncatingRemainder(dividingBy: 360)
                self.samples.append([m.timestamp, heading, tilt])
            }
        }
        button.setTitle("Stop", for: .normal)
        let began = Date()
        tick = Timer.scheduledTimer(withTimeInterval: 0.25, repeats: true) { [weak self] _ in
            guard let self else { return }
            let s = Int(Date().timeIntervalSince(began))
            self.timer.text = String(format: "● 0:%02d / 0:30", min(s, 30))
            if s >= 30 { self.stop() }
        }
    }

    /// Everything the `.depth` file and the result need, copied on the main thread when recording stops, so the
    /// writer's completion (on its own queue) never reads what the main thread is still changing.
    private struct Taken {
        let clipURL: URL
        let start: Double
        let frames: [(Double, [Float], Data)]
        let lens: [String: Double]?
        let depthSize: (w: Int, h: Int)
        let startCamera: [Double]
        let cards: [[String: Any]]
        let cardTimes: [[Any]]
        let samples: [[Any]]
        let rotation: Int
    }

    private func stop() {
        guard recording, let w = writer else { return }
        button.isEnabled = false // at once: a second tap must not stop twice
        cancel.isEnabled = false
        guard let start else {
            cancelled()  // stopped before ARKit gave a single frame: nothing was recorded
            return
        }
        recording = false
        tick?.invalidate()
        motion.stopDeviceMotionUpdates()
        adaptor?.assetWriterInput.markAsFinished()
        audioIn?.markAsFinished()
        let taken = Taken(
            clipURL: clipURL, start: start, frames: frames, lens: lens, depthSize: depthSize, startCamera: startCamera,
            // accepted cards only (steady for about 0.5 s while recording), as Android's CardFinder writes them
            cards: tracker.records.filter { r in acceptedAt.keys.contains { $0.rawValue == r.id } }.map(\.json), cardTimes: acceptedAt.map { [$0.key.rawValue, $0.value] },
            samples: samples, rotation: rotation)
        w.finishWriting {
            let seconds = CMTimeGetSeconds(AVURLAsset(url: taken.clipURL).duration)
            guard w.status == .completed, seconds.isFinite, seconds > 0 else {
                // the file stays where it is (it may hold something worth rescuing); the page is told why
                let why = w.error?.localizedDescription ?? (seconds.isFinite ? "the clip is empty" : "the clip has no length")
                DispatchQueue.main.async {
                    self.arView.session.pause()
                    self.dismiss(animated: true) { self.onFail?("The clip could not be saved: \(why)") }
                }
                return
            }
            let depthURL = Self.writeDepth(taken)
            let result: [String: Any] = [
                "path": taken.clipURL.path, "seconds": seconds, "samples": taken.samples,
                "ended": taken.start + seconds,
                "hfov": Self.hfov(taken) ?? NSNull(),
                "depth_path": depthURL?.path ?? NSNull(),
            ]
            DispatchQueue.main.async {
                self.arView.session.pause()
                self.dismiss(animated: true) { self.onDone?(result) }
            }
        }
    }

    // MARK: frames

    func session(_ session: ARSession, didUpdate frame: ARFrame) {
        findCards(frame)
        guard recording, let w = writer, let ad = adaptor else { return }
        let pts = CMTime(seconds: frame.timestamp, preferredTimescale: 1_000_000_000)
        if start == nil {
            start = frame.timestamp
            w.startSession(atSourceTime: pts)
            let c = frame.camera.transform.columns.3
            startCamera = [Double(c.x), Double(c.y), Double(c.z)]
        }
        if ad.assetWriterInput.isReadyForMoreMediaData { ad.append(frame.capturedImage, withPresentationTime: pts) }
        guard let s = start, let depth = frame.sceneDepth else { return }
        let t = frame.timestamp - s
        guard t - lastDepth >= 0.1, let packed = pack(depth.depthMap, camera: frame.camera) else { return }
        lastDepth = t
        let m = frame.camera.transform // camera to world (the capture frame), column-major
        let pose: [Float] = [m.columns.0.x, m.columns.1.x, m.columns.2.x, m.columns.3.x,
                             m.columns.0.y, m.columns.1.y, m.columns.2.y, m.columns.3.y,
                             m.columns.0.z, m.columns.1.z, m.columns.2.z, m.columns.3.z]
        frames.append((t, pose, packed))
    }

    func session(_ session: ARSession, didOutputAudioSampleBuffer audioSampleBuffer: CMSampleBuffer) {
        guard recording, start != nil, let a = audioIn, a.isReadyForMoreMediaData else { return }
        a.append(audioSampleBuffer)
    }

    /// Runs the shared card detector about 5 times a second (one detection in flight), keeps the sightings and draws
    /// the outlines.
    private func findCards(_ frame: ARFrame) {
        guard !detecting, frame.timestamp - lastDetect >= 0.2, let luma = GreyImage(lumaOf: frame.capturedImage) else { return }
        detecting = true
        lastDetect = frame.timestamp
        let depth = frame.sceneDepth.flatMap { DepthGrid(copying: $0.depthMap, confidence: $0.confidenceMap) }
        let at = frame.timestamp - (start ?? frame.timestamp)
        let camera = frame.camera
        let size = view.bounds.size
        detector.detect(CardFrame(luma: luma, depth: depth, intrinsics: camera.intrinsics, camera: camera.transform)) { r in
            DispatchQueue.main.async {
                self.detecting = false
                for s in r.found {
                    self.tracker.add(s)
                    if self.recording {
                        self.goodTimes[s.card, default: []].append(at)
                        if self.acceptedAt[s.card] == nil, CardSteady.accepted(times: self.goodTimes[s.card] ?? []) {
                            self.acceptedAt[s.card] = at
                        }
                    }
                }
                self.drawOutlines(r.found, camera: camera, size: size)
                self.showHint()
            }
        }
    }

    private func drawOutlines(_ found: [CardSighting], camera: ARCamera, size: CGSize) {
        let path = UIBezierPath()
        tags.subviews.forEach { $0.removeFromSuperview() }
        let orientation = view.window?.windowScene?.interfaceOrientation ?? .portrait
        var anyAccepted = false
        for s in found {
            let corners = s.corners.isEmpty ? (s.point.map { [$0] } ?? []) : s.corners
            let pts = corners.map { camera.projectPoint(SIMD3<Float>(Float($0.x), Float($0.y), Float($0.z)), orientation: orientation, viewportSize: size) }
            guard let first = pts.first else { continue }
            path.move(to: first)
            pts.dropFirst().forEach { path.addLine(to: $0) }
            path.close()
            let ok = acceptedAt[s.card] != nil
            anyAccepted = anyAccepted || ok
            let tag = UILabel()
            tag.text = "\(s.card.word) · \(labels[s.card] ?? "")\(ok ? " ✓" : "")"
            tag.font = .systemFont(ofSize: 13, weight: .semibold)
            tag.textColor = .black
            tag.backgroundColor = ok ? .systemGreen : .systemYellow
            tag.sizeToFit()
            tag.center = CGPoint(x: first.x, y: first.y - 18)
            tags.addSubview(tag)
        }
        outlines.strokeColor = (anyAccepted ? UIColor.systemGreen : UIColor.systemYellow).cgColor
        outlines.path = path.cgPath
    }

    /// Names the cards still missing and where to turn ("REAR: turn toward A3").
    private func showHint() {
        let missing = StationCard.allCases.filter { acceptedAt[$0] == nil && !(labels[$0] ?? "").isEmpty }
        let placed = StationCard.allCases.filter { acceptedAt[$0] != nil }
        var lines: [String] = []
        if !placed.isEmpty { lines.append("\(placed.count) card\(placed.count == 1 ? "" : "s") placed · " + placed.map { labels[$0] ?? $0.word }.joined(separator: ", ")) }
        for c in missing { lines.append(c == .current ? "CURRENT: show the card on \(labels[c]!)" : "\(c.word): turn toward \(labels[c]!)") }
        hint.text = lines.joined(separator: "\n")
        hint.isHidden = lines.isEmpty
    }

    /// One depth frame as raw-DEFLATE millimetres; notes the depth size and lens (scaled from the camera image) first.
    private func pack(_ px: CVPixelBuffer, camera: ARCamera) -> Data? {
        CVPixelBufferLockBaseAddress(px, .readOnly)
        defer { CVPixelBufferUnlockBaseAddress(px, .readOnly) }
        let w = CVPixelBufferGetWidth(px), h = CVPixelBufferGetHeight(px)
        guard let base = CVPixelBufferGetBaseAddress(px) else { return nil }
        let row = CVPixelBufferGetBytesPerRow(px)
        if lens == nil {
            let k = camera.intrinsics
            let sx = Double(w) / Double(camera.imageResolution.width), sy = Double(h) / Double(camera.imageResolution.height)
            lens = ["fx": Double(k.columns.0.x) * sx, "fy": Double(k.columns.1.y) * sy, "cx": Double(k.columns.2.x) * sx, "cy": Double(k.columns.2.y) * sy]
            depthSize = (w, h)
        }
        var mm = [UInt16](repeating: 0, count: w * h)
        for y in 0..<h {
            let line = base.advanced(by: y * row).assumingMemoryBound(to: Float32.self)
            for x in 0..<w {
                let m = line[x]
                mm[y * w + x] = m.isFinite && m > 0 ? UInt16(min(65535, (m * 1000).rounded())) : 0
            }
        }
        let raw = mm.withUnsafeBufferPointer { Data(buffer: $0) }
        return try? (raw as NSData).compressed(using: .zlib) as Data // Apple's zlib is raw DEFLATE
    }

    /// The clip's horizontal field of view as shown, degrees: the sensor's long side when held landscape, its narrow
    /// side (height, fy) when the clip is shown upright (turned 90 or 270).
    private static func hfov(_ k: Taken) -> Double? {
        guard let lens = k.lens, let fx = lens["fx"], let fy = lens["fy"] else { return nil }
        let upright = k.rotation == 90 || k.rotation == 270
        let (side, f) = upright ? (Double(k.depthSize.h), fy) : (Double(k.depthSize.w), fx)
        return 2 * atan(side / (2 * f)) * 180 / .pi
    }

    /// Writes the `.depth` file beside the clip (crates/cave-depth format 1, posed); nil when no depth was recorded.
    private static func writeDepth(_ k: Taken) -> URL? {
        guard !k.frames.isEmpty, let lens = k.lens, let clip = try? Data(contentsOf: k.clipURL) else { return nil }
        let sha = SHA256.hash(data: clip).map { String(format: "%02x", $0) }.joined()
        let header: [String: Any] = [
            "version": 1, "source": "lidar", "width": k.depthSize.w, "height": k.depthSize.h,
            "video_width": 960, "video_height": 720, "lens": lens, "clip_sha": sha,
            "north_aligned": true, "start_camera": k.startCamera, "cards": k.cards, "card_times": k.cardTimes, "posed": true,
            "video_rotation": k.rotation,
        ]
        guard let json = try? JSONSerialization.data(withJSONObject: header) else { return nil }
        var out = Data("CCDEPTH1".utf8)
        func u32(_ v: Int) { var x = UInt32(v).littleEndian; out.append(Data(bytes: &x, count: 4)) }
        func f64(_ v: Double) { var x = v.bitPattern.littleEndian; out.append(Data(bytes: &x, count: 8)) }
        func f32(_ v: Float) { var x = v.bitPattern.littleEndian; out.append(Data(bytes: &x, count: 4)) }
        u32(json.count)
        out.append(json)
        u32(k.frames.count)
        for (t, pose, z) in k.frames {
            f64(t)
            pose.forEach(f32)
            u32(z.count)
            out.append(z)
        }
        let url = k.clipURL.deletingPathExtension().appendingPathExtension("depth")
        return (try? out.write(to: url)) != nil ? url : nil
    }
}
