import AppKit

/// The side panel of View > Switch Theme…: type to filter, the arrow keys preview, Return keeps, Esc cancels.
final class ThemePicker: NSView, NSSearchFieldDelegate, NSTableViewDataSource, NSTableViewDelegate {
    static let defaultLabel = "Default"
    static let width: CGFloat = 260

    var onPreview: (String?) -> Void = { _ in }
    var onKeep: (String?) -> Void = { _ in }
    var onCancel: () -> Void = {}

    private let names: [String]
    private var shown: [String]
    private let search = NSSearchField()
    private let table = NSTableView()
    private let scroll = NSScrollView()

    init(names: [String], current: String?, colors: (background: NSColor, foreground: NSColor)) {
        self.names = names
        shown = [ThemePicker.defaultLabel] + names
        super.init(frame: NSRect(x: 0, y: 0, width: ThemePicker.width, height: 400))
        wantsLayer = true
        layer?.backgroundColor = colors.background.blended(withFraction: 0.08, of: colors.foreground)?.cgColor

        search.placeholderString = "Filter themes"
        search.delegate = self
        search.translatesAutoresizingMaskIntoConstraints = false

        let column = NSTableColumn(identifier: NSUserInterfaceItemIdentifier("name"))
        table.addTableColumn(column)
        table.headerView = nil
        table.dataSource = self
        table.delegate = self
        table.backgroundColor = .clear
        table.target = self
        table.doubleAction = #selector(keepSelected)
        scroll.documentView = table
        scroll.hasVerticalScroller = true
        scroll.drawsBackground = false
        scroll.translatesAutoresizingMaskIntoConstraints = false

        addSubview(search)
        addSubview(scroll)
        NSLayoutConstraint.activate([
            search.topAnchor.constraint(equalTo: topAnchor, constant: 8),
            search.leadingAnchor.constraint(equalTo: leadingAnchor, constant: 8),
            search.trailingAnchor.constraint(equalTo: trailingAnchor, constant: -8),
            scroll.topAnchor.constraint(equalTo: search.bottomAnchor, constant: 8),
            scroll.leadingAnchor.constraint(equalTo: leadingAnchor),
            scroll.trailingAnchor.constraint(equalTo: trailingAnchor),
            scroll.bottomAnchor.constraint(equalTo: bottomAnchor),
        ])
        table.reloadData()
        select(row: current.flatMap { shown.firstIndex(of: $0) } ?? 0, preview: false)
    }

    required init?(coder: NSCoder) { nil }

    func focus() {
        window?.makeFirstResponder(search)
    }

    private var selectedName: String? {
        let row = table.selectedRow
        guard row > 0, row < shown.count else { return nil }
        return shown[row]
    }

    private func select(row: Int, preview: Bool = true) {
        guard !shown.isEmpty else { return }
        let row = min(max(row, 0), shown.count - 1)
        table.selectRowIndexes(IndexSet(integer: row), byExtendingSelection: false)
        table.scrollRowToVisible(row)
        if preview { onPreview(selectedName) }
    }

    @objc private func keepSelected() {
        guard table.selectedRow >= 0 else { return }
        onKeep(selectedName)
    }

    // MARK: NSSearchFieldDelegate

    func controlTextDidChange(_ notification: Notification) {
        let filter = search.stringValue.lowercased()
        let matches = filter.isEmpty ? names : names.filter { $0.lowercased().contains(filter) }
        shown = filter.isEmpty || ThemePicker.defaultLabel.lowercased().contains(filter) ? [ThemePicker.defaultLabel] + matches : matches
        table.reloadData()
        if !shown.isEmpty { table.selectRowIndexes(IndexSet(integer: 0), byExtendingSelection: false) }
    }

    func control(_ control: NSControl, textView: NSTextView, doCommandBy selector: Selector) -> Bool {
        switch selector {
        case #selector(NSResponder.moveUp(_:)): select(row: table.selectedRow - 1)
        case #selector(NSResponder.moveDown(_:)): select(row: table.selectedRow + 1)
        case #selector(NSResponder.insertNewline(_:)): keepSelected()
        case #selector(NSResponder.cancelOperation(_:)): onCancel()
        default: return false
        }
        return true
    }

    // MARK: NSTableViewDataSource, NSTableViewDelegate

    func numberOfRows(in tableView: NSTableView) -> Int { shown.count }

    func tableView(_ tableView: NSTableView, viewFor tableColumn: NSTableColumn?, row: Int) -> NSView? {
        let label = NSTextField(labelWithString: shown[row])
        label.lineBreakMode = .byTruncatingTail
        return label
    }

    func tableViewSelectionDidChange(_ notification: Notification) {
        guard let event = NSApp.currentEvent, event.type == .leftMouseDown || event.type == .leftMouseUp else { return }
        onPreview(selectedName)
    }
}
