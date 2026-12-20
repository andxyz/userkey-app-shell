import Foundation

/// The app settings that the bundler writes in the `UserkeyAppShell` dictionary of `Info.plist`.
struct AppConfig {
    static let plistKey = "UserkeyAppShell"

    let name: String
    let bundleID: String
    let commandLine: String
    let workingDirectory: String
    let path: [String]
    let width: Double
    let height: Double
    let theme: String?
    let shellIntegration: String?

    static func load(from bundle: Bundle = .main) -> AppConfig? {
        guard let info = bundle.infoDictionary,
              let values = info[plistKey] as? [String: Any],
              let commandLine = values["CommandLine"] as? String
        else { return nil }
        return AppConfig(
            name: info["CFBundleName"] as? String ?? "AppShell",
            bundleID: bundle.bundleIdentifier ?? "local.userkey-app-shell",
            commandLine: commandLine,
            workingDirectory: expandHome(values["WorkingDirectory"] as? String ?? "~"),
            path: (values["Path"] as? [String] ?? []).map(expandHome),
            width: values["Width"] as? Double ?? 1000,
            height: values["Height"] as? Double ?? 700,
            theme: values["Theme"] as? String,
            shellIntegration: values["ShellIntegration"] as? String
        )
    }

    var searchPath: String {
        let inherited = ProcessInfo.processInfo.environment["PATH"] ?? "/usr/bin:/bin:/usr/sbin:/sbin"
        return (path + [inherited]).joined(separator: ":")
    }
}

func expandHome(_ path: String) -> String {
    (path as NSString).expandingTildeInPath
}

let homeDirectory = FileManager.default.homeDirectoryForCurrentUser

/// `$XDG_CONFIG_HOME`, or `~/.config`, as the current app and Ghostty use it.
var configDirectory: URL {
    if let xdg = ProcessInfo.processInfo.environment["XDG_CONFIG_HOME"], xdg.hasPrefix("/") {
        return URL(fileURLWithPath: xdg, isDirectory: true)
    }
    return homeDirectory.appendingPathComponent(".config", isDirectory: true)
}

func cacheDirectory(for bundleID: String) -> URL {
    FileManager.default.urls(for: .cachesDirectory, in: .userDomainMask)[0]
        .appendingPathComponent(bundleID, isDirectory: true)
}

func warn(_ message: String) {
    FileHandle.standardError.write(Data("userkey-app-shell: \(message)\n".utf8))
}
