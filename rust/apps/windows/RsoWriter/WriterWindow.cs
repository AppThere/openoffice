using AppThere.Rso.Ffi;
using AppThere.Rso.Shell;
using Microsoft.UI.Windowing;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Automation;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Controls.Primitives;
using Microsoft.UI.Xaml.Input;
using Microsoft.UI.Xaml.Media;
using Windows.Storage.Pickers;
using Windows.System;
using WinRT.Interop;

namespace AppThere.Rso.Writer;

/// One document's window: menu bar, toolbars, the pages and a status bar, laid out as the GTK
/// app's `WriterWindow`. The menus and toolbars come from the UI model through rso-ffi.
public sealed class WriterWindow : Window, IShellHost
{
    readonly WriterSession session;
    readonly DocumentCanvas canvas;
    readonly Dictionary<string, List<Control>> controls = new(StringComparer.Ordinal);
    readonly TextBox styleBox = new() { Width = 150, PlaceholderText = "Style" };
    readonly TextBox fontBox = new() { Width = 170, PlaceholderText = "Font" };
    readonly NumberBox sizeBox = new()
    {
        Width = 90,
        Minimum = 2,
        Maximum = 999,
        SmallChange = 0.5,
        SpinButtonPlacementMode = NumberBoxSpinButtonPlacementMode.Compact,
    };
    readonly TextBlock pageText = new();
    readonly TextBlock wordsText = new();
    readonly TextBlock zoomText = new();
    readonly Grid statusBar = new() { Padding = new Thickness(12, 4, 12, 4), ColumnSpacing = 18 };
    readonly InfoBar messageBar = new() { Severity = InfoBarSeverity.Warning, IsOpen = false };
    readonly List<string> messages = [];
    readonly MenuBar menuBar;
    bool filling;
    bool closeConfirmed;

    public WriterWindow(Document document)
    {
        session = new WriterSession(document, this);
        canvas = new DocumentCanvas(session);

        AutomationProperties.SetName(styleBox, "Paragraph Style");
        AutomationProperties.SetName(fontBox, "Font Name");
        AutomationProperties.SetName(sizeBox, "Font Size");
        styleBox.KeyDown += (_, e) => ApplyBox(e, BoxKind.Style, styleBox.Text);
        fontBox.KeyDown += (_, e) => ApplyBox(e, BoxKind.FontName, fontBox.Text);
        sizeBox.ValueChanged += (_, e) =>
        {
            if (!filling && !double.IsNaN(e.NewValue))
            {
                session.SetBox(BoxKind.FontSize, e.NewValue.ToString(System.Globalization.CultureInfo.InvariantCulture));
                canvas.Focus(FocusState.Programmatic);
            }
        };

        statusBar.ColumnDefinitions.Add(new ColumnDefinition { Width = GridLength.Auto });
        statusBar.ColumnDefinitions.Add(new ColumnDefinition { Width = new GridLength(1, GridUnitType.Star) });
        statusBar.ColumnDefinitions.Add(new ColumnDefinition { Width = GridLength.Auto });
        Grid.SetColumn(wordsText, 1);
        Grid.SetColumn(zoomText, 2);
        statusBar.Children.Add(pageText);
        statusBar.Children.Add(wordsText);
        statusBar.Children.Add(zoomText);
        AutomationProperties.SetName(statusBar, "Status Bar");

        var root = new Grid();
        foreach (var h in new[] { GridLength.Auto, GridLength.Auto, new GridLength(1, GridUnitType.Star), GridLength.Auto, GridLength.Auto })
        {
            root.RowDefinitions.Add(new RowDefinition { Height = h });
        }
        var menubar = menuBar = BuildMenuBar();
        var toolbars = BuildToolbars();
        Grid.SetRow(toolbars, 1);
        Grid.SetRow(canvas, 2);
        Grid.SetRow(messageBar, 3);
        Grid.SetRow(statusBar, 4);
        root.Children.Add(menubar);
        root.Children.Add(toolbars);
        root.Children.Add(canvas);
        root.Children.Add(messageBar);
        root.Children.Add(statusBar);
        // Shortcuts work wherever the focus is, as in AOO, once the focused control has had them.
        root.KeyDown += OnRootKeyDown;
        Content = root;

        AppWindow.Resize(new Windows.Graphics.SizeInt32(1100, 800));
        AppWindow.Closing += OnClosing;
        Closed += (_, _) => session.Dispose();
        root.Loaded += (_, _) =>
        {
            Refresh(session.State);
            canvas.Focus(FocusState.Programmatic);
        };
        Refresh(session.State);
    }

    public WriterSession Session => session;
    public MenuBar MenuBar => menuBar;
    public DocumentCanvas Canvas => canvas;
    public IReadOnlyList<string> Messages => messages;
    public string PageText => pageText.Text;
    public string WordsText => wordsText.Text;
    public string ZoomText => zoomText.Text;

    /// The menu items and toolbar buttons for a command.
    public IReadOnlyList<Control> ControlsFor(string command) =>
        controls.TryGetValue(command, out var c) ? c : [];

    /// Every menu item and toolbar button made for a command.
    public IEnumerable<Control> AllControls => controls.Values.SelectMany(c => c);

    void Track(string command, Control c)
    {
        if (!controls.TryGetValue(command, out var list))
        {
            controls[command] = list = [];
        }
        list.Add(c);
    }

    MenuBar BuildMenuBar()
    {
        var bar = new MenuBar();
        foreach (var m in RsoFfi.Menubar())
        {
            var top = new MenuBarItem { Title = m.PlainLabel };
            if (m.AccessKey is { } k)
            {
                top.AccessKey = k;
            }
            foreach (var n in MenuTree.Build(m))
            {
                top.Items.Add(MenuItem(n));
            }
            bar.Items.Add(top);
        }
        return bar;
    }

    MenuFlyoutItemBase MenuItem(MenuNode n)
    {
        switch (n.Entry.Kind)
        {
            case UiMenuEntryKind.Separator:
                return new MenuFlyoutSeparator();
            case UiMenuEntryKind.Submenu:
            {
                var sub = new MenuFlyoutSubItem { Text = n.Entry.PlainLabel };
                if (n.Entry.AccessKey is { } k)
                {
                    sub.AccessKey = k;
                }
                foreach (var c in n.Children)
                {
                    sub.Items.Add(MenuItem(c));
                }
                return sub;
            }
            default:
            {
                var i = n.Entry.Item!;
                MenuFlyoutItem item = i.Toggle ? new ToggleMenuFlyoutItem() : new MenuFlyoutItem();
                item.Text = i.PlainLabel;
                if (i.AccessKey is { } k)
                {
                    item.AccessKey = k;
                }
                if (i.Shortcut is { } s)
                {
                    item.KeyboardAcceleratorTextOverride = Keys.Display(s);
                }
                if (Icons.Glyph(i.Icon) is { } g)
                {
                    item.Icon = new FontIcon { Glyph = g, FontFamily = new FontFamily(Icons.Font) };
                }
                var command = i.Command;
                item.Click += async (_, _) => await RunAsync(command);
                Track(command, item);
                return item;
            }
        }
    }

    StackPanel BuildToolbars()
    {
        var panel = new StackPanel();
        foreach (var b in RsoFfi.Toolbars())
        {
            var bar = new CommandBar
            {
                DefaultLabelPosition = CommandBarDefaultLabelPosition.Right,
                HorizontalAlignment = HorizontalAlignment.Left,
                IsDynamicOverflowEnabled = true,
            };
            AutomationProperties.SetName(bar, b.Name);
            foreach (var t in b.Tools)
            {
                bar.PrimaryCommands.Add(t switch
                {
                    UiTool.Separator => new AppBarSeparator(),
                    UiTool.StyleBox => new AppBarElementContainer { Content = styleBox, VerticalContentAlignment = VerticalAlignment.Center },
                    UiTool.FontName => new AppBarElementContainer { Content = fontBox, VerticalContentAlignment = VerticalAlignment.Center },
                    UiTool.FontSize => new AppBarElementContainer { Content = sizeBox, VerticalContentAlignment = VerticalAlignment.Center },
                    UiTool.Button button => ToolButton(button.Item),
                    _ => new AppBarSeparator(),
                });
            }
            panel.Children.Add(bar);
        }
        return panel;
    }

    ICommandBarElement ToolButton(UiItem i)
    {
        var tip = i.Shortcut is { } s ? $"{i.PlainLabel} ({Keys.Display(s)})" : i.PlainLabel;
        var glyph = Icons.Glyph(i.Icon);
        IconElement? icon = glyph is null ? null : new FontIcon { Glyph = glyph, FontFamily = new FontFamily(Icons.Font) };
        var label = glyph is null ? CommandBarLabelPosition.Default : CommandBarLabelPosition.Collapsed;
        var command = i.Command;
        Control b;
        if (i.Toggle)
        {
            var t = new AppBarToggleButton { Label = i.PlainLabel, Icon = icon, LabelPosition = label };
            t.Click += async (_, _) => await RunAsync(command);
            b = t;
        }
        else
        {
            var p = new AppBarButton { Label = i.PlainLabel, Icon = icon, LabelPosition = label };
            p.Click += async (_, _) => await RunAsync(command);
            b = p;
        }
        ToolTipService.SetToolTip(b, tip);
        AutomationProperties.SetName(b, i.PlainLabel);
        // The pages keep the focus, as the GTK toolbar's buttons leave it.
        b.AllowFocusOnInteraction = false;
        Track(command, b);
        return (ICommandBarElement)b;
    }

    async Task RunAsync(string command)
    {
        await session.InvokeAsync(command);
        canvas.Focus(FocusState.Programmatic);
    }

    void ApplyBox(KeyRoutedEventArgs e, BoxKind kind, string text)
    {
        if (e.Key != VirtualKey.Enter)
        {
            return;
        }
        e.Handled = true;
        session.SetBox(kind, text);
        canvas.Focus(FocusState.Programmatic);
    }

    void OnRootKeyDown(object sender, KeyRoutedEventArgs e)
    {
        if (e.Handled || canvas.FocusState != FocusState.Unfocused)
        {
            return;
        }
        static bool Down(VirtualKey k) =>
            Microsoft.UI.Input.InputKeyboardSource.GetKeyStateForCurrentThread(k)
                .HasFlag(Windows.UI.Core.CoreVirtualKeyStates.Down);
        bool ctrl = Down(VirtualKey.Control), alt = Down(VirtualKey.Menu);
        if (!ctrl && !alt)
        {
            return;
        }
        if (Keys.ForDocument((int)e.Key, ctrl, Down(VirtualKey.Shift), alt) is { } key)
        {
            var (o, _) = session.HandleKey(key);
            e.Handled = o is not Outcome.Ignored;
        }
    }

    // IShellHost

    public void Refresh(ShellState state)
    {
        foreach (var c in state.Changed)
        {
            foreach (var control in ControlsFor(c.Command))
            {
                control.IsEnabled = c.Enabled;
                SetChecked(control, c.Checked ?? false);
            }
        }
        foreach (var control in ControlsFor("view.status_bar"))
        {
            SetChecked(control, statusBar.Visibility == Visibility.Visible);
        }
        foreach (var control in ControlsFor("view.full_screen"))
        {
            SetChecked(control, AppWindow.Presenter.Kind == AppWindowPresenterKind.FullScreen);
        }
        if (state.Boxes is { } b)
        {
            filling = true;
            if (styleBox.FocusState == FocusState.Unfocused)
            {
                styleBox.Text = b.Style;
            }
            if (fontBox.FocusState == FocusState.Unfocused)
            {
                fontBox.Text = b.Font;
            }
            sizeBox.Value = b.Size;
            filling = false;
        }
        Title = StatusText.WindowTitle(state.Status);
        pageText.Text = StatusText.Page(state.Status);
        wordsText.Text = StatusText.Words(state.Status);
        zoomText.Text = StatusText.Zoom(state.Status);
        canvas.Refresh();
    }

    static void SetChecked(Control c, bool on)
    {
        switch (c)
        {
            case ToggleMenuFlyoutItem t:
                t.IsChecked = on;
                break;
            case AppBarToggleButton t:
                t.IsChecked = on;
                break;
        }
    }

    public Task<FieldValue[]?> ShowFormAsync(FormSpec form, FieldValue[] values) =>
        FormDialog.ShowAsync(form, values, Content.XamlRoot);

    public async Task<string?> AskSavePathAsync(string suggestedName, bool pdf)
    {
        var picker = new FileSavePicker { SuggestedFileName = Path.GetFileNameWithoutExtension(suggestedName) };
        if (pdf)
        {
            picker.FileTypeChoices.Add("PDF", [".pdf"]);
        }
        else
        {
            picker.FileTypeChoices.Add("ODF Text Document", [".odt"]);
        }
        InitializeWithWindow.Initialize(picker, WindowNative.GetWindowHandle(this));
        var file = await picker.PickSaveFileAsync();
        return file?.Path;
    }

    public async Task<SaveChoice> AskToSaveAsync(string title)
    {
        var dialog = new ContentDialog
        {
            Title = $"Save changes to \u201c{title}\u201d?",
            Content = "Your changes will be lost if you don't save them.",
            PrimaryButtonText = "Save",
            SecondaryButtonText = "Don't Save",
            CloseButtonText = "Cancel",
            DefaultButton = ContentDialogButton.Primary,
            XamlRoot = Content.XamlRoot,
        };
        return await dialog.ShowAsync() switch
        {
            ContentDialogResult.Primary => SaveChoice.Save,
            ContentDialogResult.Secondary => SaveChoice.Discard,
            _ => SaveChoice.Cancel,
        };
    }

    public async Task ShowReportAsync(string title, string text)
    {
        var dialog = new ContentDialog
        {
            Title = title,
            Content = new TextBlock { Text = text, IsTextSelectionEnabled = true, TextWrapping = TextWrapping.Wrap },
            CloseButtonText = "Close",
            XamlRoot = Content.XamlRoot,
        };
        await dialog.ShowAsync();
    }

    public void RunWindowCommand(string command)
    {
        switch (command)
        {
            case "app.new":
                App.Current.OpenWindow(Document.NewText());
                break;
            case "app.open":
                _ = OpenAsync();
                break;
            case "app.close":
                _ = CloseAsync();
                break;
            case "app.quit":
                _ = App.Current.QuitAsync();
                break;
            case "app.about":
                _ = ShowReportAsync("AppThere Writer", $"Version {RsoFfi.Version()}");
                break;
            case "view.status_bar":
                statusBar.Visibility = statusBar.Visibility == Visibility.Visible ? Visibility.Collapsed : Visibility.Visible;
                Refresh(session.State);
                break;
            case "view.full_screen":
                AppWindow.SetPresenter(AppWindow.Presenter.Kind == AppWindowPresenterKind.FullScreen
                    ? AppWindowPresenterKind.Default
                    : AppWindowPresenterKind.FullScreen);
                Refresh(session.State);
                break;
            default:
                ShowMessage($"{command} isn't available yet");
                break;
        }
    }

    public void ShowMessage(string text)
    {
        messages.Add(text);
        messageBar.Message = text;
        messageBar.IsOpen = true;
    }

    async Task OpenAsync()
    {
        var picker = new FileOpenPicker();
        picker.FileTypeFilter.Add(".odt");
        picker.FileTypeFilter.Add(".ott");
        InitializeWithWindow.Initialize(picker, WindowNative.GetWindowHandle(this));
        if (await picker.PickSingleFileAsync() is { } file)
        {
            App.Current.Open(file.Path, this);
        }
    }

    /// Closes the window, asking to save changes first; false when the user cancelled.
    public async Task<bool> CloseAsync()
    {
        if (!await session.CanCloseAsync())
        {
            return false;
        }
        closeConfirmed = true;
        Close();
        return true;
    }

    void OnClosing(AppWindow sender, AppWindowClosingEventArgs e)
    {
        if (closeConfirmed || !session.Document.Status().Modified)
        {
            return;
        }
        e.Cancel = true;
        _ = CloseAsync();
    }
}
