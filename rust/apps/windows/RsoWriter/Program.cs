using Microsoft.UI.Dispatching;
using Microsoft.UI.Xaml;

namespace AppThere.Rso.Writer;

public static class Program
{
    /// `RsoWriter [file.odt]` opens a window; `RsoWriter --self-test report.txt` opens one,
    /// drives it as a user would, writes what it checked to the report and exits 0 when every
    /// check passed (CI runs this on Windows).
    [STAThread]
    public static int Main(string[] args)
    {
        WinRT.ComWrappersSupport.InitializeComWrappers();
        Application.Start(p =>
        {
            var context = new DispatcherQueueSynchronizationContext(DispatcherQueue.GetForCurrentThread());
            SynchronizationContext.SetSynchronizationContext(context);
            _ = new App(args);
        });
        return App.ExitCode;
    }
}
