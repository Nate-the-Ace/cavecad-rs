// swift-tools-version:5.5
import PackageDescription

let package = Package(
  name: "tauri-plugin-peer-link",
  platforms: [
    .iOS(.v15)
  ],
  products: [
    .library(
      name: "tauri-plugin-peer-link",
      type: .static,
      targets: ["tauri-plugin-peer-link"])
  ],
  dependencies: [
    .package(name: "Tauri", path: "../.tauri/tauri-api")
  ],
  targets: [
    .target(
      name: "tauri-plugin-peer-link",
      dependencies: [
        .byName(name: "Tauri")
      ],
      path: "Sources")
  ]
)
