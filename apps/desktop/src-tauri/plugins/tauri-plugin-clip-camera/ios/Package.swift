// swift-tools-version:5.5
import PackageDescription

let package = Package(
  name: "tauri-plugin-clip-camera",
  platforms: [
    .iOS(.v15)
  ],
  products: [
    .library(
      name: "tauri-plugin-clip-camera",
      type: .static,
      targets: ["tauri-plugin-clip-camera"])
  ],
  dependencies: [
    .package(name: "Tauri", path: "../.tauri/tauri-api")
  ],
  targets: [
    .target(
      name: "tauri-plugin-clip-camera",
      dependencies: [
        .byName(name: "Tauri")
      ],
      path: "Sources")
  ]
)
