namespace AppThere.Rso.Shell.Tests;

/// The status bar and title read as the GTK window's do.
public class StatusTextTests
{
    static Status Sample(bool modified = false) =>
        new("Letter.odt", "/home/k", modified, 2, 5, 120, 640, 150);

    [Fact]
    public void Texts()
    {
        Assert.Equal("Letter.odt \u2014 Writer", StatusText.WindowTitle(Sample()));
        Assert.Equal("• Letter.odt \u2014 Writer", StatusText.WindowTitle(Sample(modified: true)));
        Assert.Equal("Page 2 of 5", StatusText.Page(Sample()));
        Assert.Equal("120 words, 640 characters", StatusText.Words(Sample()));
        Assert.Equal("150%", StatusText.Zoom(Sample()));
    }

    [Fact]
    public void OneWordIsSingular()
    {
        var s = Sample() with { Words = 1, Characters = 1 };
        Assert.Equal("1 word, 1 character", StatusText.Words(s));
    }
}
