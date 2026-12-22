import AppKit

//a borderless panel that takes keys without activating the app, as launchers do
final class LauncherPanel: NSPanel {
    var onKey: (NSEvent) -> Void = { _ in }
    var onResign: () -> Void = {}

    override var canBecomeKey: Bool { true }

    override func sendEvent(_ event: NSEvent) {
        //key presses go to the bridge before the text field sees them, so the field never edits itself
        if event.type == .keyDown { onKey(event) } else { super.sendEvent(event) }
    }

    override func performKeyEquivalent(with event: NSEvent) -> Bool {
        //shortcuts with Cmd come here first; the keymap decides what they do
        onKey(event)
        return true
    }

    override func resignKey() {
        super.resignKey()
        onResign()
    }

    override func cancelOperation(_ sender: Any?) {}
}

final class LauncherController {
    static let width: CGFloat = 640
    let panel = LauncherPanel(contentRect: NSRect(x: 0, y: 0, width: width, height: 120), styleMask: [.borderless, .nonactivatingPanel], backing: .buffered, defer: true)
    private let launcher: Launcher
    private let apply: ([Effect]) -> Void
    private let box = NSView()
    private let stack = NSStackView()
    private var typed: EditingField!
    private let menuButton = NSButton()
    private let field = NSStackView()
    private let fieldIcon = NSImageView()
    private let fieldTitle = NSTextField(labelWithString: "")
    private let description = NSStackView()
    private let detail = NSTextField(labelWithString: "")
    private let action = NSTextField(labelWithString: "")
    private let list = NSStackView()
    private let status = NSTextField(labelWithString: "")
    private let footer = NSTextField(labelWithString: "")
    private var palette = Palette.forSetting("system")
    private var drawnRows: [Row]?
    private var drawnTheme = ""
    //set while the panel updates the text field, so its own changes are not read back
    private var syncing = false
    private var selectionObserver: NSObjectProtocol?
    private var menuOpen = false
    //the panel's top edge in screen coordinates and the visible frame of its monitor, while shown
    private var top: CGFloat = 0
    private var area = NSRect.zero
    private(set) var shown = false

    init(launcher: Launcher, wording: Wording, apply: @escaping ([Effect]) -> Void, openPreferences: @escaping () -> Void) {
        self.launcher = launcher
        self.apply = apply
        panel.isFloatingPanel = true
        panel.level = .floating
        panel.hidesOnDeactivate = false
        panel.isOpaque = false
        panel.backgroundColor = .clear
        panel.hasShadow = true
        panel.collectionBehavior = [.moveToActiveSpace, .fullScreenAuxiliary]
        box.wantsLayer = true
        box.layer?.cornerRadius = 12
        box.layer?.borderWidth = 1
        stack.orientation = .vertical
        stack.alignment = .leading
        stack.spacing = 4
        stack.edgeInsets = NSEdgeInsets(top: 10, left: 14, bottom: 12, right: 14)
        typed = EditingField(text: "") { [weak self] _ in self?.fieldChanged() }
        typed.font = .systemFont(ofSize: 14)
        typed.isBordered = false
        typed.isBezeled = false
        typed.drawsBackground = false
        typed.focusRingType = .none
        typed.cell?.isScrollable = true
        selectionObserver = NotificationCenter.default.addObserver(forName: NSTextView.didChangeSelectionNotification, object: nil, queue: .main) { [weak self] notice in
            guard let self, let editor = notice.object as? NSTextView, editor === self.typed.currentEditor() else { return }
            self.fieldChanged()
        }
        menuButton.image = NSImage(systemSymbolName: "line.3.horizontal", accessibilityDescription: wording.menu)
        menuButton.isBordered = false
        menuButton.toolTip = wording.menu
        let menu = NSMenu()
        let preferences = MenuAction(title: wording.preferences) { openPreferences() }
        menu.addItem(preferences.item)
        menuButton.target = MenuTarget.shared
        menuButton.action = #selector(MenuTarget.open(_:))
        MenuTarget.shared.menus[ObjectIdentifier(menuButton)] = (menu, { [weak self] open in self?.menuOpen = open })
        let header = NSStackView(views: [typed, menuButton])
        header.orientation = .horizontal
        typed.setContentHuggingPriority(.defaultLow, for: .horizontal)
        fieldIcon.imageScaling = .scaleProportionallyUpOrDown
        fieldIcon.widthAnchor.constraint(equalToConstant: 48).isActive = true
        fieldIcon.heightAnchor.constraint(equalToConstant: 48).isActive = true
        fieldTitle.font = .systemFont(ofSize: 26)
        fieldTitle.lineBreakMode = .byTruncatingTail
        field.orientation = .horizontal
        field.spacing = 12
        field.addArrangedSubview(fieldIcon)
        field.addArrangedSubview(fieldTitle)
        for label in [detail, action, status, footer] { label.font = .systemFont(ofSize: 11) }
        detail.lineBreakMode = .byTruncatingMiddle
        detail.setContentHuggingPriority(.defaultLow, for: .horizontal)
        detail.setContentCompressionResistancePriority(.defaultLow, for: .horizontal)
        description.orientation = .horizontal
        description.addArrangedSubview(detail)
        description.addArrangedSubview(action)
        list.orientation = .vertical
        list.alignment = .leading
        list.spacing = 2
        for view in [header, field, description, list, status, footer] {
            stack.addArrangedSubview(view)
            if view !== status && view !== footer { view.widthAnchor.constraint(equalTo: stack.widthAnchor, constant: -28).isActive = true }
        }
        stack.translatesAutoresizingMaskIntoConstraints = false
        box.addSubview(stack)
        NSLayoutConstraint.activate([
            stack.leadingAnchor.constraint(equalTo: box.leadingAnchor), stack.trailingAnchor.constraint(equalTo: box.trailingAnchor),
            stack.topAnchor.constraint(equalTo: box.topAnchor), stack.bottomAnchor.constraint(equalTo: box.bottomAnchor),
            box.widthAnchor.constraint(equalToConstant: Self.width),
        ])
        panel.contentView = box
        panel.onKey = { [weak self] event in self?.key(event) }
        panel.onResign = { [weak self] in
            //losing the keyboard means the user clicked elsewhere, unless the launcher's own menu took it
            guard let self, self.shown, !self.menuOpen else { return }
            self.hide()
        }
    }

    private func key(_ event: NSEvent) {
        guard !Keys.isModifier(event) else { return }
        apply(launcher.key(event: Keys.event(event)))
        render()
    }

    private func fieldChanged() {
        //the mouse or the field's menu changed the text, selection, or cursor
        guard !syncing, let editor = typed.currentEditor() as? NSTextView else { return }
        let range = editor.selectedRange()
        apply(launcher.edited(text: editor.string, anchor: UInt32(range.location), cursor: UInt32(range.location + range.length)))
        render()
    }

    private func sync(_ view: View) {
        //shows the session's text, selection, and cursor in the field
        syncing = true
        defer { syncing = false }
        guard let editor = typed.currentEditor() as? NSTextView else {
            if typed.stringValue != view.typed { typed.stringValue = view.typed }
            return
        }
        if editor.string != view.typed { editor.string = view.typed }
        let length = (editor.string as NSString).length
        let (from, to) = view.selection.start == view.selection.end ? (view.cursor, view.cursor) : (view.selection.start, view.selection.end)
        let start = min(Int(from), length)
        editor.setSelectedRange(NSRange(location: start, length: max(0, min(Int(to), length) - start)))
        editor.insertionPointColor = palette.text
    }

    private func titled(_ title: String, _ spans: [Span], size: CGFloat, color: NSColor) -> NSAttributedString {
        //underlines the matched characters; span positions count UTF-16 units, as NSString does
        let text = NSMutableAttributedString(string: title, attributes: [.font: NSFont.systemFont(ofSize: size), .foregroundColor: color])
        let length = (title as NSString).length
        for span in spans {
            let start = min(Int(span.start), length), end = min(max(Int(span.end), start), length)
            text.addAttribute(.underlineStyle, value: NSUnderlineStyle.single.rawValue, range: NSRange(location: start, length: end - start))
        }
        return text
    }

    private func rowView(_ row: Row, index: Int) -> NSView {
        let foreground = row.selected ? palette.selectionText : palette.text
        let dim = row.selected ? palette.selectionText : palette.dim
        let icon = NSImageView(image: Icons.image(row.icon, size: 32) ?? NSImage())
        icon.contentTintColor = foreground
        icon.widthAnchor.constraint(equalToConstant: 32).isActive = true
        icon.heightAnchor.constraint(equalToConstant: 32).isActive = true
        let title = NSTextField(labelWithAttributedString: titled(row.title, row.spans, size: 14, color: foreground))
        title.lineBreakMode = .byTruncatingTail
        let texts = NSStackView(views: [title])
        texts.orientation = .vertical
        texts.alignment = .leading
        texts.spacing = 0
        if !row.detail.isEmpty {
            let second = NSTextField(labelWithString: row.detail)
            second.font = .systemFont(ofSize: 11)
            second.textColor = dim
            second.lineBreakMode = .byTruncatingMiddle
            texts.addArrangedSubview(second)
        }
        texts.setContentCompressionResistancePriority(.defaultLow, for: .horizontal)
        let label = NSTextField(labelWithString: row.action)
        label.font = .systemFont(ofSize: 11)
        label.textColor = dim
        let line = ClickableRow(views: [icon, texts, label]) { [weak self] in
            guard let self else { return }
            self.apply(self.launcher.click(row: UInt32(index)))
            self.render()
        }
        line.orientation = .horizontal
        line.spacing = 10
        line.edgeInsets = NSEdgeInsets(top: 4, left: 6, bottom: 4, right: 6)
        line.wantsLayer = true
        line.layer?.cornerRadius = 6
        line.layer?.backgroundColor = row.selected ? palette.selection.cgColor : NSColor.clear.cgColor
        return line
    }

    func render() {
        let view = launcher.view()
        palette = Palette.forSetting(view.theme)
        box.layer?.backgroundColor = palette.background.cgColor
        box.layer?.borderColor = palette.text.cgColor
        menuButton.contentTintColor = palette.text
        let empty = view.typed.isEmpty
        typed.textColor = palette.text
        typed.placeholderAttributedString = NSAttributedString(string: view.placeholder, attributes: [.foregroundColor: palette.text.withAlphaComponent(palette.dark ? 0.8 : 0.55), .font: palette.dark ? NSFont.systemFont(ofSize: 14, weight: .semibold) : NSFont.systemFont(ofSize: 14)])
        sync(view)
        let compact = view.rows == nil && !(view.autoShowList && empty)
        field.isHidden = !compact
        description.isHidden = !(compact && view.extendedInfo)
        detail.textColor = palette.dim
        action.textColor = palette.dim
        status.textColor = palette.dim
        footer.textColor = palette.dim
        if let focused = view.field {
            fieldTitle.attributedStringValue = titled(focused.title, focused.spans, size: 26, color: palette.text)
            fieldIcon.image = Icons.image(focused.icon, size: 48)
            fieldIcon.contentTintColor = palette.text
            detail.stringValue = focused.detail
            action.stringValue = focused.action
        } else {
            fieldTitle.stringValue = ""
            fieldIcon.image = nil
            detail.stringValue = ""
            action.stringValue = ""
        }
        //rows are rebuilt only when they change, so a row under the pointer stays put between press and release
        if view.rows != drawnRows || view.theme != drawnTheme {
            list.arrangedSubviews.forEach { $0.removeFromSuperview() }
            for (index, row) in (view.rows ?? []).enumerated() {
                let line = rowView(row, index: index)
                list.addArrangedSubview(line)
                line.widthAnchor.constraint(equalTo: list.widthAnchor).isActive = true
            }
            drawnRows = view.rows
            drawnTheme = view.theme
        }
        list.isHidden = (view.rows ?? []).isEmpty
        status.stringValue = view.status
        footer.stringValue = view.footer
        status.isHidden = view.rows == nil || view.status.isEmpty
        footer.isHidden = view.rows == nil || view.footer.isEmpty
        fit()
    }

    private func fit() {
        //keeps the panel's top where it opened, and the whole panel on the monitor as the list grows
        box.layoutSubtreeIfNeeded()
        let height = box.fittingSize.height
        guard shown else {
            panel.setContentSize(NSSize(width: Self.width, height: height))
            return
        }
        let y = max(area.minY, min(top - height, area.maxY - height))
        panel.setFrame(NSRect(x: panel.frame.minX, y: y, width: Self.width, height: height), display: true)
    }

    func show() {
        //opens on the monitor under the pointer; the bridge measures from the top left, Cocoa from the bottom left
        let mouse = NSEvent.mouseLocation
        let screen = NSScreen.screens.first { NSMouseInRect(mouse, $0.frame, false) } ?? NSScreen.main ?? NSScreen.screens[0]
        area = screen.visibleFrame
        shown = true
        render()
        let height = box.fittingSize.height
        let place = launcher.position(x: 0, y: 0, width: Int32(area.width), height: Int32(area.height), windowWidth: Int32(Self.width), windowHeight: Int32(height))
        top = area.maxY - CGFloat(place.y)
        panel.setFrame(NSRect(x: area.minX + CGFloat(place.x), y: top - height, width: Self.width, height: height), display: true)
        panel.makeKeyAndOrderFront(nil)
        panel.makeFirstResponder(typed)
        sync(launcher.view())
    }

    func hide() {
        //hiding clears the query and selection, so the window always opens empty
        shown = false
        panel.orderOut(nil)
        launcher.reset()
    }
}

final class ClickableRow: NSStackView {
    private let clicked: () -> Void

    init(views: [NSView], clicked: @escaping () -> Void) {
        self.clicked = clicked
        super.init(frame: .zero)
        views.forEach { addArrangedSubview($0) }
    }

    required init?(coder: NSCoder) { nil }

    override func mouseUp(with event: NSEvent) {
        clicked()
    }
}

//targets for menu items and buttons, which AppKit calls through selectors
final class MenuAction: NSObject {
    let item: NSMenuItem
    private let run: () -> Void

    init(title: String, run: @escaping () -> Void) {
        self.run = run
        item = NSMenuItem(title: title, action: #selector(fire), keyEquivalent: "")
        super.init()
        item.target = self
        MenuAction.kept.append(self)
    }

    private static var kept: [MenuAction] = []

    @objc private func fire() { run() }
}

final class MenuTarget: NSObject, NSMenuDelegate {
    static let shared = MenuTarget()
    var menus: [ObjectIdentifier: (NSMenu, (Bool) -> Void)] = [:]

    @objc func open(_ sender: NSButton) {
        guard let (menu, opened) = menus[ObjectIdentifier(sender)] else { return }
        opened(true)
        menu.popUp(positioning: nil, at: NSPoint(x: 0, y: sender.bounds.height + 4), in: sender)
        opened(false)
        sender.window?.makeKey()
    }
}
