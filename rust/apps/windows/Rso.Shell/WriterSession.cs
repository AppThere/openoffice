using AppThere.Rso.Ffi;

namespace AppThere.Rso.Shell;

/// One document in one window: carries out what the document asks of the shell (forms, save
/// paths, reports, window commands) through the host, as the GTK window's `invoke` does.
public sealed class WriterSession : IDisposable
{
    readonly IShellHost host;

    public Document Document { get; }
    public ShellState State { get; } = new();

    public WriterSession(Document document, IShellHost host)
    {
        Document = document;
        this.host = host;
        State.Apply(document.State());
        document.SetListener(new Listener(this));
    }

    sealed class Listener(WriterSession session) : DocumentListener
    {
        public void Changed(StateUpdate update)
        {
            session.State.Apply(update);
            session.host.Refresh(session.State);
        }
    }

    /// The text of a failed call, without the binding's `@message=` prefix.
    public static string Describe(Exception e) => e switch
    {
        RsoException.File f => f.@message,
        RsoException.Command c => c.@message,
        RsoException.Invalid i => i.@message,
        _ => e.Message,
    };

    /// Runs a menu item or button's command. True when it was carried out, false when the user
    /// cancelled or it failed (and the host was told why).
    public async Task<bool> InvokeAsync(string command) =>
        await CarryOutAsync(Document.Invoke(command));

    /// A key press the shell didn't consume. The outcome comes back at once, so a key handler
    /// can mark the key handled; a shortcut for something that asks first (a form, a save
    /// dialog) goes on in `Done`.
    public (Outcome Outcome, Task<bool> Done) HandleKey(KeyEvent key)
    {
        var o = Document.Key(key);
        var done = o is Outcome.Invoke i ? InvokeAsync(i.Command) : Task.FromResult(o is not Outcome.Ignored);
        return (o, done);
    }

    public Outcome Commit(string text) => Document.Commit(text);

    public void SetBox(BoxKind kind, string value)
    {
        try
        {
            Document.SetBox(kind, value);
        }
        catch (RsoException e)
        {
            host.ShowMessage(Describe(e));
        }
    }

    async Task<bool> CarryOutAsync(ShellAction action)
    {
        switch (action)
        {
            case ShellAction.Done:
                return true;
            case ShellAction.ShowForm f:
            {
                var values = await host.ShowFormAsync(f.Form, f.Values);
                if (values is null)
                {
                    return false;
                }
                ShellAction next;
                try
                {
                    next = Document.SubmitForm(f.Form.Id, values);
                }
                catch (RsoException e)
                {
                    host.ShowMessage(Describe(e));
                    return false;
                }
                return await CarryOutAsync(next);
            }
            case ShellAction.AskSavePath a:
            {
                var path = await host.AskSavePathAsync(a.SuggestedName, a.Pdf);
                if (path is null)
                {
                    return false;
                }
                try
                {
                    Document.SaveTo(a.Command, a.Param, path);
                    return true;
                }
                catch (RsoException e)
                {
                    host.ShowMessage(Describe(e));
                    return false;
                }
            }
            case ShellAction.Report r:
                await host.ShowReportAsync(r.Title, r.Text);
                return true;
            case ShellAction.Window w:
                host.RunWindowCommand(w.Command);
                return true;
            case ShellAction.Failed f:
                host.ShowMessage(f.Message);
                return false;
            default:
                return false;
        }
    }

    /// Whether the window may close: asks to save a changed document first.
    public async Task<bool> CanCloseAsync()
    {
        if (!Document.Status().Modified)
        {
            return true;
        }
        switch (await host.AskToSaveAsync(Document.Status().Title))
        {
            case SaveChoice.Discard:
                return true;
            case SaveChoice.Save:
                return await InvokeAsync("writer.file.save") && !Document.Status().Modified;
            default:
                return false;
        }
    }

    public void Dispose()
    {
        Document.SetListener(null);
        Document.Dispose();
    }
}
