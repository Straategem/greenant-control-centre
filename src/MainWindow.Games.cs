using System.Windows;
using System.Windows.Automation;
using System.Windows.Controls;
namespace GreenAnt;

/// The Games tab: settings that switch on while a game runs, and back off afterwards.
public partial class MainWindow
{
    readonly System.Windows.Threading.DispatcherTimer _gameTimer = new() { Interval = TimeSpan.FromSeconds(5) }; GameRule? _playing; bool _looking;
    static readonly string[] ModeNames = ["Battery Saver", "Quiet", "Balanced", "Performance"]; const string KeepLights = "Keep my lights";

    void StartGames() { _gameTimer.Tick += (_, _) => LookForGames(); _gameTimer.Start(); LookForGames(); }
    /// Game settings only apply while plugged in. On battery, Battery Saver comes first.
    async void LookForGames()
    {
        if (_looking) return; _looking = true;
        try
        {
            GameRule? now = null; bool ac = _onAc; var rules = _e.S.Games.ToArray();
            if (ac && rules.Length > 0) now = await Task.Run(() => GameRule.Pick(rules, RunningPrograms.Names()));
            if (now == _playing && (now != null || _e.S.GameLights == null)) return;
            var was = _playing; _playing = now; await Task.Run(() => _e.SetGame(now, ac));
            if (was?.Lights != now?.Lights || now == null) { LightsBack(); if (now is { Lights.Length: > 0 }) LightsOn(now.Lights); }
            ListGames(); Pace(); Refresh();
        }
        finally { _looking = false; }
    }
    void LightsOn(string profile)
    {
        if (!_e.S.LightProfiles.TryGetValue(profile, out var p)) return;
        _e.S.GameLights = _e.S.Lights.Where(l => p.ContainsKey(l.Key)).ToDictionary(l => l.Key, l => new GameLight(l.Value, p[l.Key])); // on disk first, so a crash can't lose your colours
        UseProfile(profile);
    }
    /// Lights you changed while playing keep their new colour.
    void LightsBack()
    {
        if (_e.S.GameLights is not { } back) return; _e.S.GameLights = null; var changed = new HashSet<string>();
        foreach (var (id, l) in back) if (_e.S.Lights.TryGetValue(id, out var c) && c == l.During) { _e.S.Lights[id] = l.Before; changed.Add(id); }
        _e.Save(); foreach (var l in _lights.All) if (changed.Contains(l.Id)) Send(l, true); ListLights();
    }

    void ListGames()
    {
        GameList.Children.Clear();
        GameNote.Text = _e.S.Games.Count == 0 ? "Add a game below. GreenAnt will switch to its settings while it runs, then put yours back when you quit."
            : "These apply while the game runs and the laptop is plugged in. If you pick another mode while playing, your choice stays until you quit the game.";
        foreach (var g in _e.S.Games)
        {
            var row = new Grid { Margin = new Thickness(0, 0, 0, 10) }; foreach (var w in new[] { new GridLength(1, GridUnitType.Star), new(150), new(170), GridLength.Auto, GridLength.Auto }) row.ColumnDefinitions.Add(new() { Width = w });
            var name = new StackPanel { VerticalAlignment = VerticalAlignment.Center, Margin = new(0, 0, 12, 0) }; name.Children.Add(new TextBlock { Text = g.Name, TextTrimming = TextTrimming.CharacterEllipsis, TextWrapping = TextWrapping.NoWrap });
            var sub = new TextBlock { Text = _playing?.Exe == g.Exe ? "Running now" : g.Exe + ".exe", FontSize = 12, TextTrimming = TextTrimming.CharacterEllipsis, TextWrapping = TextWrapping.NoWrap }; sub.SetResourceReference(TextBlock.ForegroundProperty, _playing?.Exe == g.Exe ? "Green" : "Dim"); name.Children.Add(sub);
            var mode = new ComboBox { ItemsSource = ModeNames, SelectedIndex = (int)g.Mode, Margin = new(0, 0, 8, 0) }; AutomationProperties.SetName(mode, $"Mode for {g.Name}"); mode.SelectionChanged += (_, _) => Change(g.Exe, r => r with { Mode = (Mode)mode.SelectedIndex });
            var names = new List<string> { KeepLights }; names.AddRange(_e.S.LightProfiles.Keys.Order(StringComparer.CurrentCultureIgnoreCase));
            var lights = new ComboBox { ItemsSource = names, SelectedIndex = Math.Max(0, names.IndexOf(g.Lights)), Margin = new(0, 0, 14, 0) }; AutomationProperties.SetName(lights, $"Lighting for {g.Name}"); lights.SelectionChanged += (_, _) => Change(g.Exe, r => r with { Lights = lights.SelectedIndex <= 0 ? "" : names[lights.SelectedIndex] });
            var fast = new CheckBox { Content = "Fastest screen", IsChecked = g.FastScreen, VerticalAlignment = VerticalAlignment.Center, Margin = new(0, 0, 14, 0), ToolTip = "Runs the laptop screen at its highest refresh rate while you play" }; AutomationProperties.SetName(fast, $"Fastest screen for {g.Name}"); fast.Click += (_, _) => Change(g.Exe, r => r with { FastScreen = fast.IsChecked == true });
            var del = new Button { Content = "Remove" }; AutomationProperties.SetName(del, $"Remove {g.Name}"); del.Click += (_, _) => { _e.S.Games.RemoveAll(r => r.Exe == g.Exe); _e.Save(); ListGames(); LookForGames(); };
            UIElement[] cells = [name, mode, lights, fast, del]; for (int i = 0; i < cells.Length; i++) { Grid.SetColumn(cells[i], i); row.Children.Add(cells[i]); }
            GameList.Children.Add(row);
        }
    }
    void Change(string exe, Func<GameRule, GameRule> f) { int i = _e.S.Games.FindIndex(r => r.Exe == exe); if (i < 0) return; _e.S.Games[i] = f(_e.S.Games[i]); _e.Save(); LookForGames(); }
    async void GamePickOpen(object o, EventArgs a) { var w = await Task.Run(RunningPrograms.Windows); GamePick.ItemsSource = w.Select(x => new ComboBoxItem { Content = x.Exe, Tag = x, ToolTip = x.Title }).ToList(); }
    void GameAdd(object o, RoutedEventArgs a) { if ((GamePick.SelectedItem as ComboBoxItem)?.Tag is RunningPrograms.Window w) AddGame(w.Exe, w.Exe); else GameAddNote.Text = "Pick a running program first, or browse for the game's file."; }
    void GameBrowse(object o, RoutedEventArgs a)
    {
        var d = new Microsoft.Win32.OpenFileDialog { Title = "Choose the game's program", Filter = "Programs (*.exe)|*.exe", DereferenceLinks = true };
        if (d.ShowDialog(this) != true) return; string exe = Path.GetFileNameWithoutExtension(d.FileName), name = exe;
        try { if (System.Diagnostics.FileVersionInfo.GetVersionInfo(d.FileName).ProductName?.Trim() is { Length: > 0 } p) name = p; } catch (IOException) { }
        AddGame(name, exe);
    }
    void AddGame(string name, string exe)
    {
        if (!GameRule.IsName(exe)) { GameAddNote.Text = "That file can't be used."; return; }
        if (_e.S.Games.Any(g => g.Exe.Equals(exe, StringComparison.OrdinalIgnoreCase))) { GameAddNote.Text = $"{exe} is already in your list."; return; }
        if (_e.S.Games.Count >= GameRule.Max) { GameAddNote.Text = $"You can keep {GameRule.Max} games. Remove one first."; return; }
        _e.S.Games.Add(new(name, exe)); _e.S.Games = GameRule.Clean(_e.S.Games); _e.Save(); GameAddNote.Text = $"Added {name}. It will use Performance mode."; ListGames(); LookForGames();
    }
}
