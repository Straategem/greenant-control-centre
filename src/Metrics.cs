using System.Runtime.InteropServices;
namespace GreenAnt;

/// Live usage figures from Windows' own counters, plus NVIDIA's library for temperature and power.
sealed class Metrics
{
    public record Sample(double Cpu, double RamUsedGb, double RamTotalGb, double Gpu, double Disk, double DriveFreeGb, double DriveTotalGb, int? GpuTemp, double? GpuWatts, double? VramUsedGb, double? VramTotalGb, double? CpuWatts, bool GpuSlowed);

    nint _query, _gpu, _disk, _energy; long _idle, _total; bool _nvml;

    public Sample Read(bool mayWakeNvidia)
    {
        GetSystemTimes(out long idle, out long kernel, out long user);
        long total = kernel + user, dt = total - _total, di = idle - _idle; bool first = _total == 0; _total = total; _idle = idle;
        double cpu = first || dt <= 0 ? 0 : 100.0 * (dt - di) / dt;
        var mem = new MEM { Length = (uint)Marshal.SizeOf<MEM>() }; GlobalMemoryStatusEx(ref mem);
        const double GB = 1L << 30;
        if (_query == 0 && PdhOpenQuery(null, 0, out _query) == 0)
        {
            PdhAddEnglishCounter(_query, @"\GPU Engine(*)\Utilization Percentage", 0, out _gpu);
            PdhAddEnglishCounter(_query, @"\PhysicalDisk(_Total)\% Idle Time", 0, out _disk);
            PdhAddEnglishCounter(_query, @"\Energy Meter(*)\Power", 0, out _energy); // milliwatts, on processors that report it
        }
        PdhCollectQueryData(_query);
        // Sum every process on each engine, then report the busiest engine, as Task Manager does.
        var engines = new Dictionary<string, double>();
        foreach (var (name, v) in Values(_gpu)) { int i = name.IndexOf("_luid", StringComparison.Ordinal); if (i >= 0) engines[name[i..]] = engines.GetValueOrDefault(name[i..]) + v; }
        double gpu = engines.Count == 0 ? 0 : engines.Values.Max();
        var idleDisk = Values(_disk); double disk = idleDisk.Count == 0 ? 0 : 100 - idleDisk[0].Value;
        double mw = Values(_energy).Where(e => e.Name.EndsWith("_PKG", StringComparison.OrdinalIgnoreCase)).Sum(e => e.Value);
        var sys = new DriveInfo(Path.GetPathRoot(Environment.SystemDirectory)!);
        var nv = mayWakeNvidia ? ReadNvidia() : StopNvidia();
        return new(Pct(cpu), (mem.TotalPhys - mem.AvailPhys) / GB, mem.TotalPhys / GB, Pct(gpu), Pct(disk), sys.TotalFreeSpace / GB, sys.TotalSize / GB, nv.Temp, nv.Watts, nv.Used, nv.Total, mw is > 0 and < 1_000_000 ? mw / 1000 : null, nv.Slowed);
    }
    static double Pct(double v) => Math.Clamp(v, 0, 100);

    public static nint Open() => PdhOpenQuery(null, 0, out var q) == 0 ? q : 0;
    public static nint Add(nint q, string path) => PdhAddEnglishCounter(q, path, 0, out var c) == 0 ? c : 0;
    public static void Collect(nint q) => PdhCollectQueryData(q);
    public static List<(string Name, double Value)> Values(nint counter)
    {
        var list = new List<(string, double)>(); uint size = 0, count = 0;
        if (counter == 0 || PdhGetFormattedCounterArray(counter, 0x200, ref size, ref count, 0) != 0x800007D2 || size == 0) return list;
        var buf = Marshal.AllocHGlobal((int)size);
        try
        {
            if (PdhGetFormattedCounterArray(counter, 0x200, ref size, ref count, buf) != 0) return list;
            for (int i = 0; i < count; i++)
            {
                var it = Marshal.PtrToStructure<PDHITEM>(buf + i * Marshal.SizeOf<PDHITEM>());
                if (it.Status is 0 or 1) list.Add((Marshal.PtrToStringUni(it.Name) ?? "", it.Value));
            }
        }
        finally { Marshal.FreeHGlobal(buf); }
        return list;
    }

    (int? Temp, double? Watts, double? Used, double? Total, bool Slowed) ReadNvidia()
    {
        try
        {
            if (!_nvml) { if (nvmlInit_v2() != 0) return default; _nvml = true; }
            if (nvmlDeviceGetHandleByIndex_v2(0, out var d) != 0) return default;
            int? t = nvmlDeviceGetTemperature(d, 0, out uint temp) == 0 ? (int)temp : null;
            double? w = nvmlDeviceGetPowerUsage(d, out uint mw) == 0 ? mw / 1000.0 : null;
            bool ok = nvmlDeviceGetMemoryInfo(d, out var m) == 0;
            return (t, w, ok ? m.Used / (double)(1L << 30) : null, ok ? m.Total / (double)(1L << 30) : null, nvmlDeviceGetCurrentClocksThrottleReasons(d, out ulong why) == 0 && (why & 0x60) != 0); // slowed by heat
        }
        catch (DllNotFoundException) { return default; } // no NVIDIA driver
    }
    /// Holding this library open can keep the NVIDIA chip awake, so let go of it on battery.
    (int? Temp, double? Watts, double? Used, double? Total, bool Slowed) StopNvidia() { if (_nvml) { nvmlShutdown(); _nvml = false; } return default; }

    [StructLayout(LayoutKind.Sequential)] struct MEM { public uint Length, Load; public ulong TotalPhys, AvailPhys, TotalPage, AvailPage, TotalVirt, AvailVirt, AvailExt; }
    [StructLayout(LayoutKind.Sequential)] struct PDHITEM { public nint Name; public uint Status; public double Value; }
    [StructLayout(LayoutKind.Sequential)] struct NVMEM { public ulong Total, Free, Used; }
    [DllImport("kernel32.dll")] static extern bool GetSystemTimes(out long idle, out long kernel, out long user);
    [DllImport("kernel32.dll")] static extern bool GlobalMemoryStatusEx(ref MEM m);
    [DllImport("pdh.dll", EntryPoint = "PdhOpenQueryW", CharSet = CharSet.Unicode)] static extern uint PdhOpenQuery(string? src, nint user, out nint q);
    [DllImport("pdh.dll", EntryPoint = "PdhAddEnglishCounterW", CharSet = CharSet.Unicode)] static extern uint PdhAddEnglishCounter(nint q, string path, nint user, out nint c);
    [DllImport("pdh.dll")] static extern uint PdhCollectQueryData(nint q);
    [DllImport("pdh.dll", EntryPoint = "PdhGetFormattedCounterArrayW")] static extern uint PdhGetFormattedCounterArray(nint c, uint fmt, ref uint size, ref uint count, nint buf);
    [DllImport("nvml.dll")] static extern int nvmlInit_v2();
    [DllImport("nvml.dll")] static extern int nvmlShutdown();
    [DllImport("nvml.dll")] static extern int nvmlDeviceGetHandleByIndex_v2(uint i, out nint d);
    [DllImport("nvml.dll")] static extern int nvmlDeviceGetTemperature(nint d, int sensor, out uint t);
    [DllImport("nvml.dll")] static extern int nvmlDeviceGetPowerUsage(nint d, out uint mw);
    [DllImport("nvml.dll")] static extern int nvmlDeviceGetCurrentClocksThrottleReasons(nint d, out ulong reasons);
    [DllImport("nvml.dll")] static extern int nvmlDeviceGetMemoryInfo(nint d, out NVMEM m);
}
