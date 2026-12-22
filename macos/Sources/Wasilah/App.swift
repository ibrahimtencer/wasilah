import AppKit
import UserNotifications

//the bridge calls these from its own threads, so each one moves to the main thread
final class Events: Listener, @unchecked Sendable {
    var onChanged: () -> Void = {}
    var onNotify: (String, String) -> Void = { _, _ in }
    var onHotkeysChanged: () -> Void = {}

    func changed() { DispatchQueue.main.async { self.onChanged() } }
    func notify(summary: String, body: String) { DispatchQueue.main.async { self.onNotify(summary, body) } }
    func hotkeysChanged() { DispatchQueue.main.async { self.onHotkeysChanged() } }
}

final class Host: NSObject, NSApplicationDelegate {
    static let toggleNotice = Notification.Name("com.wasilah.toggle")
    private let show: Bool?
    private let events = Events()
    private var launcher: Launcher!
    private let wording = bridgeWording()
    private var controller: LauncherController!
    private var preferences: PreferencesController?
    private var hotKeys: HotKeys!
    private let status = NSStatusBar.system.statusItem(withLength: NSStatusItem.squareLength)
    private var items: [MenuAction] = []
    private var pasteboardCount = NSPasteboard.general.changeCount

    init(show: Bool?) {
        self.show = show
        super.init()
    }

    func applicationDidFinishLaunching(_ notification: Notification) {
        UNUserNotificationCenter.current().requestAuthorization(options: [.alert]) { _, _ in }
        events.onNotify = { [weak self] summary, body in self?.notify(summary, body) }
        launcher = Launcher(listener: events)
        controller = LauncherController(launcher: launcher, wording: wording, apply: { [weak self] effects in self?.apply(effects) }, openPreferences: { [weak self] in self?.openPreferences() })
        events.onChanged = { [weak self] in if self?.controller.shown == true { self?.controller.render() } }
        hotKeys = HotKeys { [weak self] in DispatchQueue.main.async { self?.toggle() } }
        events.onHotkeysChanged = { [weak self] in self?.registerHotkeys() }
        registerHotkeys()
        status.button?.image = NSImage(systemSymbolName: "magnifyingglass", accessibilityDescription: "Wasilah")
        let menu = NSMenu()
        for (title, run) in [(wording.trayShow, { [weak self] in self?.toggle() }), (wording.preferences, { [weak self] in self?.openPreferences() }), (wording.trayQuit, { NSApp.terminate(nil) })] as [(String, () -> Void)] {
            let item = MenuAction(title: title, run: run)
            items.append(item)
            menu.addItem(item.item)
        }
        status.menu = menu
        DistributedNotificationCenter.default().addObserver(forName: Self.toggleNotice, object: nil, queue: .main) { [weak self] _ in self?.toggle() }
        //the pasteboard has no change notification, so the clipboard history polls its change count
        Timer.scheduledTimer(withTimeInterval: 0.5, repeats: true) { [weak self] _ in
            guard let self, NSPasteboard.general.changeCount != self.pasteboardCount else { return }
            self.pasteboardCount = NSPasteboard.general.changeCount
            if let text = NSPasteboard.general.string(forType: .string) { self.launcher.copied(text: text) }
        }
        let wanted: Bool
        if case .flag(let value) = launcher.setting(key: "show-on-startup") { wanted = value } else { wanted = true }
        if show ?? wanted { controller.show() }
    }

    private func notify(_ summary: String, _ body: String) {
        //prints the message to stderr as well, for when Wasilah runs in a terminal
        FileHandle.standardError.write(Data("wasilah: \(summary): \(body)\n".utf8))
        let content = UNMutableNotificationContent()
        content.title = summary
        content.body = body
        UNUserNotificationCenter.current().add(UNNotificationRequest(identifier: UUID().uuidString, content: content, trigger: nil))
    }

    private func registerHotkeys() {
        //registers each activate shortcut, and says which ones another program already holds
        let names = launcher.hotkeyNames()
        let taken = hotKeys.set(launcher.hotkeys()).map { names[$0] }
        if !taken.isEmpty {
            notify(wording.shortcutTaken, wording.shortcutTakenBody.replacingOccurrences(of: "{shortcuts}", with: taken.joined(separator: ", ")))
        }
    }

    func toggle() {
        if controller.shown { controller.hide() } else { controller.show() }
    }

    private func apply(_ effects: [Effect]) {
        for effect in effects {
            switch effect {
            case .hide:
                controller.hide()
            case .quit:
                NSApp.terminate(nil)
            case .copy(let text):
                NSPasteboard.general.clearContents()
                NSPasteboard.general.setString(text, forType: .string)
            case .paste:
                if let text = NSPasteboard.general.string(forType: .string) { apply(launcher.typeText(text: text)) }
            case .preferences:
                openPreferences()
            case .output(let title, let arguments, let directory):
                OutputController.start(title: title, arguments: arguments, directory: directory, wording: wording) { [weak self] summary, body in self?.notify(summary, body) }
            }
        }
    }

    private func openPreferences() {
        //the launcher hides first so it cannot sit over the preferences
        controller.hide()
        if case .flag(false) = launcher.setting(key: "settings-window") {
            if let problem = launcher.openSettingsFile() { notify(wording.settingsNotOpened, problem) }
            return
        }
        preferences?.window.close()
        preferences = PreferencesController(launcher: launcher, wording: wording) { [weak self] summary, body in self?.notify(summary, body) }
        NSApp.activate(ignoringOtherApps: true)
        preferences?.window.makeKeyAndOrderFront(nil)
    }
}
