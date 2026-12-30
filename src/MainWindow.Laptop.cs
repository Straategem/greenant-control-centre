using System.Windows;
namespace GreenAnt;

/// Keeps the laptop's own mode and its button light in step with GreenAnt, and watches battery health.
public partial class MainWindow
{
    static int LaptopModeFor(Mode m) => m switch { Mode.Quiet => 0, Mode.Balanced => 1, Mode.Performance => 2, _ => 3 };
    static readonly string[] LaptopModes = ["Office (green)", "Balance (blue)", "Turbo (purple)", "Custom (white)"];
    int _laptopMode = -1, _sentMode = -1, _care = -1; bool _sendingMode; BatteryHealth.Info? _health; DateTime _healthRead, _careRead;

    int _sentWatts; bool? _service; DateTime _retryAt;
    (int Mode, int Watts) Wanted { get { var m = _e.Current; int l = LaptopModeFor(m); return (l, WattLimit.Effective(l, _e.S.WattLimits[(int)m])); } }

    /// Sends a mode and its watt limit once per change. The maker's app also reacts to its button and the charger, so check again a little later.
    async void SyncLaptopMode()
    {
        if (_sendingMode || !_e.S.FollowButton || Wanted == (_sentMode, _sentWatts) || DateTime.Now < _retryAt) return;
        _sendingMode = true;
        try
        {
            _service = await Task.Run(() => FanClient.Installed); if (_service == false) { (_sentMode, _sentWatts) = Wanted; return; }
            while (_e.S.FollowButton && Wanted != (_sentMode, _sentWatts))
            {
                var want = Wanted; (_sentMode, _sentWatts) = want; Took(await FanClient.Ask(new("mode", Mode: want.Mode, Watts: want.Watts)));
                await Task.Delay(5000); if (Wanted != want) continue;
                var s = await FanClient.Ask(new("status")); if (s is { Supported: true } && (s.LaptopMode, s.Watts) != want) s = await FanClient.Ask(new("mode", Mode: want.Mode, Watts: want.Watts)); Took(s);
                if (s is not { Supported: true }) { _sentMode = -1; _retryAt = DateTime.Now.AddSeconds(30); return; } // the service may not be ready yet, so ask again soon
            }
        }
        finally { _sendingMode = false; ShowWatts(); }
    }

    // ---- processor watt limits ----
    int _limit; readonly System.Windows.Threading.DispatcherTimer _wattSave = new() { Interval = TimeSpan.FromMilliseconds(700) };
    (System.Windows.Controls.Slider Slider, System.Windows.Controls.TextBlock Text)[] WattRows => [(W0, W0Text), (W1, W1Text), (W2, W2Text), (W3, W3Text)];
    void SetWatts()
    {
        for (int i = 0; i < 4; i++)
        {
            var (slider, _) = WattRows[i]; int max = WattLimit.Max[LaptopModeFor((Mode)i)], w = _e.S.WattLimits[i];
            slider.Minimum = WattLimit.Min; slider.Maximum = max; slider.Value = w <= 0 ? max : Math.Clamp(w, WattLimit.Min, max);
        }
        ShowWatts();
    }
    void StartWatts() => _wattSave.Tick += (_, _) => { _wattSave.Stop(); _e.Save(); SyncLaptopMode(); }; // wait until the slider rests
    void WattChanged(object o, RoutedPropertyChangedEventArgs<double> a)
    {
        if (!_ready) return; var s = (System.Windows.Controls.Slider)o; int i = int.Parse((string)s.Tag);
        _e.S.WattLimits[i] = s.Value >= s.Maximum ? 0 : (int)s.Value; ShowWatts(); _wattSave.Stop(); _wattSave.Start();
    }
    void ShowWatts()
    {
        for (int i = 0; i < 4; i++) { var (slider, text) = WattRows[i]; text.Text = slider.Value < slider.Maximum ? $"{slider.Value:0} W" : i == 0 ? $"{WattLimit.CustomOwn} W" : "Laptop's own"; }
        bool can = _service != false && _e.S.FollowButton; WattBox.IsEnabled = can; WattBox.Opacity = can ? 1 : .4;
        WattNote.Text = !_e.S.FollowButton ? "Turn on the link with the performance button to use these."
            : _service == false ? "To use these, add GreenAnt's optional laptop service. See the Fans tab."
            : "Processor watt limits. Lower means cooler and longer on battery, but slower in heavy work. All the way right is the laptop's own limit." + (_limit > 0 ? $" In force now: {_limit} W." : "");
    }
    /// GreenAnt won't be there to look after a limit once it has exited, so give the laptop its own back.
    void DropLimit() { if (_limit > 0 && _laptopMode >= 0 && _limit != WattLimit.Effective(_laptopMode, 0)) { int m = _laptopMode; Task.Run(() => FanClient.Ask(new("mode", Mode: m))).Wait(12_000); } }
    void Took(FanStatus? s) { if (s is { Supported: true }) { _laptopMode = s.LaptopMode; _care = s.ChargeCare; _limit = s.Watts; } ShowLaptopMode(); ShowWatts(); }
    void ShowLaptopMode()
    {
        ButtonBox.IsEnabled = _button.Name != null;
        ButtonNote.Text = _button.Name == null ? "No supported performance button found on this laptop."
            : _laptopMode >= 0 ? $"Laptop mode and button light: {LaptopModes[_laptopMode]}" : $"Laptop button is set to: {_button.Name}. To let GreenAnt change the button's light too, add its optional laptop service.";
    }

    // ---- battery care ----
    bool _careBusy, _reminded; bool? _careAc;
    async Task ShowCare(Hardware.Battery b, bool act)
    {
        bool can = _care >= 0; CareBox.IsEnabled = can && !_careBusy; CareBox.Opacity = can ? 1 : .4;
        _painting = true; Care0.IsChecked = _care == 0; Care1.IsChecked = _care == 1; Care2.IsChecked = _care == 2; _painting = false;
        bool once = _e.S.CareAfterFullCharge >= 0;
        CareNote.Text = !can ? "Your laptop's charge limit can't be changed from GreenAnt here. Look for a battery care or charge limit setting in your laptop maker's app."
            : once ? "Charging fully this once. Your battery care setting comes back when you unplug."
            : _care switch { 0 => "Longest time unplugged, but staying full wears the battery faster.", 1 => "Charges a little less, for a mix of plugged-in and battery use.", _ => "Charges less. Best if the laptop is plugged in most of the time." };
        FullOnce.Visibility = can && (_care > 0 || once) ? Visibility.Visible : Visibility.Collapsed; FullOnce.Content = once ? "Cancel full charge" : "Charge fully once";
        CareTip.Text = b.OnAc && b.Percent >= 95 && _care <= 0 ? "Tip: it's plugged in and full. If it stays like this for days, a charge limit will help it last." : "Tip: heat wears batteries too. Keep the vents clear, and use Quiet or Balanced when you don't need full speed.";
        if (!act) return;
        if (_careAc == true && !b.OnAc && once) { int back = _e.S.CareAfterFullCharge; if (await SetCare(back)) { _e.S.CareAfterFullCharge = -1; _e.Save(); } }
        _careAc = b.OnAc;
        if (b.OnAc || b.Percent > 25) _reminded = false;
        else if (b.Percent <= 20 && !_reminded && _e.S.ChargeReminder && _tray != null) { _reminded = true; _tray.ShowBalloonTip(10_000, "Time to charge", $"Battery is at {b.Percent}%. Charging before it runs flat helps it last.", System.Windows.Forms.ToolTipIcon.Info); }
    }
    async Task<bool> SetCare(int level)
    {
        if (_careBusy) return false; _careBusy = true;
        try { var s = await FanClient.Ask(new("care", Mode: level)); Took(s); return s?.ChargeCare == level; } finally { _careBusy = false; }
    }
    async void CareClick(object o, RoutedEventArgs a)
    {
        if (!_ready || _painting) return; int level = int.Parse((string)((System.Windows.Controls.RadioButton)o).Tag);
        _e.S.CareAfterFullCharge = -1; _e.Save(); if (!await SetCare(level)) CareNote.Text = "The laptop didn't accept that setting."; Refresh();
    }
    async void FullOnceClick(object o, RoutedEventArgs a)
    {
        int back = _e.S.CareAfterFullCharge, now = _care;
        if (back >= 0) { if (await SetCare(back)) { _e.S.CareAfterFullCharge = -1; _e.Save(); } }
        else if (now > 0) { _e.S.CareAfterFullCharge = now; _e.Save(); if (!await SetCare(0)) { _e.S.CareAfterFullCharge = -1; _e.Save(); } } // the way back is saved first
        Refresh();
    }
    void RemindClick(object o, RoutedEventArgs a) { if (!_ready) return; _e.S.ChargeReminder = RemindBox.IsChecked == true; _e.Save(); }

    async Task ShowHealth(bool warn)
    {
        if (DateTime.Now - _healthRead > TimeSpan.FromMinutes(30)) { _healthRead = DateTime.Now; _health = await Task.Run(BatteryHealth.Read); }
        if (_care < 0 && DateTime.Now - _careRead > TimeSpan.FromSeconds(20)) { _careRead = DateTime.Now; if (await Task.Run(() => FanClient.Installed) && await FanClient.Ask(new("status")) is { Supported: true } s) _care = s.ChargeCare; } // the service can be busy, so keep asking
        if (_percent < 0 && _health == null) { HealthWarn.Visibility = Visibility.Collapsed; return; }
        if (_health is not { } h) { HealthBig.Text = "–"; HealthNote.Text = "This battery doesn't report its original capacity."; HealthWarn.Visibility = Visibility.Collapsed; return; }
        int level = BatteryHealth.Level(h.Percent); HealthBig.Text = $"{h.Percent}%"; HealthBar.Set(h.Percent);
        HealthBig.SetResourceReference(ForegroundProperty, level > 0 ? "Amber" : "Ink"); HealthBar.SetResourceReference(Bar.FillProperty, level > 0 ? "Amber" : "Green");
        string limit = _care > 0 ? "\nYour laptop's battery care setting is on. It charges less to protect the battery, so real health may be better than this. To check, choose Full charge below for a day or two, then look again." : "";
        HealthNote.Text = $"Holds {h.FullWh:0.0} Wh of the {h.DesignWh:0.0} Wh it had when new{(h.Cycles > 0 ? $", after {h.Cycles} charge cycles" : "")}.\n" + level switch
        { 0 => "In good shape.", 1 => "It runs for less time than when new.", _ => "Plan to replace it. If the laptop bulges or the touchpad lifts, stop using it and get the battery checked." } + limit;
        HealthWarn.Text = level == 0 ? "" : $"Battery health is {h.Percent}%. See the Battery tab."; HealthWarn.Visibility = level == 0 ? Visibility.Collapsed : Visibility.Visible;
        if (_care > 0 && level > 0) HealthWarn.Text = $"Battery holds {h.Percent}% of its original charge. A charge limit may be part of it. See the Battery tab.";
        if (!warn || level <= _e.S.HealthWarned || _tray == null) return;
        _e.S.HealthWarned = level; _e.Save(); // each level warns once
        _tray.ShowBalloonTip(10_000, "Battery health", HealthWarn.Text, System.Windows.Forms.ToolTipIcon.Warning);
    }
}
