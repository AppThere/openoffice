using AppThere.Rso.Ffi;

namespace AppThere.Rso.Shell;

/// A menu entry with what its submenu holds.
public sealed record MenuNode(UiMenuEntry Entry, IReadOnlyList<MenuNode> Children);

/// The menus come over the FFI flat, each entry with its depth; WinUI wants them nested.
public static class MenuTree
{
    public static IReadOnlyList<MenuNode> Build(UiMenu menu)
    {
        var root = new List<MenuNode>();
        // The list each depth adds to.
        var open = new List<List<MenuNode>> { root };
        foreach (var e in menu.Entries)
        {
            var depth = (int)e.Depth;
            while (open.Count > depth + 1)
            {
                open.RemoveAt(open.Count - 1);
            }
            var children = new List<MenuNode>();
            open[^1].Add(new MenuNode(e, children));
            if (e.Kind == UiMenuEntryKind.Submenu)
            {
                open.Add(children);
            }
        }
        return root;
    }

    /// How many entries a tree holds, submenus' included.
    public static int Count(IEnumerable<MenuNode> nodes) =>
        nodes.Sum(n => 1 + Count(n.Children));
}
