// swift-tools-version: 5.9
import PackageDescription

let package = Package(
    name: "ClipkeyBar",
    platforms: [.macOS(.v13)],
    targets: [
        .executableTarget(
            name: "ClipkeyBar",
            path: "Sources/ClipkeyBar"
        )
    ]
)
