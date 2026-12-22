import AppKit

//a window that closes on Escape, which its text view would otherwise take
final class OutputWindow: NSWindow {
    override func sendEvent(_ event: NSEvent) {
        if event.type == .keyDown && event.keyCode == 0x35 { close() } else { super.sendEvent(event) }
    }
}

//runs a command and shows what it prints in a small window; closing the window stops the command and everything it started
final class OutputController: NSObject, NSWindowDelegate {
    //output past this many bytes is read but not shown
    private static let limit = 2 << 20
    private static var open: [OutputController] = []
    private let window = OutputWindow(contentRect: NSRect(x: 0, y: 0, width: 720, height: 420), styleMask: [.titled, .closable, .resizable, .miniaturizable], backing: .buffered, defer: false)
    private let scroll = NSTextView.scrollableTextView()
    private let status = NSTextField(labelWithString: "")
    private let wording: Wording
    private let pid: pid_t
    private var shown = 0
    private var done = false
    private var pending: [UInt8] = []

    static func start(title: String, arguments: [String], directory: String, wording: Wording, notify: (String, String) -> Void) {
        var ends: [Int32] = [0, 0]
        guard pipe(&ends) == 0 else {
            notify(wording.outputNotStarted, String(cString: strerror(errno)))
            return
        }
        //the command gets its own session, so stopping its process group stops everything it started
        var actions: posix_spawn_file_actions_t?
        var attributes: posix_spawnattr_t?
        posix_spawn_file_actions_init(&actions)
        posix_spawnattr_init(&attributes)
        defer {
            posix_spawn_file_actions_destroy(&actions)
            posix_spawnattr_destroy(&attributes)
        }
        posix_spawn_file_actions_addopen(&actions, 0, "/dev/null", O_RDONLY, 0)
        posix_spawn_file_actions_adddup2(&actions, ends[1], 1)
        posix_spawn_file_actions_adddup2(&actions, ends[1], 2)
        posix_spawn_file_actions_addclose(&actions, ends[0])
        posix_spawn_file_actions_addclose(&actions, ends[1])
        if FileManager.default.fileExists(atPath: directory) { posix_spawn_file_actions_addchdir_np(&actions, directory) }
        posix_spawnattr_setflags(&attributes, Int16(POSIX_SPAWN_SETSID))
        let argv = arguments.map { strdup($0) } + [nil]
        let envp = ProcessInfo.processInfo.environment.map { strdup("\($0.key)=\($0.value)") } + [nil]
        defer { (argv + envp).forEach { free($0) } }
        var pid: pid_t = 0
        let failed = posix_spawnp(&pid, arguments[0], &actions, &attributes, argv, envp)
        close(ends[1])
        guard failed == 0 else {
            close(ends[0])
            notify(wording.outputNotStarted, String(cString: strerror(failed)))
            return
        }
        let controller = OutputController(title: title, pid: pid, wording: wording)
        open.append(controller)
        controller.read(FileHandle(fileDescriptor: ends[0], closeOnDealloc: true))
    }

    private init(title: String, pid: pid_t, wording: Wording) {
        self.pid = pid
        self.wording = wording
        super.init()
        window.title = title
        window.isReleasedWhenClosed = false
        window.delegate = self
        let view = scroll.documentView as! NSTextView
        view.isEditable = false
        view.font = .monospacedSystemFont(ofSize: 12, weight: .regular)
        view.textContainerInset = NSSize(width: 6, height: 8)
        status.stringValue = wording.outputRunning
        status.textColor = .secondaryLabelColor
        status.lineBreakMode = .byTruncatingTail
        let content = NSStackView(views: [scroll, status])
        content.orientation = .vertical
        content.alignment = .centerX
        content.distribution = .fill
        content.spacing = 6
        content.edgeInsets = NSEdgeInsets(top: 0, left: 0, bottom: 8, right: 0)
        scroll.setContentHuggingPriority(.defaultLow, for: .vertical)
        status.setContentHuggingPriority(.required, for: .vertical)
        scroll.widthAnchor.constraint(equalTo: content.widthAnchor).isActive = true
        status.widthAnchor.constraint(equalTo: content.widthAnchor, constant: -20).isActive = true
        window.contentView = content
        //floats the window in the middle of the monitor under the pointer
        let mouse = NSEvent.mouseLocation
        let area = (NSScreen.screens.first { NSMouseInRect(mouse, $0.frame, false) } ?? NSScreen.main ?? NSScreen.screens[0]).visibleFrame
        window.setFrameOrigin(NSPoint(x: area.midX - window.frame.width / 2, y: area.midY - window.frame.height / 2))
        NSApp.activate(ignoringOtherApps: true)
        window.makeKeyAndOrderFront(nil)
    }

    private static func complete(_ bytes: [UInt8]) -> Int {
        //how many leading bytes end on a character boundary, holding back a character cut off at the end
        let length = { (byte: UInt8) -> Int in byte >= 0xF0 ? 4 : byte >= 0xE0 ? 3 : byte >= 0xC0 ? 2 : 1 }
        guard let at = bytes.indices.reversed().prefix(3).first(where: { bytes[$0] & 0xC0 != 0x80 }), at + length(bytes[at]) > bytes.count else { return bytes.count }
        return at
    }

    private func read(_ handle: FileHandle) {
        //streams the merged stdout and stderr into the window, then waits for the command to finish, even after the window closed
        let pid = self.pid
        handle.readabilityHandler = { [weak self] handle in
            let data = handle.availableData
            if data.isEmpty {
                handle.readabilityHandler = nil
                DispatchQueue.global().async {
                    var status: Int32 = 0
                    while waitpid(pid, &status, 0) == -1 && errno == EINTR {}
                    DispatchQueue.main.async { self?.finish(status) }
                }
            } else {
                DispatchQueue.main.async { self?.received(Array(data)) }
            }
        }
    }

    private func received(_ bytes: [UInt8]) {
        pending += bytes
        let cut = Self.complete(pending)
        append(String(decoding: pending[..<cut], as: UTF8.self), count: cut)
        pending.removeFirst(cut)
    }

    private func append(_ text: String, count: Int) {
        //follows the end unless the user scrolled up
        let view = scroll.documentView as! NSTextView
        let following = scroll.contentView.documentVisibleRect.maxY >= view.bounds.height - 1
        let piece = shown + count <= Self.limit ? text : shown <= Self.limit ? wording.outputCut : ""
        view.textStorage?.append(NSAttributedString(string: piece, attributes: [.font: view.font ?? .monospacedSystemFont(ofSize: 12, weight: .regular), .foregroundColor: NSColor.textColor]))
        shown += count
        if following { view.scrollToEndOfDocument(nil) }
    }

    private func finish(_ status: Int32) {
        if !pending.isEmpty {
            append(String(decoding: pending, as: UTF8.self), count: pending.count)
            pending = []
        }
        done = true
        let signal = status & 0x7f, code = (status >> 8) & 0xff
        self.status.stringValue = signal != 0 ? wording.outputKilled.replacingOccurrences(of: "{signal}", with: String(signal))
            : code != 0 ? wording.outputFailed.replacingOccurrences(of: "{status}", with: String(code))
            : shown == 0 ? wording.outputEmpty : wording.outputFinished
    }

    func windowWillClose(_ notification: Notification) {
        if !done { kill(-pid, SIGTERM) }
        Self.open.removeAll { $0 === self }
    }
}
