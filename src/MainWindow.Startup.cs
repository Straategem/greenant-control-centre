using System.Windows;
using System.Windows.Automation;
using System.Windows.Controls;
namespace GreenAnt;

/// The Startup tab, and heat warnings.
public partial class MainWindow
{
    async Task ShowStartup()
    {
        var all = await Task.Run(StartupApps.Read); StartMine.Children.Clear(); StartAll.Children.Clear();
        foreach (var i in all)
        {
            var text = new TextBlock { Text = i.Label, TextTrimming = TextTrimming.CharacterEllipsis, TextWrapping = TextWrapping.NoWrap, ToolTip = i.Command };
            if (!i.Mine) { StartAll.Children.Add(Line(i.Label, i.On ? "On" : "Off")); continue; }
            var box = new CheckBox { Content = text, IsChecked = i.On }; AutomationProperties.SetName(box, i.Label);
            box.Click += async (_, _) => { bool on = box.IsChecked == true; bool ok = await Task.Run(() => StartupApps.Set(i, on)); if (!ok) box.IsChecked = !on; StartNote.Text = !ok ? $"Windows didn't let GreenAnt change {i.Label}." : on ? $"{i.Label} will start with Windows." : $"{i.Label} won't start with Windows. You can still open it yourself."; };
            StartMine.Children.Add(box);
        }
        StartNote.Text = $"{all.Count(i => i.On)} of {all.Count} start with Windows. Fewer means a faster start and longer battery life.";
    }
    void StartSettings(object o, RoutedEventArgs a)
    {
        try { System.Diagnostics.Process.Start(new System.Diagnostics.ProcessStartInfo("ms-settings:startupapps") { UseShellExecute = true })?.Dispose(); }
        catch (System.ComponentModel.Win32Exception) { StartNote.Text = "Couldn't open Windows Settings. Look under Apps, then Startup."; }
    }

    // ---- heat ----
    readonly HeatWatch _heat = new(); DateTime _heatRead; int _cpuTemp; bool _heatBusy;
    /// Reads the temperatures every 20 seconds while plugged in. On battery, checking isn't worth waking anything for.
    async void CheckHeat(Metrics.Sample? s)
    {
        if (_heatBusy || !_onAc || DateTime.Now - _heatRead < TimeSpan.FromSeconds(20)) { if (!_onAc) _cpuTemp = 0; return; }
        _heatBusy = true; _heatRead = DateTime.Now;
        try
        {
            var f = await Task.Run(() => FanClient.Installed) ? await FanClient.Ask(new("status")) : null; _cpuTemp = f is { Supported: true } ? f.CpuTemp : 0;
            int gpu = s?.GpuTemp ?? (f is { Supported: true } ? f.GpuTemp : 0);
            if (_heat.Add(_cpuTemp, gpu, s?.GpuSlowed == true, DateTime.Now) is { } warning && _e.S.HeatAlerts) _tray?.ShowBalloonTip(10_000, "Your laptop is running hot", warning, System.Windows.Forms.ToolTipIcon.Warning);
        }
        finally { _heatBusy = false; }
    }
}
