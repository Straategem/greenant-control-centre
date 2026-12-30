using System.Management;
namespace GreenAnt;

/// What Windows itself says about each built-in drive. Detailed wear figures need admin rights, so they aren't read.
static class DriveHealth
{
    public record Drive(string Name, int Health) { public bool Ok => Health == 0; }
    public static List<Drive> Read()
    {
        var all = new List<Drive>();
        try
        {
            using var s = new ManagementObjectSearcher(@"root\Microsoft\Windows\Storage", "SELECT FriendlyName,HealthStatus,BusType FROM MSFT_PhysicalDisk"); using var r = s.Get();
            foreach (var o in r) using (o) if (Convert.ToInt32(o["BusType"] ?? 0) is not 7) all.Add(new(((o["FriendlyName"] as string) ?? "Drive").Trim(), Convert.ToInt32(o["HealthStatus"] ?? 5))); // 7 = USB
        }
        catch (Exception e) when (e is ManagementException or System.Runtime.InteropServices.COMException or UnauthorizedAccessException) { }
        return all;
    }
    /// 0 = healthy, 1 = warning, 2 = unhealthy, 5 = Windows doesn't know, which is no reason to worry anyone.
    public static string? Warning(IEnumerable<Drive> drives) => drives.FirstOrDefault(d => d.Health is 1 or 2) is { } d ? $"Windows says {d.Name} {(d.Health == 2 ? "is failing" : "may be starting to fail")}. Copy anything important to another drive now." : null;
}
