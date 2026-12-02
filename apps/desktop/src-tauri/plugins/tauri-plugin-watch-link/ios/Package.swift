// swift-tools-version:5.5
import PackageDescription

let package = Package(
  name: "tauri-plugin-watch-link",
  platforms: [
    .iOS(.v15)
  ],
  products: [
    .library(
      name: "tauri-plugin-watch-link",
      type: .static,
      targets: ["tauri-plugin-watch-link"])
  ],
  dependencies: [
    .package(name: "Tauri", path: "../.tauri/tauri-api")
  ],
  targets: [
    .target(
      name: "tauri-plugin-watch-link",
      dependencies: [
        .byName(name: "Tauri")
      ],
      path: "Sources")
  ]
)
