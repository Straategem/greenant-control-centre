using GreenAnt;
using System.IO;
using System.Text.Json;

// Checks GreenAnt's decisions. Nothing here changes the laptop.
int failed = 0, passed = 0; string dir = Path.Combine(AppContext.BaseDirectory, "data"), file = Path.Combine(dir, "settings.json");
void Is<T>(string what, T got, T want) { if (EqualityComparer<T>.Default.Equals(got, want)) passed++; else { failed++; Console.WriteLine($"FAIL {what}: got {got}, wanted {want}"); } }
Engine With(string json) { Directory.CreateDirectory(dir); File.WriteAllText(file, json); return new Engine(); }

// Which mode wins
Is("unplugged goes to Battery Saver", Engine.Decide(false, true, false, null, Mode.Performance), Mode.Saver);
Is("Battery Saver beats a game", Engine.Decide(false, true, false, Mode.Performance, Mode.Quiet), Mode.Saver);
Is("your choice on battery stays", Engine.Decide(false, true, true, Mode.Performance, Mode.Quiet), Mode.Quiet);
Is("automatic saving off", Engine.Decide(false, false, false, Mode.Performance, Mode.Balanced), Mode.Balanced);
Is("game mode when plugged in", Engine.Decide(true, true, false, Mode.Performance, Mode.Quiet), Mode.Performance);
Is("no game when plugged in", Engine.Decide(true, true, false, null, Mode.Quiet), Mode.Quiet);

// Games
var a = new GameRule("A", "alpha"); var b = new GameRule("B", "beta", Mode.Balanced);
Is("nothing running", GameRule.Pick([a, b], new HashSet<string>()), null);
Is("finds a running game, any capitals", GameRule.Pick([a, b], new HashSet<string>(["BETA"], StringComparer.OrdinalIgnoreCase)), b);
Is("first in the list wins", GameRule.Pick([a, b], new HashSet<string>(["beta", "alpha"])), a);
Is("bad rules are dropped", GameRule.Clean([a, new("dup", "ALPHA"), new("", @"..\evil"), new("x", ""), new("m", "mode", (Mode)9), null!]).Count, 1);
Is("a blank name uses the file name", GameRule.Clean([new("  ", "gamma")])[0].Name, "gamma");
Is("a missing list is fine", GameRule.Clean(null).Count, 0);

// Heat
var t = new DateTime(2026, 1, 1); string? Feed(HeatWatch h, int n, int cpu, int gpu, bool slow = false, int step = 20) { string? s = null; for (int i = 0; i < n; i++) s = h.Add(cpu, gpu, slow, t = t.AddSeconds(step)) ?? s; return s; }
Is("a short spike is ignored", Feed(new(), 2, 100, 60), null);
Is("lasting processor heat warns", Feed(new(), 3, 98, 60)?.StartsWith("The processor has") ?? false, true);
Is("a slowed graphics card warns", Feed(new(), 3, 60, 80, true)?.StartsWith("The graphics card has") ?? false, true);
Is("unknown temperatures never warn", Feed(new(), 20, 0, 0), null);
Is("a gap starts the count again", Feed(new(), 6, 99, 60, step: 600), null);
var hw = new HeatWatch(); Feed(hw, 3, 99, 60); Is("doesn't nag", Feed(hw, 30, 99, 60), null); Is("warns again after half an hour", Feed(hw, 90, 99, 60) != null, true);
var broken = new HeatWatch(); Feed(broken, 2, 99, 60); Feed(broken, 1, 80, 60); Is("cooling resets the count", Feed(broken, 2, 99, 60), null);

// Startup apps
Is("no mark means on", StartupApps.IsOn(null), true); Is("02 is on", StartupApps.IsOn([2, 0]), true); Is("06 is on", StartupApps.IsOn([6]), true); Is("03 is off", StartupApps.IsOn([3, 0]), false); Is("07 is off", StartupApps.IsOn([7]), false);
Is("switching off is read back as off", StartupApps.IsOn(StartupApps.Mark(false, DateTime.UtcNow)), false); Is("switching on is read back as on", StartupApps.IsOn(StartupApps.Mark(true, DateTime.UtcNow)), true); Is("the mark is 12 bytes", StartupApps.Mark(false, DateTime.UtcNow).Length, 12);
Is("quoted command", StartupApps.ExeOf("\"C:\\A B\\x.exe\" --hidden"), @"C:\A B\x.exe"); Is("plain command", StartupApps.ExeOf(@"C:\A B\x.exe /s"), @"C:\A B\x.exe"); Is("no program in it", StartupApps.ExeOf("something"), null); Is("a stray quote", StartupApps.ExeOf("\""), null);

// Fan curves and watt limits: the safety rules
foreach (var floor in new[] { FanCurve.CpuFloor, FanCurve.GpuFloor })
    for (int seed = 0; seed < 200; seed++)
    {
        var r = new Random(seed); var c = FanCurve.MakeSafe([.. Enumerable.Range(0, 11).Select(_ => r.Next(-50, 200))], floor);
        bool ok = c[^1] == 100; for (int i = 0; i < c.Length; i++) ok &= c[i] >= floor[i] && c[i] <= 100 && c[i] is 0 or >= FanCurve.SlowestSpin && (i == 0 || c[i] >= c[i - 1]);
        if (!ok) { Is($"safe fan curve {seed}", ok, true); break; } passed++;
    }
Is("a curve of the wrong length is replaced", FanCurve.MakeSafe([1, 2], FanCurve.CpuFloor).Length, 11);
for (int m = 0; m < 4; m++) { Is($"mode {m} limit can't go above the maker's", WattLimit.Effective(m, 999), WattLimit.Effective(m, 0)); Is($"mode {m} limit has a minimum", WattLimit.Effective(m, 1), WattLimit.Min); }

// Battery health and report
Is("80 is fine", BatteryHealth.Level(80), 0); Is("79 is worn", BatteryHealth.Level(79), 1); Is("59 is poor", BatteryHealth.Level(59), 2);
Directory.CreateDirectory(dir); var log = Path.Combine(dir, "history-test.csv"); File.WriteAllText(log, "time,percent,watts,remaining_wh,mode,intel_present,nvidia_asleep\n2026-01-01 10:00:00,90,20.0,60,Saver,True,True\n2026-01-01 10:01:00,89,40.0,59,Saver,True,True\nbroken line\n2026-01-01 10:02:00,88,oops,59,Saver,True,True\n");
var rep = BatteryReport.Read(log, 60); Is("report has one set-up", rep.Count, 1); Is("report average", rep[0].Watts, 30.0); Is("report hours", rep[0].HoursFull, 2.0); Is("no file, no report", BatteryReport.Read(log + "x", 60).Count, 0);

File.WriteAllLines(log, new[] { "header" }.Concat(Enumerable.Range(0, 1000).Select(i => $"line {i}"))); Engine.TrimHistory(log, 1_000_000); Is("small history is left alone", File.ReadAllLines(log).Length, 1001); Engine.TrimHistory(log, 100); var cut = File.ReadAllLines(log);
Is("trimmed history keeps its header", cut[0], "header"); Is("and the newest line", cut[^1], "line 999"); Is("and about half", cut.Length is > 450 and < 550, true); Engine.TrimHistory(log + "x", 100);
bool on1 = true; for (int i = 0; i < 10; i++) on1 &= ErrorLog.Note(new Exception("test"), t.AddSeconds(i)); Is("a few errors are survived", on1, true); Is("a flood isn't", ErrorLog.Note(new Exception("test"), t.AddSeconds(11)), false); Is("calm again later", ErrorLog.Note(new Exception("test"), t.AddMinutes(5)), true); Is("errors are written down", File.Exists(ErrorLog.File), true);

// Drives and slowed apps
Is("healthy drives are quiet", DriveHealth.Warning([new("A", 0), new("B", 5)]), null); Is("a failing drive warns", DriveHealth.Warning([new("A", 0), new("B", 2)])?.Contains("B is failing") ?? false, true);
Is("app names are tidied", string.Join("|", Settings.CleanApps([" steam.exe\r", "", "Steam", "explorer.exe", "greenant", "a/b", "OneDrive"])), "steam|OneDrive"); Is("no list is fine", Settings.CleanApps(null).Length, 0);

// Usage graphs
var uh = new UsageHistory(); Usage U(int sec, double? cpu) => new(t.AddSeconds(sec), null, cpu, null, null, null, null, null, null);
foreach (var (sec, v) in new (int, double?)[] { (0, 10), (2, 20), (4, null), (6, 30), (60, 40), (62, 50) }) uh.Add(U(sec, v));
Is("lines break at missing readings and gaps", string.Join("|", UsageHistory.Lines(uh.All, u => u.Cpu).Select(l => l.Count)), "2|1|2"); Is("nothing to draw", UsageHistory.Lines(uh.All, u => u.Gpu).Count, 0);
uh.Add(U(400, 60)); Is("old readings are dropped", uh.All.Count, 1); uh.Add(U(10, 70)); Is("a clock change starts again", uh.All.Count, 1);
Is("scale stays at its least", UsageHistory.Top(30, 50), 50.0); Is("scale grows", UsageHistory.Top(110, 50), 150.0); Is("scale covers anything", UsageHistory.Top(1500, 50), 1500.0);

// Busy programs
BusyPrograms.Seen P(int id, string n, double s) => new(id, n, TimeSpan.FromSeconds(s));
var busy = BusyPrograms.Compare([P(1, "a", 10), P(2, "a", 0), P(3, "b", 5), P(4, "idle", 1), P(5, "old", 9)], [P(1, "a", 12), P(2, "a", 2), P(3, "b", 6), P(4, "idle", 1), P(5, "new", 99), P(6, "b", 50)], TimeSpan.FromSeconds(2), 10);
Is("busy programs are added up and sorted", string.Join("|", busy.Select(r => $"{r.Name}={r.Percent:0}")), "a=20|b=5"); Is("no time passed", BusyPrograms.Compare([], [], TimeSpan.Zero, 8).Count, 0);

// Settings: damaged or hand-edited files must never stop the app
Is("broken file gives defaults", With("{ not json").S.AutoSaver, true); Is("and keeps a copy", File.Exists(file + ".bad"), true);
var s = With("""{"WattLimits":[9999,-5,1],"BatteryBrightness":500,"Selected":42,"Games":null,"GameLights":{"x":null,"y":{"Before":{"Colour":"red","Brightness":5},"During":null}},"Lights":{"k":{"Colour":"bad","Brightness":5},"ok":{"Colour":"#112233","Brightness":900}},"GameRefresh":-3,"BackgroundApps":null}""").S;
Is("bad watt list replaced", s.WattLimits.Length, 4); Is("brightness limited", s.BatteryBrightness, 100); Is("bad mode dropped", Enum.IsDefined(s.Selected!.Value), true); Is("bad colours dropped", s.Lights.Count, 1); Is("light brightness limited", s.Lights["ok"].Brightness, 100); Is("bad saved lights dropped", s.GameLights!.Count, 0); Is("bad refresh dropped", s.GameRefresh, 0); Is("games never null", s.Games.Count, 0);
var e = With("""{"Selected":1}"""); e.S.Games.Add(new("Test game", "testgame", Mode.Quiet, "Red", true)); e.S.GameLights = new() { ["k"] = new(new("#010203", 10), new("#040506", 20)) }; e.Save();
var back = new Engine().S; Is("games survive a restart", back.Games[0], e.S.Games[0]); Is("saved lights survive a restart", back.GameLights!["k"], e.S.GameLights["k"]);

// Lights that follow
Is("following nothing keeps your colour", LightFollower.Colour(LightFollow.Off, Mode.Quiet, 50, 60), null); Is("performance is purple", LightFollower.Colour(LightFollow.Mode, Mode.Performance, 50, 60), "#A000FF");
Is("empty battery is red", LightFollower.Colour(LightFollow.Battery, Mode.Quiet, 0, 0), "#FF0000"); Is("full battery is green", LightFollower.Colour(LightFollow.Battery, Mode.Quiet, 100, 0), "#00FF00"); Is("half is yellow", LightFollower.Colour(LightFollow.Battery, Mode.Quiet, 50, 0), "#FFFF00"); Is("no battery", LightFollower.Colour(LightFollow.Battery, Mode.Quiet, 255, 0), null);
Is("hot is red", LightFollower.Colour(LightFollow.Temperature, Mode.Quiet, 0, 99), "#FF0000"); Is("cool is blue", LightFollower.Colour(LightFollow.Temperature, Mode.Quiet, 0, 40)![5..], "FF"); Is("unknown temperature", LightFollower.Colour(LightFollow.Temperature, Mode.Quiet, 0, 0), null);
bool hex = true; for (int i = 0; i < 130; i++) foreach (var f in Enum.GetValues<LightFollow>()) if (LightFollower.Colour(f, Mode.Saver, i, i) is { } c) hex &= System.Text.RegularExpressions.Regex.IsMatch(c, "^#[0-9A-F]{6}$"); Is("every colour is valid", hex, true);

// Backups
var from = With("""{"Selected":3,"Theme":"Light","WattLimits":[30,40,0,0],"Follow":2,"SaverActive":true,"SavedPlan":"11111111-2222-3333-4444-555555555555","SavedRefresh":240,"SavedBrightness":70,"GameRefresh":165}""");
from.S.Games.Add(new("G", "gexe")); from.S.Lights["k"] = new("#040506", 20); from.S.GameLights = new() { ["k"] = new(new("#010203", 10), new("#040506", 20)) };
var bak = Path.Combine(dir, "backup.json"); File.WriteAllText(bak, Backup.Write(from.S)); var got = Backup.Read(bak)!;
Is("backup keeps your mode", got.Selected, Mode.Performance); Is("and limits", got.WattLimits[1], 40); Is("and games", got.Games.Count, 1); Is("and what lights follow", got.Follow, LightFollow.Battery);
Is("a game's colours aren't saved as yours", got.Lights["k"].Colour, "#010203"); Is("undo details are left out", (got.SaverActive, got.SavedRefresh, got.SavedBrightness, got.GameRefresh, got.GameLights == null), (false, 0, -1, 0, true)); Is("writing doesn't change your settings", (from.S.SaverActive, from.S.Lights["k"].Colour), (true, "#040506"));
var here = With("""{"SaverActive":true,"SavedRefresh":240,"SavedPlan":"11111111-2222-3333-4444-555555555555"}""").S; Backup.Take(got, here); Is("restoring keeps this PC's way back", (here.SaverActive, here.SavedRefresh, here.SavedPlan[..4], here.Theme), (true, 240, "1111", "Light"));
foreach (var (what, text) in new[] { ("empty", ""), ("not JSON", "hello"), ("another app's file", "{\"a\":1}"), ("raw settings", File.ReadAllText(file)), ("no settings", "{\"GreenAnt\":1}"), ("a newer kind", "{\"GreenAnt\":2,\"Settings\":{}}"), ("huge", new string(' ', 1_000_001)) }) { File.WriteAllText(bak, text); Is($"refuses a backup that is {what}", Backup.Read(bak), null); }
File.WriteAllText(bak, """{"GreenAnt":1,"Settings":{"WattLimits":null,"Follow":77,"Games":null,"Lights":null,"BackgroundApps":null}}"""); Is("a damaged backup is made safe", (Backup.Read(bak)!.WattLimits.Length, Backup.Read(bak)!.Follow), (4, LightFollow.Off));
Directory.Delete(dir, true);

// The graphics card's words on other kinds of PC
Is("desktop PC isn't told off", MainWindow.GraphicsText(new(false, true, false), true, false, "").Poor, false); Is("NVIDIA-only laptop is", MainWindow.GraphicsText(new(false, true, false), true, true, "").Poor, true);
Is("AMD is named", MainWindow.GraphicsText(new(true, true, true, "AMD"), false, true, "").Title, "AMD graphics on, NVIDIA asleep"); Is("one chip", MainWindow.GraphicsText(new(true, false, false), false, true, "").Title, "Graphics");
Is("tested model", (TestedModels.Has("AFTERSHOCK PC", "Rift 16X"), TestedModels.Has("AFTERSHOCK PC", "Other"), TestedModels.Has(null, null)), (true, false, false));

Console.WriteLine($"{passed} passed, {failed} failed"); return failed == 0 ? 0 : 1;
