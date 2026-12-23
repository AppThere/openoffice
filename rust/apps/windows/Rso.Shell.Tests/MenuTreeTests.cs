namespace AppThere.Rso.Shell.Tests;

public class MenuTreeTests
{
    [Fact]
    public void FlatEntriesNestBackIntoSubmenus()
    {
        var menus = RsoFfi.Menubar();
        var tree = menus.Select(MenuTree.Build).ToList();
        Assert.Equal(menus.Length, tree.Count);
        // Every entry lands once, at its depth.
        foreach (var (menu, nodes) in menus.Zip(tree))
        {
            Assert.Equal(menu.Entries.Length, MenuTree.Count(nodes));
        }
        var sub = tree.SelectMany(t => t).First(n => n.Entry.Kind == UiMenuEntryKind.Submenu);
        Assert.NotEmpty(sub.Children);
        Assert.All(sub.Children, c => Assert.Equal(sub.Entry.Depth + 1, c.Entry.Depth));
    }

    [Fact]
    public void LabelsCarryAnAccessKeyMarkerForWinUI()
    {
        var file = RsoFfi.Menubar()[0];
        Assert.Equal("File", file.PlainLabel);
        Assert.Equal("F", file.AccessKey);
    }
}
