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
    static readonly string[] Colours = ["#34D17B", "#2FB8FF", "#7A5CFF", "#FF4FA3", "#FF3B30", "#FF9F1A", "#FFE14D", "#FFFFFF"];
    readonly Engine _e = new(); readonly Metrics _m = new(); readonly Lighting _lights = new(); readonly LaptopButton _button = new();
    readonly DispatcherTimer _timer = new(); readonly System.Windows.Forms.NotifyIcon? _tray; readonly Queue<double> _watts = new();
    readonly bool _ready; bool _busy, _exit, _again, _painting, _onAc = true; DateTime _lastLog;

    public MainWindow(bool preview)
    {
        InitializeComponent();
        foreach (var d in new[] { GpuDial, CpuDial, RamDial, DiskDial }) { d.Track = (Brush)FindResource("Line"); d.Ink = (Brush)FindResource("Ink"); d.Fill = (Brush)FindResource("Green"); d.Hot = (Brush)FindResource("Amber"); }
        AutoBox.IsChecked = _e.S.AutoSaver; HzBox.IsChecked = _e.S.LowerRefresh; CalmBox.IsChecked = _e.S.CalmBackgroundApps; LogBox.IsChecked = _e.S.KeepBatteryHistory; ButtonBox.IsChecked = _e.S.FollowButton;
        BrightSlider.Value = _e.S.BatteryBrightness; LightSlider.Value = _e.S.LightBrightness; ShowBright();
        foreach (var c in Colours)
        {
            var b = new Button { Width = 34, Height = 34, Margin = new Thickness(0, 0, 8, 8), Background = (Brush)new BrushConverter().ConvertFromString(c)!, BorderBrush = Brushes.Transparent, BorderThickness = new Thickness(2), Tag = c, Cursor = System.Windows.Input.Cursors.Hand };
            System.Windows.Automation.AutomationProperties.SetName(b, "Set lights to " + c); b.Click += (_, _) => { _e.S.LightColour = c; _e.Save(); PaintLights(); }; Swatches.Children.Add(b);
        }
        _ready = true;
        Loaded += async (_, _) => await FindLights();
        if (preview) return;
        using var img = Application.GetResourceStream(new Uri("pack://application:,,,/ant.ico")).Stream;
        _tray = new() { Icon = new System.Drawing.Icon(img), Visible = true, Text = "GreenAnt", ContextMenuStrip = new() };
        _tray.ContextMenuStrip.Items.Add("Open", null, (_, _) => Reveal());
        _tray.ContextMenuStrip.Items.Add("Exit and restore normal settings", null, (_, _) => Quit());
        _tray.DoubleClick += (_, _) => Reveal();
        _button.Pressed += m => Dispatcher.BeginInvoke(() => { if (m is { } x && _e.S.FollowButton && _onAc) Pick(x); else Refresh(); });
        SystemEvents.PowerModeChanged += (_, a) => { if (a.Mode != PowerModes.Suspend) Dispatcher.BeginInvoke(() => { _watts.Clear(); Refresh(); }); };
        SystemEvents.SessionEnding += (_, _) => _e.Save();
        IsVisibleChanged += (_, _) => Pace(); StateChanged += (_, _) => Pace();
        _timer.Tick += (_, _) => Refresh(); Pace(); _timer.Start(); Refresh();
    }
    bool Shown => IsVisible && WindowState != WindowState.Minimized;
    void Pace() { _timer.Interval = TimeSpan.FromSeconds(!Shown ? 30 : _onAc ? 2 : 5); if (Shown) Refresh(); }
    public void Reveal() { Show(); WindowState = WindowState.Normal; Activate(); }
    void Quit() { _e.Restore(); _exit = true; _tray!.Visible = false; Application.Current.Shutdown(); }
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
        bool shown = Shown || !act;
        var (b, g, p, hz, bright, s) = await Task.Run(() =>
        {
            var b = Hardware.ReadBattery(); if (act) _e.Update(b.OnAc);
            var g = Hardware.ReadGraphics(); var p = shown ? Hardware.FindPanel() : null;
            return (b, g, p, p == null ? 0 : Hardware.RefreshRate(p.Device), p == null ? -1 : Hardware.Brightness(), shown ? _m.Read(b.OnAc || !g.IntelPresent) : null);
        });
        bool changed = _onAc != b.OnAc; _onAc = b.OnAc; if (changed) Pace();
        if (b.Watts > 0) { _watts.Enqueue(b.Watts); while (_watts.Count > 12) _watts.Dequeue(); }
        if (act && !b.OnAc && DateTime.Now - _lastLog > TimeSpan.FromSeconds(60)) { _e.LogBattery(b, g); _lastLog = DateTime.Now; }
        double w = _watts.Count == 0 ? 0 : _watts.Average();
        if (b.OnAc || w == 0) { BatBig.Text = $"{b.Percent}%"; BatNote.Text = b.OnAc ? "Plugged in" : "On battery, measuring power use…"; }
        else { var t = TimeSpan.FromHours(b.RemainingWh / w); BatBig.Text = $"{(int)t.TotalHours} h {t.Minutes:00} min left"; BatNote.Text = $"{b.Percent}% charge, using {w:0.0} W. A full charge would last about {b.FullWh / w:0.0} hours at this rate."; }
        if (_tray != null) _tray.Text = $"GreenAnt: {_e.Current}, {b.Percent}%" + (b.OnAc ? "" : $", {w:0} W");
        var btns = new[] { M0, M1, M2, M3 }; _painting = true; for (int i = 0; i < 4; i++) btns[i].IsChecked = (int)_e.Current == i; _painting = false;
        Last.Text = _e.LastAction;
        ButtonNote.Text = _button.Name == null ? "No supported performance button found on this laptop." : $"Laptop button is set to: {_button.Name}"; ButtonBox.IsEnabled = _button.Name != null;
        if (s == null) return;
        CpuDial.Set(s.Cpu); GpuDial.Set(s.Gpu); RamDial.Set(100 * s.RamUsedGb / s.RamTotalGb); DiskDial.Set(100 * (1 - s.DriveFreeGb / s.DriveTotalGb));
        CpuNote.Text = $"{Environment.ProcessorCount} threads"; RamNote.Text = $"{s.RamUsedGb:0.0} of {s.RamTotalGb:0} GB in use"; DiskNote.Text = $"{s.DriveFreeGb:0} GB free of {s.DriveTotalGb:0} GB\n{s.Disk:0}% busy";
        var bits = new List<string>(); if (s.GpuTemp is { } c) bits.Add($"{c} °C"); if (s.GpuWatts is { } gw) bits.Add($"{gw:0} W");
        GpuNote.Text = string.Join(", ", bits) + (s.VramUsedGb is { } v ? $"\n{v:0.0} of {s.VramTotalGb:0} GB video memory" : g.NvidiaPresent ? (g.NvidiaAsleep ? "NVIDIA asleep" : "NVIDIA details paused to save power") : "");
        bool nvScreen = p?.Adapter.Contains("NVIDIA") ?? false; GfxTitle.Foreground = (Brush)FindResource(g.NvidiaPresent && (!g.IntelPresent || nvScreen) ? "Amber" : "Ink");
        string screen = p == null ? "Laptop screen is off or closed." : $"Laptop screen: {hz} Hz, brightness {bright}%.";
        (GfxTitle.Text, GfxNote.Text) = (g.IntelPresent, g.NvidiaPresent) switch
        {
            (_, false) => ("Graphics", screen),
            (false, true) => ("NVIDIA is running everything", "No Intel graphics are active, so the NVIDIA chip can't sleep and battery life suffers. If your laptop has a hybrid graphics setting, turn it on in its BIOS or its maker's app, then restart.\n" + screen),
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
        _e.S.AutoSaver = AutoBox.IsChecked == true; _e.S.LowerRefresh = HzBox.IsChecked == true; _e.S.CalmBackgroundApps = CalmBox.IsChecked == true; _e.S.KeepBatteryHistory = LogBox.IsChecked == true; _e.S.FollowButton = ButtonBox.IsChecked == true;
        await Task.Run(_e.ApplyOptions); Refresh();
    }
    void ShowBright() => BrightText.Text = $"Brightness limit in Battery Saver: {BrightSlider.Value:0}%";
    async void BrightChanged(object o, RoutedPropertyChangedEventArgs<double> a) { if (!_ready) return; ShowBright(); _e.S.BatteryBrightness = (int)BrightSlider.Value; await Task.Run(_e.ApplyOptions); }

    public async Task FindLights()
    {
        try { await _lights.FindAsync(); } catch (Exception x) { LightNote.Text = "Windows couldn't list your lights: " + x.Message; return; }
        if (_lights.Names.Count == 0) { LightNote.Text = "No lights that support Windows Dynamic Lighting were found."; return; }
        LightNote.Text = string.Join(", ", _lights.Names) + ". Windows lets GreenAnt colour these while this window is in front."; LightPanel.Visibility = Visibility.Visible; MarkSwatch();
    }
    void MarkSwatch() { foreach (Button b in Swatches.Children) b.BorderBrush = (string)b.Tag == _e.S.LightColour ? (Brush)FindResource("Ink") : Brushes.Transparent; }
    void PaintLights() { MarkSwatch(); var c = (Color)ColorConverter.ConvertFromString(_e.S.LightColour); try { _lights.Set(c.R, c.G, c.B, _e.S.LightBrightness / 100.0); } catch (Exception x) { LightNote.Text = "The lights didn't accept that: " + x.Message; } }
    void LightChanged(object o, RoutedPropertyChangedEventArgs<double> a) { if (!_ready) return; _e.S.LightBrightness = (int)LightSlider.Value; _e.Save(); PaintLights(); }
}
