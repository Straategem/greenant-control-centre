using System.ComponentModel;
using System.Windows;
using System.Windows.Controls;
using System.Windows.Interop;
using System.Windows.Media;
using System.Windows.Threading;
using Microsoft.Win32;
namespace GreenAnt;

public partial class MainWindow : Window
{
    readonly Engine _e = new(); readonly Metrics _m = new(); readonly LaptopButton _button = new();
    readonly DispatcherTimer _timer = new(); readonly System.Windows.Forms.NotifyIcon? _tray; readonly Queue<double> _watts = new();
    bool _ready, _busy, _exit, _again, _painting, _onAc = true; DateTime _lastLog;

    public MainWindow(bool preview)
    {
        InitializeComponent();
        ShowOptions();
        UseTheme(Light); Curve.Edited += CurveEdited; Picker.Picked += ColourPicked; ShowCurve();
        StartWatts(); ShowDonate(); _ready = true; StartLights(); ListGames();
        if (preview) return;
        using var img = Application.GetResourceStream(new Uri("pack://application:,,,/ant.ico")).Stream;
        _tray = new() { Icon = new System.Drawing.Icon(img), Visible = true, Text = "GreenAnt", ContextMenuStrip = new() };
        _tray.ContextMenuStrip.Items.Add("Open", null, (_, _) => Reveal());
        _tray.ContextMenuStrip.Items.Add("Exit and restore normal settings", null, (_, _) => Quit());
        _tray.DoubleClick += (_, _) => Reveal();
        _button.Pressed += m => Dispatcher.BeginInvoke(() => { if (m is { } x && _e.S.FollowButton && _onAc) { _sentMode = -1; Pick(x); } else Refresh(); });
        SystemEvents.PowerModeChanged += (_, a) => { if (a.Mode != PowerModes.Suspend) Dispatcher.BeginInvoke(() => { _watts.Clear(); _sentMode = -1; /* the laptop may have reset itself */ Refresh(); SendAll(); }); };
        SystemEvents.SessionEnding += (_, _) => _e.Save();
        IsVisibleChanged += (_, _) => Pace(); StateChanged += (_, _) => Pace();
        _timer.Tick += (_, _) => Refresh(); Pace(); _timer.Start(); Refresh(); StartGames(); UseKeys();
    }
    /// Sets every control from your settings, without the controls answering back.
    void ShowOptions()
    {
        bool was = _ready; _ready = false;
        AutoBox.IsChecked = _e.S.AutoSaver; HzBox.IsChecked = _e.S.LowerRefresh; CalmBox.IsChecked = _e.S.CalmBackgroundApps; LogBox.IsChecked = _e.S.KeepBatteryHistory; ButtonBox.IsChecked = _e.S.FollowButton; RemindBox.IsChecked = _e.S.ChargeReminder; HeatBox.IsChecked = _e.S.HeatAlerts; KeysBox.IsChecked = _e.S.ModeKeys; ShowCalmApps();
        BrightSlider.Value = _e.S.BatteryBrightness; ShowBright(); ShowFollow(); SetWatts();
        _ready = was;
    }
    bool Shown => IsVisible && WindowState != WindowState.Minimized;
    void Pace() { _timer.Interval = TimeSpan.FromSeconds(!Shown ? _playing != null ? 5 : 30 : _onAc ? 2 : 5); if (Shown) Refresh(); }
    public void Reveal() { Show(); WindowState = WindowState.Normal; Activate(); }
    void Quit() { _gameTimer.Stop(); LightsBack(); if (_follow != null) { _follow = null; SendAll(); } _lights.Finish(1500); _e.Restore(); DropLimit(); _exit = true; _tray!.Visible = false; Application.Current.Shutdown(); }
    protected override void OnClosing(CancelEventArgs a) { if (!_exit && _tray != null) { a.Cancel = true; Hide(); } base.OnClosing(a); }

    async void Refresh()
    {
        if (_busy) { _again = true; return; }
        _busy = true;
        try { do { _again = false; await RefreshOnce(true); } while (_again); } finally { _busy = false; }
    }
    /// Reads the hardware off the UI thread, then draws it.
    public async Task RefreshOnce(bool act)
    {
        bool shown = Shown || !act, watch = shown || _playing != null || _onAc && _e.S.Follow == LightFollow.Temperature; // keep the graphs going while you play
        var (b, g, p, hz, bright, s) = await Task.Run(() =>
        {
            var b = Hardware.ReadBattery(); if (act) _e.Update(b.OnAc);
            var g = Hardware.ReadGraphics(); var p = shown ? Hardware.FindPanel() : null;
            return (b, g, p, p == null ? 0 : Hardware.RefreshRate(p.Device), p == null ? -1 : Hardware.Brightness(), watch ? _m.Read(b.OnAc || !g.IntelPresent) : null);
        });
        bool changed = _onAc != b.OnAc; _onAc = b.OnAc; if (changed) { Pace(); if (act) LookForGames(); }
        if (b.Watts > 0) { _watts.Enqueue(b.Watts); while (_watts.Count > 12) _watts.Dequeue(); }
        if (act && !b.OnAc && DateTime.Now - _lastLog > TimeSpan.FromSeconds(60)) { _e.LogBattery(b, g); _lastLog = DateTime.Now; }
        double w = _watts.Count == 0 ? 0 : _watts.Average();
        if (b.OnAc || w == 0) { BatBig.Text = $"{b.Percent}%"; BatNote.Text = b.OnAc ? "Plugged in" : "On battery, measuring power use…"; }
        else { var t = TimeSpan.FromHours(b.RemainingWh / w); BatBig.Text = $"{(int)t.TotalHours}h {t.Minutes:00}m left"; BatNote.Text = $"{b.Percent}% charged, using {w:0.0} W. A full charge lasts about {b.FullWh / w:0.0} hours."; }
        if (_tray != null) _tray.Text = $"GreenAnt: {ModeNames[(int)_e.Current]}, {b.Percent}%" + (b.OnAc ? "" : $", {w:0} W");
        var btns = new[] { M0, M1, M2, M3 }; _painting = true; for (int i = 0; i < 4; i++) btns[i].IsChecked = (int)_e.Current == i; _painting = false;
        Last.Text = _playing is { } pg ? $"Playing {pg.Name}. {_e.LastAction}" : _e.LastAction;
        ShowLaptopMode(); ShowWatts(); if (act) SyncLaptopMode(); await ShowHealth(act); await ShowCare(b, act);
        _percent = b.Percent; _gpuTemp = s?.GpuTemp ?? 0; if (act) FollowNow();
        CheckHeat(s); await CheckDrives(act); if (s == null) return; if (shown) await RefreshPage();
        double ram = 100 * s.RamUsedGb / s.RamTotalGb, used = 100 * (1 - s.DriveFreeGb / s.DriveTotalGb); ShowGraphs(s, ram);
        foreach (var (val, v) in new[] { (GpuVal, s.Gpu), (CpuVal, s.Cpu), (RamVal, ram), (DiskVal, s.Disk) }) { val.Text = $"{v:0}%"; val.SetResourceReference(ForegroundProperty, v >= 90 ? "Amber" : "Ink"); }
        var cpu = new List<string>(); if (_cpuTemp > 0) cpu.Add($"{_cpuTemp} °C"); if (s.CpuWatts is { } cw) cpu.Add($"{cw:0} W"); CpuNote.Text = $"{string.Join(", ", cpu)}\n{Environment.ProcessorCount} threads".Trim(); RamNote.Text = $"{s.RamUsedGb:0.0} of {s.RamTotalGb:0} GB in use"; DiskNote.Text = $"{s.DriveFreeGb:0} of {s.DriveTotalGb:0} GB free{DriveNote}"; DiskNote.SetResourceReference(ForegroundProperty, _driveSaid != null || used >= 90 ? "Amber" : "Dim");
        var bits = new List<string>(); if (s.GpuTemp is { } c) bits.Add($"{c} °C"); if (s.GpuWatts is { } gw) bits.Add($"{gw:0} W");
        GpuNote.Text = string.Join(", ", bits) + (s.VramUsedGb is { } v2 ? $"\n{v2:0.0} of {s.VramTotalGb:0} GB video memory" : g.NvidiaAsleep ? "NVIDIA is asleep" : g.NvidiaPresent ? "Details paused to save power" : "");
        bool nvScreen = p?.Adapter.Contains("NVIDIA") ?? false; GfxTitle.SetResourceReference(ForegroundProperty, g.NvidiaPresent && (!g.IntelPresent || nvScreen) ? "Amber" : "Ink");
        string screen = p == null ? "Laptop screen is off or closed." : $"Laptop screen: {hz} Hz, brightness {bright}%.";
        (GfxTitle.Text, GfxNote.Text) = (g.IntelPresent, g.NvidiaPresent) switch
        {
            (_, false) => ("Graphics", screen),
            (false, true) => ("NVIDIA is running everything", "It can't sleep, which costs battery life. Your laptop's hybrid graphics mode would let it. Read the checks in the Battery tab first.\n" + screen),
            _ when nvScreen => ("NVIDIA is running the laptop screen", screen),
            _ when g.NvidiaAsleep => ("Intel graphics on, NVIDIA asleep", "The best state for battery life. " + screen),
            _ => ("Intel graphics on, NVIDIA awake", "An app or external monitor is using the NVIDIA chip. " + screen),
        };
    }
    void ModeClick(object o, RoutedEventArgs a) { if (_ready && !_painting) Pick((Mode)int.Parse((string)((RadioButton)o).Tag)); }
    async void Pick(Mode m) { bool ac = _onAc; await Task.Run(() => _e.Choose(m, ac)); Refresh(); }
    async void OptionClick(object o, RoutedEventArgs a)
    {
        if (!_ready) return;
        _e.S.AutoSaver = AutoBox.IsChecked == true; _e.S.LowerRefresh = HzBox.IsChecked == true; _e.S.CalmBackgroundApps = CalmBox.IsChecked == true; _e.S.KeepBatteryHistory = LogBox.IsChecked == true; _e.S.FollowButton = ButtonBox.IsChecked == true; _e.S.HeatAlerts = HeatBox.IsChecked == true;
        await Task.Run(_e.ApplyOptions); Refresh();
    }
    void ShowBright() => BrightText.Text = $"Brightness limit in Battery Saver: {BrightSlider.Value:0}%";
    async void BrightChanged(object o, RoutedPropertyChangedEventArgs<double> a) { if (!_ready) return; ShowBright(); _e.S.BatteryBrightness = (int)BrightSlider.Value; await Task.Run(_e.ApplyOptions); }

}
