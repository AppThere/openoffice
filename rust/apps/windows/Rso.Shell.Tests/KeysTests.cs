namespace AppThere.Rso.Shell.Tests;

/// Windows virtual keys in the document's terms, as the GTK shell maps GDK keys.
public class KeysTests
{
    [Theory]
    [InlineData(0x25, "Left")]
    [InlineData(0x28, "Down")]
    [InlineData(0x21, "PageUp")]
    [InlineData(0x0D, "Enter")]
    [InlineData(0x08, "Backspace")]
    [InlineData(0x2E, "Delete")]
    [InlineData(0x09, "Tab")]
    [InlineData(0x20, "Space")]
    [InlineData(0x41, "a")]
    [InlineData(0x5A, "z")]
    [InlineData(0x30, "0")]
    [InlineData(0x76, "F7")]
    [InlineData(0xBB, "+")]
    [InlineData(0x6B, "+")]
    [InlineData(0xBD, "-")]
    [InlineData(0xDD, "]")]
    public void Names(int vk, string name) => Assert.Equal(name, Keys.Name(vk));

    [Fact]
    public void ModifiersAloneHaveNoName()
    {
        Assert.Null(Keys.Name(0x10)); // Shift
        Assert.Null(Keys.Name(0x11)); // Control
        Assert.Null(Keys.Name(0x12)); // Menu (Alt)
    }

    [Fact]
    public void PlainCharactersAreLeftToTextInput()
    {
        // Typing goes through the text input path so IMEs and dead keys work.
        Assert.Null(Keys.ForDocument(0x41, ctrl: false, shift: false, alt: false));
        Assert.Null(Keys.ForDocument(0x41, ctrl: false, shift: true, alt: false));
        Assert.Null(Keys.ForDocument(0x20, ctrl: false, shift: false, alt: false));
        Assert.Equal(new KeyEvent("a", true, false, false), Keys.ForDocument(0x41, true, false, false));
        Assert.Equal(new KeyEvent("Left", false, true, false), Keys.ForDocument(0x25, false, true, false));
        Assert.Equal(new KeyEvent("Enter", false, false, false), Keys.ForDocument(0x0D, false, false, false));
    }

    [Fact]
    public void EveryMenuShortcutShowsAndReachesTheDocument()
    {
        var shortcuts = RsoFfi.Menubar()
            .SelectMany(m => m.Entries)
            .Select(e => e.Item?.Shortcut)
            .OfType<string>()
            .ToList();
        Assert.Contains("Ctrl+O", shortcuts);
        foreach (var s in shortcuts)
        {
            var shown = Keys.Display(s);
            Assert.DoesNotContain("plus", shown);
            Assert.DoesNotContain("minus", shown);
        }
        Assert.Equal("Ctrl++", Keys.Display("Ctrl+plus"));
        Assert.Equal("Ctrl+-", Keys.Display("Ctrl+minus"));
        Assert.Equal("Ctrl+Shift+J", Keys.Display("Ctrl+Shift+J"));
    }

    [Fact]
    public void CtrlOAsksTheWindowToOpen()
    {
        using var d = Document.NewText();
        var o = d.Key(Keys.ForDocument(0x4F, true, false, false)!);
        Assert.Equal(new Outcome.Invoke("app.open"), o);
    }
}
