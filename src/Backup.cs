using System.Text.Json;
namespace GreenAnt;

/// Copies of your choices in one file. What GreenAnt needs to undo its own changes belongs to this PC right now, so it's never included.
static class Backup
{
    sealed record Copy(int GreenAnt, Settings? Settings);
    const long Largest = 1_000_000;
    static readonly string[] ThisPcOnly = [nameof(Settings.SaverActive), nameof(Settings.SavedPlan), nameof(Settings.SavedRefresh), nameof(Settings.SavedBrightness), nameof(Settings.GameRefresh), nameof(Settings.GameLights), nameof(Settings.HealthWarned), nameof(Settings.CareAfterFullCharge), nameof(Settings.Welcomed), nameof(Settings.KeepBatteryHistory)];

    public static string Write(Settings s)
    {
        var c = JsonSerializer.Deserialize<Settings>(JsonSerializer.Serialize(s))!;
        foreach (var (id, l) in c.GameLights ?? []) if (c.Lights.TryGetValue(id, out var now) && now == l.During) c.Lights[id] = l.Before; // your colours, not the game's
        Take(new Settings(), c, true); return JsonSerializer.Serialize(new Copy(1, c), new JsonSerializerOptions { WriteIndented = true });
    }
    /// Null if the file isn't a GreenAnt backup.
    public static Settings? Read(string file)
    {
        if (new FileInfo(file).Length > Largest) return null;
        try { if (JsonSerializer.Deserialize<Copy>(File.ReadAllText(file)) is not { GreenAnt: 1, Settings: { } s }) return null; s.Clean(); return s; }
        catch (JsonException) { return null; }
    }
    /// Copies your choices, or only the parts that belong to this PC.
    public static void Take(Settings from, Settings to, bool thisPcOnly = false)
    {
        foreach (var p in typeof(Settings).GetProperties().Where(p => p.CanWrite && ThisPcOnly.Contains(p.Name) == thisPcOnly)) p.SetValue(to, p.GetValue(from));
    }
}
