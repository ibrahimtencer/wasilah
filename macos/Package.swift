// swift-tools-version:5.10
import Foundation
import PackageDescription

//the build script copies this package into the build folder with the generated bindings and the bridge library beside it
let library = ProcessInfo.processInfo.environment["WASILAH_BRIDGE_LIB"] ?? "lib"

let package = Package(
    name: "Wasilah",
    platforms: [.macOS(.v13)],
    targets: [
        .systemLibrary(name: "wasilah_bridgeFFI", path: "Generated/ffi"),
        .executableTarget(
            name: "Wasilah",
            dependencies: ["wasilah_bridgeFFI"],
            path: "Sources/Wasilah",
            linkerSettings: [
                .unsafeFlags(["-L\(library)"]),
                .linkedLibrary("wasilah_bridge"),
                .linkedLibrary("sqlite3"),
                .linkedFramework("AppKit"),
                .linkedFramework("Carbon"),
                .linkedFramework("CoreServices"),
                .linkedFramework("ServiceManagement"),
                .linkedFramework("UserNotifications"),
            ]
        ),
    ]
)
