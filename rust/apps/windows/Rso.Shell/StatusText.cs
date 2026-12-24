using AppThere.Rso.Ffi;

namespace AppThere.Rso.Shell;

/// The title and status bar texts, as the GTK window writes them.
public static class StatusText
{
    public static string WindowTitle(Status s) =>
        $"{(s.Modified ? "• " : "")}{s.Title} \u2014 Writer";

    public static string Page(Status s) => $"Page {s.Page} of {s.Pages}";

    public static string Words(Status s) =>
        $"{s.Words} {(s.Words == 1 ? "word" : "words")}, " +
        $"{s.Characters} {(s.Characters == 1 ? "character" : "characters")}";

    public static string Zoom(Status s) => $"{s.ZoomPercent}%";
}
