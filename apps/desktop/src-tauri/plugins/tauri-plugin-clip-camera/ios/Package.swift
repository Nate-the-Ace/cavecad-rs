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
    .package(name: "Tauri", path: "../.tauri/tauri-api"),
    // Capture's station cards (apps/station-cards): the same detector finds the cards while a depth clip records
    .package(name: "StationCards", path: "../../../../../station-cards"),
  ],
  targets: [
    .target(
      name: "tauri-plugin-clip-camera",
      dependencies: [
        .byName(name: "Tauri"),
        .product(name: "StationCards", package: "StationCards"),
      ],
      path: "Sources")
  ]
)
