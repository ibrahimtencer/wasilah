import AppKit
import ServiceManagement

//a window that hands key presses to the shortcut being recorded
final class RecordingWindow: NSWindow {
    var onKey: (NSEvent) -> Bool = { _ in false }

    override func keyDown(with event: NSEvent) {
        if !onKey(event) { super.keyDown(with: event) }
    }

    override func performKeyEquivalent(with event: NSEvent) -> Bool {
        onKey(event) || super.performKeyEquivalent(with: event)
    }

    override func cancelOperation(_ sender: Any?) {}
}

final class PreferencesController: NSObject {
    let window = RecordingWindow(contentRect: NSRect(x: 0, y: 0, width: 640, height: 680), styleMask: [.titled, .closable, .resizable], backing: .buffered, defer: false)
    private let launcher: Launcher
    private let wording: Wording
    private let notify: (String, String) -> Void
    private let shortcuts = NSStackView()
    //the action whose key is being recorded, and the key it replaces
    private var recording: (action: String, old: String?)?
    private var targets: [MenuAction] = []

    init(launcher: Launcher, wording: Wording, notify: @escaping (String, String) -> Void) {
        self.launcher = launcher
        self.wording = wording
        self.notify = notify
        super.init()
        window.title = wording.preferencesTitle
        window.isReleasedWhenClosed = false
        let tabs = NSTabView()
        let general = NSTabViewItem(identifier: "general")
        general.label = wording.general
        general.view = scrolling(generalPage())
        let plugins = NSTabViewItem(identifier: "plugins")
        plugins.label = wording.plugins
        plugins.view = scrolling(pluginsPage())
        tabs.addTabViewItem(general)
        tabs.addTabViewItem(plugins)
        window.contentView = tabs
        window.center()
        window.onKey = { [weak self] event in self?.key(event) ?? false }
    }

    private func scrolling(_ content: NSView) -> NSView {
        let scroll = NSScrollView()
        scroll.hasVerticalScroller = true
        scroll.drawsBackground = false
        let holder = FlippedView()
        content.translatesAutoresizingMaskIntoConstraints = false
        holder.addSubview(content)
        holder.translatesAutoresizingMaskIntoConstraints = false
        scroll.documentView = holder
        NSLayoutConstraint.activate([
            content.leadingAnchor.constraint(equalTo: holder.leadingAnchor, constant: 16), content.trailingAnchor.constraint(equalTo: holder.trailingAnchor, constant: -16),
            content.topAnchor.constraint(equalTo: holder.topAnchor, constant: 16), content.bottomAnchor.constraint(equalTo: holder.bottomAnchor, constant: -16),
            holder.widthAnchor.constraint(equalTo: scroll.contentView.widthAnchor),
        ])
        return scroll
    }

    private func button(_ title: String, run: @escaping () -> Void) -> NSButton {
        let action = MenuAction(title: title, run: run)
        targets.append(action)
        return NSButton(title: title, target: action.item.target, action: action.item.action)
    }

    private func check(_ title: String, on: Bool, toggled: @escaping (Bool) -> Void) -> NSButton {
        var box: NSButton?
        let action = MenuAction(title: title) { toggled(box?.state == .on) }
        targets.append(action)
        box = NSButton(checkboxWithTitle: title, target: action.item.target, action: action.item.action)
        box!.state = on ? .on : .off
        return box!
    }

    private func saved(_ problem: String?, _ summary: String) {
        if let problem { notify(summary, problem) }
    }

    private func settingCheck(_ title: String, _ key: String) -> NSButton {
        let on: Bool
        if case .flag(let value) = launcher.setting(key: key) { on = value } else { on = false }
        return check(title, on: on) { [weak self] on in
            guard let self else { return }
            self.saved(self.launcher.setSetting(key: key, value: .flag(value: on)), self.wording.settingNotSaved)
        }
    }

    private func label(_ text: String, bold: Bool = false, wraps: Bool = false) -> NSTextField {
        let field = wraps ? NSTextField(wrappingLabelWithString: text) : NSTextField(labelWithString: text)
        if bold { field.font = .boldSystemFont(ofSize: NSFont.systemFontSize) }
        return field
    }

    private func generalPage() -> NSView {
        let page = NSStackView()
        page.orientation = .vertical
        page.alignment = .leading
        page.spacing = 6
        page.addArrangedSubview(check(wording.login, on: SMAppService.mainApp.status == .enabled) { [weak self] on in
            //startup on login is a login item, which starts Wasilah hidden since it is a menu bar app
            do {
                if on { try SMAppService.mainApp.register() } else { try SMAppService.mainApp.unregister() }
            } catch {
                self?.notify(self?.wording.loginNotChanged ?? "", error.localizedDescription)
            }
        })
        for (title, key) in [(wording.showOnStartup, "show-on-startup"), (wording.settingsWindow, "settings-window"), (wording.autoShowList, "auto-show-list"), (wording.wrapAround, "wrap-around"), (wording.fuzzy, "fuzzy-matching"), (wording.initials, "initial-matching")] {
            page.addArrangedSubview(settingCheck(title, key))
        }
        let heading = label(wording.shortcuts, bold: true)
        page.addArrangedSubview(heading)
        page.setCustomSpacing(12, after: page.arrangedSubviews[page.arrangedSubviews.count - 2])
        page.addArrangedSubview(label(wording.shortcutsHelp, wraps: true))
        shortcuts.orientation = .vertical
        shortcuts.alignment = .leading
        shortcuts.spacing = 4
        page.addArrangedSubview(shortcuts)
        shortcuts.widthAnchor.constraint(equalTo: page.widthAnchor).isActive = true
        fillShortcuts()
        let defaults = label(wording.defaults, bold: true)
        page.addArrangedSubview(defaults)
        page.setCustomSpacing(12, after: shortcuts)
        page.addArrangedSubview(label(wording.defaultsHelp, wraps: true))
        let exports = NSStackView(views: [exportButton(wording.exportSettings, file: launcher.settingsPath(), save: saveDefaultSettings), exportButton(wording.exportKeymap, file: launcher.keymapPath(), save: saveDefaultKeymap)])
        exports.orientation = .horizontal
        page.addArrangedSubview(exports)
        return page
    }

    private func exportButton(_ title: String, file: String, save: @escaping (String) -> String?) -> NSButton {
        //asks where to save, suggesting the real file's name, and writes the default text there
        button(title) { [weak self] in
            guard let self else { return }
            let panel = NSSavePanel()
            panel.title = title.replacingOccurrences(of: "…", with: "")
            panel.nameFieldStringValue = (file as NSString).lastPathComponent
            panel.beginSheetModal(for: self.window) { response in
                if response == .OK, let path = panel.url?.path, let problem = save(path) { self.notify(self.wording.exportNotSaved, problem) }
            }
        }
    }

    private func fillShortcuts() {
        //one row per action with a button per key; clicking a button records its replacement
        shortcuts.arrangedSubviews.forEach { $0.removeFromSuperview() }
        for row in launcher.shortcuts() {
            let combos: [String?] = row.combos.isEmpty ? [nil] : row.combos.map { $0 }
            let buttons = combos.map { combo -> NSButton in
                let active = recording.map { $0.action == row.action && $0.old == combo } ?? false
                return button(active ? wording.recording : combo ?? wording.noShortcut) { [weak self] in
                    self?.recording = (row.action, combo)
                    self?.fillShortcuts()
                }
            }
            let name = label(row.label)
            name.setContentHuggingPriority(.defaultLow, for: .horizontal)
            let line = NSStackView(views: [name] + buttons)
            line.orientation = .horizontal
            shortcuts.addArrangedSubview(line)
            line.widthAnchor.constraint(equalTo: shortcuts.widthAnchor).isActive = true
        }
    }

    private func key(_ event: NSEvent) -> Bool {
        //Escape cancels a recording, or closes the window when nothing is being recorded
        guard event.type == .keyDown else { return false }
        let plain = event.modifierFlags.intersection([.command, .control, .option, .shift]).isEmpty
        guard let edit = recording else {
            if event.keyCode == 0x35 && plain { window.close(); return true }
            return false
        }
        if !(event.keyCode == 0x35 && plain) {
            let remove = (event.keyCode == 0x33 || event.keyCode == 0x75) && plain
            saved(launcher.rebind(action: edit.action, old: edit.old, new: remove ? nil : Keys.event(event)), wording.shortcutNotSaved)
        }
        recording = nil
        fillShortcuts()
        return true
    }

    private func pluginsPage() -> NSView {
        let page = NSStackView()
        page.orientation = .vertical
        page.alignment = .leading
        page.spacing = 10
        for plugin in launcher.plugins() {
            let icon = NSImageView(image: Icons.symbol(plugin.icon, size: 32) ?? NSImage())
            icon.widthAnchor.constraint(equalToConstant: 32).isActive = true
            let name = NSTextField(labelWithAttributedString: {
                let text = NSMutableAttributedString(string: plugin.name, attributes: [.font: NSFont.boldSystemFont(ofSize: NSFont.systemFontSize)])
                text.append(NSAttributedString(string: "  " + plugin.id, attributes: [.font: NSFont.systemFont(ofSize: 10), .foregroundColor: NSColor.secondaryLabelColor]))
                return text
            }())
            let texts = NSStackView(views: [name, label(plugin.description, wraps: true)])
            texts.orientation = .vertical
            texts.alignment = .leading
            texts.spacing = 2
            if let program = plugin.missing {
                let note = label(wording.unavailable.replacingOccurrences(of: "{program}", with: program), wraps: true)
                note.textColor = .secondaryLabelColor
                texts.addArrangedSubview(note)
            }
            texts.setContentHuggingPriority(.defaultLow, for: .horizontal)
            var views: [NSView] = [icon, texts]
            if !plugin.settings.isEmpty {
                views.append(button(wording.configure) { [weak self] in self?.configure(plugin) })
            }
            var toggle: NSSwitch?
            let action = MenuAction(title: plugin.name) { [weak self] in
                guard let self, let toggle else { return }
                self.saved(self.launcher.setPluginEnabled(id: plugin.id, enabled: toggle.state == .on), self.wording.settingNotSaved)
            }
            targets.append(action)
            toggle = NSSwitch()
            toggle!.target = action.item.target
            toggle!.action = action.item.action
            toggle!.state = plugin.enabled && !plugin.unavailable ? .on : .off
            toggle!.isEnabled = !plugin.unavailable
            toggle!.toolTip = wording.switchTooltip.replacingOccurrences(of: "{plugin}", with: plugin.name)
            views.append(toggle!)
            let tile = NSStackView(views: views)
            tile.orientation = .horizontal
            tile.alignment = .top
            tile.spacing = 12
            page.addArrangedSubview(tile)
            tile.widthAnchor.constraint(equalTo: page.widthAnchor).isActive = true
        }
        return page
    }

    private func configure(_ plugin: PluginInfo) {
        //one editor per setting, each saving as it changes
        let sheet = RecordingWindow(contentRect: NSRect(x: 0, y: 0, width: 460, height: 300), styleMask: [.titled, .closable], backing: .buffered, defer: false)
        sheet.title = wording.configTitle.replacingOccurrences(of: "{plugin}", with: plugin.name)
        sheet.isReleasedWhenClosed = false
        let page = NSStackView()
        page.orientation = .vertical
        page.alignment = .leading
        page.spacing = 8
        page.edgeInsets = NSEdgeInsets(top: 16, left: 16, bottom: 16, right: 16)
        let save = { [weak self] (key: String, value: SettingValue) in
            guard let self else { return }
            self.saved(self.launcher.setSetting(key: key, value: value), self.wording.settingNotSaved)
        }
        for setting in plugin.settings {
            switch launcher.setting(key: setting.key) {
            case .flag(let value):
                page.addArrangedSubview(check(setting.label, on: value) { on in save(setting.key, .flag(value: on)) })
            case .number(let value):
                let entry = EditingField(text: String(value)) { text in
                    if let number = Int64(text), number >= 0 { save(setting.key, .number(value: number)) }
                }
                entry.widthAnchor.constraint(equalToConstant: 100).isActive = true
                let line = NSStackView(views: [label(setting.label), entry])
                page.addArrangedSubview(line)
            case .list(let values):
                page.addArrangedSubview(label(setting.label))
                let editor = EditingText(text: values.joined(separator: "\n")) { text in
                    save(setting.key, .list(values: text.split(separator: "\n").map { $0.trimmingCharacters(in: .whitespaces) }.filter { !$0.isEmpty }))
                }
                editor.heightAnchor.constraint(equalToConstant: 90).isActive = true
                editor.widthAnchor.constraint(equalToConstant: 428).isActive = true
                page.addArrangedSubview(editor)
            default:
                break
            }
        }
        sheet.contentView = page
        sheet.onKey = { [weak sheet] event in
            guard event.keyCode == 0x35, let sheet else { return false }
            sheet.sheetParent?.endSheet(sheet)
            return true
        }
        window.beginSheet(sheet)
    }
}

final class FlippedView: NSView {
    override var isFlipped: Bool { true }
}

final class EditingField: NSTextField, NSTextFieldDelegate {
    private let changed: (String) -> Void

    init(text: String, changed: @escaping (String) -> Void) {
        self.changed = changed
        super.init(frame: .zero)
        stringValue = text
        delegate = self
    }

    required init?(coder: NSCoder) { nil }

    func controlTextDidChange(_ notification: Notification) {
        changed(stringValue)
    }
}

final class EditingText: NSScrollView, NSTextViewDelegate {
    private let changed: (String) -> Void
    private let view = NSTextView()

    init(text: String, changed: @escaping (String) -> Void) {
        self.changed = changed
        super.init(frame: .zero)
        view.string = text
        view.font = .monospacedSystemFont(ofSize: 12, weight: .regular)
        view.isRichText = false
        view.delegate = self
        view.autoresizingMask = [.width]
        documentView = view
        hasVerticalScroller = true
        borderType = .bezelBorder
    }

    required init?(coder: NSCoder) { nil }

    func textDidChange(_ notification: Notification) {
        changed(view.string)
    }
}
