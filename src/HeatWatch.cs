namespace GreenAnt;

/// Decides when to warn about heat. Short spikes are normal on gaming laptops, so it only speaks up when heat lasts.
sealed class HeatWatch
{
    public const int CpuHot = 97, GpuHot = 87, Needed = 3;
    static readonly TimeSpan Quiet = TimeSpan.FromMinutes(30), Gap = TimeSpan.FromMinutes(2);
    int _cpu, _gpu; DateTime _said = DateTime.MinValue, _last = DateTime.MinValue;

    /// Give it one reading at a time. Returns a warning when the last few in a row were too hot. A temperature of 0 means unknown.
    public string? Add(int cpu, int gpu, bool gpuSlowed, DateTime now)
    {
        if (now - _last > Gap) _cpu = _gpu = 0; // the laptop slept, or was on battery
        _last = now; _cpu = cpu >= CpuHot ? _cpu + 1 : 0; _gpu = gpu >= GpuHot || gpuSlowed ? _gpu + 1 : 0;
        bool c = _cpu >= Needed, g = _gpu >= Needed; if (!c && !g || now - _said < Quiet) return null;
        _said = now; string what = c && g ? "The processor and graphics card have" : c ? "The processor has" : "The graphics card has";
        var temps = new List<string>(); if (c) temps.Add($"processor {cpu} °C"); if (g && gpu > 0) temps.Add($"graphics {gpu} °C");
        return $"{what} stayed very hot{(temps.Count > 0 ? $" ({string.Join(", ", temps)})" : "")}, so the laptop may be slowing down. Check the vents are clear, or try Balanced or a lower watt limit.";
    }
}
