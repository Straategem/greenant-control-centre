using System.Windows;
using System.Windows.Controls;
using System.Windows.Input;
using System.Windows.Media;
namespace GreenAnt;

/// The Battery, Fans and Lighting tabs.
public partial class MainWindow
{
    readonly Lighting _lights = new(); readonly NvidiaApps _nvApps = new(); readonly BusyPrograms _busyApps = new();
    int[] _cpu = FanCurve.MakeSafe(null, FanCurve.CpuFloor), _gpu = FanCurve.MakeSafe(null, FanCurve.GpuFloor); bool _onGpu, _curvesLoaded, _fanEdited; FanStatus? _fan;

    Brush B(string key) => (Brush)FindResource(key);
    async void TabChanged(object o, SelectionChangedEventArgs a) { if (!_ready || !ReferenceEquals(a.OriginalSource, Tabs)) return; await OpenPage(); }
    /// Each tab reads its own data, and only while it's open.
    async Task RefreshPage()
    {
        if (Tabs.SelectedIndex == 1) await ShowBatteryPage(); else if (Tabs.SelectedIndex == 2) await ShowFans(await FanClient.Ask(new("status")));
    }
    /// These pages have controls you may be using, so they are only drawn again when you open them.
    async Task OpenPage() { if (Tabs.SelectedIndex == 4) ListGames(); else if (Tabs.SelectedIndex == 5) await ShowStartup(); else if (Tabs.SelectedIndex == 7) await ShowMyPc(); else await RefreshPage(); }

    // ---- battery ----
    async Task ShowBatteryPage()
    {
        var (b, g, apps, report, check, busy) = await Task.Run(() => { var b = Hardware.ReadBattery(); return (b, Hardware.ReadGraphics(), _nvApps.Read(), BatteryReport.Read(_e.HistoryFile, b.FullWh), GraphicsCheck.Read(), _busyApps.Read()); }); ShowBusy(busy); ShowSwitchCheck(g, check);
        AwakeRows.Children.Clear();
        AwakeNote.Text = !g.NvidiaPresent ? "This laptop has no NVIDIA chip switched on." : g.NvidiaAsleep ? "Nothing. The NVIDIA chip is asleep."
            : !g.IntelPresent ? "It can't sleep in this setup, because it runs every screen. Once the hybrid graphics mode is on, the programs below are the ones to look at." : "Close these, or set them to Power saving in Windows Settings > System > Display > Graphics. A screen plugged into the NVIDIA chip also keeps it awake.";
        if (g.NvidiaPresent && !g.NvidiaAsleep) foreach (var x in apps.Take(12)) AwakeRows.Children.Add(Line(x.Name, $"{x.Use:0}%   {x.MemoryMb:0} MB"));
        ReportRows.Children.Clear();
        int total = report.Sum(r => r.Minutes);
        ReportNote.Text = total == 0 ? "Turn this on, then use the laptop unplugged for 15 minutes to see your real power use." : "Average power use on battery, and how long a full charge would last at that rate.";
        foreach (var r in report) ReportRows.Children.Add(Line(r.Setup, r.Minutes < 5 ? $"{r.Minutes} of 5 minutes needed" : $"{r.Watts:0.0} W   {r.HoursFull:0.0} hours"));
    }
    void ShowBusy(List<BusyPrograms.Row>? all)
    {
        if (all == null) return; BusyRows.Children.Clear(); foreach (var r in all.Take(6)) BusyRows.Children.Add(Line(r.Name, $"{r.Percent:0.0}%"));
        BusyNote.Text = all.Count == 0 ? "Nothing much. That's ideal for battery life." : "The busiest programs right now. Closing ones you don't need helps the battery and keeps the laptop cooler.";
    }
    UIElement Line(string left, string right)
    {
        var d = new DockPanel { Margin = new Thickness(0, 4, 0, 4) }; var r = new TextBlock { Text = right, }; r.SetResourceReference(ForegroundProperty, "Dim"); DockPanel.SetDock(r, Dock.Right);
        d.Children.Add(r); d.Children.Add(new TextBlock { Text = left, TextTrimming = TextTrimming.CharacterEllipsis, TextWrapping = TextWrapping.NoWrap }); return d;
    }

    // ---- fans ----
    async Task ShowFans(FanStatus? s)
    {
        _fan = s; bool ok = s is { Supported: true }; FanPanel.IsEnabled = ok; FanPanel.Opacity = ok ? 1 : .4;
        if (s == null && !TestedModel) FanNote.Text = "Nobody has tested fan control on this model yet, so GreenAnt leaves its fans alone. To help add it, copy the report from the My PC tab into an issue on GitHub.";
        else if (s == null) FanNote.Text = await Task.Run(() => FanClient.Installed) ? "The GreenAnt fan service isn't answering." : "Fan control is an optional extra that needs admin approval once. To add it, run install-fan-control.ps1 from the GreenAnt download.";
        else FanNote.Text = !ok ? s.Message : (s.Applied ? "Your curves are controlling the fans." : "The laptop is controlling the fans.") + (_fanEdited ? " You have changes that aren't in use yet." : "") + (s.Message == "" ? "" : " " + s.Message);
        if (ok)
        {
            FanCpu.Text = $"{s!.CpuTemp} °C"; FanGpu.Text = $"{s.GpuTemp} °C"; Fan1.Text = $"{s.Fan1Rpm:N0} rpm"; Fan2.Text = $"{s.Fan2Rpm:N0} rpm"; Fan1Note.Text = $"Fan 1, {s.Fan1Pct}%"; Fan2Note.Text = $"Fan 2, {s.Fan2Pct}%";
            if (!_curvesLoaded) { if (s.Cpu != null) _cpu = s.Cpu; if (s.Gpu != null) _gpu = s.Gpu; _curvesLoaded = true; ShowCurve(); }
            Curve.ShowTemp(_onGpu ? s.GpuTemp : s.CpuTemp); FanStop.IsEnabled = s.Enabled; FanApply.IsEnabled = !s.Applied || _fanEdited;
        }
    }
    void ShowCurve()
    {
        Curve.Show(_onGpu ? _gpu : _cpu, _onGpu ? FanCurve.GpuFloor : FanCurve.CpuFloor); if (_fan != null) Curve.ShowTemp(_onGpu ? _fan.GpuTemp : _fan.CpuTemp);
        (_onGpu ? GpuCurveBtn : CpuCurveBtn).FontWeight = FontWeights.Bold; (_onGpu ? CpuCurveBtn : GpuCurveBtn).FontWeight = FontWeights.Normal;
        foreach (var (btn, on) in new[] { (CpuCurveBtn, !_onGpu), (GpuCurveBtn, _onGpu) }) { btn.SetResourceReference(BackgroundProperty, on ? "Sel" : "Card"); btn.SetResourceReference(BorderBrushProperty, on ? "Green" : "Line"); }
    }
    void CurveClick(object o, RoutedEventArgs a) { _onGpu = o == GpuCurveBtn; ShowCurve(); }
    void CurveEdited() { if (_onGpu) _gpu = Curve.Value; else _cpu = Curve.Value; _fanEdited = true; FanApply.IsEnabled = true; }
    void PresetClick(object o, RoutedEventArgs a)
    {
        int[] c = ((string)((Button)o).Tag) switch { "0" => [0, 0, 25, 25, 30, 35, 45, 60, 75, 90, 100], "2" => [30, 35, 40, 50, 60, 70, 80, 90, 100, 100, 100], _ => FanCurve.Default };
        _cpu = FanCurve.MakeSafe(c, FanCurve.CpuFloor); _gpu = FanCurve.MakeSafe(c, FanCurve.GpuFloor); _fanEdited = true; FanApply.IsEnabled = true; ShowCurve();
    }
    async void FanApplyClick(object o, RoutedEventArgs a) => await SendFans(true);
    async void FanStopClick(object o, RoutedEventArgs a) => await SendFans(false);
    async Task SendFans(bool on) { FanNote.Text = "Working…"; FanApply.IsEnabled = FanStop.IsEnabled = false; var s = await FanClient.Ask(new("set", on, _cpu, _gpu)); if (s is { Supported: true } && s.Enabled == on) _fanEdited = false; await ShowFans(s); }

    // ---- lighting ----
    Light? Picked => (LightList.SelectedItem as ListBoxItem)?.Tag as Light;
    LightChoice Choice(Light l) => _e.S.Lights.TryGetValue(l.Id, out var c) ? c : new("#34D17B", 60);
    static Color Parse(string s) => (Color)ColorConverter.ConvertFromString(s);
    void StartLights()
    {
        _lights.Arrived += l => Dispatcher.BeginInvoke(() => { if (!l.NeedsFocus || IsActive) Send(l, false); }); // put your colour back on a device that was just plugged in
        _lights.Changed += () => Dispatcher.BeginInvoke(() => { ListLights(); ShowGear(); }); _lights.Failed += m => Dispatcher.BeginInvoke(() => LightNote.Text = "Couldn't change " + m);
        Activated += (_, _) => { foreach (var l in _lights.All) if (l.NeedsFocus) Send(l, false); };
        Task.Run(_lights.Start);
    }
    /// Only touches lights you have picked a colour for.
    void Send(Light l, bool keep) { if (_e.S.Lights.TryGetValue(l.Id, out var c)) { var see = Shaded(c); var x = Parse(see.Colour); _lights.Set(l, x.R, x.G, x.B, c.Brightness, keep && see == c); } }
    void SendAll() { foreach (var l in _lights.All) if (!l.NeedsFocus || IsActive) Send(l, false); }
    void ListLights()
    {
        var was = Picked?.Id; var all = _lights.All; LightList.Items.Clear();
        foreach (var l in all)
        {
            var pic = new DevicePicture { Width = 72, Height = 46, Margin = new Thickness(0, 0, 14, 0), Kind = l.Kind }; if (_e.S.Lights.TryGetValue(l.Id, out var c)) { pic.Glow = Parse(Shaded(c).Colour); pic.Level = c.Brightness; }
            var row = new DockPanel(); row.Children.Add(pic); row.Children.Add(new TextBlock { Text = l.Name, VerticalAlignment = VerticalAlignment.Center, TextWrapping = TextWrapping.Wrap });
            var item = new ListBoxItem { Content = row, Tag = l }; System.Windows.Automation.AutomationProperties.SetName(item, l.Name); LightList.Items.Add(item);
        }
        LightNote.Text = all.Count == 0 ? "No supported lights found. GreenAnt works with anything that supports Windows Dynamic Lighting, and some built-in laptop lights." : "New devices appear here when you plug them in.";
        LightList.SelectedIndex = all.Count == 0 ? -1 : Math.Max(0, all.FindIndex(l => l.Id == was)); ListProfiles();
    }
    void LightPicked(object o, SelectionChangedEventArgs a) => ShowPicked();
    void ShowPicked()
    {
        PickPanel.Visibility = Picked == null ? Visibility.Collapsed : Visibility.Visible; if (Picked is not { } l) return;
        var c = Choice(l); _painting = true; Picker.Show(Parse(c.Colour)); LightSlider.Value = c.Brightness; _painting = false; ShowColour(c); ShowFollow();
        PickName.Text = l.Name; PickPicture.Kind = l.Kind; PickNote.Text = l.NeedsFocus ? "Your colour is also saved in Windows' own lighting settings, so it stays when GreenAnt isn't in front." : "If your laptop maker's app changes these lights, pick your colour again.";
    }
    void ShowColour(LightChoice c) { Hex.Text = c.Colour; Swatch.Background = new SolidColorBrush(Parse(c.Colour)); LightBright.Text = $"Brightness: {c.Brightness}%"; PickPicture.Glow = Parse(Picked is { } p ? Seen(p).Colour : c.Colour); PickPicture.Level = c.Brightness; if (LightList.SelectedItem is ListBoxItem { Content: DockPanel d } && d.Children[0] is DevicePicture pic && _e.S.Lights.ContainsKey(Picked!.Id)) { pic.Glow = PickPicture.Glow; pic.Level = c.Brightness; } }
    void Use(Light l, LightChoice c, bool done) { _e.S.Lights[l.Id] = c; Send(l, done); if (done) { _e.Save(); ListProfiles(); } }
    void ColourPicked(Color x, bool done) { if (Picked is not { } l) return; var c = Choice(l) with { Colour = $"#{x.R:X2}{x.G:X2}{x.B:X2}" }; Use(l, c, done); ShowColour(c); }
    void LightChanged(object o, RoutedPropertyChangedEventArgs<double> a) { if (!_ready || _painting || Picked is not { } l) return; var c = Choice(l) with { Brightness = (int)LightSlider.Value }; Use(l, c, true); ShowColour(c); }
    void HexKey(object o, KeyEventArgs a) { if (a.Key == Key.Enter) HexUse(); }
    void HexDone(object o, KeyboardFocusChangedEventArgs a) => HexUse();
    void HexUse()
    {
        if (Picked is not { } l) return; var t = Hex.Text.Trim(); if (!t.StartsWith('#')) t = "#" + t; var now = Choice(l);
        if (!System.Text.RegularExpressions.Regex.IsMatch(t, "^#[0-9A-Fa-f]{6}$")) { Hex.Text = now.Colour; return; }
        if (t.Equals(now.Colour, StringComparison.OrdinalIgnoreCase)) return; var c = now with { Colour = t.ToUpperInvariant() }; Use(l, c, true); Picker.Show(Parse(c.Colour)); ShowColour(c);
    }
    void AllClick(object o, RoutedEventArgs a) { if (Picked is not { } l) return; var c = Choice(l); foreach (var x in _lights.All) { _e.S.Lights[x.Id] = c; Send(x, true); } _e.Save(); ListLights(); }
}
