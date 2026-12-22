using System;
using System.Linq;
using System.Threading;
using System.Windows;
using System.Windows.Interop;
using System.Windows.Threading;
using uniffi.wasilah_bridge;

namespace Wasilah;

class Events : Listener
{
    //the bridge calls these from its own threads, so each one moves to the window's thread
    public Action OnChanged = () => { };
    public Action<string, string> OnNotify = (_, _) => { };
    public Action OnHotkeysChanged = () => { };
    readonly Dispatcher dispatcher = Dispatcher.CurrentDispatcher;

    public void Changed() => dispatcher.BeginInvoke(() => OnChanged());
    public void Notify(string summary, string body) => dispatcher.BeginInvoke(() => OnNotify(summary, body));
    public void HotkeysChanged() => dispatcher.BeginInvoke(() => OnHotkeysChanged());
}

class Host
{
    readonly Launcher launcher;
    readonly Wording wording = WasilahBridgeMethods.Wording();
    readonly LauncherWindow window;
    readonly System.Windows.Forms.NotifyIcon tray;
    readonly HwndSource messages;
    PreferencesWindow? preferences;
    int hotkeys;

    public Host(bool? show)
    {
        var events = new Events();
        tray = new System.Windows.Forms.NotifyIcon { Text = "Wasilah", Icon = System.Drawing.Icon.ExtractAssociatedIcon(Environment.ProcessPath!), Visible = true };
        events.OnNotify = Notify;
        launcher = new Launcher(events);
        window = new LauncherWindow(launcher, wording, Apply, OpenPreferences);
        events.OnChanged = () => { if (window.Shown) window.Render(); };
        messages = new HwndSource(new HwndSourceParameters("Wasilah messages") { Width = 0, Height = 0, WindowStyle = 0 });
        messages.AddHook(Hook);
        Native.AddClipboardFormatListener(messages.Handle);
        events.OnHotkeysChanged = RegisterHotkeys;
        RegisterHotkeys();
        var menu = new System.Windows.Forms.ContextMenuStrip();
        menu.Items.Add(wording.TrayShow, null, (_, _) => Toggle());
        menu.Items.Add(wording.Preferences, null, (_, _) => OpenPreferences());
        menu.Items.Add(wording.TrayQuit, null, (_, _) => Quit());
        tray.ContextMenuStrip = menu;
        tray.MouseClick += (_, click) => { if (click.Button == System.Windows.Forms.MouseButtons.Left) Toggle(); };
        if (show ?? launcher.Setting("show-on-startup") is SettingValue.Flag { Value: true })
            window.ShowLauncher();
    }

    IntPtr Hook(IntPtr handle, int message, IntPtr wParam, IntPtr lParam, ref bool handled)
    {
        if (message == Native.WM_HOTKEY)
        {
            Toggle();
            handled = true;
        }
        else if (message == Native.WM_CLIPBOARDUPDATE)
        {
            //feeds the clipboard history; another program may still hold the clipboard, which makes reading it fail
            try
            {
                if (Clipboard.ContainsText())
                    launcher.Copied(Clipboard.GetText());
            }
            catch (Exception) { }
        }
        return IntPtr.Zero;
    }

    void RegisterHotkeys()
    {
        //registers each activate shortcut, and says which ones another program already holds
        foreach (var id in Enumerable.Range(1, hotkeys))
            Native.UnregisterHotKey(messages.Handle, id);
        var wanted = launcher.Hotkeys();
        var names = launcher.HotkeyNames();
        hotkeys = wanted.Length;
        var taken = wanted.Select((hotkey, index) => (hotkey, index)).Where(item =>
        {
            var (modifiers, key) = Native.Hotkey(item.hotkey);
            return key == 0 || !Native.RegisterHotKey(messages.Handle, item.index + 1, modifiers, key);
        }).Select(item => names[item.index]).ToArray();
        if (taken.Length > 0)
            Notify(wording.ShortcutTaken, wording.ShortcutTakenBody.Replace("{shortcuts}", string.Join(", ", taken)));
    }

    void Notify(string summary, string body) => tray.ShowBalloonTip(8000, summary, body, System.Windows.Forms.ToolTipIcon.None);

    public void Toggle()
    {
        if (window.Shown)
            window.HideLauncher();
        else
            window.ShowLauncher();
    }

    void Apply(Effect[] effects)
    {
        foreach (var effect in effects)
        {
            switch (effect)
            {
                case Effect.Hide:
                    window.HideLauncher();
                    break;
                case Effect.Quit:
                    Quit();
                    break;
                case Effect.Copy copy:
                    try { Clipboard.SetText(copy.Text); } catch (Exception) { }
                    break;
                case Effect.Paste:
                    if (Clipboard.ContainsText())
                        Apply(launcher.TypeText(Clipboard.GetText()));
                    break;
                case Effect.Preferences:
                    OpenPreferences();
                    break;
                case Effect.Output output:
                    OutputWindow.Open(output, wording, Notify);
                    break;
            }
        }
    }

    void OpenPreferences()
    {
        //the launcher hides first so it cannot sit over the preferences
        window.HideLauncher();
        if (launcher.Setting("settings-window") is SettingValue.Flag { Value: false })
        {
            if (launcher.OpenSettingsFile() is { } problem)
                Notify(wording.SettingsNotOpened, problem);
            return;
        }
        preferences?.Close();
        preferences = new PreferencesWindow(launcher, wording, Notify);
        preferences.Show();
        preferences.Activate();
    }

    void Quit()
    {
        tray.Visible = false;
        tray.Dispose();
        Application.Current.Shutdown();
    }
}

static class Program
{
    const string Toggle = @"Local\WasilahToggle";

    static int Print(string[] args, string? unknown)
    {
        //answers an option that prints; a WinExe has no console of its own, so it writes to the one it was started from
        Native.AttachConsole(-1);
        var has = (string flag) => args.Contains(flag);
        if (has("--help") || has("-h"))
            Console.WriteLine(WasilahBridgeMethods.Help());
        else if (has("--version"))
            Console.WriteLine("wasilah " + WasilahBridgeMethods.Version());
        else if (has("--default-settings"))
            Console.Write(WasilahBridgeMethods.DefaultSettings());
        else if (has("--default-keymap"))
            Console.Write(WasilahBridgeMethods.DefaultKeymap());
        else if (has("--check-keymap"))
        {
            var check = WasilahBridgeMethods.CheckKeymap();
            (check.Problems ? Console.Error : Console.Out).WriteLine(check.Message);
            return check.Problems ? 1 : 0;
        }
        else
        {
            Console.Error.WriteLine($"wasilah: unknown option {unknown}\n\n{WasilahBridgeMethods.Help()}");
            return 2;
        }
        return 0;
    }

    [STAThread]
    static int Main(string[] args)
    {
        var printing = new[] { "--help", "-h", "--version", "--default-settings", "--default-keymap", "--check-keymap" };
        var unknown = args.FirstOrDefault(arg => !printing.Contains(arg) && arg is not ("--show" or "--no-show"));
        if (unknown != null || args.Any(printing.Contains))
            return Print(args, unknown);
        //a second launch toggles the running copy's window and exits
        using var signal = new EventWaitHandle(false, EventResetMode.AutoReset, Toggle, out var created);
        if (!created)
        {
            signal.Set();
            return 0;
        }
        var app = new Application { ShutdownMode = ShutdownMode.OnExplicitShutdown };
        bool? show = args.Contains("--show") ? true : args.Contains("--no-show") ? false : null;
        var host = new Host(show);
        ThreadPool.RegisterWaitForSingleObject(signal, (_, _) => app.Dispatcher.BeginInvoke(host.Toggle), null, Timeout.Infinite, false);
        return app.Run();
    }
}
