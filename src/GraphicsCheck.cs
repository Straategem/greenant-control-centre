using Microsoft.Win32;
namespace GreenAnt;

/// Things worth checking before changing the laptop's graphics mode. Only reads; it changes nothing.
static class GraphicsCheck
{
    const string DisplayClass = "{4d36e968-e325-11ce-bfc1-08002be10318}";
    public enum IntelDriver { None, Basic, Ready }
    public record Result(List<string> OtherWindows, IntelDriver Intel);
    public static Result Read() => new(FindOtherWindows(), ReadIntelDriver());

    /// Other Windows installs, by drive. After a graphics change the PC may start one of these instead.
    static List<string> FindOtherWindows()
    {
        var found = new List<string>(); string mine = Path.GetPathRoot(Environment.SystemDirectory) ?? @"C:\";
        foreach (var d in DriveInfo.GetDrives())
            try
            {
                if (d.DriveType != DriveType.Fixed || !d.IsReady || d.Name.Equals(mine, StringComparison.OrdinalIgnoreCase)) continue;
                if (File.Exists(Path.Combine(d.Name, @"Windows\System32\winload.efi"))) found.Add(d.VolumeLabel.Length > 0 ? $"{d.VolumeLabel} ({d.Name[..2]})" : d.Name[..2]);
            }
            catch (Exception e) when (e is IOException or UnauthorizedAccessException) { }
        return found;
    }

    /// Windows remembers the driver it last used for the Intel chip, even while the chip is switched off.
    static IntelDriver ReadIntelDriver()
    {
        var best = IntelDriver.None;
        try
        {
            using var pci = Registry.LocalMachine.OpenSubKey(@"SYSTEM\CurrentControlSet\Enum\PCI"); if (pci == null) return best;
            foreach (var n in pci.GetSubKeyNames().Where(n => n.StartsWith("VEN_8086", StringComparison.OrdinalIgnoreCase)))
            {
                using var chip = pci.OpenSubKey(n); if (chip == null) continue;
                foreach (var i in chip.GetSubKeyNames())
                {
                    using var k = chip.OpenSubKey(i); if (!DisplayClass.Equals(k?.GetValue("ClassGUID") as string, StringComparison.OrdinalIgnoreCase)) continue;
                    var now = k!.GetValue("Service") is string s && s.Length > 0 && !s.Equals("BasicDisplay", StringComparison.OrdinalIgnoreCase) ? IntelDriver.Ready : IntelDriver.Basic;
                    if (now > best) best = now;
                }
            }
        }
        catch (Exception e) when (e is System.Security.SecurityException or UnauthorizedAccessException or IOException) { }
        return best;
    }
}
