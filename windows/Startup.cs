using System;
using Microsoft.Win32;

namespace Wasilah;

static class Startup
{
    const string RunKey = @"Software\Microsoft\Windows\CurrentVersion\Run";

    public static bool Enabled()
    {
        using var key = Registry.CurrentUser.OpenSubKey(RunKey);
        return key?.GetValue("Wasilah") != null;
    }

    public static string? Set(bool on)
    {
        //startup on login is the current user's Run key, which starts Wasilah hidden
        try
        {
            using var key = Registry.CurrentUser.CreateSubKey(RunKey);
            if (on)
                key.SetValue("Wasilah", $"\"{Environment.ProcessPath}\" --no-show");
            else
                key.DeleteValue("Wasilah", false);
            return null;
        }
        catch (Exception error)
        {
            return error.Message;
        }
    }
}
