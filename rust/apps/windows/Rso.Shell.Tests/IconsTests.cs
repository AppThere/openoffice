namespace AppThere.Rso.Shell.Tests;

public class IconsTests
{
    [Fact]
    public void TheCommonButtonsHaveGlyphs()
    {
        var keys = RsoFfi.Toolbars()
            .SelectMany(b => b.Tools)
            .OfType<UiTool.Button>()
            .Select(b => b.Item.Icon)
            .OfType<string>()
            .ToList();
        Assert.Contains("format-text-bold", keys);
        foreach (var k in new[] { "document-open", "document-save", "edit-undo", "format-text-bold" })
        {
            Assert.Contains(k, keys);
            Assert.NotNull(Icons.Glyph(k));
        }
        Assert.Null(Icons.Glyph("no-such-icon"));
        Assert.Null(Icons.Glyph(null));
    }
}
