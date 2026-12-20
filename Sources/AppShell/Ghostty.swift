import AppKit
import CGhostty

/// Owns the libghostty app and its config, and answers libghostty's runtime callbacks.
final class Ghostty {
    private(set) var app: ghostty_app_t?
    private(set) var config: ghostty_config_t?
    private let overrideFile: URL
    weak var terminal: TerminalView?

    init?(overrideFile: URL, overrideText: String) {
        self.overrideFile = overrideFile
        setenv("GHOSTTY_LOG", "stderr", 0)
        unsetenv("GHOSTTY_RESOURCES_DIR") // set when started from Ghostty.app; ours are in Contents/Resources
        guard ghostty_init(0, nil) == GHOSTTY_SUCCESS else {
            warn("ghostty_init failed")
            return nil
        }
        guard let config = makeConfig(overrideText) else { return nil }
        self.config = config

        var runtime = ghostty_runtime_config_s()
        runtime.userdata = Unmanaged.passUnretained(self).toOpaque()
        runtime.supports_selection_clipboard = false
        runtime.wakeup_cb = { userdata in
            guard let userdata else { return }
            let ghostty = Unmanaged<Ghostty>.fromOpaque(userdata).takeUnretainedValue()
            DispatchQueue.main.async { ghostty.tick() }
        }
        runtime.action_cb = { app, target, action in
            guard let app, let userdata = ghostty_app_userdata(app) else { return false }
            return Unmanaged<Ghostty>.fromOpaque(userdata).takeUnretainedValue().perform(action, target: target)
        }
        runtime.read_clipboard_cb = { userdata, location, request, mimes, count, list in
            guard let userdata else { return GHOSTTY_CLIPBOARD_READ_UNAVAILABLE }
            let ghostty = Unmanaged<Ghostty>.fromOpaque(userdata).takeUnretainedValue()
            return ghostty.readClipboard(location: location, request: request, mimes: mimes, count: count, list: list)
        }
        runtime.confirm_read_clipboard_cb = { userdata, confirm, request, kind in
            guard let userdata, let confirm else { return }
            Unmanaged<Ghostty>.fromOpaque(userdata).takeUnretainedValue().confirmClipboard(confirm.pointee, request: request, kind: kind)
        }
        runtime.write_clipboard_cb = { _, location, contents, count, confirm in
            guard location == GHOSTTY_CLIPBOARD_STANDARD, !confirm, let contents else { return }
            for index in 0..<count {
                guard let text = plainText(contents[index]) else { continue }
                DispatchQueue.main.async {
                    NSPasteboard.general.clearContents()
                    NSPasteboard.general.setString(text, forType: .string)
                }
                return
            }
        }
        runtime.close_surface_cb = { _, _ in
            DispatchQueue.main.async { NSApp.terminate(nil) }
        }

        guard let app = ghostty_app_new(&runtime, config) else {
            warn("ghostty_app_new failed")
            ghostty_config_free(config)
            return nil
        }
        self.app = app
    }

    deinit {
        if let app { ghostty_app_free(app) }
        if let config { ghostty_config_free(config) }
    }

    func tick() {
        if let app { ghostty_app_tick(app) }
    }

    /// Loads the config again with a new override file, for example after a theme change.
    func reload(overrideText: String) {
        guard let app, let newConfig = makeConfig(overrideText) else { return }
        ghostty_app_update_config(app, newConfig)
        if let surface = terminal?.surface { ghostty_surface_update_config(surface, newConfig) }
        if let old = config { ghostty_config_free(old) }
        config = newConfig
    }

    func setColorScheme(dark: Bool) {
        let scheme = dark ? GHOSTTY_COLOR_SCHEME_DARK : GHOSTTY_COLOR_SCHEME_LIGHT
        if let app { ghostty_app_set_color_scheme(app, scheme) }
        if let surface = terminal?.surface { ghostty_surface_set_color_scheme(surface, scheme) }
    }

    var backgroundColor: NSColor {
        var color = ghostty_config_color_s()
        let key = "background"
        guard let config, ghostty_config_get(config, &color, key, UInt(key.utf8.count)) else { return .windowBackgroundColor }
        return NSColor(srgbRed: CGFloat(color.r) / 255, green: CGFloat(color.g) / 255, blue: CGFloat(color.b) / 255, alpha: 1)
    }

    private func makeConfig(_ overrideText: String) -> ghostty_config_t? {
        do {
            try FileManager.default.createDirectory(at: overrideFile.deletingLastPathComponent(), withIntermediateDirectories: true)
            try overrideText.write(to: overrideFile, atomically: true, encoding: .utf8)
        } catch {
            warn("write \(overrideFile.path): \(error)")
        }
        guard let config = ghostty_config_new() else {
            warn("ghostty_config_new failed")
            return nil
        }
        ghostty_config_load_default_files(config)
        ghostty_config_load_recursive_files(config)
        ghostty_config_load_file(config, overrideFile.path)
        ghostty_config_finalize(config)
        for index in 0..<ghostty_config_diagnostics_count(config) {
            let diagnostic = ghostty_config_get_diagnostic(config, index)
            if let message = diagnostic.message { warn("config: \(String(cString: message))") }
        }
        return config
    }

    private func perform(_ action: ghostty_action_s, target: ghostty_target_s) -> Bool {
        switch action.tag {
        case GHOSTTY_ACTION_RENDER:
            guard target.tag == GHOSTTY_TARGET_SURFACE, let surface = target.target.surface else { return false }
            ghostty_surface_draw(surface)
            return true
        case GHOSTTY_ACTION_QUIT, GHOSTTY_ACTION_CLOSE_WINDOW:
            DispatchQueue.main.async { NSApp.terminate(nil) }
            return true
        case GHOSTTY_ACTION_MOUSE_SHAPE:
            let shape = action.action.mouse_shape
            DispatchQueue.main.async { self.terminal?.setCursor(shape) }
            return true
        case GHOSTTY_ACTION_OPEN_URL:
            let value = action.action.open_url
            guard let pointer = value.url else { return false }
            let data = Data(bytes: pointer, count: Int(value.len))
            guard let text = String(data: data, encoding: .utf8) else { return false }
            let url = URL(string: text) ?? URL(fileURLWithPath: expandHome(text))
            DispatchQueue.main.async { NSWorkspace.shared.open(url) }
            return true
        default:
            return false
        }
    }

    private func readClipboard(
        location: ghostty_clipboard_e,
        request: UnsafeMutableRawPointer?,
        mimes: UnsafePointer<UnsafePointer<CChar>?>?,
        count: Int,
        list: Bool
    ) -> ghostty_clipboard_read_result_e {
        guard location == GHOSTTY_CLIPBOARD_STANDARD, !list, count == 1,
              let mime = mimes?[0], String(cString: mime) == "text/plain"
        else { return GHOSTTY_CLIPBOARD_READ_UNSUPPORTED }
        guard let surface = terminal?.surface, let text = NSPasteboard.general.string(forType: .string)
        else { return GHOSTTY_CLIPBOARD_READ_UNAVAILABLE }
        complete(surface: surface, text: text, request: request, confirmed: false)
        return GHOSTTY_CLIPBOARD_READ_STARTED
    }

    /// Ghostty asks before a paste that could run commands, and before a program reads or writes the
    /// clipboard. We ask the user about a paste and deny the rest, as the GPUI version did.
    private func confirmClipboard(_ confirm: ghostty_clipboard_confirm_s, request: UnsafeMutableRawPointer?, kind: ghostty_clipboard_request_e) {
        guard let surface = terminal?.surface else { return }
        guard kind == GHOSTTY_CLIPBOARD_REQUEST_PASTE, confirm.contents_len == 1, let contents = confirm.contents,
              let text = plainText(contents[0])
        else {
            ghostty_surface_deny_clipboard_request(surface, request)
            return
        }
        DispatchQueue.main.async {
            let alert = NSAlert()
            alert.messageText = "Paste this text?"
            alert.informativeText = "The text has more than one line, or other content that can run commands."
            alert.addButton(withTitle: "Paste")
            alert.addButton(withTitle: "Cancel")
            if alert.runModal() == .alertFirstButtonReturn {
                self.complete(surface: surface, text: text, request: request, confirmed: true)
            } else {
                ghostty_surface_deny_clipboard_request(surface, request)
            }
        }
    }

    private func complete(surface: ghostty_surface_t, text: String, request: UnsafeMutableRawPointer?, confirmed: Bool) {
        "text/plain".withCString { mime in
            text.withCString { data in
                var content = ghostty_clipboard_content_s(mime: mime, data: data, len: strlen(data))
                withUnsafePointer(to: &content) { pointer in
                    var complete = ghostty_clipboard_complete_s()
                    complete.contents = pointer
                    complete.contents_len = 1
                    complete.confirmed = confirmed
                    ghostty_surface_complete_clipboard_request(surface, &complete, request)
                }
            }
        }
    }
}

private func plainText(_ content: ghostty_clipboard_content_s) -> String? {
    guard let mime = content.mime, String(cString: mime) == "text/plain", let data = content.data else { return nil }
    return String(data: Data(bytes: data, count: content.len), encoding: .utf8)
}
