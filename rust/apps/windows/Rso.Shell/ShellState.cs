using AppThere.Rso.Ffi;

namespace AppThere.Rso.Shell;

/// What the window shows of the document: every command's state, the toolbar boxes and the
/// status. The document sends only what changed, so this keeps the rest.
public sealed class ShellState
{
    readonly Dictionary<string, CommandState> commands = new(StringComparer.Ordinal);

    public Status Status { get; private set; } = new("", "", false, 1, 1, 0, 0, 100);
    public BoxValues? Boxes { get; private set; }
    public ulong Generation { get; private set; }

    /// The commands the last update changed, for a window that updates only those.
    public IReadOnlyList<CommandState> Changed { get; private set; } = [];

    public void Apply(StateUpdate update)
    {
        foreach (var c in update.Commands)
        {
            commands[c.Command] = c;
        }
        Changed = update.Commands;
        if (update.Boxes is not null)
        {
            Boxes = update.Boxes;
        }
        Status = update.Status;
        Generation = update.Generation;
    }

    public CommandState? Command(string id) => commands.GetValueOrDefault(id);

    /// Commands the document doesn't track, the window's own, are always enabled.
    public bool IsEnabled(string id) => Command(id)?.Enabled ?? true;

    public bool IsChecked(string id) => Command(id)?.Checked ?? false;
}
