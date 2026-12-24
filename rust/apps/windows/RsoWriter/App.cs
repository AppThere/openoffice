using AppThere.Rso.Ffi;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Markup;
using Microsoft.UI.Xaml.XamlTypeInfo;

namespace AppThere.Rso.Writer;

/// The application, written without XAML: it supplies the controls' type information itself,
/// which a XAML App would have had generated.
public sealed class App : Application, IXamlMetadataProvider
{
    readonly XamlControlsXamlMetaDataProvider metadata = new();
    readonly string[] args;
    readonly List<WriterWindow> windows = [];

    public static int ExitCode { get; set; }

    public App(string[] args)
    {
        this.args = args;
        UnhandledException += (_, e) =>
        {
            ExitCode = 3;
            SelfTest.Fail($"unhandled: {e.Exception}");
        };
    }

    public static new App Current => (App)Application.Current;

    public IXamlType GetXamlType(Type type) => metadata.GetXamlType(type);
    public IXamlType GetXamlType(string fullName) => metadata.GetXamlType(fullName);
    public XmlnsDefinition[] GetXmlnsDefinitions() => metadata.GetXmlnsDefinitions();

    protected override void OnLaunched(LaunchActivatedEventArgs e)
    {
        Resources.MergedDictionaries.Add(new XamlControlsResources());
        if (args.Length >= 1 && args[0] == "--self-test")
        {
            var w = OpenWindow(Document.NewText());
            SelfTest.Start(w, args.Length >= 2 ? args[1] : "self-test.txt");
            return;
        }
        var first = args.FirstOrDefault(a => !a.StartsWith("--", StringComparison.Ordinal));
        WriterWindow? opened = null;
        if (first is not null)
        {
            opened = Open(first);
        }
        opened ??= OpenWindow(Document.NewText());
    }

    public WriterWindow OpenWindow(Document document)
    {
        var w = new WriterWindow(document);
        windows.Add(w);
        w.Closed += (_, _) =>
        {
            windows.Remove(w);
            if (windows.Count == 0)
            {
                Exit();
            }
        };
        w.Activate();
        return w;
    }

    /// Opens a file in a new window; null, and a message in `from`, when it can't be read.
    public WriterWindow? Open(string path, WriterWindow? from = null)
    {
        try
        {
            return OpenWindow(Document.Open(path));
        }
        catch (RsoException ex)
        {
            from?.ShowMessage(Shell.WriterSession.Describe(ex));
            return null;
        }
    }

    /// Exit: each window asks to save its changes first, as AOO does.
    public async Task QuitAsync()
    {
        foreach (var w in windows.ToList())
        {
            if (!await w.CloseAsync())
            {
                return;
            }
        }
    }
}
