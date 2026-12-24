using AppThere.Rso.Ffi;

namespace AppThere.Rso.Shell;

/// What the user chose when asked to save before closing.
public enum SaveChoice
{
    Save,
    Discard,
    Cancel,
}

/// The window's side of a session: its dialogs, pickers and chrome. WinUI implements it with
/// ContentDialog and the file pickers; tests with a fake.
public interface IShellHost
{
    /// Shows a form filled with these values; the values entered, or null when cancelled.
    Task<FieldValue[]?> ShowFormAsync(FormSpec form, FieldValue[] values);

    /// Asks where to save; a path, or null when cancelled.
    Task<string?> AskSavePathAsync(string suggestedName, bool pdf);

    /// Asks whether to save changes to the named document before it closes.
    Task<SaveChoice> AskToSaveAsync(string title);

    Task ShowReportAsync(string title, string text);

    /// A command for the window itself: new, open, close, quit, about, status bar, full screen.
    void RunWindowCommand(string command);

    /// A short message that something failed, as the GTK window's toast.
    void ShowMessage(string text);

    /// The document changed: update the menus, toolbars, status bar and canvas.
    void Refresh(ShellState state);
}
