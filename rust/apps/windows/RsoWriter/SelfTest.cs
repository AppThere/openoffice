using System.Runtime.InteropServices;
using AppThere.Rso.Shell;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Automation;
using Microsoft.UI.Xaml.Automation.Peers;
using Microsoft.UI.Xaml.Automation.Provider;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Media;
using WinRT.Interop;

namespace AppThere.Rso.Writer;

/// `RsoWriter --self-test report.txt`: drives a real window the way a user and a screen reader
/// would, and writes one line per check. CI on Windows runs it after the build.
static partial class SelfTest
{
    static readonly List<string> lines = [];
    static string reportPath = "self-test.txt";
    static bool failed;

    public static void Start(WriterWindow w, string path)
    {
        reportPath = path;
        // Give up rather than hang CI if something never loads.
        var watchdog = new System.Threading.Timer(_ =>
        {
            Fail("timed out after 120 s");
            Finish(exit: false);
            Environment.Exit(2);
        }, null, TimeSpan.FromSeconds(120), Timeout.InfiniteTimeSpan);
        ((FrameworkElement)w.Content).Loaded += async (_, _) =>
        {
            try
            {
                await Run(w);
            }
            catch (Exception e)
            {
                Fail($"threw {e}");
            }
            watchdog.Dispose();
            Finish(exit: true);
        };
    }

    public static void Fail(string what)
    {
        failed = true;
        lines.Add($"FAIL {what}");
    }

    static void Check(bool ok, string what, string? got = null)
    {
        if (ok)
        {
            lines.Add($"ok   {what}");
        }
        else
        {
            Fail(got is null ? what : $"{what} (got {got})");
        }
    }

    static void Finish(bool exit)
    {
        lines.Add(failed ? "FAILED" : "PASSED");
        File.WriteAllLines(reportPath, lines);
        App.ExitCode = failed ? 1 : 0;
        if (exit)
        {
            App.Current.Exit();
        }
    }

    static Task Idle() => Task.Delay(300);

    static async Task Run(WriterWindow w)
    {
        await Idle();
        var s = w.Session;

        // The menus and toolbars come from the UI model.
        var menus = w.MenuBar.Items.Select(i => i.Title).ToList();
        Check(menus.Take(3).SequenceEqual(["File", "Edit", "View"]), "menu bar starts File, Edit, View", string.Join(",", menus));
        var bold = w.ControlsFor("writer.format.bold");
        Check(bold.Any(c => c is AppBarToggleButton), "Bold is a toggle button on the toolbar");
        Check(w.AllControls.Any(c => c is ToggleMenuFlyoutItem), "the menus have checkable items");
        Check(w.Title.EndsWith("\u2014 Writer", StringComparison.Ordinal), "title names the document", w.Title);
        Check(w.Canvas.DrawnPages >= 1, "the first page is drawn", w.Canvas.DrawnPages.ToString());

        // Typing through the keyboard, as Windows delivers it.
        w.Canvas.Focus(FocusState.Programmatic);
        var hwnd = WindowNative.GetWindowHandle(w);
        SetForegroundWindow(hwnd);
        await Idle();
        TypeUnicode("Hello");
        // SendInput queues the keys; give the window time to take them all.
        for (var i = 0; i < 50 && !s.Document.AccessibleText().Text.StartsWith("Hello", StringComparison.Ordinal); i++)
        {
            await Task.Delay(100);
        }
        Check(s.Document.AccessibleText().Text.StartsWith("Hello", StringComparison.Ordinal),
            "keys typed into the window reach the document", s.Document.AccessibleText().Text);

        // The rest through the session, so it doesn't depend on keyboard focus.
        s.Commit(" world");
        await Idle();
        Check(w.WordsText == "2 words, 11 characters", "status bar counts words", w.WordsText);
        Check(w.Title.StartsWith("• ", StringComparison.Ordinal), "title shows unsaved changes", w.Title);
        Check(w.Canvas.DrawnPages >= 1, "pages redrawn after typing");

        await s.InvokeAsync("writer.format.bold");
        await Idle();
        var boldButtons = bold.OfType<AppBarToggleButton>().ToList();
        Check(boldButtons.Count > 0 && boldButtons.All(b => b.IsChecked == true), "Bold button shows checked");

        // A form: Insert Table opens a dialog; OK inserts the table.
        var insert = s.InvokeAsync("writer.insert.table");
        await Idle();
        var dialog = VisualTreeHelper.GetOpenPopupsForXamlRoot(w.Content.XamlRoot)
            .Select(p => p.Child).OfType<ContentDialog>().FirstOrDefault();
        Check(dialog is not null, "Insert Table shows a dialog");
        if (dialog is not null)
        {
            var labels = Descendants(dialog).OfType<NumberBox>().Select(n => n.Header as string).ToList();
            Check(labels.Contains("Columns") && labels.Contains("Rows"), "dialog asks for columns and rows", string.Join(",", labels));
            var ok = Descendants(dialog).OfType<Button>().FirstOrDefault(b => b.Name == "PrimaryButton");
            if (ok is not null && FrameworkElementAutomationPeer.CreatePeerForElement(ok)
                    .GetPattern(PatternInterface.Invoke) is IInvokeProvider press)
            {
                press.Invoke();
            }
            else
            {
                dialog.Hide();
            }
        }
        var inserted = await Task.WhenAny(insert, Task.Delay(5000)) == insert && insert.Result;
        await Idle();
        Check(inserted && s.Document.AccessibleText().Paragraphs.Length > 1, "OK inserts the table",
            s.Document.AccessibleText().Paragraphs.Length.ToString());

        // What a screen reader gets.
        var peer = FrameworkElementAutomationPeer.CreatePeerForElement(w.Canvas);
        Check(peer.GetAutomationControlType() == AutomationControlType.Document, "pages are a UIA Document");
        var value = peer.GetPattern(PatternInterface.Value) as IValueProvider;
        Check(value?.Value.Contains("Hello world", StringComparison.Ordinal) == true, "UIA reads the text", value?.Value);
        var status = FrameworkElementAutomationPeer.CreatePeerForElement(w.ControlsFor("writer.format.bold")
            .OfType<AppBarToggleButton>().First());
        Check(status.GetName() == "Bold", "toolbar buttons have names", status.GetName());

        // A toolbar button pressed as UI Automation presses it: Undo takes the table out again.
        var before = s.Document.AccessibleText().Paragraphs.Length;
        var undo = w.ControlsFor("writer.edit.undo").OfType<AppBarButton>().FirstOrDefault();
        if (undo is not null && FrameworkElementAutomationPeer.CreatePeerForElement(undo)
                .GetPattern(PatternInterface.Invoke) is IInvokeProvider invoke)
        {
            invoke.Invoke();
            await Idle();
            var after = s.Document.AccessibleText().Paragraphs.Length;
            Check(after < before, "Undo on the toolbar takes the table out", $"{before} then {after}");
        }
        else
        {
            Fail("Undo button on the toolbar");
        }

        // Leave without the save prompt.
        s.Document.Undo(false);
    }

    static IEnumerable<DependencyObject> Descendants(DependencyObject root)
    {
        var n = VisualTreeHelper.GetChildrenCount(root);
        for (var i = 0; i < n; i++)
        {
            var c = VisualTreeHelper.GetChild(root, i);
            yield return c;
            foreach (var d in Descendants(c))
            {
                yield return d;
            }
        }
    }

    // Keyboard input through Windows itself, so it arrives as WM_CHAR like a real key press.

    [StructLayout(LayoutKind.Sequential)]
    struct KeyboardInput
    {
        public ushort Vk;
        public ushort Scan;
        public uint Flags;
        public uint Time;
        public nint ExtraInfo;
    }

    [StructLayout(LayoutKind.Explicit, Size = 40)]
    struct Input
    {
        [FieldOffset(0)] public uint Type;
        [FieldOffset(8)] public KeyboardInput Ki;
    }

    const uint InputKeyboard = 1;
    const uint KeyUnicode = 0x0004;
    const uint KeyUp = 0x0002;

    [LibraryImport("user32.dll")]
    private static partial uint SendInput(uint count, [In] Input[] inputs, int size);

    [LibraryImport("user32.dll")]
    [return: MarshalAs(UnmanagedType.Bool)]
    private static partial bool SetForegroundWindow(nint hwnd);

    static void TypeUnicode(string text)
    {
        var inputs = text.SelectMany(c => new[]
        {
            new Input { Type = InputKeyboard, Ki = new KeyboardInput { Scan = c, Flags = KeyUnicode } },
            new Input { Type = InputKeyboard, Ki = new KeyboardInput { Scan = c, Flags = KeyUnicode | KeyUp } },
        }).ToArray();
        SendInput((uint)inputs.Length, inputs, Marshal.SizeOf<Input>());
    }
}
