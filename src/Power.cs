using System.Diagnostics;
using System.Runtime.InteropServices;
namespace GreenAnt;

/// Windows power plans and power modes. All of this works without admin rights.
static class Power
{
    static readonly Guid Efficiency = new("961cc777-2547-4f9d-8174-7d86181b8a7a"), Normal = Guid.Empty, Best = new("ded574b5-45a0-4f42-8737-46345c09c238");

    public static Mode CurrentMode()
    {
        if (PowerGetEffectiveOverlayScheme(out var g) != 0) return Mode.Balanced;
        return g == Efficiency ? Mode.Quiet : g == Best ? Mode.Performance : Mode.Balanced;
    }
    public static bool SetMode(Mode m) => PowerSetActiveOverlayScheme(m switch { Mode.Quiet => Efficiency, Mode.Performance => Best, _ => Normal }) == 0;

    /// Creates the separate battery plan once. The user's existing plans are never changed.
    public static bool EnsureBatteryPlan()
    {
        const string g = Hardware.BatteryPlan;
        if (Run("/list").Out.Contains(g, StringComparison.OrdinalIgnoreCase)) return true;
        if (Run("/duplicatescheme", Hardware.BalancedPlan, g).Code != 0) return false;
        Run("/changename", g, "GreenAnt Battery Saver", "Used by GreenAnt Control Centre on battery");
        (string Sub, string Name, int Value)[] both =
        [
            ("SUB_PROCESSOR", "PERFBOOSTMODE", 0),      // no turbo
            ("SUB_PROCESSOR", "PERFEPP", 90),           // prefer efficiency
            ("SUB_PROCESSOR", "PERFEPP1", 90),
            ("SUB_PROCESSOR", "PROCTHROTTLEMIN", 5),
            ("SUB_PROCESSOR", "SCHEDPOLICY", 4),        // prefer efficient cores
            ("SUB_PROCESSOR", "SHORTSCHEDPOLICY", 4),
            ("SUB_PCIEXPRESS", "ASPM", 2),              // deepest link power saving
            ("SUB_ENERGYSAVER", "ESBATTTHRESHOLD", 100),// Windows energy saver from 100%
            ("SUB_ENERGYSAVER", "ESBRIGHTNESS", 100),   // GreenAnt handles brightness itself
        ];
        foreach (var (s, n, v) in both) { Run("/setacvalueindex", g, s, n, v.ToString()); Run("/setdcvalueindex", g, s, n, v.ToString()); }
        Run("/setdcvalueindex", g, "SUB_VIDEO", "VIDEOIDLE", "180");
        Run("/setdcvalueindex", g, "SUB_SLEEP", "STANDBYIDLE", "600");
        return true;
    }

    static (int Code, string Out) Run(params string[] args)
    {
        var psi = new ProcessStartInfo(Path.Combine(Environment.SystemDirectory, "powercfg.exe")) { CreateNoWindow = true, UseShellExecute = false, RedirectStandardOutput = true };
        foreach (var a in args) psi.ArgumentList.Add(a);
        using var p = Process.Start(psi)!; var o = p.StandardOutput.ReadToEnd(); p.WaitForExit();
        return (p.ExitCode, o);
    }
    [DllImport("powrprof.dll")] static extern uint PowerSetActiveOverlayScheme(Guid g);
    [DllImport("powrprof.dll")] static extern uint PowerGetEffectiveOverlayScheme(out Guid g);
}
