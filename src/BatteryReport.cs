using System.Globalization;
namespace GreenAnt;

/// Average power use for each kind of setup, from the history file on this PC. One line is written per minute on battery.
static class BatteryReport
{
    public record Row(string Setup, int Minutes, double Watts, double HoursFull);
    public static List<Row> Read(string file, double fullWh)
    {
        if (!File.Exists(file) || fullWh <= 0) return [];
        return [.. File.ReadLines(file).Skip(1).Select(l => l.Split(',')).Where(c => c.Length >= 7 && double.TryParse(c[2], CultureInfo.InvariantCulture, out var w) && w > 0)
            .GroupBy(c => $"{(c[4] == "Saver" ? "Battery Saver" : c[4])}, {(c[5] == "True" ? "Intel graphics on" : "NVIDIA only")}")
            .Select(g => (g.Key, N: g.Count(), W: g.Average(c => double.Parse(c[2], CultureInfo.InvariantCulture)))).OrderBy(g => g.W).Select(g => new Row(g.Key, g.N, g.W, fullWh / g.W))];
    }
}
