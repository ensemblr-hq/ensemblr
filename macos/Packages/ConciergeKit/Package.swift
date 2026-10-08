// swift-tools-version: 6.2

import PackageDescription

// UI modules run on the main actor unless they opt out, the same default the
// app target uses.
let uiSettings: [SwiftSetting] = [
    .defaultIsolation(MainActor.self),
    .enableUpcomingFeature("NonisolatedNonsendingByDefault"),
    .enableUpcomingFeature("InferIsolatedConformances"),
]

let package = Package(
    name: "ConciergeKit",
    platforms: [.macOS(.v15)],
    products: [
        .library(name: "ConciergeUI", targets: ["ConciergeUI"])
    ],
    targets: [
        .target(
            name: "ConciergeUI",
            dependencies: ["DesignSystem"],
            swiftSettings: uiSettings
        ),
        .target(
            name: "DesignSystem",
            swiftSettings: uiSettings
        ),
    ]
)
