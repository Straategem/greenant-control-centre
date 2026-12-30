using System.Text.Json;
namespace GreenAnt;

/// Each of the maker's modes has its own fan curve. This reads the one for a mode from the maker's own settings,
/// in Program Files where only an admin can change them, so a fast mode never runs on a quiet mode's fans.
static class MakerCurves
{
    static readonly string[] Section = ["2", "1", "3", "4"], Index = ["OfficeProfileIndex", "GamingProfileIndex", "TurboProfileIndex", "CustomProfileIndex"];
    public static byte[]? For(int mode)
    {
        try
        {
            var root = Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.ProgramFiles), "OEM"); if (!Directory.Exists(root)) return null;
            var dir = Directory.GetDirectories(root).Select(d => Path.Combine(d, "AiStoneService", "MyControlCenter")).FirstOrDefault(Directory.Exists); if (dir == null) return null;
            using var main = Open(Path.Combine(dir, "UserPofiles", "MainOption.json")); int n = main.RootElement.GetProperty(Index[mode]).GetInt32(); if (n is < 0 or > 4) return null;
            using var profile = Open(Path.Combine(dir, "UserPofiles", $"Mode{Section[mode]}_Profile{n + 1}.json"));
            var name = profile.RootElement.GetProperty("FAN").GetProperty("TableName").GetString(); if (name is not { Length: 4 } || name[0] != 'M' || name[1] != Section[mode][0] || name[2] != 'T' || !char.IsAsciiDigit(name[3])) return null;
            using var table = Open(Path.Combine(dir, "UserFanTables", name + ".json"));
            var t = new byte[96]; Half(table.RootElement.GetProperty("CPU"), 0); Half(table.RootElement.GetProperty("GPU"), 48);
            return IsSafe(t, mode) ? t : null;

            void Half(JsonElement rows, int at)
            {
                var r = rows.EnumerateArray().Select(x => (Up: x.GetProperty("UpT").GetByte(), Down: x.GetProperty("DownT").GetByte(), Duty: x.GetProperty("Duty").GetByte())).ToArray(); if (r.Length != 16) throw new JsonException("Expected 16 rows.");
                for (int i = 0; i < 16; i++) { t[at + i] = i < 15 ? r[i + 1].Up : (byte)255; t[at + 16 + i] = i == 0 ? (byte)0 : r[i - 1].Down; t[at + 32 + i] = (byte)Math.Min(200, r[i].Duty * 2); }
            }
        }
        catch (Exception e) when (e is IOException or UnauthorizedAccessException or JsonException or KeyNotFoundException or InvalidOperationException or FormatException) { return null; }
    }
    /// Beyond being well formed: steps rise, the last one starts by 95 °C, and the top speed suits the mode's power.
    public static bool IsSafe(byte[] t, int mode)
    {
        if (!FanController.LooksValid(t)) return false; int least = mode == 0 ? 50 : 75;
        foreach (int at in new[] { 0, 48 }) { int last = 0; for (int i = 0; i < 16; i++) { int up = t[at + i]; if (up == 255) break; if (up < last) return false; last = up; } if (last > 95 || t[at + 47] < least * 2) return false; }
        return true;
    }
    static JsonDocument Open(string file) => JsonDocument.Parse(File.ReadAllText(file));
}
