using System.Globalization;
using System.Management;
using System.Runtime.InteropServices;
using System.Runtime.Versioning;
namespace GreenAnt;

[SupportedOSPlatform("windows")]
static class WindowsScan
{
    public static Pc Read()
    {
        var sys = Rows("SELECT Manufacturer,Model,TotalPhysicalMemory FROM Win32_ComputerSystem").FirstOrDefault(); var board = Rows("SELECT Manufacturer,Product FROM Win32_BaseBoard").FirstOrDefault();
        var cpu = Rows("SELECT Name FROM Win32_Processor").FirstOrDefault(); var os = Rows("SELECT Caption,BuildNumber FROM Win32_OperatingSystem").FirstOrDefault();
        string maker = Scanner.Clean(Text(sys, "Manufacturer")), model = Scanner.Clean(Text(sys, "Model")); if (model == "") (maker, model) = (Scanner.Clean(Text(board, "Manufacturer")), Scanner.Clean(Text(board, "Product"))); // home-built PCs
        var all = Rows("SELECT Name,DeviceID,PNPClass,ConfigManagerErrorCode FROM Win32_PnPEntity"); var devices = new List<Device>(); var usb = new List<Usb>();
        foreach (var d in Rows("SELECT DeviceName,DeviceID,HardWareID,DeviceClass,DriverVersion,DriverDate,DriverProviderName FROM Win32_PnPSignedDriver"))
        {
            string id = Text(d, "DeviceID"), name = Scanner.Clean(Text(d, "DeviceName")), ver = Text(d, "DriverVersion"); if (name == "" || Virtual(id)) continue;
            devices.Add(new(PartOf(Text(d, "DeviceClass")), name, Text(d, "DriverProviderName"), Text(d, "HardWareID"), Version(name, ver), Date(Text(d, "DriverDate"))));
        }
        foreach (var d in all)
        {
            string id = Text(d, "DeviceID"), name = Scanner.Clean(Text(d, "Name"));
            if (Problem(Convert.ToInt32(d.GetValueOrDefault("ConfigManagerErrorCode") ?? 0)) is { } p && !Virtual(id)) devices.Add(new(PartOf(Text(d, "PNPClass")), name == "" ? "Unknown device" : name, "", id, Problem: p));
            if (!Virtual(id) && UsbId(id) is { } u) usb.Add(new(u.Maker, u.Model, name));
        }
        return new(Os.Windows, $"{Text(os, "Caption").Replace("Microsoft ", "").Trim()} (build {Text(os, "BuildNumber")})", maker, model, Scanner.Clean(Text(cpu, "Name")), Environment.ProcessorCount,
            Math.Round(Convert.ToDouble(sys?.GetValueOrDefault("TotalPhysicalMemory") ?? 0) / (1L << 30)), Rows("SELECT DeviceID FROM Win32_Battery").Count > 0, devices, usb);
    }

    static bool Virtual(string id) => id.StartsWith(@"ROOT\", StringComparison.OrdinalIgnoreCase) || id.StartsWith(@"SWD\", StringComparison.OrdinalIgnoreCase)
        || id.StartsWith("BTH", StringComparison.OrdinalIgnoreCase); // paired Bluetooth devices often carry a person's name
    public static Part PartOf(string cls) => cls.ToUpperInvariant() switch { "DISPLAY" => Part.Graphics, "NET" => Part.Network, "BLUETOOTH" => Part.Bluetooth, "MEDIA" => Part.Sound, "SCSIADAPTER" or "HDC" => Part.Storage, _ => Part.Other };
    /// Windows' own fault codes. Switched off on purpose (22) and unplugged (45) aren't faults.
    public static string? Problem(int code) => code switch { 0 or 22 or 45 => null, 28 => "No driver is installed", 10 or 43 => "Windows stopped it because it wasn't working", 14 => "Needs a restart to work", 1 or 18 or 31 or 37 or 39 or 52 => "Its driver isn't working", _ => $"Windows reports a problem (code {code})" };
    /// NVIDIA's own version number is the last five digits of the one Windows shows: 32.0.15.7283 is 572.83.
    public static string Version(string name, string v) => name.Contains("NVIDIA", StringComparison.OrdinalIgnoreCase) && name.Contains("GeForce", StringComparison.OrdinalIgnoreCase) && v.Replace(".", "") is { Length: >= 9 } n && n.All(char.IsDigit) ? $"{n[^5..^2]}.{n[^2..]}" : v;
    public static DateOnly? Date(string s) => s.Length >= 8 && DateOnly.TryParseExact(s[..8], "yyyyMMdd", CultureInfo.InvariantCulture, DateTimeStyles.None, out var d) ? d : null;
    public static (int Maker, int Model)? UsbId(string id)
    {
        int i = id.IndexOf("VID_", StringComparison.OrdinalIgnoreCase), j = id.IndexOf("PID_", StringComparison.OrdinalIgnoreCase);
        return i >= 0 && j >= 0 && id.Length >= i + 8 && id.Length >= j + 8 && int.TryParse(id.AsSpan(i + 4, 4), NumberStyles.HexNumber, null, out int v) && int.TryParse(id.AsSpan(j + 4, 4), NumberStyles.HexNumber, null, out int p) ? (v, p) : null;
    }
    static string Text(Dictionary<string, object?>? row, string key) => row?.GetValueOrDefault(key)?.ToString() ?? "";
    static List<Dictionary<string, object?>> Rows(string q)
    {
        var all = new List<Dictionary<string, object?>>();
        try { using var s = new ManagementObjectSearcher(q); using var r = s.Get(); foreach (var o in r) using (o) all.Add(o.Properties.Cast<PropertyData>().ToDictionary(p => p.Name, p => (object?)p.Value)); }
        catch (Exception e) when (e is ManagementException or COMException or UnauthorizedAccessException) { }
        return all;
    }
}
