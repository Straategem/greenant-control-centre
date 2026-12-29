using System.Text.Json;
namespace GreenAnt;

enum Mode { Saver, Quiet, Balanced, Performance }

sealed record LightChoice(string Colour, int Brightness);

sealed class Settings
{
    public Mode? Selected { get; set; }
    public string Theme { get; set; } = "";              // "Light", "Dark", or empty to follow Windows
    public bool AutoSaver { get; set; } = true;
    public bool FollowButton { get; set; } = true;
    public bool LowerRefresh { get; set; } = true;
    public bool CalmBackgroundApps { get; set; } = true;
    public bool KeepBatteryHistory { get; set; }          // off unless the user turns it on; stays on this PC
    public int[] WattLimits { get; set; } = [25, 0, 0, 0]; // processor watts for each mode, 0 = the laptop's own
    public int CareAfterFullCharge { get; set; } = -1;    // battery care to go back to after "charge fully once"
    public bool ChargeReminder { get; set; } = true;
    public int HealthWarned { get; set; }                 // battery health level already warned about
    public int BatteryBrightness { get; set; } = 40;
    public Dictionary<string, LightChoice> Lights { get; set; } = [];  // your colour for each device
    public const int MaxProfiles = 32;
    public Dictionary<string, Dictionary<string, LightChoice>> LightProfiles { get; set; } = [];  // saved sets of the above, by name
    public string[] BackgroundApps { get; set; } = ["EpicGamesLauncher", "EpicWebHelper", "EOSOverlayRenderer-Win64-Shipping", "steamwebhelper", "GalaxyClient", "EADesktop", "Battle.net", "OneDrive", "OneDrive.Sync.Service", "AdskAccessUIHost", "AdskIdentityManager", "iCloudHome"];
    // What to put back afterwards. On disk, so a crash or restart can't lose it.
    public bool SaverActive { get; set; }
    public string SavedPlan { get; set; } = Hardware.BalancedPlan;
    public int SavedRefresh { get; set; }
    public int SavedBrightness { get; set; } = -1;

    static Dictionary<string, LightChoice> CleanLights(Dictionary<string, LightChoice>? lights) => (lights ?? []).Where(l => l.Value != null && System.Text.RegularExpressions.Regex.IsMatch(l.Value.Colour ?? "", "^#[0-9A-Fa-f]{6}$")).Take(64).ToDictionary(l => l.Key, l => l.Value with { Brightness = Math.Clamp(l.Value.Brightness, 0, 100) });
    public void Clean()
    {
        BatteryBrightness = Math.Clamp(BatteryBrightness, 10, 100);
        if (!Guid.TryParse(SavedPlan, out _)) SavedPlan = Hardware.BalancedPlan;
        Lights = CleanLights(Lights);
        if (WattLimits is not { Length: 4 }) WattLimits = [25, 0, 0, 0]; for (int i = 0; i < 4; i++) WattLimits[i] = Math.Clamp(WattLimits[i], 0, 160);
        LightProfiles = (LightProfiles ?? []).Where(p => p.Key.Trim().Length is > 0 and <= 40).Select(p => (p.Key, Value: CleanLights(p.Value))).Where(p => p.Value.Count > 0).Take(MaxProfiles).ToDictionary(p => p.Key, p => p.Value);
        if (Selected is { } m && !Enum.IsDefined(m)) Selected = null;
        BackgroundApps ??= [];
    }
}

/// Decides which mode applies, applies it once per change, and restores exactly what was there.
sealed class Engine
{
    readonly string _dir = Path.Combine(AppContext.BaseDirectory, "data"), _file; readonly object _lock = new();
    bool? _onAc; bool _override; Mode? _applied;
    public Settings S { get; } = new();
    public string LastAction { get; private set; } = "";
    public string HistoryFile => Path.Combine(_dir, "battery-history.csv");
    public Mode Current { get { lock (_lock) return _applied ?? S.Selected ?? Mode.Balanced; } }

    public Engine()
    {
        Directory.CreateDirectory(_dir); _file = Path.Combine(_dir, "settings.json");
        try { if (File.Exists(_file)) S = JsonSerializer.Deserialize<Settings>(File.ReadAllText(_file)) ?? new(); }
        catch (JsonException) { File.Copy(_file, _file + ".bad", true); }
        S.Clean(); S.Selected ??= Power.CurrentMode(); // first start keeps whatever Windows is using
    }
    public void Save() { lock (_lock) { File.WriteAllText(_file + ".tmp", JsonSerializer.Serialize(S, new JsonSerializerOptions { WriteIndented = true })); File.Move(_file + ".tmp", _file, true); } }

    public void Choose(Mode m, bool onAc)
    {
        lock (_lock)
        {
            if (!onAc && S.AutoSaver) _override = m != Mode.Saver; // lasts until the charger is next plugged in or out
            if (onAc || !S.AutoSaver || m != Mode.Saver) S.Selected = m;
            Save(); Update(onAc);
        }
    }
    public void Update(bool onAc)
    {
        lock (_lock)
        {
            if (_onAc != onAc) { _override = false; if (_onAc != null) _applied = null; _onAc = onAc; }
            var want = !onAc && S.AutoSaver && !_override ? Mode.Saver : S.Selected ?? Mode.Balanced;
            if (_applied == want && S.SaverActive == (want == Mode.Saver)) return;
            if (want == Mode.Saver) { if (!S.SaverActive) Enter(); }
            else { if (S.SaverActive) Leave(); if (!Power.SetMode(want)) Note($"{want}: Windows refused the change"); else if (_applied != null) Note($"{want} mode on"); }
            _applied = want;
        }
    }
    public void Restore() { lock (_lock) if (S.SaverActive) Leave(); }
    public void ApplyOptions()
    {
        lock (_lock)
        {
            Save(); if (!S.SaverActive) return;
            Hardware.SetEfficiency(S.BackgroundApps, S.CalmBackgroundApps); Hardware.SetBrightness(Math.Min(S.BatteryBrightness, S.SavedBrightness < 0 ? 100 : S.SavedBrightness));
            if (Hardware.FindPanel() is not { } p || S.SavedRefresh <= 0) return;
            int low = Hardware.LowRate(p.Device); Hardware.SetRefreshRate(p.Device, S.LowerRefresh && low > 0 ? low : S.SavedRefresh);
        }
    }
    void Enter()
    {
        var did = new List<string>(); var panel = Hardware.FindPanel(); var plan = Hardware.ActivePlan();
        if (plan != "" && plan != Hardware.BatteryPlan) S.SavedPlan = plan;
        S.SavedRefresh = panel == null ? 0 : Hardware.RefreshRate(panel.Device); S.SavedBrightness = Hardware.Brightness();
        S.SaverActive = true; Save(); // record the way back before changing anything
        did.Add(Power.EnsureBatteryPlan() && Hardware.SetPlan(Hardware.BatteryPlan) ? "battery plan on" : "battery plan failed");
        if (S.LowerRefresh && panel != null && Hardware.LowRate(panel.Device) is > 0 and var low && low < S.SavedRefresh) did.Add(Hardware.SetRefreshRate(panel.Device, low) ? $"screen {low} Hz" : "screen rate failed");
        if (S.SavedBrightness > S.BatteryBrightness) did.Add(Hardware.SetBrightness(S.BatteryBrightness) ? $"brightness {S.BatteryBrightness}%" : "brightness failed");
        if (S.CalmBackgroundApps) did.Add($"{Hardware.SetEfficiency(S.BackgroundApps, true)} background processes slowed");
        Note("Battery Saver on: " + string.Join(", ", did));
    }
    void Leave()
    {
        var did = new List<string> { Hardware.SetPlan(S.SavedPlan) ? "your power plan is back" : "power plan failed" };
        if (S.SavedRefresh > 0 && Hardware.FindPanel() is { } p) did.Add(Hardware.SetRefreshRate(p.Device, S.SavedRefresh) ? $"screen {S.SavedRefresh} Hz" : "screen rate failed");
        if (S.SavedBrightness >= 0) did.Add(Hardware.SetBrightness(S.SavedBrightness) ? $"brightness {S.SavedBrightness}%" : "brightness failed");
        Hardware.SetEfficiency(S.BackgroundApps, false); S.SaverActive = false; Save();
        Note("Battery Saver off: " + string.Join(", ", did));
    }
    void Note(string s) => LastAction = $"{DateTime.Now:HH:mm}  {s}";
    public void LogBattery(Hardware.Battery b, Hardware.Graphics g)
    {
        if (!S.KeepBatteryHistory || b.OnAc) return;
        var f = HistoryFile;
        if (!File.Exists(f)) File.WriteAllText(f, "time,percent,watts,remaining_wh,mode,intel_present,nvidia_asleep\n");
        File.AppendAllText(f, FormattableString.Invariant($"{DateTime.Now:yyyy-MM-dd HH:mm:ss},{b.Percent},{b.Watts:0.0},{b.RemainingWh:0.0},{Current},{g.IntelPresent},{g.NvidiaAsleep}\n"));
    }
}
