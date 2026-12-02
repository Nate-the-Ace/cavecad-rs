// swift-tools-version:5.9
import PackageDescription

let package = Package(
  name: "WatchLinkKit",
  platforms: [.watchOS(.v10), .iOS(.v17), .macOS(.v14)],
  products: [.library(name: "WatchLinkKit", targets: ["WatchLinkKit"])],
  targets: [
    .target(name: "WatchLinkKit"),
    .testTarget(name: "WatchLinkKitTests", dependencies: ["WatchLinkKit"]),
  ]
)
