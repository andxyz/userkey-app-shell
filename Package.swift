// swift-tools-version:6.0
import PackageDescription

let ghosttyLib = Context.packageDirectory + "/build/ghostty/lib"

let package = Package(
    name: "AppShell",
    platforms: [.macOS(.v13)],
    targets: [
        .systemLibrary(name: "CGhostty", path: "Sources/CGhostty"),
        .executableTarget(
            name: "AppShell",
            dependencies: ["CGhostty"],
            swiftSettings: [.unsafeFlags(["-Osize"], .when(configuration: .release))],
            linkerSettings: [
                .unsafeFlags(["-L", ghosttyLib]),
                .unsafeFlags(
                    ["-Xlinker", "-dead_strip", "-Xlinker", "-dead_strip_dylibs"],
                    .when(configuration: .release)
                ),
                .linkedLibrary("ghostty-internal"),
                .linkedLibrary("c++"),
                .linkedLibrary("objc"),
                .linkedFramework("AppKit"),
                .linkedFramework("Carbon"),
                .linkedFramework("CoreFoundation"),
                .linkedFramework("CoreGraphics"),
                .linkedFramework("CoreText"),
                .linkedFramework("CoreVideo"),
                .linkedFramework("Foundation"),
                .linkedFramework("IOSurface"),
                .linkedFramework("Metal"),
                .linkedFramework("QuartzCore"),
            ]
        ),
    ],
    swiftLanguageModes: [.v5]
)
