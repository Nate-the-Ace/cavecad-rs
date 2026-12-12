// swift-tools-version:5.9
// Capture's station cards (AprilTag tag16h5 CURRENT, FORWARD, REAR): the detector and the per-card tracking, shared by
// CaveCAD Capture and CaveCAD's own clip recorder (tauri-plugin-clip-camera), so both apps find and place cards alike.
import PackageDescription

let package = Package(
    name: "StationCards",
    platforms: [.iOS(.v15), .macOS(.v13)],
    products: [
        .library(name: "StationCards", targets: ["StationCards"]),
        // the C detector itself, for Capture's card sheet (it draws the glyphs with apriltag_to_image)
        .library(name: "CAprilTag", targets: ["CAprilTag"]),
    ],
    targets: [
        // AprilTag (BSD-2), vendored unmodified: core detector + tag16h5 only (see VENDORED.txt)
        .target(
            name: "CAprilTag",
            path: "Sources/CAprilTag",
            exclude: ["LICENSE.md", "VENDORED.txt"],
            cSettings: [.headerSearchPath("."), .unsafeFlags(["-w", "-O2"])]
        ),
        .target(name: "StationCards", dependencies: ["CAprilTag"], path: "Sources/StationCards"),
        .testTarget(name: "StationCardsTests", dependencies: ["StationCards"], path: "Tests/StationCardsTests"),
    ]
)
