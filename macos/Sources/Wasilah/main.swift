import AppKit

let arguments = CommandLine.arguments.dropFirst()
let show: Bool? = arguments.contains("--show") ? true : arguments.contains("--no-show") ? false : nil

//a second launch toggles the running copy's window and exits
let running = NSRunningApplication.runningApplications(withBundleIdentifier: Bundle.main.bundleIdentifier ?? "com.wasilah.Wasilah").filter { $0 != NSRunningApplication.current }
if !running.isEmpty {
    DistributedNotificationCenter.default().postNotificationName(Host.toggleNotice, object: nil, userInfo: nil, deliverImmediately: true)
    exit(0)
}

let app = NSApplication.shared
let host = Host(show: show)
app.delegate = host
app.setActivationPolicy(.accessory)
app.run()
