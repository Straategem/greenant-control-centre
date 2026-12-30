namespace GreenAnt;

enum Os { Windows, Mac, Linux }
enum Part { Graphics, Network, Bluetooth, Sound, Storage, Other }

/// One device. Id is how the system names the hardware model. It is never a serial number.
sealed record Device(Part Part, string Name, string Maker, string Id, string? Driver = null, DateOnly? Date = null, string? Problem = null);
/// A USB device by maker and model number.
sealed record Usb(int Maker, int Model, string Name);
/// What the scan found. It holds no serial numbers, user names or network addresses, so it's safe to show others.
sealed record Pc(Os Os, string System, string Maker, string Model, string Processor, int Threads, double MemoryGb, bool? Battery, List<Device> Devices, List<Usb> Usb)
{
    public string Title => string.Join(" ", new[] { Maker, Model }.Where(s => s.Length > 0)) is { Length: > 0 } t ? t : "This computer";
}

static class Scanner
{
    /// Reads this computer. Can take several seconds, so call it off the UI thread. It changes nothing and needs no admin rights.
    public static Pc Read() => OperatingSystem.IsWindows() ? WindowsScan.Read() : OperatingSystem.IsMacOS() ? MacScan.Read() : LinuxScan.Read();

    /// Makers leave placeholders in their firmware. Those are worse than nothing.
    public static string Clean(string? s) { s = string.Join(' ', (s ?? "").Replace("(R)", "").Replace("(TM)", "").Replace("®", "").Replace("™", "").Split((char[]?)null, StringSplitOptions.RemoveEmptyEntries)); return Junk.Contains(s, StringComparer.OrdinalIgnoreCase) ? "" : s; }
    static readonly string[] Junk = ["To Be Filled By O.E.M.", "System manufacturer", "System Product Name", "Default string", "O.E.M.", "OEM", "Not Specified", "Not Applicable", "None", "Unknown", "INVALID", "x.x"];
}
