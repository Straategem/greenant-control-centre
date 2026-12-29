namespace GreenAnt;

/// A fan curve: one speed (in percent) for each temperature step. Shared by the app and the fan service.
/// The service applies the safety rules again itself, so nothing the app sends can get around them.
static class FanCurve
{
    /// Each step starts at this temperature in °C. The first covers everything cooler than the second.
    public static readonly int[] Temps = [0, 50, 55, 60, 65, 70, 75, 80, 85, 90, 95];
    /// The slowest speed allowed at each step. Full speed is forced when very hot.
    public static readonly int[] CpuFloor = [0, 0, 0, 25, 25, 30, 40, 50, 65, 80, 100];
    public static readonly int[] GpuFloor = [0, 0, 0, 25, 30, 40, 50, 65, 80, 100, 100];
    public static readonly int[] Default = [0, 30, 30, 35, 40, 50, 60, 70, 80, 90, 100];
    public const int SlowestSpin = 25; // below this a fan may stall, so it is either off or at least this fast

    public static int[] MakeSafe(int[]? wanted, int[] floor)
    {
        var c = wanted is { } w && w.Length == Temps.Length ? (int[])w.Clone() : (int[])Default.Clone();
        for (int i = 0; i < c.Length; i++)
        {
            c[i] = Math.Clamp(c[i], floor[i], 100);
            if (c[i] is > 0 and < SlowestSpin) c[i] = SlowestSpin;
            if (i > 0) c[i] = Math.Max(c[i], c[i - 1]); // hotter never means slower
        }
        return c;
    }
}

sealed record FanRequest(string Cmd, bool Enabled = false, int[]? Cpu = null, int[]? Gpu = null, int Mode = -1, int Watts = 0);
sealed record FanStatus(bool Supported, string Message, bool Enabled = false, bool Applied = false, int CpuTemp = 0, int GpuTemp = 0, int Fan1Rpm = 0, int Fan2Rpm = 0, int Fan1Pct = 0, int Fan2Pct = 0, int[]? Cpu = null, int[]? Gpu = null, int LaptopMode = -1, int ChargeCare = -1, int Watts = 0);
