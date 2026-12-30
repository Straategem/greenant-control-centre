namespace GreenAnt;

/// Good, Look (worth doing) or Fix (something isn't working). Link is a page or Windows setting that opens only when you click it.
enum Level { Good, Look, Fix }
sealed record Tip(Level Level, string Title, string Text, string? Link = null, string? Button = null);

static class Advice
{
    public const string OptionalUpdates = "ms-settings:windowsupdate-optionalupdates";
    /// Graphics makers release drivers several times a year. After this long it's worth a look.
    const int OldMonths = 12;

    public static List<Tip> For(Pc pc, List<Offer>? offers, DateOnly today)
    {
        var tips = new List<Tip>();
        foreach (var d in pc.Devices.Where(d => d.Problem != null).DistinctBy(d => (d.Name, d.Problem)))
            tips.Add(new(Level.Fix, d.Name, d.Problem + ". " + (pc.Os == Os.Windows ? "Look for its driver in Windows' optional updates, or on the support page for your PC." : "Look for a driver in your system's updates."), pc.Os == Os.Windows ? OptionalUpdates : null, pc.Os == Os.Windows ? "Open optional updates" : null));
        var better = Newer(pc, offers); // Windows also lists drivers older than yours, and those would be a step back
        foreach (var (d, o) in better) tips.Add(new(Level.Look, d.Name, $"Windows Update has a newer driver, from {o.Date:MMMM yyyy}. Yours is from {d.Date:MMMM yyyy}.", OptionalUpdates, "Open optional updates"));
        foreach (var d in pc.Devices.Where(d => d.Part == Part.Graphics && d.Problem == null && better.All(b => b.Device != d)))
        {
            if (pc.Os == Os.Linux && d.Driver?.StartsWith("nouveau") == true) tips.Add(new(Level.Look, d.Name, "It's using the basic open-source driver. NVIDIA's own driver is usually faster in games and saves more power. Install it with your system's driver tool."));
            else if (d.Date is { } made && Months(made, today) is var age && age >= OldMonths) { var l = MakerPage(d.Name + " " + d.Maker); tips.Add(new(Level.Look, d.Name, $"Its driver is {Age(age)} old, so there's probably a newer one.", l?.Url, l == null ? null : $"Open {l.Value.Name}'s driver page")); }
        }
        if (pc.Os == Os.Mac) tips.Add(new(Level.Good, "Drivers come with macOS", "Apple updates them in System Settings, under General, then Software Update."));
        if (tips.All(t => t.Level == Level.Good)) tips.Insert(0, new(Level.Good, "Nothing needs attention", "Every device GreenAnt can see is working."));
        return [.. tips.OrderByDescending(t => t.Level)];
    }
    /// Only drivers that match a device in this PC and are newer than the one it has.
    public static List<(Device Device, Offer Offer)> Newer(Pc pc, List<Offer>? offers) => [.. (offers ?? []).Where(o => o.Id.Length > 0 && !o.Kind.Equals("Extension", StringComparison.OrdinalIgnoreCase))
        .Select(o => (D: pc.Devices.FirstOrDefault(d => d.Id.StartsWith(o.Id, StringComparison.OrdinalIgnoreCase) && d.Date != null), O: o)).Where(x => x.D != null && x.O.Date > x.D.Date).GroupBy(x => x.D!).Select(g => (g.Key, g.MaxBy(x => x.O.Date).O))];
    public static int Months(DateOnly from, DateOnly to) => (to.Year - from.Year) * 12 + to.Month - from.Month - (to.Day < from.Day ? 1 : 0);
    static string Age(int m) => m < 24 ? $"{m} months" : $"{m / 12} years";
    static (string Name, string Url)? MakerPage(string s) => s.Contains("NVIDIA", StringComparison.OrdinalIgnoreCase) ? ("NVIDIA", "https://www.nvidia.com/drivers/") : s.Contains("AMD", StringComparison.OrdinalIgnoreCase) || s.Contains("Radeon", StringComparison.OrdinalIgnoreCase) || s.Contains("Advanced Micro", StringComparison.OrdinalIgnoreCase) ? ("AMD", "https://www.amd.com/en/support/download/drivers.html") : s.Contains("Intel", StringComparison.OrdinalIgnoreCase) ? ("Intel", "https://www.intel.com/content/www/us/en/download-center/home.html") : null;
}
