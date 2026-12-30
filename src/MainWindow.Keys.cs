using System.Runtime.InteropServices;
using System.Windows;
using System.Windows.Interop;
namespace GreenAnt;

/// Keyboard shortcuts for the four modes, drive health, and the list of apps Battery Saver slows down.
public partial class MainWindow
{
    // ---- Ctrl + Alt + F1 to F4 ----
    bool _hooked;
    /// Windows tells GreenAnt only when one of these four combinations is pressed. No other keys are seen.
    void UseKeys()
    {
        var h = new WindowInteropHelper(this).EnsureHandle(); for (int i = 0; i < 4; i++) UnregisterHotKey(h, 0x4700 + i);
        KeysNote.Visibility = Visibility.Collapsed; if (!_e.S.ModeKeys) return;
        if (!_hooked) { HwndSource.FromHwnd(h).AddHook(OnKey); _hooked = true; }
        var taken = new List<string>(); for (int i = 0; i < 4; i++) if (!RegisterHotKey(h, 0x4700 + i, 0x4000 | 1 | 2, (uint)(0x70 + i))) taken.Add($"F{i + 1}");
        if (taken.Count == 0) return; KeysNote.Visibility = Visibility.Visible; KeysNote.Text = $"Another program already uses Ctrl + Alt + {string.Join(", ", taken)}, so GreenAnt can't. The others work.";
    }
    nint OnKey(nint h, int msg, nint w, nint l, ref bool handled)
    {
        if (msg != 0x0312 || w < 0x4700 || w > 0x4703) return 0; handled = true; var m = (Mode)(int)(w - 0x4700); Pick(m);
        if (!Shown) _tray?.ShowBalloonTip(2_000, "GreenAnt", $"{ModeNames[(int)m]} mode", System.Windows.Forms.ToolTipIcon.None);
        return 0;
    }
    void KeysClick(object o, RoutedEventArgs a) { if (!_ready) return; _e.S.ModeKeys = KeysBox.IsChecked == true; _e.Save(); UseKeys(); }
    [DllImport("user32.dll")] static extern bool RegisterHotKey(nint h, int id, uint mods, uint key);
    [DllImport("user32.dll")] static extern bool UnregisterHotKey(nint h, int id);

    // ---- drives ----
    DateTime _drivesRead; string? _driveSaid; List<DriveHealth.Drive> _drives = [];
    async Task CheckDrives(bool warn)
    {
        if (DateTime.Now - _drivesRead < TimeSpan.FromHours(6)) return; _drivesRead = DateTime.Now; _drives = await Task.Run(DriveHealth.Read);
        var said = DriveHealth.Warning(_drives); if (warn && said != null && said != _driveSaid) _tray?.ShowBalloonTip(15_000, "Drive warning", said, System.Windows.Forms.ToolTipIcon.Warning);
        _driveSaid = said;
    }
    string DriveNote => _driveSaid != null ? "\nDrive problem: back up now" : _drives.Count > 0 && _drives.All(d => d.Ok) ? $"\n{(_drives.Count == 1 ? "Drive is" : $"{_drives.Count} drives")} healthy" : "";

    // ---- apps to slow down ----
    void ShowCalmApps() => CalmApps.Text = string.Join(Environment.NewLine, _e.S.BackgroundApps);
    async void CalmAppsDone(object o, RoutedEventArgs a)
    {
        if (!_ready) return; var now = Settings.CleanApps(CalmApps.Text.Split('\n')); var was = _e.S.BackgroundApps; if (now.SequenceEqual(was)) { ShowCalmApps(); return; }
        _e.S.BackgroundApps = now; ShowCalmApps(); await Task.Run(() => { Hardware.SetEfficiency(was.Except(now, StringComparer.OrdinalIgnoreCase), false); _e.ApplyOptions(); }); // give full speed back to any you removed
    }
}
