using System.Runtime.InteropServices;
using Microsoft.Win32.SafeHandles;
namespace GreenAnt;

/// How much charge the battery holds now compared with when it was new, straight from the battery through Windows.
static class BatteryHealth
{
    public record Info(double DesignWh, double FullWh, int Cycles) { public int Percent => (int)Math.Round(100 * FullWh / DesignWh); }
    public const int Worn = 80, Poor = 60;
    /// 0 = fine, 1 = worn, 2 = poor
    public static int Level(int percent) => percent < Poor ? 2 : percent < Worn ? 1 : 0;

    public static Info? Read()
    {
        double design = 0, full = 0; int cycles = 0; var g = new Guid("72631e54-78a4-11d0-bcf7-00aa00b7b32a");
        if (CM_Get_Device_Interface_List_Size(out int n, ref g, null, 0) != 0) return null;
        var buf = new char[n]; if (CM_Get_Device_Interface_List(ref g, null, buf, n, 0) != 0) return null;
        foreach (var path in new string(buf).Split('\0', StringSplitOptions.RemoveEmptyEntries))
        {
            using var h = CreateFile(path, 0xC0000000, 3, 0, 3, 0, 0); if (h.IsInvalid) continue;
            int wait = 0; if (!DeviceIoControl(h, 0x294040, ref wait, 4, out uint tag, 4, out _, 0) || tag == 0) continue;
            var q = new Query { Tag = tag }; if (!DeviceIoControl(h, 0x294044, ref q, Marshal.SizeOf<Query>(), out BatteryInfo b, Marshal.SizeOf<BatteryInfo>(), out _, 0)) continue;
            if ((b.Capabilities & 0x40000000) != 0 || b.Design is 0 or uint.MaxValue || b.Full is 0 or uint.MaxValue) continue; // reports in relative units, so can't be compared
            design += b.Design / 1000.0; full += b.Full / 1000.0; cycles = Math.Max(cycles, (int)Math.Min(b.Cycles, 100_000));
        }
        return design > 0 ? new(design, full, cycles) : null;
    }
    [StructLayout(LayoutKind.Sequential)] struct Query { public uint Tag; public int Level, AtRate; }
    [StructLayout(LayoutKind.Sequential)] struct BatteryInfo { public uint Capabilities, Technology, Chemistry, Design, Full, Alert1, Alert2, Bias, Cycles; }
    [DllImport("kernel32.dll", EntryPoint = "CreateFileW", CharSet = CharSet.Unicode)] static extern SafeFileHandle CreateFile(string n, uint access, uint share, nint sec, uint how, uint flags, nint t);
    [DllImport("kernel32.dll")] static extern bool DeviceIoControl(SafeFileHandle h, uint code, ref int i, int il, out uint o, int ol, out int got, nint ov);
    [DllImport("kernel32.dll")] static extern bool DeviceIoControl(SafeFileHandle h, uint code, ref Query i, int il, out BatteryInfo o, int ol, out int got, nint ov);
    [DllImport("cfgmgr32.dll", EntryPoint = "CM_Get_Device_Interface_List_SizeW", CharSet = CharSet.Unicode)] static extern int CM_Get_Device_Interface_List_Size(out int n, ref Guid g, string? d, int f);
    [DllImport("cfgmgr32.dll", EntryPoint = "CM_Get_Device_Interface_ListW", CharSet = CharSet.Unicode)] static extern int CM_Get_Device_Interface_List(ref Guid g, string? d, [Out] char[] b, int n, int f);
}
