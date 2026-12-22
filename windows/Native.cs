using System;
using System.Runtime.InteropServices;
using System.Text;
using uniffi.wasilah_bridge;

namespace Wasilah;

static class Native
{
    public const int WM_KEYDOWN = 0x0100;
    public const int WM_SYSKEYDOWN = 0x0104;
    public const int WM_CHAR = 0x0102;
    public const int WM_SYSCHAR = 0x0106;
    public const int WM_HOTKEY = 0x0312;
    public const int WM_CLIPBOARDUPDATE = 0x031D;

    [StructLayout(LayoutKind.Sequential)]
    public struct POINT
    {
        public int X;
        public int Y;
    }

    [DllImport("user32.dll", SetLastError = true)]
    public static extern bool RegisterHotKey(IntPtr window, int id, uint modifiers, uint key);

    [DllImport("user32.dll")]
    public static extern bool UnregisterHotKey(IntPtr window, int id);

    [DllImport("user32.dll")]
    static extern short GetKeyState(int key);

    [DllImport("user32.dll")]
    static extern bool GetKeyboardState(byte[] state);

    [DllImport("user32.dll")]
    static extern IntPtr GetKeyboardLayout(uint thread);

    [DllImport("user32.dll", CharSet = CharSet.Unicode)]
    static extern int ToUnicodeEx(uint key, uint scan, byte[] state, StringBuilder buffer, int size, uint flags, IntPtr layout);

    [DllImport("user32.dll", CharSet = CharSet.Unicode)]
    static extern short VkKeyScanW(char character);

    [DllImport("user32.dll")]
    static extern uint MapVirtualKeyW(uint code, uint type);

    [DllImport("user32.dll")]
    public static extern bool AddClipboardFormatListener(IntPtr window);

    [DllImport("kernel32.dll")]
    public static extern bool AttachConsole(int process);

    [DllImport("user32.dll")]
    public static extern bool SetForegroundWindow(IntPtr window);

    [DllImport("user32.dll")]
    public static extern bool GetCursorPos(out POINT point);

    static bool Down(int key) => (GetKeyState(key) & 0x8000) != 0;

    public static bool IsModifier(uint key) => key is 0x10 or 0x11 or 0x12 or (>= 0xA0 and <= 0xA5) or 0x5B or 0x5C or 0x14;

    static string Translate(uint key, uint scan, byte[] state)
    {
        //flag 4 keeps ToUnicodeEx from changing the keyboard state, so dead keys still work in other programs
        var buffer = new StringBuilder(8);
        var count = ToUnicodeEx(key, scan & 0xFF, state, buffer, buffer.Capacity, 4, GetKeyboardLayout(0));
        return count > 0 ? buffer.ToString(0, count) : "";
    }

    public static KeyEvent Key(IntPtr wParam, IntPtr lParam)
    {
        //describes a WM_KEYDOWN for the bridge: the character with Shift and AltGr as held, the character with no modifiers, and which side of each modifier is down
        var key = (uint)wParam.ToInt64();
        var flags = lParam.ToInt64();
        var scan = (uint)((flags >> 16) & 0xFF) | (((flags >> 24) & 1) != 0 ? 0xE000u : 0u);
        bool ctrlLeft = Down(0xA2), ctrlRight = Down(0xA3), altLeft = Down(0xA4), altRight = Down(0xA5);
        var state = new byte[256];
        GetKeyboardState(state);
        if (!(ctrlLeft && altRight))
        {
            foreach (var modifier in new[] { 0x11, 0xA2, 0xA3, 0x12, 0xA4, 0xA5 })
                state[modifier] = 0;
        }
        return new KeyEvent(key, scan, Translate(key, scan, state), Translate(key, scan, new byte[256]), ctrlLeft, ctrlRight, altLeft, altRight, Down(0xA0), Down(0xA1), Down(0x5B), Down(0x5C));
    }

    public static (uint modifiers, uint key) Hotkey(Hotkey hotkey)
    {
        //turns a bridge hotkey into RegisterHotKey's modifiers and virtual key; MOD_NOREPEAT keeps a held key from toggling over and over
        var key = hotkey.Code;
        if (key == 0 && hotkey.Scan != 0)
            key = MapVirtualKeyW(hotkey.Scan, 3);
        if (key == 0 && hotkey.Character.Length == 1)
            key = (uint)(VkKeyScanW(hotkey.Character[0]) & 0xFF);
        var modifiers = 0x4000u | (hotkey.Alt ? 1u : 0) | (hotkey.Ctrl ? 2u : 0) | (hotkey.Shift ? 4u : 0) | (hotkey.Meta ? 8u : 0);
        return (modifiers, key);
    }
}
