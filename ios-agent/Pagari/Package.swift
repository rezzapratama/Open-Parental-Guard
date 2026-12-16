// swift-tools-version: 6.0

import PackageDescription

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
        // Pure Foundation: wire formats and parsing, testable on macOS.
        .target(name: "PagariKit"),
        .target(
            name: "Pagari",
            dependencies: ["PagariKit"]
        ),
        .testTarget(
            name: "PagariKitTests",
            dependencies: ["PagariKit"]
        ),
    ]
)
