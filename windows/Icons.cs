using System;
using System.Collections.Generic;
using System.IO;
using System.Runtime.InteropServices;
using System.Windows;
using System.Windows.Controls;
using System.Windows.Interop;
using System.Windows.Media;
using System.Windows.Media.Imaging;
using uniffi.wasilah_bridge;

namespace Wasilah;

static class Icons
{
    [StructLayout(LayoutKind.Sequential, CharSet = CharSet.Unicode)]
    struct SHFILEINFO
    {
        public IntPtr icon;
        public int index;
        public uint attributes;
        [MarshalAs(UnmanagedType.ByValTStr, SizeConst = 260)]
        public string name;
        [MarshalAs(UnmanagedType.ByValTStr, SizeConst = 80)]
        public string type;
    }

    [DllImport("shell32.dll", CharSet = CharSet.Unicode)]
    static extern IntPtr SHGetFileInfoW(string path, uint attributes, ref SHFILEINFO info, uint size, uint flags);

    [DllImport("user32.dll")]
    static extern bool DestroyIcon(IntPtr icon);

    static readonly Dictionary<string, ImageSource?> cache = new();

    //Segoe Fluent Icons glyphs standing in for the freedesktop icon names the core uses
    static readonly Dictionary<string, string> glyphs = new()
    {
        ["system-run"] = "",
        ["utilities-terminal"] = "",
        ["application-x-executable"] = "",
        ["folder"] = "",
        ["system-file-manager"] = "",
        ["document-open"] = "",
        ["document-open-recent"] = "",
        ["accessories-calculator"] = "",
        ["x-office-calendar"] = "",
        ["applications-games"] = "",
        ["edit-paste"] = "",
        ["text-x-generic"] = "",
        ["dialog-password"] = "",
        ["system-search"] = "",
        ["web-browser"] = "",
        ["user-bookmarks"] = "",
        ["system-lock-screen"] = "",
        ["system-log-out"] = "",
        ["system-suspend"] = "",
        ["system-hibernate"] = "",
        ["system-reboot"] = "",
        ["system-shutdown"] = "",
    };

    static ImageSource? FromShell(string path)
    {
        //the icon Explorer shows for a file, folder, or shortcut
        var info = new SHFILEINFO();
        var attributes = Directory.Exists(path) ? 0x10u : 0x80u;
        var flags = 0x100u | (File.Exists(path) || Directory.Exists(path) ? 0 : 0x10u);
        if (SHGetFileInfoW(path, attributes, ref info, (uint)Marshal.SizeOf(info), flags) == IntPtr.Zero || info.icon == IntPtr.Zero)
            return null;
        var image = Imaging.CreateBitmapSourceFromHIcon(info.icon, Int32Rect.Empty, BitmapSizeOptions.FromEmptyOptions());
        DestroyIcon(info.icon);
        image.Freeze();
        return image;
    }

    public static UIElement For(RowIcon icon, double size, Brush text)
    {
        switch (icon)
        {
            case RowIcon.File file:
                if (!cache.TryGetValue(file.Path, out var image))
                {
                    image = FromShell(file.Path);
                    if (cache.Count > 500)
                        cache.Clear();
                    cache[file.Path] = image;
                }
                if (image != null)
                    return new Image { Source = image, Width = size, Height = size };
                return Glyph("text-x-generic", size, text);
            case RowIcon.Named named:
                return Glyph(named.Name, size, text);
            default:
                return new FrameworkElement { Width = size, Height = size };
        }
    }

    public static UIElement Glyph(string name, double size, Brush text) =>
        new TextBlock
        {
            Text = glyphs.TryGetValue(name, out var glyph) ? glyph : "",
            FontFamily = new FontFamily("Segoe Fluent Icons, Segoe MDL2 Assets"),
            FontSize = size * 0.75,
            Width = size,
            Height = size,
            Foreground = text,
            TextAlignment = TextAlignment.Center,
            VerticalAlignment = VerticalAlignment.Center,
            Padding = new Thickness(0, size * 0.1, 0, 0),
        };
}
