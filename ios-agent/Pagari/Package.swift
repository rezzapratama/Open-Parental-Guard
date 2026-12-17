// swift-tools-version: 6.0

import Foundation
import PackageDescription

// xtool menyalin Package.swift ke direktori sementara, jadi jalur relatif
// tidak selalu berlaku. Wrapper build.sh mengisi variabel ini dengan jalur absolut.
let coreLibDir = ProcessInfo.processInfo.environment["OPG_CORE_LIB"] ?? "lib"

let package = Package(
    name: "Pagari",
    platforms: [
        .iOS(.v17),
        .macOS(.v14),
    ],
    products: [
        // An xtool project should contain exactly one library product,
        // representing the main app.
        .library(
            name: "Pagari",
            targets: ["Pagari"]
        ),
    ],
    targets: [
        // Header and modulemap for the shared Rust core.
        // lib/libopg_core.a is chosen per platform by ios-agent/scripts/select-core.sh.
        .systemLibrary(
            name: "opg_coreFFI",
            path: "Sources/opg_coreFFI"
        ),
        // Generated Swift binding plus the thin policy wrapper.
        .target(
            name: "PolicyCore",
            dependencies: ["opg_coreFFI"],
            swiftSettings: [.swiftLanguageMode(.v5)],
            linkerSettings: [
                .unsafeFlags(["-L\(coreLibDir)"]),
                .linkedLibrary("opg_core"),
            ]
        ),
        // Pure Foundation: wire formats and parsing, testable on macOS.
        .target(name: "PagariKit"),
        .target(
            name: "Pagari",
            dependencies: ["PagariKit", "PolicyCore"]
        ),
        .testTarget(
            name: "PagariKitTests",
            dependencies: ["PagariKit"]
        ),
        .testTarget(
            name: "PolicyCoreTests",
            dependencies: ["PolicyCore"]
        ),
    ]
)
