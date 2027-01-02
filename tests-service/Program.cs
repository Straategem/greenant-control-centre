using GreenAnt;
int bad = 0, good = 0; void Check(bool ok, string what) { if (ok) good++; else { bad++; Console.WriteLine("FAILED: " + what); } }
bool Soon(Func<bool> f) { for (int i = 0; i < 400; i++) { if (f()) return true; Thread.Sleep(20); } return false; }
byte[] Maker(int m) { var t = new byte[96]; foreach (int at in new[] { 0, 48 }) for (int i = 0; i < 16; i++) { t[at + i] = (byte)(i < 10 ? 50 + 4 * i : 255); t[at + 16 + i] = (byte)(i == 0 ? 0 : i < 11 ? 44 + 4 * i : 255); t[at + 32 + i] = (byte)Math.Min(m == 0 ? 110 : 180, 40 + 20 * i + m); } return t; }
void Run(string name, Action<string, Fake> test) { var d = Directory.CreateTempSubdirectory("greenant-svc-").FullName; try { test(d, new Fake { Table = Maker(0) }); } catch (Exception e) { Check(false, name + ": " + e); } finally { Directory.Delete(d, true); } } // made by this test
FanKeeper Keep(string d, Fake f) { OpenFans open = (out string why, out bool later) => { why = ""; later = false; return f; }; var k = new FanKeeper(d, open, Maker); Check(Soon(() => k.Handle(new("status")).Supported), "connects"); return k; }
int[] slow = new int[11];

// The same messages the Rust app is tested with, so the two can't drift apart.
{
    var at = new DirectoryInfo(AppContext.BaseDirectory); while (at != null && !File.Exists(Path.Combine(at.FullName, "check-privacy.ps1"))) at = at.Parent;
    using var file = System.Text.Json.JsonDocument.Parse(File.ReadAllText(Path.Combine(at!.FullName, "rust", "core", "tests", "fixtures", "service.json"))); var root = file.RootElement;
    bool Same<T>(System.Text.Json.JsonElement e) => System.Text.Json.Nodes.JsonNode.DeepEquals(System.Text.Json.JsonSerializer.SerializeToNode(System.Text.Json.JsonSerializer.Deserialize<T>(e.GetRawText())), System.Text.Json.Nodes.JsonNode.Parse(e.GetRawText()));
    foreach (var r in root.GetProperty("requests").EnumerateArray()) Check(Same<FanRequest>(r), "request " + r.GetProperty("Cmd")); Check(Same<FanStatus>(root.GetProperty("status")), "status reply");
}

Run("faster mode", (d, f) =>
{
    var k = Keep(d, f); f.Slow = 2; k.Handle(new("mode", Mode: 2)); Check(f.Mode == 2 && f.Limit == 45, "power is held while the curve loads"); Check(k.Handle(new("status")).Watts == 0, "the app is told what's on its way");
    Check(Soon(() => f.Limit == 0) && f.Table.AsSpan().SequenceEqual(Maker(2)), "full power once the fans are ready"); Check(f.Unsafe == 0, "never full power on the wrong curve"); k.Dispose();
});
Run("flipping modes", (d, f) => { var k = Keep(d, f); f.Slow = 1; for (int i = 0; i < 40; i++) { k.Handle(new("mode", Mode: i % 2 * 2)); Thread.Sleep(15); } k.Handle(new("mode", Mode: 2)); Check(Soon(() => f.Limit == 0 && f.Mode == 2) && f.Table.AsSpan().SequenceEqual(Maker(2)), "settles on the last choice"); Check(f.Unsafe == 0, "flipping never gives power without the curve"); k.Dispose(); });
Run("curve refused", (d, f) => { var k = Keep(d, f); f.Refuse = true; k.Handle(new("mode", Mode: 2)); Check(Soon(() => k.Handle(new("status")).Message.Contains("held to 45 W")), "says power is held"); Check(f.Limit == 45, "power stays held"); f.Refuse = false; k.Dispose(); });
Run("mode refused", (d, f) => { var k = Keep(d, f); f.RefuseMode = true; Check(k.Handle(new("mode", Mode: 2)).Message.Contains("didn't accept"), "says so"); Check(Soon(() => f.Table.AsSpan().SequenceEqual(Maker(2))), "loads the curve in case the mode changed"); f.RefuseMode = false; k.Dispose(); });
Run("lower limit", (d, f) => { var k = Keep(d, f); k.Handle(new("mode", Mode: 2, Watts: 90)); Check(Soon(() => f.Limit == 90), "your limit is used"); k.Handle(new("mode", Mode: 3, Watts: 25)); Check(Soon(() => f.Limit == 25 && f.Mode == 3), "a very low limit"); k.Dispose(); Check(f.Limit == 75, "the mode's own limit is back on stop"); });
Run("service dies half-way", (d, f) => { File.WriteAllText(Path.Combine(d, "fan.json"), "{\"Mode\":2,\"Watts\":0}"); f.Mode = 2; f.Limit = 45; var k = Keep(d, f); Check(Soon(() => f.Limit == 0 && f.Table.AsSpan().SequenceEqual(Maker(2))), "finishes the change after a restart"); k.Dispose(); });
Run("custom curve", (d, f) =>
{
    var k = Keep(d, f); var s = k.Handle(new("set", true, slow, slow)); Check(Soon(() => k.Handle(new("status")).Applied), "applies"); Check(FanController.IsGreenAnt(f.Table) && f.Table[47] == 200 && f.Table[95] == 200, "full speed at the top whatever was asked");
    k.Handle(new("mode", Mode: 2)); Check(Soon(() => f.Limit == 0 && f.Mode == 2), "a custom curve needs no wait"); k.Dispose(); Check(f.Table.AsSpan().SequenceEqual(Maker(2)), "stopping gives back the mode's own curve");
});
Run("state file locked", (d, f) =>
{
    var k = Keep(d, f); k.Handle(new("set", true, slow, slow)); Check(Soon(() => k.Handle(new("status")).Applied), "applies first");
    using (File.Open(Path.Combine(d, "fan.json"), FileMode.Open, FileAccess.Read, FileShare.Read)) { Check(k.Handle(new("status")).Supported, "still answers"); k.Handle(new("set", false)); Check(Soon(() => f.Table.AsSpan().SequenceEqual(Maker(0))), "gives the fans back even if the file is locked"); k.Handle(new("set", true, slow, slow)); Thread.Sleep(1500); Check(!FanController.IsGreenAnt(f.Table), "won't change the fans if the way back can't be saved"); k.Dispose(); }
});
Run("record lost", (d, f) => { f.Table = FanController.Build(FanCurve.Default, FanCurve.Default); File.WriteAllText(Path.Combine(d, "fan.json"), "{broken"); var k = Keep(d, f); Check(Soon(() => f.Table.AsSpan().SequenceEqual(Maker(0))), "puts the maker's curve back when the record is damaged"); Check(File.Exists(Path.Combine(d, "fan.json.bad")), "keeps the damaged file"); k.Dispose(); });
Run("crash with custom on", (d, f) => { var k = Keep(d, f); k.Handle(new("set", true, slow, slow)); Soon(() => k.Handle(new("status")).Applied); var saved = File.ReadAllText(Path.Combine(d, "fan.json")); File.WriteAllText(Path.Combine(d, "copy.json"), saved); k.Dispose(); File.WriteAllText(Path.Combine(d, "fan.json"), saved); f.Table = FanController.Build(FanCurve.MakeSafe(slow, FanCurve.CpuFloor), FanCurve.MakeSafe(slow, FanCurve.GpuFloor)); k = Keep(d, f); k.Handle(new("set", false)); Check(Soon(() => f.Table.AsSpan().SequenceEqual(Maker(0))), "the original survives a crash"); k.Dispose(); });
Run("bad requests", (d, f) => { var k = Keep(d, f); foreach (int m in new[] { -1, 4, int.MaxValue, int.MinValue }) { k.Handle(new("mode", Mode: m, Watts: m)); k.Handle(new("care", Mode: m)); } Check(f.Mode == 0 && f.Care == 0, "out-of-range requests do nothing"); k.Handle(new("mode", Mode: 2, Watts: int.MaxValue)); Check(Soon(() => f.Limit == 0), "a huge limit is the mode's own"); k.Handle(new("set", true, [1], null)); Check(Soon(() => FanController.IsGreenAnt(f.Table)) && f.Table[47] == 200, "a short curve is replaced with a safe one"); k.Dispose(); });
{
    Check(MakerCurves.IsSafe(Maker(2), 2) && MakerCurves.IsSafe(Maker(0), 0), "good maker curves"); Check(!MakerCurves.IsSafe(Maker(0), 2), "an Office curve isn't enough for Turbo");
    var t = Maker(2); t[9] = 99; Check(!MakerCurves.IsSafe(t, 2), "a last step above 95 °C"); t = Maker(2); t[5] = 10; Check(!MakerCurves.IsSafe(t, 2), "steps that fall"); Check(!MakerCurves.IsSafe([], 0) && !FanController.IsGreenAnt([]), "empty");
}
Console.WriteLine($"{good} passed, {bad} failed"); return bad == 0 ? 0 : 1;

sealed class Fake : IFans
{
    public byte[] Table = new byte[96]; public int Mode, Limit, Care, Slow, Unsafe; public bool Refuse, RefuseMode; readonly object _l = new();
    static readonly int[] Need = [0, 150, 150, 150];
    void Look() { if (Mode != 0 && (Limit == 0 || Limit > 45) && Table[47] < Need[Mode]) Unsafe++; }
    public byte[] ReadTable() { lock (_l) return [.. Table]; }
    public bool WriteTable(byte[] t, byte[]? known, Func<bool>? cancel)
    {
        if (Refuse || !FanController.LooksValid(t)) return false;
        for (int i = 0; i < 96; i++) { if (cancel?.Invoke() == true) return false; if (Table[i] == t[i]) continue; if (Slow > 0) Thread.Sleep(Slow); lock (_l) { Table[i] = t[i]; Look(); } } return true;
    }
    public (int, int, int, int, int, int) Live() => (50, 50, 0, 0, 0, 0);
    public int LaptopMode() => Mode; public int Watts() => Limit; public int ChargeCare() => Care; public bool SetChargeCare(int l) { Care = l; return true; }
    public bool SetLaptopMode(int m, int w) { if (RefuseMode) return false; lock (_l) { Mode = m; Limit = WattLimit.Effective(m, w); Look(); } return true; }
    public void Dispose() { }
}
