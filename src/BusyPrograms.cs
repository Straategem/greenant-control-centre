using System.Diagnostics;
namespace GreenAnt;

/// Which programs use the most processor time between two looks. It only reads what Windows shows any program.
sealed class BusyPrograms
{
    public record Seen(int Id, string Name, TimeSpan Used); public record Row(string Name, double Percent);
    List<Seen> _last = []; long _at;
    /// The first call has nothing to compare with, so it returns null.
    public List<Row>? Read()
    {
        var now = new List<Seen>(); foreach (var p in Process.GetProcesses()) using (p) try { if (p.Id != 0) now.Add(new(p.Id, p.ProcessName, p.TotalProcessorTime)); } catch (Exception e) when (e is InvalidOperationException or System.ComponentModel.Win32Exception) { } // closed meanwhile, or protected by Windows
        long at = Stopwatch.GetTimestamp(); var rows = _at == 0 ? null : Compare(_last, now, Stopwatch.GetElapsedTime(_at, at), Environment.ProcessorCount); (_last, _at) = (now, at); return rows;
    }
    /// Programs with the same name are added together, as a share of the whole processor.
    public static List<Row> Compare(IEnumerable<Seen> before, IEnumerable<Seen> now, TimeSpan time, int threads)
    {
        if (time <= TimeSpan.Zero) return []; var was = before.ToDictionary(b => (b.Id, b.Name), b => b.Used);
        return [.. now.Where(n => was.TryGetValue((n.Id, n.Name), out var u) && n.Used >= u).GroupBy(n => n.Name, StringComparer.OrdinalIgnoreCase).Select(g => new Row(g.Key, 100 * g.Sum(n => (n.Used - was[(n.Id, n.Name)]).TotalSeconds) / time.TotalSeconds / threads)).Where(r => r.Percent >= .5).OrderByDescending(r => r.Percent)];
    }
}
