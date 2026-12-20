import Foundation

/// The theme that the user kept in the picker, in `~/.config/userkey-app-shell/<bundle_id>.toml`.
struct Saved {
    var theme: String?

    static func file(for bundleID: String) -> URL {
        configDirectory.appendingPathComponent("userkey-app-shell/\(bundleID).toml")
    }

    static func load(bundleID: String) -> Saved {
        guard let text = try? String(contentsOf: file(for: bundleID), encoding: .utf8) else { return Saved() }
        return Saved(theme: parse(text))
    }

    func store(bundleID: String) throws {
        let file = Saved.file(for: bundleID)
        try FileManager.default.createDirectory(at: file.deletingLastPathComponent(), withIntermediateDirectories: true)
        try Saved.render(theme).write(to: file, atomically: true, encoding: .utf8)
    }

    static func parse(_ text: String) -> String? {
        for line in text.split(whereSeparator: \.isNewline) {
            let parts = line.split(separator: "=", maxSplits: 1)
            guard parts.count == 2, parts[0].trimmingCharacters(in: .whitespaces) == "theme" else { continue }
            let value = parts[1].trimmingCharacters(in: .whitespaces)
            guard value.count >= 2, value.hasPrefix("\""), value.hasSuffix("\"") else { continue }
            var result = ""
            var escaped = false
            for character in value.dropFirst().dropLast() {
                if escaped {
                    result.append(character)
                    escaped = false
                } else if character == "\\" {
                    escaped = true
                } else {
                    result.append(character)
                }
            }
            return result
        }
        return nil
    }

    static func render(_ theme: String?) -> String {
        guard let theme else { return "" }
        let escaped = theme.replacingOccurrences(of: "\\", with: "\\\\").replacingOccurrences(of: "\"", with: "\\\"")
        return "theme = \"\(escaped)\"\n"
    }
}
