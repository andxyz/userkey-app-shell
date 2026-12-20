import Foundation

/// The built-in themes (`Resources/themes.deflate`) and the user's themes in `~/.config/ghostty/themes`.
final class Themes {
    private let builtIn: [String: String]
    private let cache: URL
    private let userDirectory = configDirectory.appendingPathComponent("ghostty/themes", isDirectory: true)
    private let ghosttyConfigDirectories = [
        configDirectory.appendingPathComponent("ghostty", isDirectory: true),
        homeDirectory.appendingPathComponent("Library/Application Support/com.mitchellh.ghostty", isDirectory: true),
    ]

    init(bundleID: String, bundle: Bundle = .main) {
        cache = cacheDirectory(for: bundleID).appendingPathComponent("themes", isDirectory: true)
        builtIn = Themes.loadBuiltIn(bundle: bundle)
    }

    private static func loadBuiltIn(bundle: Bundle) -> [String: String] {
        guard let url = bundle.url(forResource: "themes", withExtension: "deflate") else { return [:] }
        do {
            let data = try (Data(contentsOf: url) as NSData).decompressed(using: .zlib) as Data
            return try JSONDecoder().decode([String: String].self, from: data)
        } catch {
            warn("read the built-in themes: \(error)")
            return [:]
        }
    }

    var names: [String] {
        let user = (try? FileManager.default.contentsOfDirectory(atPath: userDirectory.path)) ?? []
        let visible = user.filter { !$0.hasPrefix(".") }
        return Set(visible + builtIn.keys).sorted { $0.lowercased() < $1.lowercased() }
    }

    /// The `theme` value in the user's Ghostty config files, as Ghostty reads them: the last one wins.
    var ghosttyConfigTheme: String? {
        var theme: String?
        for directory in ghosttyConfigDirectories {
            for file in ["config", "config.ghostty"] {
                let url = directory.appendingPathComponent(file)
                guard let text = try? String(contentsOf: url, encoding: .utf8) else { continue }
                for line in text.split(whereSeparator: \.isNewline) {
                    let trimmed = line.trimmingCharacters(in: .whitespaces)
                    guard !trimmed.hasPrefix("#") else { continue }
                    let parts = trimmed.split(separator: "=", maxSplits: 1)
                    guard parts.count == 2, parts[0].trimmingCharacters(in: .whitespaces) == "theme" else { continue }
                    let value = parts[1].trimmingCharacters(in: .whitespaces).trimmingCharacters(in: CharacterSet(charactersIn: "\""))
                    theme = value.isEmpty ? nil : value
                }
            }
        }
        return theme
    }

    /// The value for Ghostty's `theme` setting. Built-in themes become files in the cache, because the app
    /// ships no `themes` folder. A `light:X,dark:Y` pair stays a pair, so Ghostty follows the system.
    func ghosttyValue(for choice: String) -> String? {
        var light: String?
        var dark: String?
        for part in choice.split(separator: ",").map({ $0.trimmingCharacters(in: .whitespaces) }) {
            if part.hasPrefix("light:") {
                light = String(part.dropFirst(6)).trimmingCharacters(in: .whitespaces)
            } else if part.hasPrefix("dark:") {
                dark = String(part.dropFirst(5)).trimmingCharacters(in: .whitespaces)
            }
        }
        switch (light, dark) {
        case (nil, nil):
            return path(for: choice.trimmingCharacters(in: .whitespaces))
        case let (light?, dark?):
            guard let lightPath = path(for: light), let darkPath = path(for: dark) else { return nil }
            return "light:\(lightPath),dark:\(darkPath)"
        default:
            warn("theme \"\(choice)\" needs both light: and dark:")
            return nil
        }
    }

    private func path(for name: String) -> String? {
        if name.hasPrefix("/") { return name }
        guard !name.isEmpty, !name.contains("/") else {
            warn("theme \"\(name)\" must be a theme name or an absolute path")
            return nil
        }
        if FileManager.default.fileExists(atPath: userDirectory.appendingPathComponent(name).path) { return name }
        guard let text = builtIn[name] else {
            warn("no theme named \"\(name)\"")
            return nil
        }
        let file = cache.appendingPathComponent(name)
        do {
            try FileManager.default.createDirectory(at: cache, withIntermediateDirectories: true)
            if (try? String(contentsOf: file, encoding: .utf8)) != text {
                try text.write(to: file, atomically: true, encoding: .utf8)
            }
            return file.path
        } catch {
            warn("write theme \(file.path): \(error)")
            return nil
        }
    }
}
