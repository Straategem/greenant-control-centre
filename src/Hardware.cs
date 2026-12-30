using System.Diagnostics;
using System.Management;
using System.Runtime.InteropServices;
namespace GreenAnt;

/// Everything that reads or changes the machine. Nothing here needs admin rights.
static class Hardware
{
    public const string BatteryPlan = "6b7c5a1e-0f52-4a0e-8b1d-4752414e5401"; // GreenAnt's own plan; yours is never edited
    public const string BalancedPlan = "381b4222-f694-41f0-9685-ff5bb260df2e";

    // ---- battery ----
    public record Battery(bool OnAc, int Percent, double Watts, double RemainingWh, double FullWh, bool Present = true);
    static double _fullWh;
    public static Battery ReadBattery()
    {
        var ps = System.Windows.Forms.SystemInformation.PowerStatus;
        bool ac = ps.PowerLineStatus != System.Windows.Forms.PowerLineStatus.Offline;
        double watts = 0, remaining = 0;
        try
        {
            foreach (var o in Query(@"root\wmi", "SELECT DischargeRate,RemainingCapacity FROM BatteryStatus"))
            { watts += Convert.ToDouble(o["DischargeRate"]) / 1000; remaining += Convert.ToDouble(o["RemainingCapacity"]) / 1000; }
            if (_fullWh == 0)
                foreach (var o in Query(@"root\wmi", "SELECT FullChargedCapacity FROM BatteryFullChargedCapacity"))
                    _fullWh += Convert.ToDouble(o["FullChargedCapacity"]) / 1000;
        }
        catch (ManagementException) { }
        int state = (int)ps.BatteryChargeStatus; bool none = state != 255 && (state & 128) != 0; // 128: no battery, 255: not known yet
        return new(ac || none, none ? -1 : Math.Clamp((int)Math.Round(ps.BatteryLifePercent * 100), 0, 100), ac ? 0 : watts, remaining, _fullWh, !none);
    }

    static List<ManagementBaseObject> Query(string ns, string q)
    {
        using var s = new ManagementObjectSearcher(ns, q);
        using var r = s.Get();
        return r.Cast<ManagementBaseObject>().ToList();
    }

    // ---- power plan ----
    public static string ActivePlan()
    {
        if (PowerGetActiveScheme(0, out var p) != 0) return "";
        try { return Marshal.PtrToStructure<Guid>(p).ToString(); } finally { LocalFree(p); }
    }
    public static bool SetPlan(string id) { var g = Guid.Parse(id); return PowerSetActiveScheme(0, ref g) == 0; }

    // ---- laptop screen ----
    /// Hardware id (e.g. BOE0B87) of the built-in panel. 11 = embedded DisplayPort, 6 = LVDS, 0x80000000 = internal.
    static string? PanelId()
    {
        try
        {
            foreach (var o in Query(@"root\wmi", "SELECT InstanceName,VideoOutputTechnology FROM WmiMonitorConnectionParams"))
                if (Convert.ToUInt32(o["VideoOutputTechnology"]) is 11 or 6 or 0x80000000)
                    return ((string)o["InstanceName"]).Split('\\')[1];
        }
        catch (ManagementException) { }
        return null;
    }
    public record Panel(string Device, string Adapter);
    public static Panel? FindPanel()
    {
        var id = PanelId(); if (id == null) return null;
        for (uint i = 0; ; i++)
        {
            var a = DISPLAY_DEVICE.New(); if (!EnumDisplayDevices(null, i, ref a, 0)) return null;
            if ((a.StateFlags & 1) == 0) continue;
            for (uint j = 0; ; j++)
            {
                var m = DISPLAY_DEVICE.New(); if (!EnumDisplayDevices(a.DeviceName, j, ref m, 0)) break;
                if (m.DeviceID.Contains(id, StringComparison.OrdinalIgnoreCase)) return new(a.DeviceName, a.DeviceString);
            }
        }
    }
    public static int RefreshRate(string dev)
    { var m = DEVMODE.New(); return EnumDisplaySettings(dev, -1, ref m) ? (int)m.dmDisplayFrequency : 0; }
    /// Lowest rate of at least 60 Hz, or the highest, that the panel offers at its present resolution.
    public static int LowRate(string dev) => FindRate(dev, true);
    public static int HighRate(string dev) => FindRate(dev, false);
    static int FindRate(string dev, bool low)
    {
        var cur = DEVMODE.New(); if (!EnumDisplaySettings(dev, -1, ref cur)) return 0;
        int best = 0;
        for (int i = 0; ; i++)
        {
            var m = DEVMODE.New(); if (!EnumDisplaySettings(dev, i, ref m)) break;
            if (m.dmPelsWidth == cur.dmPelsWidth && m.dmPelsHeight == cur.dmPelsHeight && m.dmDisplayFrequency >= 60
                && (best == 0 || low == m.dmDisplayFrequency < best)) best = (int)m.dmDisplayFrequency;
        }
        return best;
    }
    public static bool SetRefreshRate(string dev, int hz)
    {
        var m = DEVMODE.New(); if (hz < 24 || !EnumDisplaySettings(dev, -1, ref m)) return false;
        if (m.dmDisplayFrequency == hz) return true;
        m.dmDisplayFrequency = (uint)hz; m.dmFields = 0x400000; // DM_DISPLAYFREQUENCY
        if (ChangeDisplaySettingsEx(dev, ref m, 0, 2, 0) != 0) return false; // CDS_TEST first
        return ChangeDisplaySettingsEx(dev, ref m, 0, 0, 0) == 0;
    }
    public static int Brightness()
    {
        try { foreach (var o in Query(@"root\wmi", "SELECT CurrentBrightness FROM WmiMonitorBrightness")) return Convert.ToInt32(o["CurrentBrightness"]); }
        catch (ManagementException) { }
        return -1;
    }
    public static bool SetBrightness(int pct)
    {
        try
        {
            using var s = new ManagementObjectSearcher(@"root\wmi", "SELECT * FROM WmiMonitorBrightnessMethods");
            foreach (ManagementObject o in s.Get()) { o.InvokeMethod("WmiSetBrightness", new object[] { 1u, (byte)Math.Clamp(pct, 5, 100) }); return true; }
        }
        catch (ManagementException) { }
        return false;
    }

    // ---- graphics ----
    /// Read from Plug and Play data, so checking never wakes the NVIDIA chip.
    /// IntelPresent means the low-power chip inside the processor, from Intel or AMD. Low is its maker.
    public record Graphics(bool IntelPresent, bool NvidiaPresent, bool NvidiaAsleep, string Low = "Intel");
    public static Graphics ReadGraphics()
    {
        string low = "Intel"; bool intel = false, nv = false, asleep = false;
        const string cls = "{4d36e968-e325-11ce-bfc1-08002be10318}";
        const uint flags = 0x200 | 0x100; // CLASS | PRESENT
        if (CM_Get_Device_ID_List_Size(out uint len, cls, flags) != 0) return new(false, false, false);
        var buf = new char[len];
        if (CM_Get_Device_ID_List(cls, buf, len, flags) != 0) return new(false, false, false);
        foreach (var id in new string(buf).Split('\0', StringSplitOptions.RemoveEmptyEntries))
        {
            if (id.Contains("VEN_8086")) intel = true; if (id.Contains("VEN_1002")) { intel = true; low = "AMD"; }
            if (!id.Contains("VEN_10DE")) continue;
            nv = true;
            if (CM_Locate_DevNode(out uint node, id, 0) != 0) continue;
            var key = new DEVPROPKEY { fmtid = new("a45c254e-df1c-4efd-8020-67d146a850e0"), pid = 32 }; // DEVPKEY_Device_PowerData
            var data = new byte[128]; uint size = 128;
            if (CM_Get_DevNode_Property(node, ref key, out _, data, ref size, 0) == 0 && size >= 8)
                asleep = BitConverter.ToInt32(data, 4) == 4; // PowerDeviceD3
        }
        return new(intel, nv, asleep, low);
    }

    // ---- background apps ----
    /// Windows "efficiency mode": the app keeps running, on slower, cheaper CPU settings.
    public static int SetEfficiency(IEnumerable<string> names, bool on)
    {
        int done = 0;
        foreach (var n in names)
            foreach (var p in Process.GetProcessesByName(n))
                using (p)
                {
                    var h = OpenProcess(0x0200, false, p.Id); // PROCESS_SET_INFORMATION
                    if (h == 0) continue;
                    var s = new THROTTLE { Version = 1, ControlMask = on ? 1u : 0u, StateMask = on ? 1u : 0u };
                    if (SetProcessInformation(h, 4, ref s, 12)) done++;
                    CloseHandle(h);
                }
        return done;
    }

    // ---- interop ----
    [StructLayout(LayoutKind.Sequential)] struct THROTTLE { public uint Version, ControlMask, StateMask; }
    [StructLayout(LayoutKind.Sequential)] struct DEVPROPKEY { public Guid fmtid; public uint pid; }
    [StructLayout(LayoutKind.Sequential, CharSet = CharSet.Unicode)]
    struct DISPLAY_DEVICE
    {
        public int cb;
        [MarshalAs(UnmanagedType.ByValTStr, SizeConst = 32)] public string DeviceName;
        [MarshalAs(UnmanagedType.ByValTStr, SizeConst = 128)] public string DeviceString;
        public uint StateFlags;
        [MarshalAs(UnmanagedType.ByValTStr, SizeConst = 128)] public string DeviceID;
        [MarshalAs(UnmanagedType.ByValTStr, SizeConst = 128)] public string DeviceKey;
        public static DISPLAY_DEVICE New() => new() { cb = Marshal.SizeOf<DISPLAY_DEVICE>() };
    }
    [StructLayout(LayoutKind.Sequential, CharSet = CharSet.Unicode)]
    struct DEVMODE
    {
        [MarshalAs(UnmanagedType.ByValTStr, SizeConst = 32)] public string dmDeviceName;
        public ushort dmSpecVersion, dmDriverVersion, dmSize, dmDriverExtra; public uint dmFields;
        public int dmPositionX, dmPositionY; public uint dmDisplayOrientation, dmDisplayFixedOutput;
        public short dmColor, dmDuplex, dmYResolution, dmTTOption, dmCollate;
        [MarshalAs(UnmanagedType.ByValTStr, SizeConst = 32)] public string dmFormName;
        public ushort dmLogPixels; public uint dmBitsPerPel, dmPelsWidth, dmPelsHeight, dmDisplayFlags, dmDisplayFrequency;
        public uint dmICMMethod, dmICMIntent, dmMediaType, dmDitherType, dmReserved1, dmReserved2, dmPanningWidth, dmPanningHeight;
        public static DEVMODE New() => new() { dmSize = (ushort)Marshal.SizeOf<DEVMODE>() };
    }
    [DllImport("powrprof.dll")] static extern uint PowerGetActiveScheme(nint root, out nint guid);
    [DllImport("powrprof.dll")] static extern uint PowerSetActiveScheme(nint root, ref Guid guid);
    [DllImport("kernel32.dll")] static extern nint LocalFree(nint p);
    [DllImport("kernel32.dll")] static extern nint OpenProcess(uint access, bool inherit, int pid);
    [DllImport("kernel32.dll")] static extern bool CloseHandle(nint h);
    [DllImport("kernel32.dll")] static extern bool SetProcessInformation(nint h, int cls, ref THROTTLE s, int size);
    [DllImport("user32.dll", EntryPoint = "EnumDisplayDevicesW", CharSet = CharSet.Unicode)] static extern bool EnumDisplayDevices(string? dev, uint i, ref DISPLAY_DEVICE d, uint flags);
    [DllImport("user32.dll", EntryPoint = "EnumDisplaySettingsW", CharSet = CharSet.Unicode)] static extern bool EnumDisplaySettings(string dev, int mode, ref DEVMODE m);
    [DllImport("user32.dll", EntryPoint = "ChangeDisplaySettingsExW", CharSet = CharSet.Unicode)] static extern int ChangeDisplaySettingsEx(string dev, ref DEVMODE m, nint hwnd, uint flags, nint l);
    [DllImport("cfgmgr32.dll", EntryPoint = "CM_Get_Device_ID_List_SizeW", CharSet = CharSet.Unicode)] static extern int CM_Get_Device_ID_List_Size(out uint len, string filter, uint flags);
    [DllImport("cfgmgr32.dll", EntryPoint = "CM_Get_Device_ID_ListW", CharSet = CharSet.Unicode)] static extern int CM_Get_Device_ID_List(string filter, [Out] char[] buf, uint len, uint flags);
    [DllImport("cfgmgr32.dll", EntryPoint = "CM_Locate_DevNodeW", CharSet = CharSet.Unicode)] static extern int CM_Locate_DevNode(out uint node, string id, uint flags);
    [DllImport("cfgmgr32.dll", EntryPoint = "CM_Get_DevNode_PropertyW")] static extern int CM_Get_DevNode_Property(uint node, ref DEVPROPKEY key, out uint type, byte[] buf, ref uint size, uint flags);
}
