using System.Runtime.InteropServices;
using System.Windows;
using System.Windows.Interop;
using System.Windows.Media;
using System.Windows.Media.Imaging;
[assembly: DefaultDllImportSearchPaths(DllImportSearchPath.System32)] // never load a planted DLL
namespace GreenAnt;

static class App
{
    [STAThread]
    static void Main(string[] args)
    {
        RenderOptions.ProcessRenderMode = RenderMode.SoftwareOnly; // GreenAnt itself never needs the graphics chip
        var app = new Application { ShutdownMode = ShutdownMode.OnExplicitShutdown };
        if (args is ["--screenshot", var path, .. var tab]) { app.Startup += async (_, _) => { await Picture(path, tab.Length > 0 && int.TryParse(tab[0], out int n) ? n : 0, tab.Contains("light"), tab.Contains("long") ? 25 : 1); app.Shutdown(); }; app.Run(); return; }
        using var one = new Mutex(true, @"Local\GreenAntControlCentre", out bool first);
        using var show = new EventWaitHandle(false, EventResetMode.AutoReset, @"Local\GreenAntControlCentre.Show");
        if (!first) { show.Set(); return; }
        // One failed reading must not stop the app from giving your settings back. Too many in a minute and it closes; the way back is on disk.
        app.DispatcherUnhandledException += (_, a) => a.Handled = ErrorLog.Note(a.Exception);
        AppDomain.CurrentDomain.UnhandledException += (_, a) => { if (a.ExceptionObject is Exception x) ErrorLog.Note(x); };
        var w = new MainWindow(preview: false);
        var wait = ThreadPool.RegisterWaitForSingleObject(show, (_, _) => app.Dispatcher.BeginInvoke(w.Reveal), null, -1, false);
        if (!args.Contains("--hidden")) w.Reveal();
        app.Run(); wait.Unregister(null);
    }
    static async Task Picture(string path, int tab, bool light, int times)
    {
        var w = new MainWindow(preview: true) { ShowInTaskbar = false, ShowActivated = false, WindowStartupLocation = WindowStartupLocation.Manual, Left = -5000, Top = -5000 };
        w.Show(); w.Go(tab); if (light) w.UseTheme(true); else w.UseTheme(false); await w.RefreshOnce(false); for (int i = 0; i < times; i++) { await Task.Delay(1500); await w.RefreshOnce(false); } if (tab == 7) await w.Scanned(); w.UpdateLayout();
        var c = (FrameworkElement)w.Content; var bmp = new RenderTargetBitmap((int)c.ActualWidth, (int)c.ActualHeight, 96, 96, PixelFormats.Pbgra32);
        var back = new DrawingVisual(); using (var dc = back.RenderOpen()) dc.DrawRectangle(w.Background, null, new Rect(0, 0, c.ActualWidth, c.ActualHeight)); bmp.Render(back); bmp.Render(c);
        var enc = new PngBitmapEncoder(); enc.Frames.Add(BitmapFrame.Create(bmp)); using var f = System.IO.File.Create(path); enc.Save(f);
    }
}
