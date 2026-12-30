using System.Globalization;
using System.Windows;
using System.Windows.Input;
using System.Windows.Media;
namespace GreenAnt;

/// One set of readings. A missing value is null, and leaves a gap in its line.
sealed record Usage(DateTime Time, double? Gpu, double? Cpu, double? Ram, double? Disk, double? CpuTemp, double? GpuTemp, double? CpuWatts, double? GpuWatts);

/// The last five minutes of readings, kept in memory only and never saved.
sealed class UsageHistory
{
    public static readonly TimeSpan Window = TimeSpan.FromMinutes(5), Gap = TimeSpan.FromSeconds(15);
    readonly List<Usage> _all = []; public IReadOnlyList<Usage> All => _all;
    public void Add(Usage u) { if (_all.Count > 0 && u.Time < _all[^1].Time) _all.Clear(); /* the clock was changed */ _all.Add(u); _all.RemoveAll(x => u.Time - x.Time > Window); }
    /// Splits a line wherever a reading is missing or GreenAnt wasn't watching, so a graph never invents what happened in between.
    public static List<List<(DateTime Time, double Value)>> Lines(IEnumerable<Usage> all, Func<Usage, double?> pick)
    {
        var lines = new List<List<(DateTime, double)>>(); DateTime? last = null;
        foreach (var u in all) { if (pick(u) is not { } v) { last = null; continue; } if (last == null || u.Time - last > Gap) lines.Add([]); lines[^1].Add((u.Time, v)); last = u.Time; }
        return lines;
    }
    /// A tidy top for a scale that isn't a percentage.
    public static double Top(double max, double least) { double t = least; foreach (var x in new double[] { 25, 50, 75, 100, 150, 200, 300, 400, 600, 1000 }) if (t < max) t = x > t ? x : t; return Math.Max(t, max); }
}

/// Draws one or two lines from the history. Point at a large one to read the values at that moment.
sealed class Graph : FrameworkElement
{
    static DependencyProperty Ink(string n) => DependencyProperty.Register(n, typeof(Brush), typeof(Graph), new FrameworkPropertyMetadata(Brushes.Gray, FrameworkPropertyMetadataOptions.AffectsRender));
    public static readonly DependencyProperty MainProperty = Ink("Main"), OtherProperty = Ink("Other"), GridProperty = Ink("Grid"), TextProperty = Ink("Text");
    Brush Of(DependencyProperty p) => (Brush)GetValue(p);
    public Brush Main { get => Of(MainProperty); set => SetValue(MainProperty, value); } public Brush Other { get => Of(OtherProperty); set => SetValue(OtherProperty, value); }
    public Brush Grid { get => Of(GridProperty); set => SetValue(GridProperty, value); } public Brush Text { get => Of(TextProperty); set => SetValue(TextProperty, value); }
    public bool Small { get; set; } public string Unit { get; set; } = "%"; public double Least { get; set; } = 100; public bool Fixed { get; set; } = true;
    IReadOnlyList<Usage> _all = []; Func<Usage, double?> _a = _ => null; Func<Usage, double?>? _b; double? _mouse;

    public void Show(IReadOnlyList<Usage> all, Func<Usage, double?> a, Func<Usage, double?>? b = null) { (_all, _a, _b) = (all, a, b); InvalidateVisual(); }
    protected override void OnMouseMove(MouseEventArgs e) { if (!Small) { _mouse = e.GetPosition(this).X; InvalidateVisual(); } }
    protected override void OnMouseLeave(MouseEventArgs e) { _mouse = null; InvalidateVisual(); }

    protected override void OnRender(DrawingContext dc)
    {
        double left = Small ? 0 : 44, foot = Small ? 0 : 20, top = Small ? 2 : 8, w = ActualWidth - left - 2, h = ActualHeight - top - foot - 2; if (w < 10 || h < 10) return;
        dc.DrawRectangle(Brushes.Transparent, null, new(0, 0, ActualWidth, ActualHeight)); // so the whole area notices the mouse
        double most = _all.SelectMany(u => new[] { _a(u), _b?.Invoke(u) }).Max() ?? 0, max = Fixed ? Least : UsageHistory.Top(most, Least); var end = _all.Count == 0 ? DateTime.Now : _all[^1].Time;
        double X(DateTime t) => left + w * (1 - (end - t) / UsageHistory.Window); double Y(double v) => top + h * (1 - Math.Clamp(v / max, 0, 1));
        var line = new Pen(Grid, 1);
        foreach (var f in Small ? [0.0] : new[] { 0, .5, 1 }) { dc.DrawLine(line, new(left, Y(max * f)), new(left + w, Y(max * f))); if (!Small) { var t = Words($"{max * f:0}{Unit}"); dc.DrawText(t, new(left - 8 - t.Width, Y(max * f) - t.Height / 2)); } }
        if (!Small) { dc.DrawText(Words("5 min ago"), new(left, ActualHeight - 17)); var now = Words("Now"); dc.DrawText(now, new(left + w - now.Width, ActualHeight - 17)); }
        dc.PushClip(new RectangleGeometry(new(left, top - 2, w + 2, h + 4))); if (_b != null) Draw(_b, Other, 1.6, false); Draw(_a, Main, Small ? 1.8 : 2.2, _b == null); dc.Pop();
        if (_mouse is { } m && m >= left && _all.Count > 0)
        {
            var u = _all.MinBy(x => Math.Abs(X(x.Time) - m))!; if (Math.Abs(X(u.Time) - m) > 14) return; double x = X(u.Time); dc.DrawLine(new Pen(Text, 1), new(x, top), new(x, top + h));
            var said = Words(string.Join("   ", new[] { _a(u), _b?.Invoke(u) }.Where(v => v != null).Select(v => $"{v:0}{Unit}")) + $"   {u.Time:HH:mm:ss}"); double at = Math.Clamp(x + 8, left, Math.Max(left, left + w - said.Width));
            dc.DrawRectangle(Grid, null, new(at - 5, top, said.Width + 10, said.Height + 4)); dc.DrawText(said, new(at, top + 2));
        }
        void Draw(Func<Usage, double?> f, Brush ink, double thick, bool fill)
        {
            foreach (var p in UsageHistory.Lines(_all, f))
            {
                if (p.Count == 1) { dc.DrawEllipse(ink, null, new(X(p[0].Time), Y(p[0].Value)), 1.6, 1.6); continue; }
                StreamGeometry Shape(bool area) { var g = new StreamGeometry(); using var c = g.Open(); c.BeginFigure(area ? new(X(p[0].Time), Y(0)) : new(X(p[0].Time), Y(p[0].Value)), area, area); foreach (var (t, v) in area ? p : p.Skip(1)) c.LineTo(new(X(t), Y(v)), !area, true); if (area) c.LineTo(new(X(p[^1].Time), Y(0)), false, false); return g; }
                if (fill) { dc.PushOpacity(.16); dc.DrawGeometry(ink, null, Shape(true)); dc.Pop(); } dc.DrawGeometry(null, new Pen(ink, thick) { LineJoin = PenLineJoin.Round }, Shape(false));
            }
        }
        FormattedText Words(string s) => new(s, CultureInfo.CurrentUICulture, FlowDirection.LeftToRight, new Typeface("Segoe UI"), 11.5, Text, VisualTreeHelper.GetDpi(this).PixelsPerDip);
    }
}
