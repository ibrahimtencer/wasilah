import AppKit

let arguments = CommandLine.arguments.dropFirst()
let show: Bool? = arguments.contains("--show") ? true : arguments.contains("--no-show") ? false : nil

func printed() -> Int32? {
    //answers an option that prints, or returns nil to start the app; macOS may add a process serial number argument when it starts the app
    let has = { (flag: String) in arguments.contains(flag) }
    let unknown = arguments.first { !["--help", "-h", "--version", "--default-settings", "--default-keymap", "--check-keymap", "--show", "--no-show"].contains($0) && !$0.hasPrefix("-psn_") }
    if has("--help") || has("-h") {
        print(help())
    } else if has("--version") {
        print("wasilah " + version())
    } else if has("--default-settings") {
        print(defaultSettings(), terminator: "")
    } else if has("--default-keymap") {
        print(defaultKeymap(), terminator: "")
    } else if has("--check-keymap") {
        let check = checkKeymap()
        guard check.problems else {
            print(check.message)
            return 0
        }
        FileHandle.standardError.write(Data((check.message + "\n").utf8))
        return 1
    } else if let unknown {
        FileHandle.standardError.write(Data("wasilah: unknown option \(unknown)\n\n\(help())\n".utf8))
        return 2
    } else {
        return nil
    }
    return 0
}

if let status = printed() { exit(status) }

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
