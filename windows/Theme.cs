using System.Windows;
using System.Windows.Media;
using Microsoft.Win32;

namespace Wasilah;

record Palette(Brush Background, Brush Text, Brush Dim, Brush Selection, Brush SelectionText, bool Dark);

static class Theme
{
    static Brush Solid(byte red, byte green, byte blue)
    {
        var brush = new SolidColorBrush(Color.FromRgb(red, green, blue));
        brush.Freeze();
        return brush;
    }

    static bool SystemDark()
    {
        //Windows keeps the apps' light or dark choice in the registry
        using var key = Registry.CurrentUser.OpenSubKey(@"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize");
        return key?.GetValue("AppsUseLightTheme") is int light && light == 0;
    }

    public static Palette For(string setting)
    {
        var dark = setting switch { "dark" => true, "light" => false, _ => SystemDark() };
        var selection = Solid(SystemColors.HighlightColor.R, SystemColors.HighlightColor.G, SystemColors.HighlightColor.B);
        var selectionText = Solid(SystemColors.HighlightTextColor.R, SystemColors.HighlightTextColor.G, SystemColors.HighlightTextColor.B);
        return dark
            ? new Palette(Solid(0x2B, 0x2B, 0x2B), Solid(0xF2, 0xF2, 0xF2), Solid(0xB8, 0xB8, 0xB8), selection, selectionText, true)
            : new Palette(Solid(0xF6, 0xF5, 0xF4), Solid(0x24, 0x24, 0x24), Solid(0x6E, 0x6E, 0x6E), selection, selectionText, false);
    }
}
