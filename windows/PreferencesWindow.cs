using System;
using System.Linq;
using System.Windows;
using System.Windows.Controls;
using System.Windows.Input;
using System.Windows.Interop;
using System.Windows.Media;
using uniffi.wasilah_bridge;

namespace Wasilah;

class PreferencesWindow : Window
{
    readonly Launcher launcher;
    readonly Wording wording;
    readonly Action<string, string> notify;
    readonly StackPanel shortcuts = new();
    //the action whose key is being recorded, and the key it replaces
    (string action, string? old)? recording;

    public PreferencesWindow(Launcher launcher, Wording wording, Action<string, string> notify)
    {
        this.launcher = launcher;
        this.wording = wording;
        this.notify = notify;
        Title = wording.PreferencesTitle;
        Width = 640;
        Height = 680;
        WindowStartupLocation = WindowStartupLocation.CenterScreen;
        Content = new TabControl
        {
            Items =
            {
                new TabItem { Header = wording.General, Content = Scrolling(General()) },
                new TabItem { Header = wording.Plugins, Content = Scrolling(Plugins()) },
            },
        };
        SourceInitialized += (_, _) => HwndSource.FromHwnd(new WindowInteropHelper(this).Handle).AddHook(Hook);
    }

    static ScrollViewer Scrolling(UIElement content) => new() { Content = content, VerticalScrollBarVisibility = ScrollBarVisibility.Auto, Padding = new Thickness(16) };

    void Saved(string? problem, string summary)
    {
        if (problem != null)
            notify(summary, problem);
    }

    CheckBox SettingCheck(string text, string key)
    {
        var box = new CheckBox { Content = text, IsChecked = launcher.Setting(key) is SettingValue.Flag { Value: true }, Margin = new Thickness(0, 3, 0, 3) };
        box.Click += (_, _) => Saved(launcher.SetSetting(key, new SettingValue.Flag(box.IsChecked == true)), wording.SettingNotSaved);
        return box;
    }

    UIElement General()
    {
        var page = new StackPanel();
        var login = new CheckBox { Content = wording.Login, IsChecked = Startup.Enabled(), Margin = new Thickness(0, 3, 0, 3) };
        login.Click += (_, _) =>
        {
            var problem = Startup.Set(login.IsChecked == true);
            if (problem != null)
                notify(wording.LoginNotChanged, problem);
        };
        page.Children.Add(login);
        foreach (var (text, key) in new[] { (wording.ShowOnStartup, "show-on-startup"), (wording.SettingsWindow, "settings-window"), (wording.AutoShowList, "auto-show-list"), (wording.Fuzzy, "fuzzy-matching"), (wording.Initials, "initial-matching") })
            page.Children.Add(SettingCheck(text, key));
        page.Children.Add(new TextBlock { Text = wording.Shortcuts, FontWeight = FontWeights.Bold, Margin = new Thickness(0, 12, 0, 2) });
        page.Children.Add(new TextBlock { Text = wording.ShortcutsHelp, TextWrapping = TextWrapping.Wrap, Margin = new Thickness(0, 0, 0, 6) });
        page.Children.Add(shortcuts);
        FillShortcuts();
        return page;
    }

    void FillShortcuts()
    {
        //one row per action with a button per key; clicking a button records its replacement
        shortcuts.Children.Clear();
        foreach (var row in launcher.Shortcuts())
        {
            var line = new DockPanel { Margin = new Thickness(0, 2, 0, 2) };
            var buttons = new StackPanel { Orientation = Orientation.Horizontal };
            DockPanel.SetDock(buttons, Dock.Right);
            foreach (var combo in row.Combos.Length > 0 ? row.Combos.Select(combo => (string?)combo) : new string?[] { null })
            {
                var active = recording is { } edit && edit.action == row.Action && edit.old == combo;
                var button = new Button { Content = active ? wording.Recording : combo ?? wording.NoShortcut, Margin = new Thickness(6, 0, 0, 0), Padding = new Thickness(10, 3, 10, 3), Focusable = false };
                button.Click += (_, _) =>
                {
                    recording = (row.Action, combo);
                    FillShortcuts();
                };
                buttons.Children.Add(button);
            }
            line.Children.Add(buttons);
            line.Children.Add(new TextBlock { Text = row.Label, VerticalAlignment = VerticalAlignment.Center });
            shortcuts.Children.Add(line);
        }
    }

    IntPtr Hook(IntPtr window, int message, IntPtr wParam, IntPtr lParam, ref bool handled)
    {
        //Escape cancels a recording, or closes the window when nothing is being recorded
        var key = (uint)wParam.ToInt64();
        if (message is not (Native.WM_KEYDOWN or Native.WM_SYSKEYDOWN) || Native.IsModifier(key))
            return IntPtr.Zero;
        var plain = Keyboard.Modifiers == ModifierKeys.None;
        if (recording is not { } edit)
        {
            if (key == 0x1B && plain)
            {
                Close();
                handled = true;
            }
            return IntPtr.Zero;
        }
        if (!(key == 0x1B && plain))
        {
            var remove = key is 0x08 or 0x2E && plain;
            Saved(launcher.Rebind(edit.action, edit.old, remove ? null : Native.Key(wParam, lParam)), wording.ShortcutNotSaved);
        }
        recording = null;
        FillShortcuts();
        handled = true;
        return IntPtr.Zero;
    }

    UIElement Plugins()
    {
        var page = new StackPanel();
        foreach (var plugin in launcher.Plugins())
        {
            var tile = new DockPanel { Margin = new Thickness(0, 4, 0, 8) };
            var icon = Icons.Glyph(plugin.Icon, 32, SystemColors.ControlTextBrush);
            ((FrameworkElement)icon).Margin = new Thickness(0, 0, 12, 0);
            ((FrameworkElement)icon).VerticalAlignment = VerticalAlignment.Top;
            DockPanel.SetDock(icon, Dock.Left);
            tile.Children.Add(icon);
            var toggle = new CheckBox { IsChecked = plugin.Enabled && !plugin.Unavailable, IsEnabled = !plugin.Unavailable, VerticalAlignment = VerticalAlignment.Center, ToolTip = wording.SwitchTooltip.Replace("{plugin}", plugin.Name), Margin = new Thickness(12, 0, 0, 0) };
            toggle.Click += (_, _) => Saved(launcher.SetPluginEnabled(plugin.Id, toggle.IsChecked == true), wording.SettingNotSaved);
            DockPanel.SetDock(toggle, Dock.Right);
            tile.Children.Add(toggle);
            if (plugin.Settings.Length > 0)
            {
                var configure = new Button { Content = wording.Configure, Padding = new Thickness(10, 3, 10, 3), VerticalAlignment = VerticalAlignment.Center };
                configure.Click += (_, _) => new ConfigureWindow(launcher, wording, plugin, notify) { Owner = this }.ShowDialog();
                DockPanel.SetDock(configure, Dock.Right);
                tile.Children.Add(configure);
            }
            var texts = new StackPanel();
            var name = new TextBlock();
            name.Inlines.Add(new System.Windows.Documents.Bold(new System.Windows.Documents.Run(plugin.Name)));
            name.Inlines.Add(new System.Windows.Documents.Run("  " + plugin.Id) { FontSize = 11, Foreground = Brushes.Gray });
            texts.Children.Add(name);
            texts.Children.Add(new TextBlock { Text = plugin.Description, TextWrapping = TextWrapping.Wrap });
            if (plugin.Missing is { } program)
                texts.Children.Add(new TextBlock { Text = wording.Unavailable.Replace("{program}", program), Foreground = Brushes.Gray, TextWrapping = TextWrapping.Wrap });
            tile.Children.Add(texts);
            page.Children.Add(tile);
        }
        return page;
    }
}

class ConfigureWindow : Window
{
    public ConfigureWindow(Launcher launcher, Wording wording, PluginInfo plugin, Action<string, string> notify)
    {
        //one editor per setting, each saving as it changes
        Title = wording.ConfigTitle.Replace("{plugin}", plugin.Name);
        Width = 460;
        SizeToContent = SizeToContent.Height;
        ResizeMode = ResizeMode.NoResize;
        WindowStartupLocation = WindowStartupLocation.CenterOwner;
        var page = new StackPanel { Margin = new Thickness(16) };
        void Save(string key, SettingValue value)
        {
            if (launcher.SetSetting(key, value) is { } problem)
                notify(wording.SettingNotSaved, problem);
        }
        foreach (var setting in plugin.Settings)
        {
            switch (launcher.Setting(setting.Key))
            {
                case SettingValue.Flag flag:
                    var box = new CheckBox { Content = setting.Label, IsChecked = flag.Value, Margin = new Thickness(0, 4, 0, 4) };
                    box.Click += (_, _) => Save(setting.Key, new SettingValue.Flag(box.IsChecked == true));
                    page.Children.Add(box);
                    break;
                case SettingValue.Number number:
                    var line = new DockPanel { Margin = new Thickness(0, 4, 0, 4) };
                    var entry = new TextBox { Text = number.Value.ToString(), Width = 100 };
                    entry.TextChanged += (_, _) =>
                    {
                        if (long.TryParse(entry.Text, out var value) && value >= 0)
                            Save(setting.Key, new SettingValue.Number(value));
                    };
                    DockPanel.SetDock(entry, Dock.Right);
                    line.Children.Add(entry);
                    line.Children.Add(new TextBlock { Text = setting.Label, VerticalAlignment = VerticalAlignment.Center });
                    page.Children.Add(line);
                    break;
                case SettingValue.List values:
                    page.Children.Add(new TextBlock { Text = setting.Label, Margin = new Thickness(0, 6, 0, 2) });
                    var lines = new TextBox { Text = string.Join("\r\n", values.Values), AcceptsReturn = true, Height = 90, FontFamily = new FontFamily("Consolas"), VerticalScrollBarVisibility = ScrollBarVisibility.Auto };
                    lines.TextChanged += (_, _) => Save(setting.Key, new SettingValue.List(lines.Text.Replace("\r\n", "\n").Split('\n').Select(item => item.Trim()).Where(item => item.Length > 0).ToArray()));
                    page.Children.Add(lines);
                    break;
            }
        }
        Content = page;
        PreviewKeyDown += (_, key) =>
        {
            if (key.Key == Key.Escape)
                Close();
        };
    }
}
