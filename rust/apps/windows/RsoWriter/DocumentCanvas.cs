using System.Runtime.InteropServices.WindowsRuntime;
using AppThere.Rso.Ffi;
using AppThere.Rso.Shell;
using Microsoft.UI;
using Microsoft.UI.Input;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Automation;
using Microsoft.UI.Xaml.Automation.Peers;
using Microsoft.UI.Xaml.Automation.Provider;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Input;
using Microsoft.UI.Xaml.Media;
using Microsoft.UI.Xaml.Media.Imaging;
using Microsoft.UI.Xaml.Shapes;
using Windows.System;
using Windows.UI.Core;

namespace AppThere.Rso.Writer;

/// The pages on a grey desk, the caret and the selection, and the keyboard, mouse and text
/// input for them: the GTK app's `Canvas`. Pages are drawn by the engine (rso-ffi's
/// `render_page`) into bitmaps, and only those in view.
public sealed class DocumentCanvas : UserControl
{
    readonly WriterSession session;
    readonly ScrollViewer scroller;
    readonly Canvas surface;
    readonly Canvas overlay = new() { IsHitTestVisible = false };
    readonly Rectangle caret = new() { Width = 1.5, Fill = new SolidColorBrush(Colors.Black) };
    readonly List<Image> pages = [];
    // What each page's bitmap was drawn for: (generation, zoom, scale).
    readonly List<(ulong, double, double)> drawn = [];
    char? highSurrogate;
    DateTime lastPress;
    Windows.Foundation.Point lastPoint;
    uint clicks;
    bool dragging;
    string accessibleText = "";

    public DocumentCanvas(WriterSession session)
    {
        this.session = session;
        IsTabStop = true;
        UseSystemFocusVisuals = false;
        surface = new Canvas { Background = new SolidColorBrush(ColorHelper.FromArgb(255, 0xDE, 0xDD, 0xDA)) };
        surface.Children.Add(overlay);
        overlay.Children.Add(caret);
        scroller = new ScrollViewer
        {
            Content = surface,
            HorizontalScrollBarVisibility = ScrollBarVisibility.Auto,
            VerticalScrollBarVisibility = ScrollBarVisibility.Auto,
            ZoomMode = ZoomMode.Disabled,
            IsTabStop = false,
        };
        Content = scroller;
        AutomationProperties.SetName(this, "Document");

        SizeChanged += (_, e) =>
        {
            Document.SetViewport(e.NewSize.Width, e.NewSize.Height);
            Refresh();
        };
        scroller.ViewChanged += (_, _) => DrawVisible();
        surface.PointerPressed += OnPointerPressed;
        surface.PointerMoved += OnPointerMoved;
        surface.PointerReleased += (_, e) =>
        {
            dragging = false;
            surface.ReleasePointerCapture(e.Pointer);
        };
        KeyDown += OnKeyDown;
        CharacterReceived += OnCharacterReceived;
    }

    Document Document => session.Document;

    /// The text a screen reader reads, as the document's accessible text has it.
    public string AccessibleText => accessibleText;

    /// How many page bitmaps are drawn now, for the self-test.
    public int DrawnPages => drawn.Count(d => d.Item1 != ulong.MaxValue);

    static bool IsDown(VirtualKey k) =>
        InputKeyboardSource.GetKeyStateForCurrentThread(k).HasFlag(CoreVirtualKeyStates.Down);

    void OnKeyDown(object sender, KeyRoutedEventArgs e)
    {
        var key = Keys.ForDocument((int)e.Key, IsDown(VirtualKey.Control), IsDown(VirtualKey.Shift), IsDown(VirtualKey.Menu));
        if (key is null)
        {
            return;
        }
        var (o, _) = session.HandleKey(key);
        if (o is not Outcome.Ignored)
        {
            e.Handled = true;
            ScrollToCaret();
        }
    }

    void OnCharacterReceived(UIElement sender, CharacterReceivedRoutedEventArgs e)
    {
        var c = e.Character;
        if (char.IsHighSurrogate(c))
        {
            highSurrogate = c;
            e.Handled = true;
            return;
        }
        string text;
        if (char.IsLowSurrogate(c) && highSurrogate is { } h)
        {
            text = new string([h, c]);
        }
        else if (char.IsControl(c))
        {
            // Enter, Backspace, Tab and Ctrl+letter arrive as KeyDown.
            highSurrogate = null;
            return;
        }
        else
        {
            text = c.ToString();
        }
        highSurrogate = null;
        session.Commit(text);
        e.Handled = true;
        ScrollToCaret();
    }

    void OnPointerPressed(object sender, PointerRoutedEventArgs e)
    {
        Focus(FocusState.Pointer);
        var p = e.GetCurrentPoint(surface);
        if (!p.Properties.IsLeftButtonPressed)
        {
            return;
        }
        var now = DateTime.UtcNow;
        var near = Math.Abs(p.Position.X - lastPoint.X) < 4 && Math.Abs(p.Position.Y - lastPoint.Y) < 4;
        clicks = near && (now - lastPress).TotalMilliseconds < 500 ? Math.Min(clicks + 1, 3) : 1;
        lastPress = now;
        lastPoint = p.Position;
        var shift = (e.KeyModifiers & VirtualKeyModifiers.Shift) != 0;
        var o = Document.Click(p.Position.X, p.Position.Y, clicks, shift);
        dragging = true;
        surface.CapturePointer(e.Pointer);
        if (o is Outcome.Invoke i)
        {
            _ = session.InvokeAsync(i.Command);
        }
        e.Handled = true;
    }

    void OnPointerMoved(object sender, PointerRoutedEventArgs e)
    {
        if (!dragging)
        {
            return;
        }
        var p = e.GetCurrentPoint(surface).Position;
        Document.Drag(p.X, p.Y);
        e.Handled = true;
    }

    /// Lays the pages out again and redraws what changed; the window calls this on every update.
    public void Refresh()
    {
        var size = Document.ContentSize();
        surface.Width = size.Width;
        surface.Height = size.Height;
        var rects = Document.PageRects();
        while (pages.Count < rects.Length)
        {
            var img = new Image { Stretch = Stretch.Fill };
            pages.Add(img);
            drawn.Add((ulong.MaxValue, 0, 0));
            surface.Children.Insert(surface.Children.Count - 1, img);
        }
        while (pages.Count > rects.Length)
        {
            surface.Children.Remove(pages[^1]);
            pages.RemoveAt(pages.Count - 1);
            drawn.RemoveAt(drawn.Count - 1);
        }
        for (var i = 0; i < rects.Length; i++)
        {
            var r = rects[i];
            Canvas.SetLeft(pages[i], r.X);
            Canvas.SetTop(pages[i], r.Y);
            pages[i].Width = r.Width;
            pages[i].Height = r.Height;
        }
        DrawVisible();

        overlay.Children.Clear();
        foreach (var r in Document.SelectionRects())
        {
            var sel = new Rectangle
            {
                Width = r.Width,
                Height = r.Height,
                Fill = new SolidColorBrush(ColorHelper.FromArgb(0x60, 0x35, 0x84, 0xE4)),
            };
            Canvas.SetLeft(sel, r.X);
            Canvas.SetTop(sel, r.Y);
            overlay.Children.Add(sel);
        }
        if (Document.CaretRect() is { } c)
        {
            caret.Height = c.Height;
            Canvas.SetLeft(caret, c.X);
            Canvas.SetTop(caret, c.Y);
            overlay.Children.Add(caret);
        }
        RefreshAccessible();
    }

    void DrawVisible()
    {
        var gen = Document.Generation();
        var zoom = Document.Zoom();
        var scale = XamlRoot?.RasterizationScale ?? 1.0;
        var top = scroller.VerticalOffset;
        var bottom = top + Math.Max(scroller.ViewportHeight, ActualHeight);
        var rects = Document.PageRects();
        for (var i = 0; i < rects.Length && i < pages.Count; i++)
        {
            var r = rects[i];
            var visible = r.Y < bottom && r.Y + r.Height > top;
            if (!visible || drawn[i] == (gen, zoom, scale))
            {
                continue;
            }
            if (Document.RenderPage((uint)i, scale, PixelFormat.Bgra) is not { } img)
            {
                continue;
            }
            var bmp = new WriteableBitmap((int)img.Width, (int)img.Height);
            using (var s = bmp.PixelBuffer.AsStream())
            {
                s.Write(img.Data, 0, img.Data.Length);
            }
            bmp.Invalidate();
            pages[i].Source = bmp;
            drawn[i] = (gen, zoom, scale);
        }
    }

    void ScrollToCaret()
    {
        if (Document.CaretRect() is not { } c)
        {
            return;
        }
        var top = scroller.VerticalOffset;
        var height = scroller.ViewportHeight;
        if (c.Y < top)
        {
            scroller.ChangeView(null, c.Y - 24, null, true);
        }
        else if (c.Y + c.Height > top + height)
        {
            scroller.ChangeView(null, c.Y + c.Height - height + 24, null, true);
        }
    }

    void RefreshAccessible()
    {
        var text = Document.AccessibleText().Text;
        if (text == accessibleText)
        {
            return;
        }
        var old = accessibleText;
        accessibleText = text;
        if (FrameworkElementAutomationPeer.FromElement(this) is DocumentPeer peer)
        {
            peer.RaisePropertyChangedEvent(ValuePatternIdentifiers.ValueProperty, old, text);
        }
    }

    protected override AutomationPeer OnCreateAutomationPeer() => new DocumentPeer(this);

    /// The document to UI Automation: a Document whose value is its text, as AT-SPI reads the
    /// GTK canvas's text. Caret and selection ranges (UIA's TextPattern) are still to come.
    sealed class DocumentPeer(DocumentCanvas owner) : FrameworkElementAutomationPeer(owner), IValueProvider
    {
        protected override AutomationControlType GetAutomationControlTypeCore() => AutomationControlType.Document;

        protected override string GetClassNameCore() => "RsoDocumentCanvas";

        protected override string GetNameCore() => "Document";

        protected override bool IsKeyboardFocusableCore() => true;

        protected override object? GetPatternCore(PatternInterface patternInterface) =>
            patternInterface == PatternInterface.Value ? this : base.GetPatternCore(patternInterface);

        public bool IsReadOnly => true;

        public string Value => owner.AccessibleText;

        public void SetValue(string value) => throw new InvalidOperationException("The document is edited by typing.");
    }
}
