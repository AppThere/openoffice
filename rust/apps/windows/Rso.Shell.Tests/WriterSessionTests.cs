namespace AppThere.Rso.Shell.Tests;

/// The session carries out what the document asks of the shell, as the GTK window does; the
/// host here stands in for WinUI's dialogs and pickers.
public class WriterSessionTests
{
    sealed class FakeHost : IShellHost
    {
        public Func<FormSpec, FieldValue[], FieldValue[]?> Form = (_, v) => v;
        public Func<string, bool, string?> SavePath = (_, _) => null;
        public Func<string, SaveChoice> AskToSave = _ => SaveChoice.Cancel;
        public readonly List<string> Messages = [];
        public readonly List<(string Title, string Text)> Reports = [];
        public readonly List<string> WindowCommands = [];
        public readonly List<FormSpec> Forms = [];
        public int Refreshes;

        public Task<FieldValue[]?> ShowFormAsync(FormSpec form, FieldValue[] values)
        {
            Forms.Add(form);
            return Task.FromResult(Form(form, values));
        }
        public Task<string?> AskSavePathAsync(string suggestedName, bool pdf) =>
            Task.FromResult(SavePath(suggestedName, pdf));
        public Task<SaveChoice> AskToSaveAsync(string title) => Task.FromResult(AskToSave(title));
        public Task ShowReportAsync(string title, string text)
        {
            Reports.Add((title, text));
            return Task.CompletedTask;
        }
        public void RunWindowCommand(string command) => WindowCommands.Add(command);
        public void ShowMessage(string text) => Messages.Add(text);
        public void Refresh(ShellState state) => Refreshes++;
    }

    static string TempPath(string ext) =>
        Path.Combine(Path.GetTempPath(), $"rso-shell-{Guid.NewGuid():N}.{ext}");

    [Fact]
    public async Task TypingRefreshesTheState()
    {
        var host = new FakeHost();
        using var s = new WriterSession(Document.NewText(), host);
        s.Commit("Hello world");
        Assert.True(host.Refreshes > 0);
        Assert.Equal(2UL, s.State.Status.Words);
        Assert.True(s.State.Status.Modified);
        await s.InvokeAsync("writer.format.bold");
        Assert.True(s.State.IsChecked("writer.format.bold"));
        Assert.True(s.State.IsEnabled("writer.edit.undo"));
    }

    [Fact]
    public async Task AFormCommandAsksAndRuns()
    {
        var host = new FakeHost
        {
            Form = (f, v) => f.Id == "insert_table"
                ? f.Fields.Zip(v, (field, value) => field.Name is "Columns" or "Rows"
                    ? new FieldValue.Number(2)
                    : value).ToArray()
                : v,
        };
        using var s = new WriterSession(Document.NewText(), host);
        await s.InvokeAsync("writer.insert.table");
        var form = Assert.Single(host.Forms);
        Assert.Contains(form.Fields, f => f.Label == "Columns");
        // Four cells, each a paragraph, and the body's paragraph after the table.
        Assert.Equal(5, s.Document.AccessibleText().Paragraphs.Length);
    }

    [Fact]
    public async Task CancellingAFormChangesNothing()
    {
        var host = new FakeHost { Form = (_, _) => null };
        using var s = new WriterSession(Document.NewText(), host);
        await s.InvokeAsync("writer.insert.table");
        Assert.False(s.State.Status.Modified);
    }

    [Fact]
    public async Task SaveAsAsksForAPathThenSaves()
    {
        var path = TempPath("odt");
        var host = new FakeHost { SavePath = (name, pdf) => pdf ? null : path };
        using var s = new WriterSession(Document.NewText(), host);
        s.Commit("Saved");
        await s.InvokeAsync("writer.file.save");
        Assert.True(File.Exists(path));
        Assert.False(s.State.Status.Modified);
        Assert.Equal(Path.GetFileName(path), s.State.Status.Title);
        using var again = Document.Open(path);
        Assert.Equal("Saved\n", again.AccessibleText().Text);
        File.Delete(path);
    }

    [Fact]
    public async Task ASaveThatFailsSaysSo()
    {
        var host = new FakeHost { SavePath = (_, _) => Path.Combine(TempPath("d"), "no", "such.odt") };
        using var s = new WriterSession(Document.NewText(), host);
        await s.InvokeAsync("writer.file.save_as");
        Assert.Single(host.Messages);
        Assert.True(s.State.Status.Modified == false);
    }

    [Fact]
    public async Task WordCountIsAReport()
    {
        var host = new FakeHost();
        using var s = new WriterSession(Document.NewText(), host);
        s.Commit("one two three");
        await s.InvokeAsync("writer.tools.word_count");
        var r = Assert.Single(host.Reports);
        Assert.Contains("Words: 3", r.Text);
    }

    [Fact]
    public async Task WindowCommandsGoToTheWindow()
    {
        var host = new FakeHost();
        using var s = new WriterSession(Document.NewText(), host);
        await s.InvokeAsync("app.open");
        var (o, done) = s.HandleKey(Keys.ForDocument(0x4E, true, false, false)!); // Ctrl+N
        Assert.Equal(new Outcome.Invoke("app.new"), o);
        Assert.True(await done);
        Assert.Equal(["app.open", "app.new"], host.WindowCommands);
    }

    [Fact]
    public async Task ZoomIsTheDocumentsOwn()
    {
        var host = new FakeHost();
        using var s = new WriterSession(Document.NewText(), host);
        await s.InvokeAsync("view.zoom_in");
        Assert.Equal(120u, s.State.Status.ZoomPercent);
        Assert.Empty(host.WindowCommands);
    }

    [Fact]
    public async Task AnUnmodifiedDocumentClosesWithoutAsking()
    {
        var host = new FakeHost { AskToSave = _ => throw new InvalidOperationException("asked") };
        using var s = new WriterSession(Document.NewText(), host);
        Assert.True(await s.CanCloseAsync());
    }

    [Fact]
    public async Task ClosingAChangedDocumentAsksFirst()
    {
        var host = new FakeHost { AskToSave = _ => SaveChoice.Cancel };
        using var s = new WriterSession(Document.NewText(), host);
        s.Commit("x");
        Assert.False(await s.CanCloseAsync());
        host.AskToSave = _ => SaveChoice.Discard;
        Assert.True(await s.CanCloseAsync());
        // Saving, then the save dialog cancelled: stay open.
        host.AskToSave = _ => SaveChoice.Save;
        Assert.False(await s.CanCloseAsync());
        var path = TempPath("odt");
        host.SavePath = (_, _) => path;
        Assert.True(await s.CanCloseAsync());
        Assert.True(File.Exists(path));
        File.Delete(path);
    }

    [Fact]
    public void TheBoxesApplyAndBadSizesSaySo()
    {
        var host = new FakeHost();
        using var s = new WriterSession(Document.NewText(), host);
        s.SetBox(BoxKind.FontSize, "18");
        Assert.Equal(18.0, s.State.Boxes!.Size);
        s.SetBox(BoxKind.FontSize, "huge");
        Assert.Single(host.Messages);
    }
}
