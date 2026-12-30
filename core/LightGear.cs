namespace GreenAnt;

/// Finds plugged-in devices from makers known for RGB lighting, so nothing with lights is missed just because GreenAnt can't control it yet.
static class LightGear
{
    public record Item(string Maker, string Name, int MakerId, int ModelId) { public bool Is(string deviceId) => deviceId.Contains($"VID_{MakerId:X4}", StringComparison.OrdinalIgnoreCase) && deviceId.Contains($"PID_{ModelId:X4}", StringComparison.OrdinalIgnoreCase); }
    static readonly Dictionary<int, string> Makers = new()
    {
        [0x046D] = "Logitech", [0x1532] = "Razer", [0x1B1C] = "Corsair", [0x1038] = "SteelSeries", [0x0951] = "HyperX", [0x03F0] = "HP or HyperX", [0x0B05] = "ASUS", [0x1462] = "MSI", [0x0DB0] = "MSI", [0x1E71] = "NZXT", [0x2516] = "Cooler Master",
        [0x264A] = "Thermaltake", [0x0CF2] = "Lian Li", [0x3633] = "DeepCool", [0x26CE] = "ASRock", [0x1044] = "Gigabyte", [0x0414] = "Gigabyte", [0x187C] = "Alienware", [0x1E7D] = "Roccat", [0x3434] = "Keychron", [0x31E3] = "Wooting", [0x048D] = "ITE (built-in lights)",
    };
    static readonly string[] NoLights = ["receiver", "webcam", "camera", "dongle", "hub", "storage", "card reader", "unifying", "printer", "laserjet", "officejet", "deskjet"];
    public static List<Item> Find(IEnumerable<Usb> usb)
    {
        var all = new List<Item>();
        foreach (var g in usb.Where(u => Makers.ContainsKey(u.Maker)).GroupBy(u => (u.Maker, u.Model)))
        {
            var names = g.Select(u => u.Name).Where(n => n.Length > 0 && !n.StartsWith("USB ") && !n.StartsWith("HID", StringComparison.Ordinal)).Distinct().ToList(); bool all0 = names.Count > 0; names.RemoveAll(n => NoLights.Any(x => n.Contains(x, StringComparison.OrdinalIgnoreCase)));
            if (all0 && names.Count == 0) continue; string maker = Makers[g.Key.Maker];
            all.AddRange((names.Count == 0 ? [$"{maker} device"] : names).Select(n => new Item(maker, n, g.Key.Maker, g.Key.Model)));
        }
        return all;
    }
}
