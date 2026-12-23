namespace AppThere.Rso.Shell;

/// Segoe Fluent Icons (Segoe MDL2 Assets on Windows 10) glyphs for the UI model's neutral icon
/// keys. A key with no glyph here shows the button's label, as the GTK toolbar does.
public static class Icons
{
    public const string Font = "Segoe Fluent Icons,Segoe MDL2 Assets";

    public static string? Glyph(string? key) => key switch
    {
        "document-new" => "\uE8A5",
        "document-open" => "\uE8E5",
        "document-save" => "\uE74E",
        "document-save-as" => "\uE792",
        "export-pdf" => "\uEA90",
        "edit-cut" => "\uE8C6",
        "edit-copy" => "\uE8C8",
        "edit-paste" => "\uE77F",
        "edit-undo" => "\uE7A7",
        "edit-redo" => "\uE7A6",
        "edit-find-replace" => "\uE721",
        "insert-link" => "\uE71B",
        "format-text-bold" => "\uE8DD",
        "format-text-italic" => "\uE8DB",
        "format-text-underline" => "\uE8DC",
        "format-justify-left" => "\uE8E4",
        "format-justify-center" => "\uE8E3",
        "format-justify-right" => "\uE8E2",
        "list-bullets" => "\uE8FD",
        "zoom-in" => "\uE8A3",
        "zoom-out" => "\uE71F",
        _ => null,
    };
}
