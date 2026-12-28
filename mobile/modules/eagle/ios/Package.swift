// swift-tools-version: 5.9
import PackageDescription

let package = Package(
    name: "EagleCore",
    platforms: [.macOS(.v14), .iOS("16.4")],
    targets: [
        .target(name: "EagleCore", path: "Core"),
        .executableTarget(name: "eagle-check", dependencies: ["EagleCore"], path: "Check"),
        .testTarget(name: "EagleCoreTests", dependencies: ["EagleCore"], path: "Tests"),
    ]
)
