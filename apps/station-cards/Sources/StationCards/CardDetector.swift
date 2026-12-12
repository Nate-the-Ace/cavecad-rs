import CAprilTag
import CoreVideo
import Foundation
import simd

/// An 8-bit grey image owned by Swift (rows packed, stride = width).
public struct GreyImage: Sendable {
    public let width: Int, height: Int
    public var pixels: [UInt8]

    /// Copies plane 0 (luma) of a camera buffer out, so ARKit gets its buffer back at once instead of
    /// waiting for a full-resolution detection (holding pool buffers stalls the camera).
    public init?(lumaOf buffer: CVPixelBuffer) {
        CVPixelBufferLockBaseAddress(buffer, .readOnly)
        defer { CVPixelBufferUnlockBaseAddress(buffer, .readOnly) }
        guard let base = CVPixelBufferGetBaseAddressOfPlane(buffer, 0) else { return nil }
        let w = CVPixelBufferGetWidthOfPlane(buffer, 0), h = CVPixelBufferGetHeightOfPlane(buffer, 0)
        let stride = CVPixelBufferGetBytesPerRowOfPlane(buffer, 0)
        guard w > 0, h > 0, stride >= w else { return nil }
        var out = [UInt8](repeating: 0, count: w * h)
        out.withUnsafeMutableBytes { dst in
            for y in 0..<h { memcpy(dst.baseAddress! + y * w, base + y * stride, w) }
        }
        self.init(width: w, height: h, pixels: out)
    }

    public init(width: Int, height: Int, pixels: [UInt8]) { self.width = width; self.height = height; self.pixels = pixels }
}

/// A camera frame's luma and depth, as handed to the detector queue: both already copied out, so neither the
/// ARFrame nor its pixel buffers are held.
public struct CardFrame: Sendable {
    public var luma: GreyImage
    public let depth: DepthGrid?
    public let intrinsics: simd_float3x3
    public let camera: simd_float4x4

    public init(luma: GreyImage, depth: DepthGrid?, intrinsics: simd_float3x3, camera: simd_float4x4) {
        self.luma = luma; self.depth = depth; self.intrinsics = intrinsics; self.camera = camera
    }
}

public struct CardResult: Sendable {
    public let found: [CardSighting]
    public let noRange: [StationCard]
    /// Card ids read too weakly to trust (`StationCard.minMargin`).
    public let weak: [StationCard]
    /// How long the detector took on this frame, milliseconds.
    public let millis: Double
    public let width: Int, height: Int
    /// The depth map's size (0 x 0 when the frame had none); its aspect should match the image's.
    public let depthWidth: Int, depthHeight: Int
}

extension DepthGrid {
    /// Copies an ARKit depth map (32-bit float metres) and its confidence map (8-bit, 0-2) out; nil for any
    /// other depth layout. A confidence map of another size or layout is left out.
    public init?(copying buffer: CVPixelBuffer, confidence conf: CVPixelBuffer? = nil) {
        guard CVPixelBufferGetPixelFormatType(buffer) == kCVPixelFormatType_DepthFloat32 else { return nil }
        CVPixelBufferLockBaseAddress(buffer, .readOnly)
        defer { CVPixelBufferUnlockBaseAddress(buffer, .readOnly) }
        guard let base = CVPixelBufferGetBaseAddress(buffer) else { return nil }
        let w = CVPixelBufferGetWidth(buffer), h = CVPixelBufferGetHeight(buffer)
        let stride = CVPixelBufferGetBytesPerRow(buffer)
        var out = [Float](repeating: 0, count: w * h)
        for y in 0..<h {
            let row = base.advanced(by: y * stride).assumingMemoryBound(to: Float.self)
            for x in 0..<w { out[y * w + x] = row[x] }
        }
        self.init(width: w, height: h, values: out, confidence: conf.flatMap { Self.copyConfidence($0, width: w, height: h) })
    }

    private static func copyConfidence(_ b: CVPixelBuffer, width w: Int, height h: Int) -> [UInt8]? {
        guard CVPixelBufferGetPixelFormatType(b) == kCVPixelFormatType_OneComponent8,
              CVPixelBufferGetWidth(b) == w, CVPixelBufferGetHeight(b) == h else { return nil }
        CVPixelBufferLockBaseAddress(b, .readOnly)
        defer { CVPixelBufferUnlockBaseAddress(b, .readOnly) }
        guard let base = CVPixelBufferGetBaseAddress(b) else { return nil }
        let stride = CVPixelBufferGetBytesPerRow(b)
        var out = [UInt8](repeating: 0, count: w * h)
        out.withUnsafeMutableBytes { dst in
            for y in 0..<h { memcpy(dst.baseAddress! + y * w, base + y * stride, w) }
        }
        return out
    }
}

/// Finds the station cards (AprilTag tag16h5) in camera frames, on its own serial queue. The caller keeps at
/// most one detection in flight; the C detector is only ever touched from that queue.
public final class CardDetector: @unchecked Sendable {
    private let queue = DispatchQueue(label: "app.cavecad.capture.cards", qos: .utility)
    private let detector: UnsafeMutablePointer<apriltag_detector_t>
    private let family: UnsafeMutablePointer<apriltag_family_t>

    public init() {
        family = tag16h5_create()
        detector = apriltag_detector_create()
        // bits_corrected 0: only an exact read counts as a card, and it is faster.
        apriltag_detector_add_family_bits(detector, family, 0)
        // full resolution: range is the point; the log reports how long each frame takes
        detector.pointee.quad_decimate = 1.0
        detector.pointee.nthreads = 2
        detector.pointee.refine_edges = true
    }

    deinit {
        apriltag_detector_destroy(detector)
        tag16h5_destroy(family)
    }

    public func detect(_ frame: CardFrame, decimate: Float = 1, threads: Int32 = 2, done: @escaping @Sendable (CardResult) -> Void) {
        queue.async { [self] in
            detector.pointee.quad_decimate = decimate
            detector.pointee.nthreads = threads
            var frame = frame
            let t0 = DispatchTime.now().uptimeNanoseconds
            let (w, h) = (frame.luma.width, frame.luma.height)
            let raw = frame.luma.pixels.withUnsafeMutableBufferPointer { p in
                var im = image_u8_t(width: Int32(w), height: Int32(h), stride: Int32(w), buf: p.baseAddress)
                return Self.detections(detector, &im)
            }
            let r = CardMath.sightings(from: raw, depth: frame.depth, imageW: w, imageH: h,
                                       intrinsics: frame.intrinsics, camera: frame.camera)
            let ms = Double(DispatchTime.now().uptimeNanoseconds - t0) / 1e6
            done(CardResult(found: r.found, noRange: r.noRange, weak: r.weak, millis: ms, width: w, height: h,
                            depthWidth: frame.depth?.width ?? 0, depthHeight: frame.depth?.height ?? 0))
        }
    }

    /// Runs the detector on an image and copies the results out.
    public static func detections(_ td: UnsafeMutablePointer<apriltag_detector_t>, _ im: UnsafeMutablePointer<image_u8_t>) -> [RawDetection] {
        guard let list = apriltag_detector_detect(td, im) else { return [] }
        defer { apriltag_detections_destroy(list) }
        var out: [RawDetection] = []
        for i in 0..<Int(zarray_size(list)) {
            var d: UnsafeMutablePointer<apriltag_detection_t>?
            zarray_get(list, Int32(i), &d)
            guard let det = d?.pointee else { continue }
            let p = det.p
            out.append(RawDetection(id: Int(det.id), hamming: Int(det.hamming), margin: Double(det.decision_margin),
                                    center: SIMD2(det.c.0, det.c.1),
                                    corners: [SIMD2(p.0.0, p.0.1), SIMD2(p.1.0, p.1.1), SIMD2(p.2.0, p.2.1), SIMD2(p.3.0, p.3.1)]))
        }
        return out
    }

    /// Test hook: detect on an 8-bit grey image held by the caller.
    public func detectGrey(_ pixels: inout [UInt8], width: Int, height: Int) -> [RawDetection] {
        pixels.withUnsafeMutableBufferPointer { p in
            var im = image_u8_t(width: Int32(width), height: Int32(height), stride: Int32(width), buf: p.baseAddress)
            return queue.sync { Self.detections(detector, &im) }
        }
    }
}
