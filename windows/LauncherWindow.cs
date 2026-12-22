using System;
using System.Linq;
using System.Windows;
using System.Windows.Controls;
using System.Windows.Documents;
using System.Windows.Input;
using System.Windows.Interop;
using System.Windows.Media;
using System.Windows.Media.Effects;
using System.Windows.Threading;
using uniffi.wasilah_bridge;
using Effect = uniffi.wasilah_bridge.Effect;
using Span = uniffi.wasilah_bridge.Span;

namespace Wasilah;

class LauncherWindow : Window
{
    const double PanelWidth = 640;
    const double Shadow = 24;

    readonly Launcher launcher;
    readonly Action<Effect[]> apply;
    readonly Action openPreferences;
    readonly Border panel = new() { Width = PanelWidth, CornerRadius = new CornerRadius(12), BorderThickness = new Thickness(1), Padding = new Thickness(14, 10, 14, 12), Margin = new Thickness(Shadow) };
    readonly TextBox typed = new() { FontSize = 14.5, VerticalAlignment = VerticalAlignment.Center, BorderThickness = new Thickness(0), Background = Brushes.Transparent, Padding = new Thickness(0), IsUndoEnabled = false };
    readonly TextBlock placeholder = new() { FontSize = 14.5, TextTrimming = TextTrimming.CharacterEllipsis, VerticalAlignment = VerticalAlignment.Center, IsHitTestVisible = false, Margin = new Thickness(2, 0, 0, 0) };
    readonly Button menu = new() { Content = "", FontFamily = new FontFamily("Segoe Fluent Icons, Segoe MDL2 Assets"), Width = 28, Height = 28, BorderThickness = new Thickness(0), Background = Brushes.Transparent, Focusable = false };
    readonly DockPanel field = new() { Margin = new Thickness(0, 6, 0, 2) };
    readonly ContentControl fieldIcon = new() { Width = 48, Height = 48, Margin = new Thickness(0, 0, 12, 0) };
    readonly TextBlock fieldTitle = new() { FontSize = 26, VerticalAlignment = VerticalAlignment.Center };
    readonly ScrollViewer fieldScroll = new() { HorizontalScrollBarVisibility = ScrollBarVisibility.Hidden, VerticalScrollBarVisibility = ScrollBarVisibility.Disabled };
    readonly DockPanel description = new();
    readonly TextBlock detail = new() { FontSize = 12, TextTrimming = TextTrimming.CharacterEllipsis };
    readonly TextBlock action = new() { FontSize = 12, Margin = new Thickness(12, 0, 0, 0) };
    readonly StackPanel list = new() { Margin = new Thickness(0, 4, 0, 0) };
    readonly TextBlock status = new() { FontSize = 12, Margin = new Thickness(0, 4, 0, 0) };
    readonly TextBlock footer = new() { FontSize = 12 };
    readonly DispatcherTimer slide = new() { Interval = TimeSpan.FromMilliseconds(40) };
    double slideStep = 2;
    Palette palette = Theme.For("system");
    Row[]? drawnRows;
    string drawnTheme = "";
    //set while the window updates the text field, so its own changes are not read back
    bool syncing;
    //the monitor's working area in device pixels, and the panel's top in device pixels, while shown
    System.Drawing.Rectangle area;
    double top;

    public bool Shown { get; private set; }

    public LauncherWindow(Launcher launcher, Wording wording, Action<Effect[]> apply, Action openPreferences)
    {
        this.launcher = launcher;
        this.apply = apply;
        this.openPreferences = openPreferences;
        Title = "Wasilah";
        WindowStyle = WindowStyle.None;
        AllowsTransparency = true;
        Background = Brushes.Transparent;
        ResizeMode = ResizeMode.NoResize;
        Topmost = true;
        ShowInTaskbar = false;
        SizeToContent = SizeToContent.WidthAndHeight;
        panel.Effect = new DropShadowEffect { BlurRadius = 20, ShadowDepth = 6, Direction = 270, Opacity = 0.45 };
        menu.ToolTip = wording.Menu;
        var preferences = new MenuItem { Header = wording.Preferences };
        preferences.Click += (_, _) => openPreferences();
        menu.ContextMenu = new ContextMenu { Items = { preferences } };
        menu.Click += (_, _) => { menu.ContextMenu.PlacementTarget = menu; menu.ContextMenu.IsOpen = true; };
        typed.ContextMenu = new ContextMenu { Items = { new MenuItem { Command = ApplicationCommands.Cut }, new MenuItem { Command = ApplicationCommands.Copy }, new MenuItem { Command = ApplicationCommands.Paste } } };
        typed.TextChanged += (_, _) => FieldChanged();
        typed.SelectionChanged += (_, _) => FieldChanged();
        var header = new DockPanel();
        DockPanel.SetDock(menu, Dock.Right);
        header.Children.Add(menu);
        header.Children.Add(new Grid { Children = { placeholder, typed } });
        fieldScroll.Content = fieldTitle;
        DockPanel.SetDock(fieldIcon, Dock.Left);
        field.Children.Add(fieldIcon);
        field.Children.Add(fieldScroll);
        DockPanel.SetDock(action, Dock.Right);
        description.Children.Add(action);
        description.Children.Add(detail);
        panel.Child = new StackPanel { Children = { header, field, description, list, status, footer } };
        Content = panel;
        slide.Tick += (_, _) => Slide();
        Deactivated += (_, _) =>
        {
            //losing the focus means the user clicked elsewhere, unless one of the launcher's own menus took it
            if (Shown && !MenuOpen)
                HideLauncher();
        };
        Closing += (_, closing) =>
        {
            //a window manager closing the window hides it as Escape would
            closing.Cancel = true;
            HideLauncher();
        };
        SizeChanged += (_, _) => KeepOnMonitor();
        PreviewKeyDown += (_, pressed) =>
        {
            //keys go to the bridge as the raw key messages behind them, so shortcuts and typing follow the keymap file and the text field never edits itself; an open menu keeps its own keys
            if (MenuOpen)
                return;
            var message = ComponentDispatcher.CurrentKeyboardMessage;
            if (message.message is Native.WM_KEYDOWN or Native.WM_SYSKEYDOWN && !Native.IsModifier((uint)message.wParam.ToInt64()))
            {
                apply(launcher.Key(Native.Key(message.wParam, message.lParam)));
                Render();
            }
            pressed.Handled = true;
        };
        PreviewTextInput += (_, typing) => typing.Handled = !MenuOpen;
    }

    bool MenuOpen => menu.ContextMenu?.IsOpen == true || typed.ContextMenu?.IsOpen == true;

    void FieldChanged()
    {
        //the mouse or the field's menu changed the text, selection, or cursor
        if (syncing)
            return;
        var cursor = typed.CaretIndex;
        var anchor = cursor == typed.SelectionStart ? typed.SelectionStart + typed.SelectionLength : typed.SelectionStart;
        apply(launcher.Edited(typed.Text, (uint)anchor, (uint)cursor));
        Render();
    }

    static bool SameRows(Row[]? drawn, Row[]? rows) =>
        drawn == null ? rows == null : rows != null && drawn.Length == rows.Length && drawn.Zip(rows).All(pair => pair.First with { Spans = [] } == pair.Second with { Spans = [] } && pair.First.Spans.SequenceEqual(pair.Second.Spans));

    static TextBlock Spans(TextBlock block, string title, Span[] spans)
    {
        //underlines the matched characters; span positions count UTF-16 units, as C# strings do
        block.Inlines.Clear();
        var at = 0;
        foreach (var span in spans)
        {
            int start = Math.Clamp((int)span.Start, at, title.Length), end = Math.Clamp((int)span.End, start, title.Length);
            block.Inlines.Add(new Run(title[at..start]));
            block.Inlines.Add(new Underline(new Run(title[start..end])));
            at = end;
        }
        block.Inlines.Add(new Run(title[at..]));
        return block;
    }

    UIElement RowElement(Row row, int index)
    {
        var foreground = row.Selected ? palette.SelectionText : palette.Text;
        var dim = row.Selected ? palette.SelectionText : palette.Dim;
        var texts = new StackPanel { VerticalAlignment = VerticalAlignment.Center };
        texts.Children.Add(Spans(new TextBlock { FontSize = 14, Foreground = foreground, TextTrimming = TextTrimming.CharacterEllipsis }, row.Title, row.Spans));
        if (row.Detail.Length > 0)
            texts.Children.Add(new TextBlock { Text = row.Detail, FontSize = 12, Foreground = dim, Opacity = row.Selected ? 0.9 : 1, TextTrimming = TextTrimming.CharacterEllipsis });
        var icon = Icons.For(row.Icon, 32, foreground);
        ((FrameworkElement)icon).Margin = new Thickness(0, 0, 10, 0);
        var line = new DockPanel();
        DockPanel.SetDock(icon, Dock.Left);
        var label = new TextBlock { Text = row.Action, FontSize = 12, Foreground = dim, VerticalAlignment = VerticalAlignment.Center };
        DockPanel.SetDock(label, Dock.Right);
        line.Children.Add(icon);
        line.Children.Add(label);
        line.Children.Add(texts);
        var border = new Border { Child = line, CornerRadius = new CornerRadius(6), Padding = new Thickness(6, 4, 6, 4), Background = row.Selected ? palette.Selection : Brushes.Transparent };
        border.MouseLeftButtonUp += (_, _) =>
        {
            apply(launcher.Click((uint)index));
            Render();
        };
        return border;
    }

    public void Render()
    {
        var view = launcher.View();
        palette = Theme.For(view.Theme);
        panel.Background = palette.Background;
        panel.BorderBrush = palette.Text;
        menu.Foreground = palette.Text;
        var empty = view.Typed.Length == 0;
        syncing = true;
        if (typed.Text != view.Typed)
            typed.Text = view.Typed;
        var (from, to) = view.Selection.Start == view.Selection.End ? (view.Cursor, view.Cursor) : (view.Selection.Start, view.Selection.End);
        typed.Select(Math.Min((int)from, typed.Text.Length), Math.Max(0, Math.Min((int)to, typed.Text.Length) - (int)from));
        syncing = false;
        typed.Foreground = typed.CaretBrush = placeholder.Foreground = palette.Text;
        typed.SelectionBrush = palette.Selection;
        placeholder.Text = view.Placeholder;
        placeholder.Visibility = empty ? Visibility.Visible : Visibility.Hidden;
        placeholder.Opacity = palette.Dark ? 0.8 : 0.55;
        placeholder.FontWeight = palette.Dark ? FontWeights.SemiBold : FontWeights.Normal;
        var compact = view.Rows == null && !(view.AutoShowList && empty);
        field.Visibility = compact ? Visibility.Visible : Visibility.Collapsed;
        description.Visibility = compact && view.ExtendedInfo ? Visibility.Visible : Visibility.Collapsed;
        fieldTitle.Foreground = palette.Text;
        detail.Foreground = action.Foreground = status.Foreground = footer.Foreground = palette.Dim;
        if (view.Field is { } focused)
        {
            Spans(fieldTitle, focused.Title, focused.Spans);
            fieldIcon.Content = Icons.For(focused.Icon, 48, palette.Text);
            detail.Text = focused.Detail;
            action.Text = focused.Action;
        }
        else
        {
            fieldTitle.Inlines.Clear();
            fieldIcon.Content = null;
            detail.Text = action.Text = "";
        }
        //rows are rebuilt only when they change, so a row under the pointer stays put between press and release
        if (view.Theme != drawnTheme || !SameRows(drawnRows, view.Rows))
        {
            list.Children.Clear();
            foreach (var (row, index) in (view.Rows ?? Array.Empty<Row>()).Select((row, index) => (row, index)))
                list.Children.Add(RowElement(row, index));
            drawnRows = view.Rows;
            drawnTheme = view.Theme;
        }
        list.Visibility = view.Rows is { Length: > 0 } ? Visibility.Visible : Visibility.Collapsed;
        status.Text = view.Status;
        footer.Text = view.Footer;
        status.Visibility = view.Rows != null && view.Status.Length > 0 ? Visibility.Visible : Visibility.Collapsed;
        footer.Visibility = view.Rows != null && view.Footer.Length > 0 ? Visibility.Visible : Visibility.Collapsed;
        if (view.Animation && Shown) slide.Start(); else slide.Stop();
    }

    void Slide()
    {
        //moves a title too long for the field back and forth
        var limit = fieldScroll.ScrollableWidth;
        var next = Math.Clamp(fieldScroll.HorizontalOffset + slideStep, 0, Math.Max(limit, 0));
        if (next <= 0 || next >= limit)
            slideStep = next <= 0 ? 2 : -2;
        fieldScroll.ScrollToHorizontalOffset(next);
    }

    double Scale() => PresentationSource.FromVisual(this)?.CompositionTarget.TransformToDevice.M11 ?? 1;

    void KeepOnMonitor()
    {
        //keeps the panel's top where it opened, and the whole panel on the monitor as the list grows
        if (!Shown)
            return;
        var scale = Scale();
        var height = (ActualHeight - 2 * Shadow) * scale;
        var y = Math.Max(area.Top, Math.Min(top, area.Bottom - height));
        Top = y / scale - Shadow;
    }

    public void ShowLauncher()
    {
        Native.GetCursorPos(out var cursor);
        area = System.Windows.Forms.Screen.FromPoint(new System.Drawing.Point(cursor.X, cursor.Y)).WorkingArea;
        Shown = true;
        Render();
        Show();
        UpdateLayout();
        var scale = Scale();
        var place = launcher.Position(area.X, area.Y, area.Width, area.Height, (int)(PanelWidth * scale), (int)((ActualHeight - 2 * Shadow) * scale));
        top = place.Y;
        Left = place.X / scale - Shadow;
        Top = place.Y / scale - Shadow;
        Activate();
        Native.SetForegroundWindow(new WindowInteropHelper(this).Handle);
        Keyboard.Focus(typed);
    }

    public void HideLauncher()
    {
        //hiding clears the query and selection, so the window always opens empty
        Shown = false;
        slide.Stop();
        Hide();
        launcher.Reset();
    }
}
