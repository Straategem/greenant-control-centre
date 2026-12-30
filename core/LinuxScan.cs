using System.Globalization;
namespace GreenAnt;

/// Reads the plain files the Linux kernel provides. The folder can be changed, so it can be tested anywhere.
static class LinuxScan
{
    public static Pc Read(string root = "/")
    {
        string At(string p) => Path.Combine(root, p); string One(string p) => First(At(p));
        var cpu = Lines(At("proc/cpuinfo")); var mem = Lines(At("proc/meminfo")).FirstOrDefault(l => l.StartsWith("MemTotal")) ?? "";
        var release = Lines(At("etc/os-release")).FirstOrDefault(l => l.StartsWith("PRETTY_NAME="))?[12..].Trim('"') ?? "Linux"; string kernel = One("proc/sys/kernel/osrelease");
        var ids = Names(new[] { "usr/share/hwdata/pci.ids", "usr/share/misc/pci.ids" }.Select(At).FirstOrDefault(File.Exists)); var devices = new List<Device>();
        foreach (var d in Folders(At("sys/bus/pci/devices")))
        {
            string cls = First(Path.Combine(d, "class")), v = Hex(First(Path.Combine(d, "vendor"))), m = Hex(First(Path.Combine(d, "device"))); if (cls.Length < 6 || PartOf(cls[2..6]) is not { } part) continue;
            var driver = Target(Path.Combine(d, "driver")); string? ver = driver == null ? null : One($"sys/module/{driver}/version") is { Length: > 0 } x ? $"{driver} {x}" : $"{driver}, part of Linux {kernel}";
            string name = ids.GetValueOrDefault(v + m) ?? $"{(ids.GetValueOrDefault(v) ?? "Unknown")} device {v}:{m}";
            devices.Add(new(part, name, ids.GetValueOrDefault(v) ?? "", $"{v}:{m}", ver, Problem: driver == null && part != Part.Storage ? "No driver is running it" : null));
        }
        var usb = Folders(At("sys/bus/usb/devices")).Select(d => (V: First(Path.Combine(d, "idVendor")), P: First(Path.Combine(d, "idProduct")), N: First(Path.Combine(d, "product"))))
            .Where(u => u.V != "").Select(u => new Usb(Number(u.V), Number(u.P), u.N)).ToList();
        bool battery = Folders(At("sys/class/power_supply")).Any(d => First(Path.Combine(d, "type")) == "Battery" && First(Path.Combine(d, "scope")) != "Device"); // not a mouse's
        string cpuName = cpu.FirstOrDefault(l => l.StartsWith("model name"))?.Split(':', 2)[1] ?? "";
        return new(Os.Linux, $"{release}, Linux {kernel}", Scanner.Clean(One("sys/class/dmi/id/sys_vendor")), Scanner.Clean(One("sys/class/dmi/id/product_name")), Scanner.Clean(cpuName), Environment.ProcessorCount,
            Math.Round(Number10(mem) / (1024.0 * 1024)), battery, devices, usb);
    }

    static Part? PartOf(string cls) => cls[..2] switch { "03" => Part.Graphics, "02" => Part.Network, "04" when cls is "0401" or "0403" => Part.Sound, "01" => Part.Storage, _ => null };
    /// The system's own list of device names, if it has one. Keys are the maker, then maker and model together.
    public static Dictionary<string, string> Names(string? file)
    {
        var all = new Dictionary<string, string>(); string maker = "";
        foreach (var l in file == null ? [] : Lines(file))
        {
            if (l.StartsWith("C ")) break; if (l.Length < 7 || l[0] == '#' || l.StartsWith("\t\t")) continue;
            if (l[0] != '\t') { maker = l[..4]; all[maker] = l[4..].Trim(); } else all[maker + l[1..5]] = Short(all[maker]) + " " + l[5..].Trim();
        }
        return all;
    }
    static string Short(string maker) => maker.Contains("NVIDIA") ? "NVIDIA" : maker.Contains("[AMD") ? "AMD" : maker.Replace(" Corporation", "").Replace(" Co., Ltd.", "");
    static string Hex(string s) => s.StartsWith("0x") ? s[2..] : s;
    static int Number(string hex) => int.TryParse(hex, NumberStyles.HexNumber, null, out int n) ? n : 0;
    static double Number10(string s) => double.TryParse(new string([.. s.Where(char.IsDigit)]), out var n) ? n : 0;
    static string? Target(string link) { try { return new DirectoryInfo(link) is { Exists: true } d ? Path.GetFileName((d.LinkTarget ?? link).TrimEnd('/')) : null; } catch (IOException) { return null; } }
    static string[] Folders(string p) { try { return Directory.Exists(p) ? Directory.GetDirectories(p) : []; } catch (Exception e) when (e is IOException or UnauthorizedAccessException) { return []; } }
    static string[] Lines(string f) { try { return File.Exists(f) ? File.ReadAllLines(f) : []; } catch (Exception e) when (e is IOException or UnauthorizedAccessException) { return []; } }
    static string First(string f) => Lines(f).FirstOrDefault()?.Trim() ?? "";
}
