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
        if (args is ["--screenshot", var path]) { app.Startup += async (_, _) => { await Picture(path); app.Shutdown(); }; app.Run(); return; }
        using var one = new Mutex(true, @"Local\GreenAntControlCentre", out bool first);
        using var show = new EventWaitHandle(false, EventResetMode.AutoReset, @"Local\GreenAntControlCentre.Show");
        if (!first) { show.Set(); return; }
        var w = new MainWindow(preview: false);
        var wait = ThreadPool.RegisterWaitForSingleObject(show, (_, _) => app.Dispatcher.BeginInvoke(w.Reveal), null, -1, false);
        if (!args.Contains("--hidden")) w.Reveal();
        app.Run(); wait.Unregister(null);
    }
    static async Task Picture(string path)
    {
        var w = new MainWindow(preview: true) { ShowInTaskbar = false, ShowActivated = false, WindowStartupLocation = WindowStartupLocation.Manual, Left = -5000, Top = -5000 };
        w.Show(); await w.RefreshOnce(false); await Task.Delay(1500); await w.RefreshOnce(false); w.UpdateLayout();
        var c = (FrameworkElement)w.Content; var bmp = new RenderTargetBitmap((int)c.ActualWidth, (int)c.ActualHeight, 96, 96, PixelFormats.Pbgra32);
        var back = new DrawingVisual(); using (var dc = back.RenderOpen()) dc.DrawRectangle(w.Background, null, new Rect(0, 0, c.ActualWidth, c.ActualHeight)); bmp.Render(back); bmp.Render(c);
        var enc = new PngBitmapEncoder(); enc.Frames.Add(BitmapFrame.Create(bmp)); using var f = System.IO.File.Create(path); enc.Save(f);
    }
}
