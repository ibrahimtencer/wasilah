using System;
using System.Diagnostics;
using System.IO;
using System.Linq;
using System.Text;
using System.Threading.Tasks;
using System.Windows;
using System.Windows.Controls;
using System.Windows.Input;
using System.Windows.Media;
using uniffi.wasilah_bridge;

namespace Wasilah;

class OutputWindow : Window
{
    //output past this many characters is read but not shown
    const int Limit = 2 << 20;

    readonly Process process;
    readonly Wording wording;
    readonly TextBox view = new() { IsReadOnly = true, FontFamily = new FontFamily("Consolas"), FontSize = 13, TextWrapping = TextWrapping.Wrap, VerticalScrollBarVisibility = ScrollBarVisibility.Auto, BorderThickness = new Thickness(0), Padding = new Thickness(8, 6, 8, 6) };
    readonly TextBlock status = new() { Margin = new Thickness(10, 6, 10, 8), TextTrimming = TextTrimming.CharacterEllipsis, Foreground = Brushes.Gray };
    int shown;
    bool done;

    public static void Open(Effect.Output output, Wording wording, Action<string, string> notify)
    {
        //runs the command and shows what it prints in a small window; closing the window stops the command and everything it started
        var start = new ProcessStartInfo(output.Arguments[0]) { WorkingDirectory = Directory.Exists(output.Directory) ? output.Directory : "", RedirectStandardOutput = true, RedirectStandardError = true, UseShellExecute = false, CreateNoWindow = true, StandardOutputEncoding = Encoding.UTF8, StandardErrorEncoding = Encoding.UTF8 };
        foreach (var argument in output.Arguments.Skip(1))
            start.ArgumentList.Add(argument);
        var process = new Process { StartInfo = start };
        try
        {
            process.Start();
        }
        catch (Exception error)
        {
            notify(wording.OutputNotStarted, error.Message);
            return;
        }
        var window = new OutputWindow(process, output.Title, wording);
        window.Show();
        window.Activate();
        window.Run();
    }

    OutputWindow(Process process, string title, Wording wording)
    {
        this.process = process;
        this.wording = wording;
        Title = title;
        Width = 720;
        Height = 420;
        //CenterScreen centers on the monitor under the pointer
        WindowStartupLocation = WindowStartupLocation.CenterScreen;
        status.Text = wording.OutputRunning;
        var content = new DockPanel();
        DockPanel.SetDock(status, Dock.Bottom);
        content.Children.Add(status);
        content.Children.Add(view);
        Content = content;
        PreviewKeyDown += (_, pressed) =>
        {
            if (pressed.Key == Key.Escape)
            {
                Close();
                pressed.Handled = true;
            }
        };
        Closing += (_, _) =>
        {
            if (done)
                return;
            try { process.Kill(entireProcessTree: true); } catch (Exception) { }
        };
    }

    async void Run()
    {
        //stdout and stderr arrive in separate pipes, so their lines are merged in the order they arrive
        await Task.WhenAll(Read(process.StandardOutput.BaseStream), Read(process.StandardError.BaseStream));
        await process.WaitForExitAsync();
        done = true;
        status.Text = process.ExitCode != 0 ? wording.OutputFailed.Replace("{status}", process.ExitCode.ToString()) : shown == 0 ? wording.OutputEmpty : wording.OutputFinished;
    }

    async Task Read(Stream stream)
    {
        //decodes as it reads, holding back a character cut off at the end of a read
        var decoder = Encoding.UTF8.GetDecoder();
        var bytes = new byte[1 << 16];
        var chars = new char[Encoding.UTF8.GetMaxCharCount(bytes.Length)];
        int count;
        while ((count = await stream.ReadAsync(bytes)) > 0)
            Append(new string(chars, 0, decoder.GetChars(bytes, 0, count, chars, 0)));
    }

    void Append(string text)
    {
        //follows the end unless the user scrolled up
        var following = view.VerticalOffset + view.ViewportHeight >= view.ExtentHeight - 1;
        if (shown + text.Length <= Limit)
            view.AppendText(text);
        else if (shown <= Limit)
            view.AppendText(wording.OutputCut);
        shown += text.Length;
        if (following)
            view.ScrollToEnd();
    }
}
