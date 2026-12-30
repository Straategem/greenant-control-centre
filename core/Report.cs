using System.Text;
namespace GreenAnt;

static class Report
{
    /// Plain text to read or paste into a problem report. Names and versions only.
    public static string Text(Pc pc, List<Tip> tips)
    {
        var s = new StringBuilder(); s.AppendLine($"{pc.Title}\n{pc.System}\n{pc.Processor}, {pc.Threads} threads, {pc.MemoryGb:0} GB memory, {(pc.Battery == true ? "battery" : "no battery")}\n\nWhat to do");
        foreach (var t in tips) s.AppendLine($"  {(t.Level switch { Level.Good => "[ok]", Level.Look => "[look]", _ => "[fix]" })} {t.Title}: {t.Text}");
        s.AppendLine("\nDevices"); foreach (var d in Main(pc)) s.AppendLine($"  {d.Part}: {d.Name}{(d.Driver is { Length: > 0 } v ? $", driver {v}" : "")}{(d.Date is { } x ? $", {x:yyyy-MM-dd}" : "")}");
        s.AppendLine("\nMay have lights"); var gear = LightGear.Find(pc.Usb); foreach (var g in gear) s.AppendLine($"  {g.Maker}: {g.Name} ({g.MakerId:X4}:{g.ModelId:X4})"); if (gear.Count == 0) s.AppendLine("  None found over USB");
        return s.ToString();
    }
    /// The devices people care about, without the hundreds of small parts inside every PC.
    public static List<Device> Main(Pc pc) => [.. pc.Devices.Where(d => d.Part != Part.Other && d.Problem == null && (d.Part == Part.Graphics || d.Maker != "Microsoft")).DistinctBy(d => (d.Part, d.Name)).OrderBy(d => d.Part).ThenBy(d => d.Name)];
}
