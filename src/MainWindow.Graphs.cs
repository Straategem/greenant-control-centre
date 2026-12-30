using System.Windows.Automation;
using System.Windows.Controls;
namespace GreenAnt;

/// The small graphs on the Overview page and the large ones on the Graphs page.
public partial class MainWindow
{
    readonly UsageHistory _history = new(); bool _measured;
    void ShowGraphs(Metrics.Sample s, double ram)
    {
        if (!_measured) { _measured = true; return; } // processor and drive use are measured between two readings, so the first is always 0
        _history.Add(new(DateTime.Now, s.Gpu, s.Cpu, ram, s.Disk, _cpuTemp > 0 ? _cpuTemp : null, s.GpuTemp, s.CpuWatts, s.GpuWatts)); var h = _history.All;
        GpuMini.Show(h, u => u.Gpu); CpuMini.Show(h, u => u.Cpu); RamMini.Show(h, u => u.Ram); DiskMini.Show(h, u => u.Disk);
        One(GpuGraph, GpuNow, "Graphics card", "%", u => u.Gpu); One(CpuGraph, CpuNow, "Processor", "%", u => u.Cpu); One(RamGraph, RamNow, "Memory", "%", u => u.Ram); One(DiskGraph, DiskNow, "Drive activity", "%", u => u.Disk);
        Two(TempGraph, TempNow, "Temperature", " °C", u => u.CpuTemp, u => u.GpuTemp); Two(PowerGraph, PowerNow, "Power use", " W", u => u.CpuWatts, u => u.GpuWatts);

        void One(Graph g, TextBlock t, string name, string unit, Func<Usage, double?> f) { g.Show(h, f); t.Text = $"{Say(f(h[^1]), unit)}, peak {Say(h.Max(f), unit)}"; AutomationProperties.SetName(g, $"{name}: {t.Text}"); }
        void Two(Graph g, TextBlock t, string name, string unit, Func<Usage, double?> a, Func<Usage, double?> b) { g.Show(h, a, b); t.Text = $"Processor {Say(a(h[^1]), unit)}, graphics {Say(b(h[^1]), unit)}"; AutomationProperties.SetName(g, $"{name}: {t.Text}"); }
        static string Say(double? v, string unit) => v is { } x ? $"{x:0}{unit}" : "–";
    }
}
