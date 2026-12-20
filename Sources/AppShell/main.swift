import AppKit
import CGhostty

final class AppDelegate: NSObject, NSApplicationDelegate, NSWindowDelegate {
    private let config: AppConfig
    private let themes: Themes
    private var saved: Saved
    private var ghostty: Ghostty?
    private var window: NSWindow!
    private let terminal = TerminalView()
    private var picker: ThemePicker?
    private var appearanceObservation: NSKeyValueObservation?

    init(config: AppConfig) {
        self.config = config
        themes = Themes(bundleID: config.bundleID)
        saved = Saved.load(bundleID: config.bundleID)
    }

    func applicationDidFinishLaunching(_ notification: Notification) {
        setUpMenus()
        let overrideFile = cacheDirectory(for: config.bundleID).appendingPathComponent("ghostty.conf")
        guard let ghostty = Ghostty(overrideFile: overrideFile, overrideText: overrideText(theme: currentTheme)) else {
            fail("libghostty did not start")
            return
        }
        self.ghostty = ghostty
        ghostty.terminal = terminal

        window = NSWindow(
            contentRect: NSRect(x: 0, y: 0, width: config.width, height: config.height),
            styleMask: [.titled, .closable, .miniaturizable, .resizable],
            backing: .buffered,
            defer: false)
        window.title = config.name
        window.titlebarAppearsTransparent = true
        window.isReleasedWhenClosed = false
        window.delegate = self
        window.contentMinSize = NSSize(width: 320, height: 200)
        window.contentView = terminal
        place(window)

        updateColors()
        ghostty.setColorScheme(dark: systemIsDark)
        guard terminal.start(ghostty: ghostty, config: config) else {
            fail("the terminal did not start")
            return
        }
        ghostty.setColorScheme(dark: systemIsDark)
        window.makeFirstResponder(terminal)
        if testScreen == nil {
            window.makeKeyAndOrderFront(nil)
            NSApp.activate(ignoringOtherApps: true)
        } else {
            window.orderFrontRegardless() // a test window must not take focus from the developer
        }

        appearanceObservation = NSApp.observe(\.effectiveAppearance) { [weak self] _, _ in
            DispatchQueue.main.async { self?.ghostty?.setColorScheme(dark: self?.systemIsDark ?? true) }
        }
    }

    func applicationShouldTerminateAfterLastWindowClosed(_ sender: NSApplication) -> Bool { true }

    func applicationDidBecomeActive(_ notification: Notification) {
        if let app = ghostty?.app { ghostty_app_set_focus(app, true) }
    }

    func applicationDidResignActive(_ notification: Notification) {
        if let app = ghostty?.app { ghostty_app_set_focus(app, false) }
    }

    func applicationWillTerminate(_ notification: Notification) {
        terminal.stop()
    }

    // MARK: Window

    private func place(_ window: NSWindow) {
        let name = testScreen
        let screen = name.flatMap { name in NSScreen.screens.first { $0.localizedName == name } } ?? NSScreen.main
        if let name, screen?.localizedName != name { warn("no screen named \"\(name)\"") }
        guard let visible = screen?.visibleFrame else {
            window.center()
            return
        }
        let size = window.frame.size
        window.setFrameOrigin(NSPoint(x: visible.midX - size.width / 2, y: visible.midY - size.height / 2))
    }

    private var systemIsDark: Bool {
        NSApp.effectiveAppearance.bestMatch(from: [.darkAqua, .aqua]) == .darkAqua
    }

    /// The title bar takes the theme's background, and its text the matching appearance.
    private func updateColors() {
        guard let ghostty else { return }
        let background = ghostty.backgroundColor
        window.backgroundColor = background
        let brightness = background.usingColorSpace(.sRGB)?.brightnessComponent ?? 0
        window.appearance = NSAppearance(named: brightness < 0.5 ? .darkAqua : .aqua)
    }

    // MARK: Themes

    /// The saved theme, then the app's theme, then the theme in the user's Ghostty config.
    private var currentTheme: String? {
        saved.theme ?? config.theme ?? themes.ghosttyConfigTheme
    }

    private func overrideText(theme: String?) -> String {
        var lines: [String] = []
        if let theme, let value = themes.ghosttyValue(for: theme) { lines.append("theme = \(value)") }
        if let shell = config.shellIntegration { lines.append("shell-integration = \(shell)") }
        return lines.joined(separator: "\n") + "\n"
    }

    private func apply(theme: String?) {
        ghostty?.reload(overrideText: overrideText(theme: theme))
        ghostty?.setColorScheme(dark: systemIsDark)
        updateColors()
    }

    @objc private func toggleThemePicker(_ sender: Any?) {
        if picker != nil {
            closePicker(restore: true)
            return
        }
        let background = ghostty?.backgroundColor ?? .windowBackgroundColor
        let picker = ThemePicker(
            names: themes.names,
            current: saved.theme ?? config.theme,
            colors: (background, background.usingColorSpace(.sRGB).map { $0.brightnessComponent < 0.5 ? .white : .black } ?? .labelColor))
        picker.onPreview = { [weak self] name in
            guard let self else { return }
            self.apply(theme: name ?? self.config.theme ?? self.themes.ghosttyConfigTheme)
        }
        picker.onKeep = { [weak self] name in
            guard let self else { return }
            self.saved.theme = name
            do {
                try self.saved.store(bundleID: self.config.bundleID)
            } catch {
                warn("save theme: \(error)")
            }
            self.closePicker(restore: true)
        }
        picker.onCancel = { [weak self] in self?.closePicker(restore: true) }
        self.picker = picker

        let container = NSView(frame: terminal.frame)
        window.contentView = container
        terminal.frame = NSRect(x: 0, y: 0, width: container.bounds.width - ThemePicker.width, height: container.bounds.height)
        terminal.autoresizingMask = [.width, .height]
        picker.frame = NSRect(x: container.bounds.width - ThemePicker.width, y: 0, width: ThemePicker.width, height: container.bounds.height)
        picker.autoresizingMask = [.minXMargin, .height]
        container.addSubview(terminal)
        container.addSubview(picker)
        picker.focus()
    }

    private func closePicker(restore: Bool) {
        guard let picker else { return }
        self.picker = nil
        picker.removeFromSuperview()
        terminal.removeFromSuperview()
        window.contentView = terminal
        window.makeFirstResponder(terminal)
        if restore { apply(theme: currentTheme) }
    }

    // MARK: Menus

    private func setUpMenus() {
        let main = NSMenu()
        let appMenu = NSMenu()
        appMenu.addItem(withTitle: "About \(config.name)", action: #selector(NSApplication.orderFrontStandardAboutPanel(_:)), keyEquivalent: "")
        appMenu.addItem(.separator())
        appMenu.addItem(withTitle: "Hide \(config.name)", action: #selector(NSApplication.hide(_:)), keyEquivalent: "h")
        appMenu.addItem(.separator())
        appMenu.addItem(withTitle: "Quit \(config.name)", action: #selector(NSApplication.terminate(_:)), keyEquivalent: "q")
        let appItem = NSMenuItem()
        appItem.submenu = appMenu
        main.addItem(appItem)

        let viewMenu = NSMenu(title: "View")
        let switchTheme = viewMenu.addItem(withTitle: "Switch Theme…", action: #selector(toggleThemePicker(_:)), keyEquivalent: "t")
        switchTheme.keyEquivalentModifierMask = [.command, .shift]
        switchTheme.target = self
        let viewItem = NSMenuItem()
        viewItem.submenu = viewMenu
        main.addItem(viewItem)

        let windowMenu = NSMenu(title: "Window")
        windowMenu.addItem(withTitle: "Close", action: #selector(NSWindow.performClose(_:)), keyEquivalent: "w")
        let windowItem = NSMenuItem()
        windowItem.submenu = windowMenu
        main.addItem(windowItem)
        NSApp.mainMenu = main
        NSApp.windowsMenu = windowMenu
    }

    private func fail(_ message: String) {
        warn(message)
        let alert = NSAlert()
        alert.messageText = "\(config.name) could not start"
        alert.informativeText = message
        alert.runModal()
        NSApp.terminate(nil)
    }
}

/// `APPSHELL_SCREEN` names a screen for tests, such as a DeskPad virtual display. The app opens its window there
/// and does not take focus.
let testScreen = ProcessInfo.processInfo.environment["APPSHELL_SCREEN"]

guard let config = AppConfig.load() else {
    warn("this program runs inside an app that the userkey-app-shell bundler made; run `mise run bundle <app.toml>`")
    exit(1)
}
let application = NSApplication.shared
application.setActivationPolicy(testScreen == nil ? .regular : .accessory)
let delegate = AppDelegate(config: config)
application.delegate = delegate
application.run()
