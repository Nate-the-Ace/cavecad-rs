// swift-tools-version:5.5
import PackageDescription

let package = Package(
  name: "tauri-plugin-speech-local",
  platforms: [
    .iOS(.v15)
  ],
  products: [
    .library(
      name: "tauri-plugin-speech-local",
      type: .static,
      targets: ["tauri-plugin-speech-local"])
  ],
  dependencies: [
    .package(name: "Tauri", path: "../.tauri/tauri-api")
  ],
  targets: [
    .target(
      name: "tauri-plugin-speech-local",
      dependencies: [
        .byName(name: "Tauri")
      ],
      path: "Sources")
  ]
)
