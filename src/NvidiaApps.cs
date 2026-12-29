using System.Diagnostics;
using Microsoft.Win32;
namespace GreenAnt;

/// Which programs are using the NVIDIA chip, from Windows' own counters, without waking it.
sealed class NvidiaApps
{
    public record App(string Name, double Use, double MemoryMb);
    nint _query, _use, _mem;
    public List<App> Read()
    {
        var ids = Luids(); if (ids.Count == 0) return [];
        if (_query == 0) { _query = Metrics.Open(); _use = Metrics.Add(_query, @"\GPU Engine(*)\Utilization Percentage"); _mem = Metrics.Add(_query, @"\GPU Process Memory(*)\Dedicated Usage"); }
        Metrics.Collect(_query);
        var use = new Dictionary<int, double>(); var mem = new Dictionary<int, double>();
        foreach (var (n, v) in Metrics.Values(_use)) if (Pid(n, ids) is { } p) use[p] = Math.Max(use.GetValueOrDefault(p), v);
        foreach (var (n, v) in Metrics.Values(_mem)) if (Pid(n, ids) is { } p) mem[p] = mem.GetValueOrDefault(p) + v / (1 << 20);
        return [.. use.Keys.Union(mem.Keys).Select(p => (Name: NameOf(p), Use: use.GetValueOrDefault(p), Mem: mem.GetValueOrDefault(p))).Where(a => a.Name != null && (a.Use >= .1 || a.Mem >= 1))
            .GroupBy(a => a.Name!).Select(g => new App(g.Key, g.Sum(a => a.Use), g.Sum(a => a.Mem))).OrderByDescending(a => Math.Round(a.Use)).ThenByDescending(a => a.MemoryMb)];
    }
    static int? Pid(string instance, List<string> ids) // pid_1234_luid_0x00000000_0x00013FAF_phys_0...
        => instance.StartsWith("pid_") && ids.Any(i => instance.Contains(i, StringComparison.OrdinalIgnoreCase)) && int.TryParse(instance.AsSpan(4, instance.IndexOf('_', 4) - 4), out int p) ? p : null;
    static string? NameOf(int pid)
    {
        if (pid is 0 or 4) return "Windows";
        try { using var p = Process.GetProcessById(pid); return p.ProcessName is "dwm" or "csrss" or "winlogon" or "System" ? "Windows" : p.ProcessName; } catch (Exception e) when (e is ArgumentException or InvalidOperationException) { return null; }
    }
    static List<string> Luids()
    {
        var l = new List<string>(); using var k = Registry.LocalMachine.OpenSubKey(@"SOFTWARE\Microsoft\DirectX"); if (k == null) return l;
        foreach (var n in k.GetSubKeyNames()) using (var a = k.OpenSubKey(n)) if (Convert.ToInt64(a?.GetValue("VendorId") ?? 0) == 0x10DE && a!.GetValue("AdapterLuid") is long id) l.Add($"luid_0x{id >> 32:X8}_0x{id & 0xFFFFFFFF:X8}");
        return l;
    }
}
