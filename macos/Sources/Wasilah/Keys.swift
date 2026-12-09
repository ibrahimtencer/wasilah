import AppKit
import Carbon.HIToolbox

enum Keys {
    //the device-dependent modifier bits, which tell the left and right keys apart
    static let leftControl: UInt = 0x0001, rightControl: UInt = 0x2000
    static let leftShift: UInt = 0x0002, rightShift: UInt = 0x0004
    static let leftCommand: UInt = 0x0008, rightCommand: UInt = 0x0010
    static let leftOption: UInt = 0x0020, rightOption: UInt = 0x0040

    static func event(_ event: NSEvent) -> KeyEvent {
        //describes a key press for the bridge: the character with Shift and Option applied, the character with no modifiers, and the sides held
        let flags = event.modifierFlags
        let raw = flags.rawValue
        let control = flags.contains(.control), command = flags.contains(.command)
        let text = (control || command ? event.charactersIgnoringModifiers : event.characters) ?? ""
        let base = event.characters(byApplyingModifiers: []) ?? ""
        let side = { (held: Bool, left: UInt, right: UInt) -> (Bool, Bool) in
            let (l, r) = (raw & left != 0, raw & right != 0)
            return held && !l && !r ? (true, false) : (l, r)
        }
        let ctrl = side(control, leftControl, rightControl)
        let alt = side(flags.contains(.option), leftOption, rightOption)
        let shift = side(flags.contains(.shift), leftShift, rightShift)
        let meta = side(command, leftCommand, rightCommand)
        return KeyEvent(code: UInt32(event.keyCode), scan: 0, text: text, base: base, ctrlLeft: ctrl.0, ctrlRight: ctrl.1, altLeft: alt.0, altRight: alt.1, shiftLeft: shift.0, shiftRight: shift.1, metaLeft: meta.0, metaRight: meta.1)
    }

    static func isModifier(_ event: NSEvent) -> Bool {
        event.type == .flagsChanged
    }
}

//global shortcuts through Carbon hot keys, which need no accessibility permission
final class HotKeys {
    private var registered: [EventHotKeyRef?] = []
    private var handler: EventHandlerRef?
    private let pressed: () -> Void

    init(pressed: @escaping () -> Void) {
        self.pressed = pressed
        var type = EventTypeSpec(eventClass: OSType(kEventClassKeyboard), eventKind: UInt32(kEventHotKeyPressed))
        let me = Unmanaged.passUnretained(self).toOpaque()
        InstallEventHandler(GetApplicationEventTarget(), { _, _, data in
            Unmanaged<HotKeys>.fromOpaque(data!).takeUnretainedValue().pressed()
            return noErr
        }, 1, &type, me, &handler)
    }

    //registers the shortcuts and returns the indexes of those another program holds
    func set(_ hotkeys: [Hotkey]) -> [Int] {
        registered.forEach { if let ref = $0 { UnregisterEventHotKey(ref) } }
        registered = []
        return hotkeys.enumerated().compactMap { index, hotkey in
            let modifiers = (hotkey.meta ? cmdKey : 0) | (hotkey.shift ? shiftKey : 0) | (hotkey.alt ? optionKey : 0) | (hotkey.ctrl ? controlKey : 0)
            var ref: EventHotKeyRef?
            let id = EventHotKeyID(signature: OSType(0x5741_5349), id: UInt32(index + 1))
            let status = RegisterEventHotKey(hotkey.code, UInt32(modifiers), id, GetApplicationEventTarget(), 0, &ref)
            registered.append(ref)
            return status == noErr ? nil : index
        }
    }
}
