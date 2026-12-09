import AppKit

struct Palette {
    let background: NSColor
    let text: NSColor
    let dim: NSColor
    let selection: NSColor
    let selectionText: NSColor
    let dark: Bool

    static func forSetting(_ setting: String) -> Palette {
        let systemDark = NSApp.effectiveAppearance.bestMatch(from: [.darkAqua, .aqua]) == .darkAqua
        let dark = setting == "dark" ? true : setting == "light" ? false : systemDark
        return dark
            ? Palette(background: NSColor(white: 0.17, alpha: 1), text: NSColor(white: 0.95, alpha: 1), dim: NSColor(white: 0.72, alpha: 1), selection: .selectedContentBackgroundColor, selectionText: .alternateSelectedControlTextColor, dark: true)
            : Palette(background: NSColor(calibratedRed: 0.965, green: 0.961, blue: 0.957, alpha: 1), text: NSColor(white: 0.14, alpha: 1), dim: NSColor(white: 0.43, alpha: 1), selection: .selectedContentBackgroundColor, selectionText: .alternateSelectedControlTextColor, dark: false)
    }
}

enum Icons {
    //SF Symbols standing in for the freedesktop icon names the core uses
    static let symbols: [String: String] = [
        "system-run": "gearshape", "utilities-terminal": "terminal", "application-x-executable": "terminal", "folder": "folder", "system-file-manager": "archivebox",
        "document-open": "folder.badge.plus", "document-open-recent": "clock", "accessories-calculator": "plus.forwardslash.minus", "x-office-calendar": "calendar",
        "applications-games": "dice", "edit-paste": "doc.on.clipboard", "text-x-generic": "doc.text", "dialog-password": "key", "system-search": "magnifyingglass",
        "web-browser": "globe", "user-bookmarks": "bookmark", "system-lock-screen": "lock", "system-log-out": "rectangle.portrait.and.arrow.right",
        "system-suspend": "moon", "system-hibernate": "moon.zzz", "system-reboot": "arrow.clockwise", "system-shutdown": "power",
    ]

    static func symbol(_ name: String, size: CGFloat) -> NSImage? {
        let image = NSImage(systemSymbolName: symbols[name] ?? "doc", accessibilityDescription: nil)
        return image?.withSymbolConfiguration(.init(pointSize: size * 0.7, weight: .regular))
    }

    static func image(_ icon: RowIcon, size: CGFloat) -> NSImage? {
        switch icon {
        case .file(let path):
            let image = NSWorkspace.shared.icon(forFile: path)
            image.size = NSSize(width: size, height: size)
            return image
        case .named(let name):
            return symbol(name, size: size)
        case .none:
            return nil
        }
    }
}

//the generated bindings compile into this module, where a property named wording would hide the function
func bridgeWording() -> Wording {
    wording()
}
